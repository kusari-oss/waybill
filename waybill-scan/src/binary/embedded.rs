//! Milestone 1378 (#1396) — the modules compiled into the binaries under one
//! path, and nothing else.
//!
//! The nix closure tier asks this of each closure member's output. It is
//! deliberately **not** a scan of that output. Measured on `rustc-1.95.0`, a
//! scan returns 709 crates and not one of them comes from a binary: they are
//! `Cargo.lock` files the compiler ships as source. A caller that wants to
//! know what was *linked into* a program must not be handed every lockfile a
//! build tool happens to carry.
//!
//! So this runs exactly two readers — Go BuildInfo and cargo-auditable — by
//! calling the functions the standalone binary scan calls. That is the whole
//! reason it lives here: two paths that share the recognition code cannot
//! disagree about what a binary contains.
//!
//! A binary's description of *itself* (the Go main module, the cargo root
//! crate) is returned separately and never as a module. The caller already
//! has a component for the program; emitting the self-description would give
//! the document two.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use waybill_common::resolution::ResolvedComponent;
use waybill_common::types::purl::Purl;

use waybill_catalog::exclude_path::ExclusionSet;
use waybill_catalog::entry::PackageDbEntry;
use waybill_go::go_binary;

pub use waybill_catalog::embedded_contents::{EmbeddedContents, SelfDescription, SelfEcosystem};

/// Read the embedded build information of every binary under `path`.
///
/// `path` may be a directory or a single file: a nix output is either.
/// #1637: the order the binaries of one output are read in, which decides
/// whose entry a module embedded in several of them keeps (the first, by
/// `seen` here and by the closure tier's `or_insert`). `discover_binaries`
/// yields them in `read_dir` order, which is unspecified and differs between
/// runners, so they are read in path order.
fn in_read_order(mut binaries: Vec<PathBuf>) -> Vec<PathBuf> {
    binaries.sort();
    binaries
}

pub fn embedded_contents(path: &Path) -> EmbeddedContents {
    let mut out = EmbeddedContents::default();
    let mut seen: HashSet<String> = HashSet::new();
    // Spec 1681: every path the walk reached, links included, as before;
    // folding links is the binary tier's concern, not this reader's.
    let binaries = in_read_order(
        super::discover::discover_binaries(path, &HashSet::new(), &ExclusionSet::new_empty(), None).every_path(),
    );

    for binary in binaries {
        out.binaries_examined += 1;

        // One read, both readers.
        let bytes = match std::fs::read(&binary) {
            Ok(b) => b,
            Err(e) => {
                tracing::debug!(target: "waybill::scan_fs::binary::embedded", path = %binary.display(), error = %e, "embedded: unreadable binary");
                out.failed = true;
                continue;
            }
        };

        // Go. A non-Go file is reported as such rather than as an error.
        if let (go_binary::BuildInfoStatus::Ok, Some(info)) =
            go_binary::read_binary_bytes(&binary, &bytes)
        {
            if let Some((name, version, _)) = &info.main_module {
                out.self_descriptions.push(SelfDescription {
                    ecosystem: SelfEcosystem::Golang,
                    name: name.clone(),
                    version: known_go_version(version),
                    binary: binary.clone(),
                });
            }
            for entry in go_binary::dependency_entries(&info) {
                if seen.insert(entry.purl.as_str().to_string()) {
                    out.modules.push(entry);
                }
            }
        }

        // cargo-auditable: one section lookup. A universal Mach-O needs its
        // slices walked, which only the full scanner does, so that shape —
        // rare, and never produced by nixpkgs for a single platform — takes
        // the scanner's path and gets the scanner's answer.
        let manifest = if super::scan::has_fat_macho_magic(&bytes) {
            super::scan::scan_binary(&binary, &bytes).and_then(|s| s.cargo_auditable)
        } else {
            super::scan::dep_v0_manifest(&bytes)
        };
        let Some(manifest) = manifest else {
            continue;
        };
        if let Some(root) = manifest.packages.iter().find(|p| p.root) {
            out.self_descriptions.push(SelfDescription {
                ecosystem: SelfEcosystem::Cargo,
                name: root.name.clone(),
                version: (!root.version.is_empty()).then(|| root.version.clone()),
                binary: binary.clone(),
            });
        }
        for entry in crate_entries(&manifest, &binary) {
            if seen.insert(entry.purl.as_str().to_string()) {
                out.modules.push(entry);
            }
        }
    }
    out
}

