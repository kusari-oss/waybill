//! Integration tests for US3 (container-image scans with Python / npm
//! workloads). Synthesises minimal docker-save tarballs on the fly so
//! CI doesn't need Docker, pull bandwidth, or large checked-in blobs.
//!
//! Each test builds an outer tar holding `manifest.json` + one layer
//! tar whose contents are the image's rootfs. The waybill CLI is then
//! invoked with `--image <tarball>`; the resulting SBOM is inspected.
//!
//! This is the integration-test counterpart to the per-module image-
//! mode unit tests in `pip.rs` and `npm.rs` — those verify the walker
//! logic; this verifies the full pipeline (extract → walk → enrich →
//! serialize) end-to-end.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One file to plant in the synthetic image's rootfs.
struct ImageFile {
    path: &'static str,
    content: Vec<u8>,
}

/// Build a docker-save tarball containing `files` as a single layer.
/// Returns the on-disk path; the caller is responsible for the TempDir
/// lifetime (the TempDir is moved out via `.into_path()` so the
/// tarball survives the test function).
fn build_synthetic_image(files: &[ImageFile]) -> PathBuf {
    // Inner layer tar.
    let mut layer_bytes = Vec::new();
    {
        let mut layer_tar = tar::Builder::new(&mut layer_bytes);
        for f in files {
            let mut header = tar::Header::new_ustar();
            header.set_path(f.path).unwrap();
            header.set_size(f.content.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            layer_tar.append(&header, f.content.as_slice()).unwrap();
        }
        layer_tar.finish().unwrap();
    }

    // Outer tarball.
    let manifest =
        r#"[{"Config":"config.json","RepoTags":["waybill-test:latest"],"Layers":["layer0/layer.tar"]}]"#;
    let tmp = tempfile::NamedTempFile::new().unwrap();
    let path = tmp.path().to_path_buf();
    let file = tmp.reopen().unwrap();
    {
        let mut outer = tar::Builder::new(file);

        let mut mh = tar::Header::new_ustar();
        mh.set_path("manifest.json").unwrap();
        mh.set_size(manifest.len() as u64);
        mh.set_mode(0o644);
        mh.set_cksum();
        outer.append(&mh, manifest.as_bytes()).unwrap();

        let mut lh = tar::Header::new_ustar();
        lh.set_path("layer0/layer.tar").unwrap();
        lh.set_size(layer_bytes.len() as u64);
        lh.set_mode(0o644);
        lh.set_cksum();
        outer.append(&lh, layer_bytes.as_slice()).unwrap();

        outer.into_inner().unwrap().flush().unwrap();
    }
    tmp.persist(&path).unwrap();
    path
}

fn scan_image(tarball: &Path) -> serde_json::Value {
    scan_image_with_stderr(tarball).0
}

/// `scan_image`'s document and the run's stderr.
fn scan_image_with_stderr(tarball: &Path) -> (serde_json::Value, String) {
    let bin = env!("CARGO_BIN_EXE_waybill");
    // Held until the output is read: a dropped temp file frees its name (#1727).
    let out_path_dir = tempfile::tempdir().unwrap();
    let out_path = out_path_dir.path().join("out");
    let output = Command::new(bin)
        .arg("--offline")
        .arg("sbom")
        .arg("scan")
        .arg("--image")
        .arg(tarball)
        .arg("--output")
        .arg(&out_path)
        .arg("--no-deep-hash")
        .output()
        .expect("waybill should run");
    assert!(
        output.status.success(),
        "scan failed: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let raw = std::fs::read_to_string(&out_path).expect("read sbom");
    (serde_json::from_str(&raw).expect("valid JSON"), String::from_utf8_lossy(&output.stderr).into_owned())
}

fn components_by_prefix<'a>(
    sbom: &'a serde_json::Value,
    prefix: &str,
) -> Vec<&'a serde_json::Value> {
    sbom["components"]
        .as_array()
        .expect("components array")
        .iter()
        .filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with(prefix)))
        .collect()
}

