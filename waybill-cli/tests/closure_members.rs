//! Milestone 1282 (#1282) — the closure members waybill does not name.
//!
//! 1,145 of 1,749 derivations on the pinned closure declare no `pname`, and
//! the tier emitted **nothing** for any of them: 65% of the closure invisible.
//! This suite drives the real binary against a stub `nix` and asserts on the
//! **emitted documents**, never on the classifier's internals — `member.rs`
//! unit-tests the classification, and what this exists to catch is the join
//! between a role and the component a consumer finally reads.
//!
//! **The gate that hid them was never a `pname` test.** `pname()` falls back
//! to the derivation's own `name`, so it returns a value for all 1,145; the
//! C182 role filter dropped them. A test written against the wrong mechanism
//! would pass while the feature emitted nothing.
//!
//! The fixtures are JSON handed to a stub `nix`. **None is ever evaluated by
//! a real one**: on 2026-11-04 that rewrote a committed `flake.lock` and
//! broke 11 tests in an unrelated file.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// The revision the fixture `flake.lock` pins.
const REV: &str = "a799d3e3886da994fa307f817a6bc705ae538eeb";

fn binary_path() -> &'static str {
    env!("CARGO_BIN_EXE_waybill")
}

/// The m1277 fixture project, reused as m1278's suite reuses it: it already
/// pins the nixpkgs revision the cache is seeded for, and a second
/// near-identical flake would be one more thing to keep in step for no new
/// coverage.
fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/closure_role_scope/project")
}

/// A closure fixture, read from disk.
///
/// **Never evaluated by a real `nix`.** On 2026-11-04 evaluating a fixture
/// flake rewrote its committed `flake.lock` and broke 11 tests in an
/// unrelated file; these are JSON documents handed to a stub, and the stub is
/// the only thing on `PATH` named `nix` while a scan runs.
fn closure(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/nix_closure_members")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn seed_cache() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let rev = dir.path().join(REV);
    std::fs::create_dir_all(&rev).unwrap();
    // Empty is enough: this milestone asserts nothing about Hackage identity,
    // and an absent cache would make that pass degrade for an unrelated
    // reason — which would then look like a finding about field coverage.
    std::fs::write(rev.join("hackage-packages.nix"), "{ }\n").unwrap();
    for s in ["9.4.x", "9.6.x", "9.8.x", "9.10.x", "9.12.x"] {
        std::fs::write(rev.join(format!("configuration-ghc-{s}.nix")), "{ }\n").unwrap();
    }
    dir
}

fn stub_script(log: &Path, closure: &str) -> String {
    format!(
        r##"#!/bin/sh
echo "$*" >> '{log}'
case "$*" in
  *builtins.currentSystem*) printf '%s' 'aarch64-darwin' ;;
  "config show"*) echo 'allow-dirty = true'; echo 'allow-import-from-derivation = false' ;;
  "derivation show"*"#packages.aarch64-darwin.default") cat <<'CLOSUREEOF'
{closure}
CLOSUREEOF
  ;;
  *"#packages.aarch64-darwin") echo '["default"]' ;;
  *"#packages") echo '["aarch64-darwin"]' ;;
  "derivation show"*) echo "error: flake 'stub' does not provide attribute" >&2; exit 1 ;;
  # m1423 (T006): intended. No store holds the evaluated output, so the scope
  # pass takes its fallback path rather than the runtime closure.
  "path-info"*) echo "error: path '/nix/store/stub' is not valid" >&2; exit 1 ;;
  *) echo 'stub nix: unhandled invocation' >&2; exit 1 ;;
esac
"##,
        log = log.display(),
        closure = closure,
    )
}

struct Scan {
    cdx: Value,
    spdx23: Value,
    spdx3: Value,
    _dir: tempfile::TempDir,
    _cache: tempfile::TempDir,
}

impl Scan {
    fn components(&self) -> &Vec<Value> {
        self.cdx["components"].as_array().unwrap()
    }
}

impl Scan {
    /// CycloneDX `dependencies[]`, flattened to `(ref, dependsOn)` pairs.
    fn cdx_edges(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for e in self.cdx["dependencies"].as_array().into_iter().flatten() {
            let Some(from) = e["ref"].as_str() else { continue };
            for to in e["dependsOn"].as_array().into_iter().flatten() {
                if let Some(t) = to.as_str() {
                    out.push((from.to_string(), t.to_string()));
                }
            }
        }
        out
    }
    /// The PURL of every component, for the endpoint-resolution property.
    fn purls(&self) -> std::collections::HashSet<String> {
        self.components()
            .iter()
            .filter_map(|c| c["purl"].as_str().map(str::to_string))
            .collect()
    }
    /// Every ref that legitimately names the subject rather than a component.
    ///
    /// **Both the PURL and the bom-ref**, because the two differ: CycloneDX's
    /// `dependencies[].ref` for the subject is the bom-ref (`name@version`)
    /// while `metadata.component.purl` is a PURL. An earlier version of this
    /// helper took `dependencies[0].ref` instead, which is whichever entry
    /// sorts first and is usually a component — it reported two dangling
    /// edges that a direct scan of the same fixture does not have.
    fn doc_root_refs(&self) -> std::collections::HashSet<String> {
        let c = &self.cdx["metadata"]["component"];
        ["purl", "bom-ref"]
            .iter()
            .filter_map(|k| c[*k].as_str().map(str::to_string))
            .collect()
    }
}

fn scan_closure(closure_json: &str) -> Scan {
    scan_closure_with_args(closure_json, &[])
}