/// A Go main-module version, or `None` when BuildInfo did not record one.
fn known_go_version(version: &str) -> Option<String> {
    let v = version.trim();
    (!v.is_empty() && v != "(devel)").then(|| v.to_string())
}

/// The crates linked into a binary, without the binary's own root crate.
///
/// Built by the standalone reader's own function over a copy of the manifest
/// with the root removed and the dependency indices cleared. The indices are
/// cleared because removing an element shifts them, and because crate-to-crate
/// edges are out of this feature's scope — the standalone path drops all of
/// them today (85 of 85 on ripgrep), and reproducing half of a graph here
/// would be a second, different, answer to the same question.
fn crate_entries(
    manifest: &super::cargo_auditable::CargoAuditableManifest,
    binary: &Path,
) -> Vec<PackageDbEntry> {
    let mut without_root = manifest.clone();
    without_root.packages.retain(|p| !p.root);
    for p in &mut without_root.packages {
        p.dependencies.clear();
    }
    // The entry builder wants the file-level PURL to nest crates under. These
    // are not nested (FR-007), so the value is a placeholder that is cleared
    // straight away.
    let Ok(placeholder) = Purl::new("pkg:generic/waybill-embedded-placeholder") else {
        return Vec::new();
    };
    let mut entries =
        super::entry::cargo_auditable_packages_to_entries(&without_root, &placeholder, binary);
    for e in &mut entries {
        e.parent_purl = None;
        e.depends.clear();
    }
    entries
}

/// The component a module the Nix closure tier recovers from a member's
/// binaries becomes (`nix::closure::contents::read`, which is passed it).
///
/// Mirrors the field propagation the scan path applies to a reader entry
/// (`scan_fs/mod.rs`), so a module recovered here is the component a
/// standalone scan of the same binary would emit. A test pins the two
/// together field by field, because a mirror is exactly the kind of second
/// copy that drifts.
pub fn component_from_entry(entry: &PackageDbEntry) -> ResolvedComponent {
    // Spec 1646, spec 1964: the same technique and confidence rule as the
    // scan's own conversion.
    crate::entry_component::census_entry_technique(entry);
    let (technique, confidence) = crate::entry_component::entry_evidence(entry);
    ResolvedComponent {
        name: entry.name.clone(),
        version: entry.version.clone(),
        purl: entry.purl.clone(),
        evidence: waybill_common::resolution::ResolutionEvidence {
            technique,
            confidence,
            source_connection_ids: vec![],
            // The binary's absolute store path. There is no scan root to be
            // relative to: the output lives outside the scanned project.
            source_file_paths: std::iter::once(&entry.source_path)
                .chain(&entry.extra_source_paths)
                .cloned()
                .collect(),
            deps_dev_match: None,
            also: Vec::new(),
        },
        licenses: entry.licenses.clone(),
        concluded_licenses: Vec::new(),
        hashes: entry.hashes.clone(),
        supplier: entry
            .maintainer
            .clone()
            .or_else(|| crate::entry_component::supplier_from_purl(&entry.purl, entry.source_type.as_deref())),
        cpes: vec![],
        advisories: vec![],
        occurrences: vec![],
        lifecycle_scope: entry.lifecycle_scope,
        build_inclusion: entry.build_inclusion,
        requirement_ranges: entry.requirement_ranges.clone(),
        source_type: entry.source_type.clone(),
        sbom_tier: entry.sbom_tier,
        buildinfo_status: entry.buildinfo_status,
        evidence_kind: entry.evidence_kind,
        binary_class: entry.binary_class,
        binary_stripped: entry.binary_stripped,
        linkage_kind: entry.linkage_kind,
        detected_go: entry.detected_go,
        confidence: entry.confidence,
        binary_packed: entry.binary_packed,
        npm_role: entry.npm_role.clone(),
        raw_version: entry.raw_version.clone(),
        parent_purl: None,
        co_owned_by: entry.co_owned_by.clone(),
        shade_relocation: entry.shade_relocation,
        external_references: crate::entry_component::external_refs_from_purl(
            &entry.purl,
            entry.source_type.as_deref(),
            &entry.extra_annotations,
        ),
        extra_annotations: entry.extra_annotations.clone(),
        binary_role: entry.binary_role,
        // Milestone 1423 — undecided here. The scope pass decides a module's
        // presence from its hosts' (`closure_role_scope::assign_role_scope`),
        // so exactly one place decides it.
        artifact_presence: None,
        scope_evidence: None,
    }
}