fn has_aggregate_complete_for(sbom: &serde_json::Value, purl_prefix: &str) -> bool {
    sbom["compositions"]
        .as_array()
        .expect("compositions array")
        .iter()
        .any(|r| {
            r["aggregate"].as_str() == Some("complete")
                && r["assemblies"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .any(|p| p.as_str().is_some_and(|s| s.starts_with(purl_prefix)))
                    })
                    .unwrap_or(false)
        })
}

// ----------------------------------------------------------------------
// T040 — Python-on-Debian image scan
// ----------------------------------------------------------------------

/// A minimal dpkg status stanza — three fields, newline-terminated.
fn dpkg_stanza(name: &str, version: &str, arch: &str) -> String {
    format!(
        "Package: {name}\nStatus: install ok installed\nVersion: {version}\nArchitecture: {arch}\nMaintainer: Debian <debian@example.org>\n\n"
    )
}

/// A minimal PEP 639 METADATA blob.
fn pypi_metadata(name: &str, version: &str, license: &str) -> String {
    format!(
        "Metadata-Version: 2.1\nName: {name}\nVersion: {version}\nLicense-Expression: {license}\nAuthor: Test\n"
    )
}

#[test]
fn scan_python_image_emits_mixed_deb_and_pypi_components() {
    let files = vec![
        // Distro identity — this synthetic image carries no VERSION_ID, so
        // the distro tag falls back to VERSION_CODENAME and deb PURLs get
        // `distro=bookworm`. Real images with ID + VERSION_ID would emit
        // `distro=debian-12` (the canonical form) instead.
        ImageFile {
            path: "etc/os-release",
            content: b"ID=debian\nVERSION_CODENAME=bookworm\n".to_vec(),
        },
        // Two deb packages in the dpkg status db.
        ImageFile {
            path: "var/lib/dpkg/status",
            content: [
                dpkg_stanza("libc6", "2.36-9", "amd64"),
                dpkg_stanza("python3", "3.11.2-1", "amd64"),
            ]
            .concat()
            .into_bytes(),
        },
        // Two pypi packages under the Debian system-python site-packages.
        ImageFile {
            path: "usr/lib/python3.11/dist-packages/fastapi-0.109.0.dist-info/METADATA",
            content: pypi_metadata("fastapi", "0.109.0", "MIT").into_bytes(),
        },
        ImageFile {
            path: "usr/lib/python3.11/dist-packages/httpx-0.25.0.dist-info/METADATA",
            content: pypi_metadata("httpx", "0.25.0", "BSD-3-Clause").into_bytes(),
        },
    ];
    let tarball = build_synthetic_image(&files);
    let sbom = scan_image(&tarball);

    let deb = components_by_prefix(&sbom, "pkg:deb/");
    let pypi = components_by_prefix(&sbom, "pkg:pypi/");

    assert_eq!(
        deb.len(),
        2,
        "expected libc6 + python3, got {:?}",
        deb.iter().map(|c| c["name"].as_str()).collect::<Vec<_>>()
    );
    assert_eq!(
        pypi.len(),
        2,
        "expected fastapi + httpx, got {:?}",
        pypi.iter().map(|c| c["name"].as_str()).collect::<Vec<_>>()
    );

    // Both ecosystems must be marked aggregate=complete — dpkg db was
    // read in full, and the pypi entries came from authoritative
    // dist-info (deployed tier).
    assert!(
        has_aggregate_complete_for(&sbom, "pkg:deb/"),
        "deb ecosystem must be aggregate=complete"
    );
    assert!(
        has_aggregate_complete_for(&sbom, "pkg:pypi/"),
        "pypi ecosystem must be aggregate=complete"
    );

    // Every PURL starts with a well-formed prefix (conformance smoke).
    for c in sbom["components"].as_array().unwrap() {
        let p = c["purl"].as_str().unwrap();
        assert!(
            p.starts_with("pkg:deb/") || p.starts_with("pkg:pypi/") || p.starts_with("pkg:apk/"),
            "unexpected PURL prefix: {p}"
        );
    }
}

// ----------------------------------------------------------------------
// T041 — Node-on-Alpine image scan
// ----------------------------------------------------------------------