/// The same, with extra CLI arguments — for the `--tier` interaction (T058).
fn scan_closure_with_args(closure_json: &str, extra: &[&str]) -> Scan {
    let dir = tempfile::tempdir().unwrap();
    let cache = seed_cache();
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let nix = bin.join("nix");
    std::fs::write(&nix, stub_script(&dir.path().join("nix.log"), closure_json)).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&nix, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    let cdx_path = dir.path().join("out.cdx.json");
    let spdx23_path = dir.path().join("out.spdx23.json");
    let spdx3_path = dir.path().join("out.spdx3.json");
    let out = {
            // #1046: never reach Hackage from a test (Principle VII).
            let mut c = Command::new(binary_path());
            c.env("WAYBILL_HACKAGE_URL", "http://127.0.0.1:9");
            c
        }
        .args([
            "sbom",
            "scan",
            "--path",
            project().to_str().unwrap(),
            "--no-deep-hash",
            "--nix-closure",
            "--format",
            "cyclonedx-json",
            "--format",
            "spdx-2.3-json",
            "--format",
            "spdx-3-json",
            "--output",
        ])
        .arg(format!("cyclonedx-json={}", cdx_path.display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", spdx23_path.display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", spdx3_path.display()))
        .args(extra)
        .env("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()))
        .env("WAYBILL_NIXPKGS_CACHE", cache.path())
        .output()
        .unwrap();
    assert!(
        cdx_path.exists(),
        "scan produced no document.\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    Scan {
        cdx: read(&cdx_path),
        spdx23: read(&spdx23_path),
        spdx3: read(&spdx3_path),
        _dir: dir,
        _cache: cache,
    }
}

/// A scan of the same project with **no** `--nix-closure`, for FR-009.
///
/// The stub `nix` is still on `PATH` and would serve a closure if asked. Not
/// asking is the point: the tier must not run, so nothing it contributes can
/// reach the document.
fn scan_without_closure() -> Scan {
    let dir = tempfile::tempdir().unwrap();
    let cache = seed_cache();
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let nix = bin.join("nix");
    std::fs::write(
        &nix,
        stub_script(&dir.path().join("nix.log"), &closure("closure.json")),
    )
    .unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&nix, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let cdx_path = dir.path().join("out.cdx.json");
    let spdx23_path = dir.path().join("out.spdx23.json");
    let spdx3_path = dir.path().join("out.spdx3.json");
    let out = {
            // #1046: never reach Hackage from a test (Principle VII).
            let mut c = Command::new(binary_path());
            c.env("WAYBILL_HACKAGE_URL", "http://127.0.0.1:9");
            c
        }
        .args([
            "sbom",
            "scan",
            "--path",
            project().to_str().unwrap(),
            "--no-deep-hash",
            "--format",
            "cyclonedx-json",
            "--format",
            "spdx-2.3-json",
            "--format",
            "spdx-3-json",
            "--output",
        ])
        .arg(format!("cyclonedx-json={}", cdx_path.display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", spdx23_path.display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", spdx3_path.display()))
        .env("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()))
        .env("WAYBILL_NIXPKGS_CACHE", cache.path())
        .output()
        .unwrap();
    assert!(
        cdx_path.exists(),
        "scan produced no document.\nstderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    Scan {
        cdx: read(&cdx_path),
        spdx23: read(&spdx23_path),
        spdx3: read(&spdx3_path),
        _dir: dir,
        _cache: cache,
    }
}

/// The member-role annotation (C206).
const MEMBER_ROLE: &str = "waybill:closure-member-role";

impl Scan {
    /// Components carrying a member role — exactly the population m1282 adds.
    fn added(&self) -> Vec<&Value> {
        self.components()
            .iter()
            .filter(|c| {
                c["properties"].as_array().is_some_and(|ps| {
                    ps.iter().any(|p| p["name"] == MEMBER_ROLE)
                })
            })
            .collect()
    }

    fn member_role_of(&self, c: &Value) -> Option<String> {
        c["properties"]
            .as_array()?
            .iter()
            .find(|p| p["name"] == MEMBER_ROLE)?["value"]
            .as_str()
            .map(str::to_string)
    }

    fn role_counts(&self) -> std::collections::BTreeMap<String, usize> {
        let mut m = std::collections::BTreeMap::new();
        for c in self.added() {
            if let Some(r) = self.member_role_of(c) {
                *m.entry(r).or_insert(0) += 1;
            }
        }
        m
    }

    /// The C184 document-scope record, parsed.
    fn closure_record(&self) -> Value {
        let raw = self.cdx["metadata"]["properties"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "waybill:nix-closure")
            .expect("the closure record must be present")["value"]
            .as_str()
            .unwrap();
        serde_json::from_str(raw).unwrap()
    }

    fn orphan_reason_of(&self, c: &Value) -> Option<String> {
        c["properties"]
            .as_array()?
            .iter()
            .find(|p| p["name"] == "waybill:orphan-reason")?["value"]
            .as_str()
            .map(str::to_string)
    }
}

fn scan() -> Scan {
    scan_closure(&closure("closure.json"))
}

// ---------------------------------------------------------------------
// CONTROL — without this every assertion below can hold vacuously
// ---------------------------------------------------------------------

fn m1282_control_the_pname_less_members_are_emitted_at_all(s: &Scan) {
    // Before this milestone the answer was zero, and zero makes every
    // "each added component carries X" assertion below true for the wrong
    // reason. The fixture holds 10 pname-less members merging to 9
    // components (two share a name and a content hash).
    let added = s.added();
    assert_eq!(
        added.len(),
        9,
        "expected 9 added components, got {}: {:?}",
        added.len(),
        added.iter().map(|c| &c["name"]).collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------
// User Story 1 — a consumer can see the sources a build consumed
// ---------------------------------------------------------------------

fn m1282_us1_a_fixed_output_member_carries_its_content_hash_in_its_identity(s: &Scan) {
    // US1 scenario 1, FR-003.
    let srcs: Vec<_> = s
        .added()
        .into_iter()
        .filter(|c| s.member_role_of(c).as_deref() == Some("source"))
        .collect();
    // **An exact count, not `!is_empty()`.** Three of the fixture's
    // `pname`-less members are referenced by a declared attribute of another
    // derivation, so the C182 role gate admits them with or without this
    // milestone. `!is_empty()` was satisfied by one of those three, and this
    // test passed with the emission disabled.
    assert_eq!(
        srcs.len(),
        4,
        "expected 4 source components, got {:?}",
        srcs.iter().map(|c| &c["purl"]).collect::<Vec<_>>()
    );
    for c in srcs {
        let purl = c["purl"].as_str().unwrap();
        assert!(
            purl.contains(".e") || purl.len() > "pkg:generic/source".len() + 8,
            "source identity carries no hash: {purl}"
        );
    }
}

fn m1282_us1_identical_content_yields_one_component(s: &Scan) {
    // US1 scenario 2, FR-003, SC-010. The two `waybill-fixture-tarball`
    // members record the SAME hash under the two different spellings —
    // `outputs[].hash` and the older `env.outputHash`. Reading only the
    // latter undercounts the population fourfold, so this also guards T008.
    //
    // **Both tarballs are unreferenced.** One of them used to be named in
    // `lib`'s `buildInputs`, so the C182 role gate emitted it on its own and
    // `len() == 1` held over a set of one with the emission disabled. The
    // declared attribute moved to `waybill-fixture-edge-input`, which exists
    // to keep a C182-admitted member in the fixture without being the thing
    // any assertion rests on.
    let tarballs: Vec<_> = s
        .added()
        .into_iter()
        .filter(|c| c["name"].as_str() == Some("waybill-fixture-tarball"))
        .collect();
    assert_eq!(
        tarballs.len(),
        1,
        "the same content fetched twice is ONE artifact; got {:?}",
        tarballs.iter().map(|c| &c["purl"]).collect::<Vec<_>>()
    );
}

fn m1282_us1_same_name_different_content_yields_two_distinct_components(s: &Scan) {
    // US1 scenario 3, FR-002, SC-014 — and the single most important
    // assertion in this file. On the real closure 56 members are named
    // `source`; the merge key was `(name, version)`, these declare no
    // version, so without the re-key all 56 collapse into one component.
    let sources: Vec<_> = s
        .added()
        .into_iter()
        .filter(|c| c["name"].as_str() == Some("source"))
        .collect();
    assert_eq!(
        sources.len(),
        2,
        "two different contents must be two components; got {:?}",
        sources.iter().map(|c| &c["purl"]).collect::<Vec<_>>()
    );

    // **Without reference to any qualifier.** A hash carried only as a
    // qualifier would let tooling that compares without them see one
    // component where the closure holds many — the collision FR-002 exists
    // to prevent, re-created by the identifier meant to prevent it.
    let bare: std::collections::HashSet<&str> = sources
        .iter()
        .map(|c| {
            let p = c["purl"].as_str().unwrap();
            p.split('?').next().unwrap()
        })
        .collect();
    assert_eq!(
        bare.len(),
        2,
        "identities must differ before the '?': {bare:?}"
    );
}

fn m1282_us1_the_name_field_is_never_rewritten(s: &Scan) {
    // FR-016 — the identifier carries uniqueness, the name carries
    // legibility. A reader must not have to read a digest to learn what
    // something is.
    for c in s.added() {
        let name = c["name"].as_str().unwrap();
        assert!(
            !name.contains(".e") && !name.contains("sha256"),
            "the hash leaked into the name field: {name}"
        );
    }
    let names: std::collections::HashSet<&str> =
        s.added().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert!(names.contains("source"), "got {names:?}");
    assert!(names.contains("waybill-fixture-strncpy"), "got {names:?}");
}

fn m1282_us1_a_source_url_is_carried_natively(s: &Scan) {
    // FR-008 — as a CycloneDX `externalReference` of type `distribution`,
    // not a `waybill:` property: Principle V, standards-native fields first.
    //
    // **The URL sits on the `pname`-less source that no declared attribute
    // references.** It used to sit on `source`(A), which `app`'s
    // `buildInputs` names — so the C182 role gate emitted it regardless and
    // this test passed with the emission disabled.
    let src = s
        .added()
        .into_iter()
        .find(|c| c["name"].as_str() == Some("source")
            && c["externalReferences"].is_array())
        .expect("a source component with external references");
    let urls: Vec<&str> = src["externalReferences"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["type"].as_str() == Some("distribution"))
        .filter_map(|r| r["url"].as_str())
        .collect();
    assert!(
        urls.iter().any(|u| u.contains("waybill-fixture-a.tar.gz")),
        "no distribution URL carried; got {urls:?}"
    );
}

#[test]
fn m1282_t049_two_scans_of_one_closure_emit_identical_component_sets() {
    // SC-004. Asserted on the sorted identifier list: a set comparison would
    // hide an ordering change that makes goldens churn.
    let sorted = |s: &Scan| {
        let mut v: Vec<String> = s
            .components()
            .iter()
            .filter_map(|c| c["purl"].as_str().map(str::to_string))
            .collect();
        v.sort();
        v
    };
    assert_eq!(sorted(&scan()), sorted(&scan()));
}

// ---------------------------------------------------------------------
// User Story 2 — a consumer can tell a source from a build script
// ---------------------------------------------------------------------

fn m1282_us2_a_write_text_member_is_marked_scaffolding(s: &Scan) {
    // US2 scenario 1.
    //
    // **Asserted on `setup-hook.sh`, not on `waybill-fixture-builder`.** The
    // builder is named in `app`'s `nativeBuildInputs`, so the C182 role gate
    // admits it as `build-tooling` whether or not this milestone emits
    // anything — and this test passed with the emission disabled for exactly
    // that reason. `setup-hook.sh` is referenced by no declared attribute, so
    // only this milestone can put it in the document.
    let b = s
        .added()
        .into_iter()
        .find(|c| c["name"].as_str() == Some("setup-hook.sh"))
        .expect("the setup-hook.sh component");
    assert_eq!(s.member_role_of(b).as_deref(), Some("scaffolding"));

    // The builder is still scaffolding; asserting it here keeps the
    // C182-admitted case covered rather than trading one blind spot for
    // another.
    let builder = s
        .added()
        .into_iter()
        .find(|c| c["name"].as_str() == Some("waybill-fixture-builder"))
        .expect("the builder component");
    assert_eq!(s.member_role_of(builder).as_deref(), Some("scaffolding"));
}

fn m1282_us2_every_added_component_carries_exactly_one_role(s: &Scan) {
    // US2 scenario 2, SC-002.
    for c in s.added() {
        let n = c["properties"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["name"] == MEMBER_ROLE)
            .count();
        assert_eq!(n, 1, "component {:?} carries {n} roles", c["name"]);
    }

    // And the four counts partition the set, asserted per role rather than
    // on the total: a classifier returning one role for everything still
    // sums correctly.
    let counts = s.role_counts();
    assert_eq!(counts.get("source"), Some(&4), "{counts:?}");
    assert_eq!(counts.get("package"), Some(&1), "{counts:?}");
    assert_eq!(counts.get("scaffolding"), Some(&2), "{counts:?}");
    assert_eq!(counts.get("fragment"), Some(&2), "{counts:?}");
    assert_eq!(counts.values().sum::<usize>(), s.added().len());
}

fn m1282_us2_filtering_to_sources_and_packages_leaves_no_scaffolding(s: &Scan) {
    // US2 scenario 3, FR-007, SC-005.
    let kept: Vec<_> = s
        .added()
        .into_iter()
        .filter(|c| {
            matches!(
                s.member_role_of(c).as_deref(),
                Some("source") | Some("package")
            )
        })
        .collect();
    assert_eq!(kept.len(), 5, "4 sources + 1 package");
    for c in &kept {
        let r = s.member_role_of(c);
        assert!(r.as_deref() != Some("scaffolding") && r.as_deref() != Some("fragment"));
    }

    // **The other half of FR-007, and the one an earlier reading got wrong.**
    // The filter must keep the components carrying NO member role — those are
    // the named packages the closure tier already emitted. A filter expressed
    // as "role is source or package" alone discards every one of them, which
    // is the opposite of what a consumer asking for sources and packages
    // wants.
    // Counted among CLOSURE components specifically. Counting the whole
    // document would be satisfied by the project's own Haskell components
    // and would stay green even if the closure tier emitted nothing but
    // m1282 members — which is exactly what an earlier fixture did.
    let closure_without_role = s
        .components()
        .iter()
        .filter(|c| {
            c["properties"].as_array().is_some_and(|ps| {
                ps.iter().any(|p| p["name"] == "waybill:closure-role")
            })
        })
        .filter(|c| s.member_role_of(c).is_none())
        .count();
    assert!(
        closure_without_role > 0,
        "the closure must emit at least one component predating m1282,          or the two populations cannot be told apart here"
    );
}

fn m1282_us2_the_role_is_carried_in_all_three_formats(s: &Scan) {
    // The role has no native carrier in any of the three — CDX
    // `component.type` is an artifact kind and `scope` is about the build's
    // need, SPDX `primaryPackagePurpose` has `SOURCE` but nothing for
    // scaffolding or a bootstrap fragment — so it is an annotation
    // everywhere, and this asserts the three agree rather than a
    // native/annotation split.
    let cdx = s.role_counts().values().sum::<usize>();
    assert_eq!(cdx, 9);

    let spdx23 = s.spdx23["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| {
            p["annotations"].as_array().is_some_and(|as_| {
                as_.iter()
                    .any(|a| a["comment"].as_str().is_some_and(|c| c.contains(MEMBER_ROLE)))
            })
        })
        .count();
    assert_eq!(spdx23, cdx, "SPDX 2.3 disagrees with CycloneDX");

    let spdx3 = s.spdx3["@graph"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| {
            e["type"].as_str() == Some("Annotation")
                && e["statement"].as_str().is_some_and(|c| c.contains(MEMBER_ROLE))
        })
        .count();
    assert_eq!(spdx3, cdx, "SPDX 3 disagrees with CycloneDX");
}

// ---------------------------------------------------------------------
// User Story 3 — the document stays usable at triple the count
// ---------------------------------------------------------------------

fn m1282_us3_a_source_behind_scaffolding_is_the_endpoint(s: &Scan) {
    // FR-013's pass-through, and the edge case that makes the graph change
    // SHAPE rather than merely grow. `lib` reaches `source`(B) only through
    // `waybill-fixture-builder`, which is scaffolding and therefore never an
    // endpoint: the walk passes through it and the edge names the source.
    //
    // This is the coverage the milestone-1280 graph test gave up when
    // `fetch.drv` became a stopping point; it is preserved here rather than
    // lost.
    //
    // **The pass-through used to be hung off `app`, which is not emitted.**
    // `app` declares a `pname` and nothing references it, so the C182 role
    // gate suppresses it — the closure contributed exactly one edge, `lib` to
    // a tarball it names directly, and no scaffolding stood between any
    // emitted pair. The scenario this test is named for did not exist in the
    // fixture. `builder` is now an input of `lib`, which IS emitted, so the
    // walk has something to pass through.
    let builder = s
        .added()
        .into_iter()
        .find(|c| c["name"].as_str() == Some("waybill-fixture-builder"))
        .unwrap();
    let builder_purl = builder["purl"].as_str().unwrap().to_string();

    // `source`(B) — the member behind the scaffolding. Identified by its
    // content hash rather than by name, because the fixture holds two
    // components named `source`.
    let behind = s
        .added()
        .into_iter()
        .find(|c| {
            c["purl"]
                .as_str()
                .is_some_and(|p| p.contains("hBBBBBBBB"))
        })
        .expect("the source behind the scaffolding");
    let behind_purl = behind["purl"].as_str().unwrap().to_string();

    let edges = s.cdx_edges();

    // **CONTROL, and it caught a vacuous pass.** The first version of this
    // fixture declared its dependencies only in `inputs.drvs`; the C182
    // classifier reads *declared attributes*, so every derivation came back
    // `unreferenced`, nothing was emitted to hang an edge on, and the
    // closure contributed **zero** edges. "Scaffolding is never an endpoint"
    // was true of an empty set, and this test passed while proving nothing.
    //
    // It was found by dumping the emitted record, not by reading the test.
    let closure_edges: Vec<_> = edges
        .iter()
        .filter(|(f, t)| f.contains("pkg:generic/") || t.contains("pkg:generic/"))
        .collect();
    assert!(
        !closure_edges.is_empty(),
        "the closure must contribute at least one edge, or this proves nothing"
    );

    // The half this test never asserted: the walk must REACH the source
    // behind the scaffolding. Asserting only that the scaffolding is absent
    // is satisfied by a graph that dropped the whole branch.
    assert!(
        edges.iter().any(|(_, to)| *to == behind_purl),
        "the source behind the scaffolding must be an edge target; got {edges:?}"
    );

    assert!(
        !edges.iter().any(|(_, to)| *to == builder_purl),
        "scaffolding must never be an edge endpoint; got {edges:?}"
    );
}

fn m1282_us3_no_edge_names_a_component_that_is_absent(s: &Scan) {
    // SC-009, SC-011, FR-013 — the property that must hold whatever the
    // graph's shape, and the one a projection-level test cannot establish.
    let present = s.purls();
    let roots = s.doc_root_refs();
    let mut dangling = Vec::new();
    for (from, to) in s.cdx_edges() {
        for end in [&from, &to] {
            if !present.contains(end) && !roots.contains(end) {
                dangling.push(end.clone());
            }
        }
    }
    assert!(dangling.is_empty(), "edges name absent components: {dangling:?}");
}

fn m1282_t036_every_unreachable_added_component_carries_the_new_reason(s: &Scan) {
    // FR-014, SC-012 — and the assertion T054 exists to make possible.
    //
    // Every member this feature adds is `unreferenced`, and
    // `already_explained` treats that C182 value as a sufficient
    // explanation. Without the narrowing these components would be
    // "explained" while carrying NO reason, this test would be the only
    // thing that could tell, and the invariant harness would have agreed
    // with the defect.
    let reached: std::collections::HashSet<String> =
        s.cdx_edges().into_iter().map(|(_, to)| to).collect();

    let mut unreachable = 0usize;
    for c in s.added() {
        let purl = c["purl"].as_str().unwrap();
        if reached.contains(purl) {
            continue;
        }
        unreachable += 1;
        let role = s.member_role_of(c);
        let reason = s.orphan_reason_of(c);
        match role.as_deref() {
            // Orphans by construction: FR-013 keeps these out of the graph.
            Some("scaffolding") | Some("fragment") => assert_eq!(
                reason.as_deref(),
                Some("closure-member-not-an-edge-endpoint"),
                "unreachable {:?} carries the wrong reason (or none)",
                c["name"]
            ),
            // A `source` or `package` IS an eligible endpoint, so one that
            // nothing reaches is unreachable for a different reason and must
            // not claim this one. It must still carry *a* reason — an
            // unexplained orphan is the defect FR-014 removes.
            _ => {
                assert!(
                    reason.is_some(),
                    "unreachable {:?} carries no reason at all",
                    c["name"]
                );
                assert_ne!(
                    reason.as_deref(),
                    Some("closure-member-not-an-edge-endpoint"),
                    "{:?} is an eligible endpoint and must not claim otherwise",
                    c["name"]
                );
            }
        }
    }
    // CONTROL: there must BE unreachable added components, or the loop
    // above asserted nothing. 2 scaffolding + 2 fragments at minimum.
    assert!(
        unreachable >= 4,
        "expected the scaffolding and fragments to be orphans; got {unreachable}"
    );
}

fn m1282_t056_the_orphan_count_is_a_lower_bound_not_an_equality(s: &Scan) {
    // SC-012 as corrected. The spec asserted the orphan count EQUALS
    // scaffolding + fragment. Nothing measures that every `source` and
    // `package` is actually reached, and this fixture is the counter-example:
    // `waybill-fixture-mini-0.27.1` is a `package` — an edge endpoint — that
    // nothing consumes, so it is an orphan too.
    //
    // The excess is reported rather than asserted away.
    let reached: std::collections::HashSet<String> =
        s.cdx_edges().into_iter().map(|(_, to)| to).collect();
    let by_construction = s
        .added()
        .into_iter()
        .filter(|c| {
            matches!(
                s.member_role_of(c).as_deref(),
                Some("scaffolding") | Some("fragment")
            )
        })
        .count();
    let unreachable = s
        .added()
        .into_iter()
        .filter(|c| !reached.contains(c["purl"].as_str().unwrap()))
        .count();
    assert!(
        unreachable >= by_construction,
        "orphans ({unreachable}) must be at least the by-construction population ({by_construction})"
    );
    assert!(
        unreachable > by_construction,
        "this fixture holds an unconsumed `package`, so the excess must be \
         non-zero — an equality here would be the claim SC-012 used to make"
    );
    // **Both relations above hold over any subset**, so with the emission
    // disabled they held over the three members the C182 role gate admits by
    // itself. The by-construction population is pinned: four scaffolding and
    // fragment members, of which the role gate admits exactly one.
    assert_eq!(
        by_construction, 4,
        "expected 4 edge-ineligible members (2 scaffolding + 2 fragment)"
    );
}

fn m1282_t035_the_c182_census_is_untouched(s: &Scan) {
    // SC-013, FR-012. It counts DERIVATIONS, so emitting more components
    // cannot change it — this catches a change that RECLASSIFIES them as a
    // side effect.
    let rec = s.closure_record();
    assert_eq!(rec["derivations"], 12, "{rec}");
    let roles = rec["roles"].as_object().unwrap();
    let total: u64 = roles.values().map(|v| v.as_u64().unwrap()).sum();
    assert_eq!(
        total, 12,
        "the census must still total every derivation: {roles:?}"
    );
}

fn m1282_t055_the_component_count_reconciles_without_the_census(s: &Scan) {
    // FR-009. The reconciliation is `components-emitted` = components
    // carrying no member role + the four role counts. The C182 census is
    // NOT an addend: it counts derivations, and summing it with a component
    // record reconciles nothing.
    let rec = s.closure_record();
    let emitted = rec["components-emitted"].as_u64().unwrap();
    let without = rec["components-without-member-role"].as_u64().unwrap();
    let by_role: u64 = rec["member-roles"]
        .as_object()
        .unwrap()
        .values()
        .map(|v| v.as_u64().unwrap())
        .sum();
    assert_eq!(
        emitted,
        without + by_role,
        "components-emitted must be the sum of the two component records: {rec}"
    );
    // **Exact, not `> 0`.** The reconciliation above is an identity that
    // holds over any set, including the three members the C182 role gate
    // admits on its own — so with the emission disabled it still balanced and
    // `by_role > 0` still held. Pinning the figures is what makes this
    // sensitive to the population actually being emitted.
    assert_eq!(emitted, 10, "{rec}");
    assert_eq!(without, 1, "{rec}");
    assert_eq!(by_role, 9, "{rec}");

    // Every role present even at zero: an absent key would make a closure
    // with no scaffolding indistinguishable from a classifier that stopped
    // producing that role.
    for role in ["source", "package", "scaffolding", "fragment"] {
        assert!(rec["member-roles"].get(role).is_some(), "missing {role}: {rec}");
    }
}

fn m1282_t033_the_edge_figure_is_carried(s: &Scan) {
    // FR-018 — a graph that silently changes size is indistinguishable from
    // one that broke, so the document carries the figure rather than leaving
    // a reader to infer it.
    let rec = s.closure_record();
    assert!(
        rec["edges"].as_u64().is_some(),
        "the edge count must be present: {rec}"
    );
}

#[test]
fn m1282_t038_a_scan_without_the_closure_flag_contributes_nothing() {
    // SC-006, FR-010. The stub `nix` is still on PATH and would serve a
    // closure if asked; not asking is the point.
    let s = scan_without_closure();
    assert!(
        s.added().is_empty(),
        "the tier must not run without --nix-closure; got {:?}",
        s.added().iter().map(|c| &c["name"]).collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------
// Spec 1380 (#1374) — `package` only for packages; `check` for checks
// ---------------------------------------------------------------------

/// One nameless member per rung of the split `package` rung, consumed by one
/// named package (`member_roles.json`). The two patches are also listed in
/// the consumer's `patches`. One has a version token and one does not; since
/// spec 1492 (#1502) both are `source`.
fn scan_roles() -> Scan {
    scan_closure(&closure("member_roles.json"))
}

impl Scan {
    fn role_by_name(&self) -> std::collections::BTreeMap<String, String> {
        self.added()
            .into_iter()
            .filter_map(|c| Some((c["name"].as_str()?.to_string(), self.member_role_of(c)?)))
            .collect()
    }
}

/// T011 — every member's C206 value, in CycloneDX.
fn s1380_each_member_carries_the_role_it_is(s: &Scan) {
    let want: std::collections::BTreeMap<String, String> = [
        ("waybill-fixture-fix-16.patch", "source"),
        // Spec 1492 (#1502): listed in the consumer's `patches`, so a patch,
        // although its name has no version token. Spec 1380 left it
        // `fragment` (R5).
        ("waybill-fixture-local.patch", "source"),
        ("waybill-fixture-tree-9.10.3", "source"),
        ("waybill-fixture-clang-src-21.1.8", "source"),
        ("waybill-fixture-tool-0.7.2-vendor", "source"),
        ("waybill-fixture-bash-get-version-5.3", "check"),
        ("waybill-fixture-gcc-simple-program-15.2.0", "check"),
        ("waybill-fixture-libc-mini-0.27.1", "package"),
        ("waybill-fixture-python3-3.13.12-env", "package"),
    ]
    .into_iter()
    .map(|(n, r)| (n.to_string(), r.to_string()))
    .collect();
    assert_eq!(s.role_by_name(), want);
}

/// US1 — filtering C206 on `package` yields packages only.
fn s1380_filtering_package_yields_packages_only(s: &Scan) {
    let packages: Vec<String> = s
        .role_by_name()
        .into_iter()
        .filter(|(_, r)| r == "package")
        .map(|(n, _)| n)
        .collect();
    assert_eq!(
        packages,
        ["waybill-fixture-libc-mini-0.27.1", "waybill-fixture-python3-3.13.12-env"]
    );
}

/// FR-007 — the role is the same in all three formats (C206 parity), and
/// C184 counts each of the five values.
fn s1380_the_role_and_its_count_agree_across_formats(s: &Scan) {
    let e = waybill::parity::extractors::EXTRACTORS
        .iter()
        .find(|e| e.row_id == "C206")
        .expect("C206 registered");
    let (a, b, c) = ((e.cdx)(&s.cdx), (e.spdx23)(&s.spdx23), (e.spdx3)(&s.spdx3));
    assert!(!a.is_empty(), "C206: CycloneDX extractor found nothing");
    assert_eq!(a, b, "C206: CycloneDX and SPDX 2.3 disagree");
    assert_eq!(a, c, "C206: CycloneDX and SPDX 3 disagree");

    let counts = &s.closure_record()["member-roles"];
    for (role, n) in [("source", 5), ("package", 2), ("check", 2), ("fragment", 0), ("scaffolding", 0)] {
        assert_eq!(counts[role], n, "C184 member-roles[{role}] in {counts}");
    }
}

/// Spec 1380 FR-006 kept the edges the pre-1380 ladder gives: every member it
/// called `package` is still an endpoint.
///
/// Spec 1492 (#1502) changes exactly one thing. The listed bare patch is
/// `source` now, so the walk stops at it and it is an edge target; before, it
/// was walked through and named by no edge. This replaces
/// `s1380_the_graph_is_unchanged`.
fn s1492_the_graph_gains_only_the_listed_bare_patch(s: &Scan) {
    let name_of: std::collections::HashMap<String, String> = s
        .components()
        .iter()
        .filter_map(|c| Some((c["bom-ref"].as_str()?.to_string(), c["name"].as_str()?.to_string())))
        .collect();
    // Closure members only: the shared fixture project contributes its own
    // manifest components and edges, which this spec does not touch.
    let members: std::collections::BTreeSet<String> = s.role_by_name().into_keys().collect();
    assert_eq!(members.len(), 9, "CONTROL: every fixture member is emitted");
    let targets: std::collections::BTreeSet<String> = s
        .cdx_edges()
        .into_iter()
        .filter_map(|(_, to)| name_of.get(&to).cloned())
        .filter(|n| members.contains(n))
        .collect();
    let want: std::collections::BTreeSet<String> = [
        "waybill-fixture-fix-16.patch",
        "waybill-fixture-local.patch",
        "waybill-fixture-tree-9.10.3",
        "waybill-fixture-clang-src-21.1.8",
        "waybill-fixture-tool-0.7.2-vendor",
        "waybill-fixture-bash-get-version-5.3",
        "waybill-fixture-gcc-simple-program-15.2.0",
        "waybill-fixture-libc-mini-0.27.1",
        "waybill-fixture-python3-3.13.12-env",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    assert_eq!(targets, want);
}

// ---------------------------------------------------------------------
// Spec 1492 (#1502) — a locally built patch is a source, and an edge target
// ---------------------------------------------------------------------

/// `local_patch.json`, shaped like the 5 members research R1 measured:
/// - `waybill-fixture-app-3.0` lists `waybill-fixture-fix-rpath.patch` in
///   `patches` and consumes it through `inputs.drvs`;
/// - the patch is a `replaceVars` output (`dontUnpack`, a local `src`, no
///   hash, no version token) that consumes `waybill-fixture-substitute-1.0`;
/// - `waybill-fixture-unlisted.patch` is the same shape, consumed but listed
///   by no `patches`. As a `fragment` it is never an edge endpoint, so it is
///   an orphan by construction and the orphan-reason assertion always runs.
fn scan_local_patch() -> Scan {
    scan_closure(&closure("local_patch.json"))
}

const PATCH: &str = "waybill-fixture-fix-rpath.patch";
const TWIN: &str = "waybill-fixture-unlisted.patch";
const SUBSTITUTE: &str = "waybill-fixture-substitute";

impl Scan {
    /// Dependency edges as `(from name, to name)` in each format.
    fn named_edges(&self) -> [std::collections::BTreeSet<(String, String)>; 3] {
        let mut cdx_name: std::collections::HashMap<String, String> = self
            .components()
            .iter()
            .filter_map(|c| Some((c["bom-ref"].as_str()?.to_string(), c["name"].as_str()?.to_string())))
            .collect();
        let subject = &self.cdx["metadata"]["component"];
        if let (Some(r), Some(n)) = (subject["bom-ref"].as_str(), subject["name"].as_str()) {
            cdx_name.insert(r.to_string(), n.to_string());
        }
        let cdx = self
            .cdx_edges()
            .into_iter()
            .filter_map(|(f, t)| Some((cdx_name.get(&f)?.clone(), cdx_name.get(&t)?.clone())))
            .collect();

        let spdx23_name: std::collections::HashMap<String, String> = self.spdx23["packages"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| Some((p["SPDXID"].as_str()?.to_string(), p["name"].as_str()?.to_string())))
            .collect();
        let spdx23 = self.spdx23["relationships"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|r| {
                let a = spdx23_name.get(r["spdxElementId"].as_str()?)?.clone();
                let b = spdx23_name.get(r["relatedSpdxElement"].as_str()?)?.clone();
                // Spec 1654: an edge into a member absent from the artifact is
                // typed, and the typed kinds read dependency -> dependent.
                match r["relationshipType"].as_str()? {
                    "DEPENDS_ON" => Some((a, b)),
                    "DEV_DEPENDENCY_OF" | "BUILD_DEPENDENCY_OF" | "TEST_DEPENDENCY_OF"
                    | "OPTIONAL_DEPENDENCY_OF" => Some((b, a)),
                    _ => None,
                }
            })
            .collect();

        let graph = self.spdx3["@graph"].as_array().unwrap();
        let spdx3_name: std::collections::HashMap<String, String> = graph
            .iter()
            .filter_map(|e| Some((e["spdxId"].as_str()?.to_string(), e["name"].as_str()?.to_string())))
            .collect();
        let mut spdx3 = std::collections::BTreeSet::new();
        // Spec 1654: a scoped edge (into a member absent from the artifact)
        // is a `LifecycleScopedRelationship`.
        for r in graph.iter().filter(|e| {
            (e["type"] == "Relationship" || e["type"] == "LifecycleScopedRelationship")
                && e["relationshipType"] == "dependsOn"
        }) {
            let Some(from) = r["from"].as_str().and_then(|f| spdx3_name.get(f)) else { continue };
            for to in r["to"].as_array().into_iter().flatten() {
                if let Some(t) = to.as_str().and_then(|t| spdx3_name.get(t)) {
                    spdx3.insert((from.clone(), t.clone()));
                }
            }
        }
        [cdx, spdx23, spdx3]
    }

    fn component_named(&self, name: &str) -> &Value {
        self.components()
            .iter()
            .find(|c| c["name"].as_str() == Some(name))
            .unwrap_or_else(|| panic!("no component named {name}"))
    }
}

/// T010 (US1, FR-001, FR-006) — the listed patch is `source` and its
/// unlisted twin `fragment`, identically in all three formats.
///
/// Spec 1503 (#1511): the twin's fixture carries a `kaem` builder, so the
/// listing stays the only difference between the two. A builder-less twin is
/// the `package` default, an edge endpoint, which this pair would not isolate.
#[test]
fn s1492_a_listed_local_patch_is_source_in_every_format() {
    let s = scan_local_patch();
    let roles = s.role_by_name();
    assert_eq!(roles.get(PATCH).map(String::as_str), Some("source"), "{roles:?}");
    assert_eq!(roles.get(TWIN).map(String::as_str), Some("fragment"), "{roles:?}");

    let e = waybill::parity::extractors::EXTRACTORS
        .iter()
        .find(|e| e.row_id == "C206")
        .expect("C206 registered");
    let (a, b, c) = ((e.cdx)(&s.cdx), (e.spdx23)(&s.spdx23), (e.spdx3)(&s.spdx3));
    assert!(!a.is_empty(), "C206: CycloneDX extractor found nothing");
    assert_eq!(a, b, "C206: CycloneDX and SPDX 2.3 disagree");
    assert_eq!(a, c, "C206: CycloneDX and SPDX 3 disagree");
}

/// T013 (US2, FR-004) — the walk stops at the listed patch, so it is an edge
/// target, and the edge past it starts at it. Identical in all three formats.
///
/// The twin is walked through, so it names no edge, and it carries the
/// not-an-edge-endpoint orphan reason that the patch no longer does.
#[test]
fn s1492_a_listed_local_patch_is_an_edge_target_in_every_format() {
    let s = scan_local_patch();
    let [cdx, spdx23, spdx3] = s.named_edges();
    let into_patch: Vec<_> = cdx.iter().filter(|(_, t)| t == PATCH).collect();
    assert!(!into_patch.is_empty(), "nothing depends on the patch: {cdx:?}");
    assert!(
        cdx.iter().any(|(f, t)| f == PATCH && t.starts_with(SUBSTITUTE)),
        "the patch's own edge is missing: {cdx:?}"
    );
    assert!(cdx.iter().all(|(f, t)| f != TWIN && t != TWIN), "the twin names an edge: {cdx:?}");

    for (name, other) in [("SPDX 2.3", &spdx23), ("SPDX 3", &spdx3)] {
        let touching = |set: &std::collections::BTreeSet<(String, String)>| -> std::collections::BTreeSet<(String, String)> {
            set.iter().filter(|(f, t)| f == PATCH || t == PATCH).cloned().collect()
        };
        assert_eq!(touching(other), touching(&cdx), "{name} disagrees about the patch's edges");
    }

    let not_endpoint = Some("closure-member-not-an-edge-endpoint".to_string());
    assert_ne!(s.orphan_reason_of(s.component_named(PATCH)), not_endpoint);
    assert_eq!(s.orphan_reason_of(s.component_named(TWIN)), not_endpoint, "CONTROL");
}

/// Spec 2022: the checks above, each formerly its own test running `scan()`,
/// run against one scan; a failure names every check that failed.
#[test]
fn the_closure_scan_passes_every_check() {
    let scan = scan();
    crate::common::checks::run(
        &scan,
        &[
            ("m1282_control_the_pname_less_members_are_emitted_at_all", m1282_control_the_pname_less_members_are_emitted_at_all),
            ("m1282_us1_a_fixed_output_member_carries_its_content_hash_in_its_identity", m1282_us1_a_fixed_output_member_carries_its_content_hash_in_its_identity),
            ("m1282_us1_identical_content_yields_one_component", m1282_us1_identical_content_yields_one_component),
            ("m1282_us1_same_name_different_content_yields_two_distinct_components", m1282_us1_same_name_different_content_yields_two_distinct_components),
            ("m1282_us1_the_name_field_is_never_rewritten", m1282_us1_the_name_field_is_never_rewritten),
            ("m1282_us1_a_source_url_is_carried_natively", m1282_us1_a_source_url_is_carried_natively),
            ("m1282_us2_a_write_text_member_is_marked_scaffolding", m1282_us2_a_write_text_member_is_marked_scaffolding),
            ("m1282_us2_every_added_component_carries_exactly_one_role", m1282_us2_every_added_component_carries_exactly_one_role),
            ("m1282_us2_filtering_to_sources_and_packages_leaves_no_scaffolding", m1282_us2_filtering_to_sources_and_packages_leaves_no_scaffolding),
            ("m1282_us2_the_role_is_carried_in_all_three_formats", m1282_us2_the_role_is_carried_in_all_three_formats),
            ("m1282_us3_a_source_behind_scaffolding_is_the_endpoint", m1282_us3_a_source_behind_scaffolding_is_the_endpoint),
            ("m1282_us3_no_edge_names_a_component_that_is_absent", m1282_us3_no_edge_names_a_component_that_is_absent),
            ("m1282_t036_every_unreachable_added_component_carries_the_new_reason", m1282_t036_every_unreachable_added_component_carries_the_new_reason),
            ("m1282_t056_the_orphan_count_is_a_lower_bound_not_an_equality", m1282_t056_the_orphan_count_is_a_lower_bound_not_an_equality),
            ("m1282_t035_the_c182_census_is_untouched", m1282_t035_the_c182_census_is_untouched),
            ("m1282_t055_the_component_count_reconciles_without_the_census", m1282_t055_the_component_count_reconciles_without_the_census),
            ("m1282_t033_the_edge_figure_is_carried", m1282_t033_the_edge_figure_is_carried),
        ],
    );
}

/// Spec 2022: the checks above, each formerly its own test running `scan_roles()`,
/// run against one scan; a failure names every check that failed.
#[test]
fn the_shared_scan_passes_every_check() {
    let scan = scan_roles();
    crate::common::checks::run(
        &scan,
        &[
            ("s1380_each_member_carries_the_role_it_is", s1380_each_member_carries_the_role_it_is),
            ("s1380_filtering_package_yields_packages_only", s1380_filtering_package_yields_packages_only),
            ("s1380_the_role_and_its_count_agree_across_formats", s1380_the_role_and_its_count_agree_across_formats),
            ("s1492_the_graph_gains_only_the_listed_bare_patch", s1492_the_graph_gains_only_the_listed_bare_patch),
        ],
    );
}