/// Test fixtures: the smallest files the two readers accept.
///
/// Synthetic by policy — module and crate names are `waybill-fixture-*` or
/// `example.test/*`, never real coordinates.
#[cfg(any(test, feature = "testing"))]
pub mod fixtures {
    use std::io::Write;

    pub use waybill_catalog::fixtures::{elf_with_section, go_binary};

    /// A file the cargo-auditable reader accepts.
    ///
    /// `crates` is `(name, version, source, kind)`; the first is the root.
    pub fn cargo_binary(crates: &[(&str, &str, &str, &str)]) -> Vec<u8> {
        let packages: Vec<serde_json::Value> = crates
            .iter()
            .enumerate()
            .map(|(i, (name, version, source, kind))| {
                let mut p = serde_json::json!({
                    "name": name, "version": version, "source": source, "kind": kind,
                });
                if i == 0 {
                    p["root"] = serde_json::Value::Bool(true);
                    p["dependencies"] = serde_json::json!((1..crates.len()).collect::<Vec<_>>());
                }
                p
            })
            .collect();
        let json = serde_json::json!({ "packages": packages }).to_string();
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        // Writing to a `Vec` cannot fail; the fixture is empty if it somehow
        // does, and the test that uses it then fails on its own assertions.
        let _ = enc.write_all(json.as_bytes());
        let section = enc.finish().unwrap_or_default();
        elf_with_section(".dep-v0", &section)
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// #1637: binaries are read in path order whatever order the directory
    /// listing gave, so a module embedded in two of them keeps the same one.
    #[test]
    fn i1637_binaries_are_read_in_path_order() {
        let listed = vec![
            PathBuf::from("/nix/store/x-waybill-fixture-tool-1.0/bin/waybill-fixture-z"),
            PathBuf::from("/nix/store/x-waybill-fixture-tool-1.0/bin/waybill-fixture-a"),
        ];
        assert_eq!(
            in_read_order(listed),
            vec![
                PathBuf::from("/nix/store/x-waybill-fixture-tool-1.0/bin/waybill-fixture-a"),
                PathBuf::from("/nix/store/x-waybill-fixture-tool-1.0/bin/waybill-fixture-z"),
            ]
        );
    }

    fn purls(c: &EmbeddedContents) -> Vec<String> {
        let mut v: Vec<String> = c.modules.iter().map(|e| e.purl.as_str().to_string()).collect();
        v.sort();
        v
    }

    #[test]
    fn a_directory_with_no_binaries_yields_nothing_and_is_not_a_failure() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("README"), "text").unwrap();
        let c = embedded_contents(d.path());
        assert_eq!(c.binaries_examined, 0);
        assert!(c.modules.is_empty());
        assert!(c.self_descriptions.is_empty());
        assert!(!c.failed);
    }

    #[test]
    fn a_go_binary_yields_its_dependencies_and_describes_itself_separately() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("bin")).unwrap();
        std::fs::write(
            d.path().join("bin/app"),
            fixtures::go_binary(
                "example.test/waybill-fixture-app",
                "(devel)",
                &[
                    ("example.test/waybill-fixture-liba", "v1.2.3"),
                    ("example.test/waybill-fixture-libb", "v0.4.0"),
                ],
            ),
        )
        .unwrap();

        let c = embedded_contents(d.path());
        assert_eq!(c.binaries_examined, 1);
        assert_eq!(
            purls(&c),
            vec![
                "pkg:golang/example.test/waybill-fixture-liba@v1.2.3",
                "pkg:golang/example.test/waybill-fixture-libb@v0.4.0",
                "pkg:golang/stdlib@v1.22.1",
            ],
            "the two dependencies and the standard library, and not the main module"
        );
        assert_eq!(
            c.self_descriptions,
            vec![SelfDescription {
                ecosystem: SelfEcosystem::Golang,
                name: "example.test/waybill-fixture-app".to_string(),
                version: None,
                binary: d.path().join("bin/app"),
            }],
            "`(devel)` is not a version"
        );
        assert!(c.modules.iter().all(|e| e.parent_purl.is_none()));
    }

    #[test]
    fn a_go_binary_that_knows_its_version_reports_it() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("app"),
            fixtures::go_binary("example.test/waybill-fixture-app", "v9.9.9", &[]),
        )
        .unwrap();
        let c = embedded_contents(d.path());
        assert_eq!(c.self_descriptions[0].version.as_deref(), Some("v9.9.9"));
    }

    #[test]
    fn a_cargo_auditable_binary_yields_its_crates_flat_and_without_its_root() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("app"),
            fixtures::cargo_binary(&[
                ("waybill-fixture-app", "1.2.3", "local", "runtime"),
                ("waybill-fixture-dep", "0.5.0", "crates.io", "runtime"),
                ("waybill-fixture-build", "2.0.0", "crates.io", "build"),
            ]),
        )
        .unwrap();

        let c = embedded_contents(d.path());
        assert_eq!(c.binaries_examined, 1, "the synthetic ELF must be discovered");
        assert_eq!(
            purls(&c),
            vec![
                "pkg:cargo/waybill-fixture-build@2.0.0",
                "pkg:cargo/waybill-fixture-dep@0.5.0",
            ],
            "the root crate is the program itself, not one of its dependencies"
        );
        assert_eq!(
            c.self_descriptions,
            vec![SelfDescription {
                ecosystem: SelfEcosystem::Cargo,
                name: "waybill-fixture-app".to_string(),
                version: Some("1.2.3".to_string()),
                binary: d.path().join("app"),
            }]
        );
        assert!(
            c.modules.iter().all(|e| e.parent_purl.is_none() && e.depends.is_empty()),
            "flat: no nesting under the binary and no half-graph"
        );
        assert!(c
            .modules
            .iter()
            .all(|e| e.evidence_kind == Some(waybill_common::types::vocab::EvidenceKind::CargoAuditable)));
    }

    #[test]
    fn a_single_file_path_is_read() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("standalone");
        std::fs::write(
            &f,
            fixtures::go_binary(
                "example.test/waybill-fixture-app",
                "(devel)",
                &[("example.test/waybill-fixture-liba", "v1.2.3")],
            ),
        )
        .unwrap();
        let c = embedded_contents(&f);
        assert_eq!(c.binaries_examined, 1);
        assert_eq!(c.modules.len(), 2);
    }

    /// The reason this module exists rather than a call to the full scan.
    #[test]
    fn a_lockfile_beside_no_binary_yields_nothing() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("Cargo.lock"),
            "version = 3\n\n[[package]]\nname = \"waybill-fixture-locked\"\nversion = \"1.0.0\"\n",
        )
        .unwrap();
        std::fs::write(d.path().join("go.sum"), "example.test/x v1.0.0 h1:abc=\n").unwrap();
        let c = embedded_contents(d.path());
        assert!(c.modules.is_empty(), "lockfiles are not embedded build information");
    }

    #[test]
    fn a_module_in_two_binaries_is_one_entry() {
        let d = tempfile::tempdir().unwrap();
        for name in ["one", "two"] {
            std::fs::write(
                d.path().join(name),
                fixtures::go_binary(
                    &format!("example.test/waybill-fixture-{name}"),
                    "(devel)",
                    &[("example.test/waybill-fixture-shared", "v1.0.0")],
                ),
            )
            .unwrap();
        }
        let c = embedded_contents(d.path());
        assert_eq!(c.binaries_examined, 2);
        assert_eq!(c.modules.len(), 2, "shared dependency + stdlib, each once");
        assert_eq!(c.self_descriptions.len(), 2);
    }
}