/// A minimal apk installed-db entry. `C:` is the SHA-1-base64 marker
/// that `apk` uses per package — we leave it unset because
/// `has_npm_signal` / the apk reader tolerate missing fields.
fn apk_stanza(name: &str, version: &str) -> String {
    format!("P:{name}\nV:{version}\nA:x86_64\n\n")
}

fn npm_package_json(name: &str, version: &str, license: &str) -> String {
    format!(r#"{{"name":"{name}","version":"{version}","license":"{license}"}}"#)
}

#[test]
fn scan_node_image_emits_mixed_apk_and_npm_components() {
    let files = vec![
        // Alpine identity — no codename, but `os-release` is still
        // consumed.
        ImageFile {
            path: "etc/os-release",
            content: b"ID=alpine\nVERSION_ID=3.19.1\n".to_vec(),
        },
        // Two apk packages.
        ImageFile {
            path: "lib/apk/db/installed",
            content: [apk_stanza("musl", "1.2.4_git20230717-r4"), apk_stanza("nodejs", "20.10.0-r0")]
                .concat()
                .into_bytes(),
        },
        // App root at the node:*-image convention: /usr/src/app/.
        ImageFile {
            path: "usr/src/app/package.json",
            content: br#"{"name":"myapp","version":"0.1.0","dependencies":{"express":"^4.18.2"}}"#.to_vec(),
        },
        // node_modules/ installed tree.
        ImageFile {
            path: "usr/src/app/node_modules/express/package.json",
            content: npm_package_json("express", "4.18.2", "MIT").into_bytes(),
        },
        ImageFile {
            path: "usr/src/app/node_modules/safe-buffer/package.json",
            content: npm_package_json("safe-buffer", "5.2.1", "MIT").into_bytes(),
        },
    ];
    let tarball = build_synthetic_image(&files);
    let sbom = scan_image(&tarball);

    let apk = components_by_prefix(&sbom, "pkg:apk/");
    let npm = components_by_prefix(&sbom, "pkg:npm/");

    assert_eq!(
        apk.len(),
        2,
        "expected musl + nodejs, got {:?}",
        apk.iter().map(|c| c["name"].as_str()).collect::<Vec<_>>()
    );
    // #1170: three, not two. `myapp` is the app's own main module at
    // /usr/src/app/package.json. Before #1170 it was skipped from
    // `components[]` on the assumption that a lone main module is always
    // the document's subject — but for an `--image` scan the IMAGE is
    // the subject, so skipping it dropped it from the document
    // altogether. It now emits as a component like any other package.
    let mut npm_names: Vec<&str> =
        npm.iter().filter_map(|c| c["name"].as_str()).collect();
    npm_names.sort_unstable();
    assert_eq!(
        npm_names,
        vec!["express", "myapp", "safe-buffer"],
        "expected express + safe-buffer from the node_modules walk under \
         /usr/src/app/, plus the app's own main module (#1170)"
    );

    assert!(
        has_aggregate_complete_for(&sbom, "pkg:apk/"),
        "apk ecosystem must be aggregate=complete"
    );
    assert!(
        has_aggregate_complete_for(&sbom, "pkg:npm/"),
        "npm ecosystem must be aggregate=complete (node_modules is deployed tier)"
    );
}

#[test]
fn scan_image_with_mixed_deb_pypi_npm_surfaces_all_three() {
    // Polyglot image: Debian base + a pypi install + an npm app. The
    // whole point of US3 is that all three ecosystems land in the same
    // SBOM from a single `--image` invocation.
    let files = vec![
        ImageFile {
            path: "etc/os-release",
            content: b"ID=debian\nVERSION_CODENAME=bookworm\n".to_vec(),
        },
        ImageFile {
            path: "var/lib/dpkg/status",
            content: dpkg_stanza("libc6", "2.36-9", "amd64").into_bytes(),
        },
        ImageFile {
            path: "usr/lib/python3.11/dist-packages/requests-2.31.0.dist-info/METADATA",
            content: pypi_metadata("requests", "2.31.0", "Apache-2.0").into_bytes(),
        },
        ImageFile {
            path: "app/package.json",
            content: br#"{"name":"service","version":"0.0.1","dependencies":{"lodash":"^4"}}"#.to_vec(),
        },
        ImageFile {
            path: "app/node_modules/lodash/package.json",
            content: npm_package_json("lodash", "4.17.21", "MIT").into_bytes(),
        },
    ];
    let tarball = build_synthetic_image(&files);
    let sbom = scan_image(&tarball);

    assert_eq!(components_by_prefix(&sbom, "pkg:deb/").len(), 1);
    assert_eq!(components_by_prefix(&sbom, "pkg:pypi/").len(), 1);
    // #1170: lodash from the node_modules walk, plus `service` — the
    // app's own main module at /app/package.json, which was previously
    // dropped from the document because a lone main module was assumed
    // to be the subject. For an `--image` scan the image is.
    let mut npm_names: Vec<&str> = components_by_prefix(&sbom, "pkg:npm/")
        .iter()
        .filter_map(|c| c["name"].as_str())
        .collect();
    npm_names.sort_unstable();
    assert_eq!(npm_names, vec!["lodash", "service"]);
}

/// #1170 — the document must SAY the image outranked a main module.
///
/// The report's second complaint was silence: "The document has no
/// `waybill:root-selection-heuristic` property, and the scan logs no
/// root-selection warning, so nothing indicates that a heuristic chose
/// this root." The old branch-2 fast path returned `heuristic: None`
/// and `losers: []`, so there was nothing to emit.
///
/// C69 is emitted only when a heuristic fired AND something lost, which
/// is why images with no main module at all (most `oci_*` fixtures) emit
/// nothing and their goldens are unchanged by this fix — no displacement
/// happened there. Here one did.
fn image_subject_records_the_main_modules_it_outranked_issue_1170(scan: &(serde_json::Value, String)) {
    let (sbom, stderr) = scan;

    let props = sbom["metadata"]["properties"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let heuristic: Vec<&str> = props
        .iter()
        .filter(|p| p["name"].as_str() == Some("waybill:root-selection-heuristic"))
        .filter_map(|p| p["value"].as_str())
        .collect();

    assert!(
        !heuristic.is_empty(),
        "the document must record WHY the image is the subject (#1170); \
         properties = {:?}",
        props
            .iter()
            .filter_map(|p| p["name"].as_str())
            .collect::<Vec<_>>()
    );
    let joined = heuristic.join(" ");
    assert!(
        joined.contains("explicit-scan-target"),
        "heuristic must name the explicit-scan-target rung; got {joined:?}"
    );
    assert!(
        joined.contains("0.99"),
        "heuristic must carry the rung's confidence; got {joined:?}"
    );

    // The displaced PURLs are NOT in this annotation: C69's envelope is
    // `{heuristic, confidence}` for every branch. `losers` drives the
    // FR-007 WARN instead, which is the surface branches 5-8 use too.
    // Asserted here so "the document says why" and "the operator is told
    // what lost" are both covered, rather than assumed. (Spec 2022: from
    // the same scan's stderr; this ran the identical scan a second time.)
    assert!(
        stderr.contains("explicit-scan-target"),
        "the FR-007 warning must name the rung; stderr tail = {:?}",
        &stderr[stderr.len().saturating_sub(600)..]
    );
    assert!(
        stderr.contains("waybill-fixture-app"),
        "the FR-007 warning must name the displaced main module; \
         stderr tail = {:?}",
        &stderr[stderr.len().saturating_sub(600)..]
    );
}

// ----------------------------------------------------------------------
// Feature 005 US1 — npm scoping in --image mode
// ----------------------------------------------------------------------

/// T021 — `--image` scans must emit npm-internals components with the
/// `waybill:npm-role = internal` property so downstream consumers can
/// distinguish application deps from the npm tooling that ships in the
/// base image.
#[test]
fn image_scan_emits_mikebom_npm_role_property() {
    let files = vec![
        // npm itself at the canonical global-install layout.
        ImageFile {
            path: "usr/lib/node_modules/npm/package.json",
            content: npm_package_json("npm", "10.2.4", "Artistic-2.0").into_bytes(),
        },
        // One bundled internal dep under npm's own node_modules tree.
        ImageFile {
            path: "usr/lib/node_modules/npm/node_modules/@npmcli/arborist/package.json",
            content: npm_package_json("@npmcli/arborist", "7.0.0", "ISC").into_bytes(),
        },
    ];
    let tarball = build_synthetic_image(&files);
    let sbom = scan_image(&tarball);

    // At least one component should carry waybill:npm-role=internal.
    let components = sbom["components"].as_array().expect("components");
    let tagged: Vec<&serde_json::Value> = components
        .iter()
        .filter(|c| {
            c["properties"]
                .as_array()
                .map(|props| {
                    props.iter().any(|p| {
                        p["name"].as_str() == Some("waybill:npm-role")
                            && p["value"].as_str() == Some("internal")
                    })
                })
                .unwrap_or(false)
        })
        .collect();
    assert!(
        !tagged.is_empty(),
        "expected at least one component with waybill:npm-role=internal in --image output"
    );
}

// ── #1170 — the image is the document's subject ─────────────────────
//
// `select_root`'s ladder had no notion of an image. An image reached
// the subject only through branch 7, the last-resort
// `SyntheticPlaceholder` at confidence 0.30, while branch 2 ("exactly
// one main-module component") sits five rungs above it. So a single
// package anywhere in the rootfs silently became the subject, with
// `heuristic: None` and no losers — which is why the reporter saw no
// `waybill:root-selection-heuristic` and no warning.
//
// Reported against `node:22-alpine`, whose global yarn install at
// `/opt/yarn-v1.22.22/package.json` is the lone main module, making
// every `node:*`-derived image ingest as `pkg:npm/yarn@1.22.22`.
// `python:3.13-slim` looked correct only because it has no main module
// at all, so it fell to branch 7 by accident rather than by rule.
//
// Reproduced here hermetically: one main module in the rootfs, no
// network, no registry.

/// The document subject (CDX `metadata.component`).
fn subject(sbom: &serde_json::Value) -> &serde_json::Value {
    sbom.get("metadata")
        .and_then(|m| m.get("component"))
        .expect("every CDX document has metadata.component")
}

#[test]
fn image_with_one_main_module_keeps_the_image_as_subject_issue_1170() {
    // An app package.json at the node:*-image convention, exactly as
    // the reporter's image carries its global yarn: the ONLY main
    // module in the rootfs, so pre-fix it won ladder branch 2.
    let files = vec![
        ImageFile {
            path: "etc/os-release",
            content: b"ID=alpine\nVERSION_ID=3.19.1\n".to_vec(),
        },
        ImageFile {
            path: "lib/apk/db/installed",
            content: apk_stanza("musl", "1.2.4_git20230717-r4").into_bytes(),
        },
        ImageFile {
            path: "usr/src/app/package.json",
            content: br#"{"name":"waybill-fixture-app","version":"0.1.0"}"#.to_vec(),
        },
    ];
    let tarball = build_synthetic_image(&files);
    let sbom = scan_image(&tarball);

    let subj = subject(&sbom);
    let purl = subj.get("purl").and_then(|p| p.as_str()).unwrap_or("");
    let name = subj.get("name").and_then(|n| n.as_str()).unwrap_or("");

    assert!(
        !purl.starts_with("pkg:npm/"),
        "a package inside the rootfs must not become the image's subject \
         (#1170); got purl={purl:?} name={name:?}"
    );
    assert!(
        purl.starts_with("pkg:generic/"),
        "the image is the subject, carried as pkg:generic/<target>; \
         got purl={purl:?} name={name:?}"
    );

    // The displaced main module must still be IN the document — this
    // changes which component is the subject, not what is inventoried.
    let all: Vec<&str> = sbom["components"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| c["purl"].as_str().or_else(|| c["name"].as_str()).unwrap_or("?"))
                .collect()
        })
        .unwrap_or_default();
    let npm = components_by_prefix(&sbom, "pkg:npm/");
    assert!(
        npm.iter().any(|c| c["name"].as_str() == Some("waybill-fixture-app")),
        "the app package stays a component, just not the subject; npm={:?} ALL={:?}",
        npm.iter().map(|c| c["name"].as_str()).collect::<Vec<_>>(),
        all
    );
}

/// #1186 — the subject must also ROOT the dependency graph.
///
/// `build_metadata` picks the subject through `select_root`, which since
/// #1170 returns `ExplicitScanTarget` for an explicitly named image.
/// `builder.rs` derived `target_ref` separately, from the first component
/// annotated `waybill:component-role: main-module`, and
/// `build_dependencies` keys the whole graph off that. When the image
/// carried a main module the two disagreed: the subject was the image,
/// the graph was rooted at the in-image package, and `dependencies[]`
/// had no entry for the subject at all.
///
/// The second half matters as much as the first. `build_dependencies`
/// anchors orphans with "primary depends on every component nothing else
/// depends on". Fired on the wrong primary, that made an ordinary npm
/// package declare `dependsOn` every apk package in the image — observed
/// on the nightly `node:22-alpine` target, where `pkg:npm/yarn@1.22.22`
/// claimed nineteen dependencies it does not have.
///
/// SPDX 2.3 was never affected: its root holds the anchor edges and the
/// in-image main module has out-degree zero there.
fn image_subject_roots_the_dependency_graph_issue_1186(scan: &(serde_json::Value, String)) {
    let (sbom, _stderr) = scan;

    let subject = sbom["metadata"]["component"]["bom-ref"]
        .as_str()
        .expect("subject bom-ref")
        .to_string();
    let deps = sbom["dependencies"].as_array().cloned().unwrap_or_default();
    let refs: Vec<&str> = deps.iter().filter_map(|d| d["ref"].as_str()).collect();

    let subject_entry = deps
        .iter()
        .find(|d| d["ref"].as_str() == Some(subject.as_str()));
    let subject_edges = subject_entry
        .and_then(|d| d["dependsOn"].as_array())
        .map(|a| a.len())
        .unwrap_or(0);

    assert!(
        subject_entry.is_some(),
        "the subject must have a dependencies[] entry, or nothing walking \
         from metadata.component finds anything; subject={subject} refs={refs:?}"
    );
    assert!(
        subject_edges > 0,
        "the subject must anchor the graph, not sit in it with an empty \
         dependsOn; subject={subject}"
    );

    // The in-image main module is an ordinary component now. It must not
    // have inherited the orphan-anchor role, which is what produced the
    // `yarn dependsOn alpine-baselayout` class of false edge.
    let main_module = "pkg:npm/waybill-fixture-app@0.1.0";
    assert!(
        refs.contains(&main_module),
        "the in-image main module must still be in the graph; refs={refs:?}"
    );
    let main_module_edges: Vec<&str> = deps
        .iter()
        .find(|d| d["ref"].as_str() == Some(main_module))
        .and_then(|d| d["dependsOn"].as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    assert!(
        main_module_edges.is_empty(),
        "the in-image main module declares no dependencies, so it must not \
         carry the root's orphan anchors; got {main_module_edges:?}"
    );
}

/// Spec 2022: the #1170 and #1186 checks, which scanned the same image (one
/// apk OS and one npm main module) three times between them, run against
/// one scan; a failure names every check that failed.
#[test]
fn the_image_with_a_main_module_scan_passes_every_check() {
    let files = vec![
        ImageFile {
            path: "etc/os-release",
            content: b"ID=alpine\nVERSION_ID=3.19.1\n".to_vec(),
        },
        ImageFile {
            path: "usr/src/app/package.json",
            content: br#"{"name":"waybill-fixture-app","version":"0.1.0"}"#.to_vec(),
        },
    ];
    let tarball = build_synthetic_image(&files);
    let scan = scan_image_with_stderr(&tarball);
    crate::common::checks::run(
        &scan,
        &[
            ("image_subject_records_the_main_modules_it_outranked_issue_1170", image_subject_records_the_main_modules_it_outranked_issue_1170),
            ("image_subject_roots_the_dependency_graph_issue_1186", image_subject_roots_the_dependency_graph_issue_1186),
        ],
    );
}
