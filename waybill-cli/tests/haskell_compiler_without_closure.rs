//! Spec 1678 (#1789, #1790) — the project's GHC without the closure.
//!
//! **User Story 2 (evaluation).** Each test writes a flake project: the m926
//! `resolvable` fixture's `flake.lock`, a `flake.nix` naming a package set,
//! and a `.cabal` declaring boot libraries. It seeds the nixpkgs cache, puts
//! a stub `nix` on `PATH` that answers the evaluation's compiler query, and
//! checks CycloneDX, SPDX 2.3 and SPDX 3 with `assert_parity` and the
//! CycloneDX schema. No network is used: deps.dev, ClearlyDefined and
//! Hackage are off, and every configuration file is seeded.
//!
//! The seeded configurations null `base`, `process` and `Win32` for every
//! series, and `file-io` only for 9.12. Without a project compiler, all four
//! are therefore `compiler-supplied` (the union rule). With ghc-9.10.3,
//! `file-io` is not a boot library of that release and takes the package
//! set's 0.1.6.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const REV: &str = "a799d3e3886da994fa307f817a6bc705ae538eeb";
const C170: &str = "waybill:haskell-version-unresolved-reason";
const C171: &str = "waybill:nixpkgs-candidate-compilers";
const C151: &str = "waybill:unresolved-reason";
const C218: &str = "waybill:boot-library-compiler";
const C219: &str = "waybill:ghc-boot-libraries";
const TIER: &str = "waybill:sbom-tier";

const PACKAGES: &str = r#"
  file-io = callPackage ({ mkDerivation }: mkDerivation {
      pname = "file-io";
      version = "0.1.6";
      sha256 = "091h1ifc1srv803rrkzc8mgvhpsnw6cn6r0mqqs44ss1shjaan6r";
  }) { };
"#;

/// Every series `candidate_series` can ask for, so no scan retrieves one.
const SERIES: &[&str] = &["9.0.x", "9.4.x", "9.6.x", "9.8.x", "9.10.x", "9.12.x", "9.14.x", "9.16.x"];

fn seed_cache() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let rev = dir.path().join(REV);
    std::fs::create_dir_all(&rev).unwrap();
    std::fs::write(rev.join("hackage-packages.nix"), PACKAGES).unwrap();
    for s in SERIES {
        let extra = if *s == "9.12.x" { "  file-io = null;\n" } else { "" };
        std::fs::write(
            rev.join(format!("configuration-ghc-{s}.nix")),
            format!("self: super: {{\n  base = null;\n  process = null;\n  Win32 = null;\n{extra}}}\n"),
        )
        .unwrap();
    }
    std::fs::write(rev.join("configuration-common.nix"), "{ pkgs, haskellLib }: self: super: { }\n").unwrap();
    dir
}

fn resolvable(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nix_haskell/resolvable").join(file)
}

/// A flake project whose `flake.nix` builds with `set_expr` and whose
/// `.cabal` declares `deps`.
fn flake_project(set_expr: &str, deps: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::copy(resolvable("flake.lock"), d.path().join("flake.lock")).unwrap();
    std::fs::write(
        d.path().join("flake.nix"),
        format!(
            "{{\n  outputs = {{ self, nixpkgs }}: let pkgs = nixpkgs.legacyPackages.x86_64-linux; in {{\n    \
             packages.x86_64-linux.default = {set_expr}.callCabal2nix \"waybill-fixture-app\" ./. {{ }};\n  }};\n}}\n"
        ),
    )
    .unwrap();
    std::fs::write(
        d.path().join("waybill-fixture-app.cabal"),
        format!(
            "cabal-version: 2.4\nname: waybill-fixture-app\nversion: 0.1.0.0\nlicense: BSD-3-Clause\n\n\
             library\n    exposed-modules: Fixture\n    build-depends: {deps}\n    default-language: Haskell2010\n"
        ),
    )
    .unwrap();
    d
}

/// A stub `nix`: passes the pre-flight, reports `x86_64-linux`, and answers
/// the resolving evaluation with `answer` (the whole stdout), or fails it.
fn stub(answer: Option<&str>) -> String {
    let eval = match answer {
        Some(json) => format!("cat <<'EOF'\n{json}\nEOF\nexit 0"),
        None => "echo 'error: something went wrong' >&2; exit 1".to_string(),
    };
    format!(
        "#!/bin/sh\n\
         if [ \"$1\" = config ]; then echo 'allow-import-from-derivation = false'; exit 0; fi\n\
         if [ \"$1\" = eval ]; then\n\
           case \"$*\" in *--raw*) echo x86_64-linux; exit 0;; esac\n\
           {eval}\n\
         fi\n\
         exit 1\n"
    )
}

/// The compiler answer for a set that exists.
fn compiler(version: &str) -> String {
    format!(r#"{{"_waybill_compiler":{{"defined":true,"version":"{version}"}}}}"#)
}

struct Docs {
    cdx: Value,
    _out: tempfile::TempDir,
}

/// Scan `root` in three formats, assert parity and CycloneDX validity.
fn scan(root: &Path, stub_nix: Option<&str>, extra: &[&str]) -> Docs {
    scan_with(root, stub_nix, extra, None)
}

/// As `scan`, with the Stack snapshot cache seeded from `snapshots`.
fn scan_with(root: &Path, stub_nix: Option<&str>, extra: &[&str], snapshots: Option<&Path>) -> Docs {
    let cache = seed_cache();
    let empty = tempfile::tempdir().unwrap();
    let snapshots = snapshots.unwrap_or(empty.path());
    let out = tempfile::tempdir().unwrap();
    let f = |n: &str| out.path().join(n);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_waybill"));
    cmd.args(["sbom", "scan", "--no-deep-hash", "--no-deps-dev", "--no-clearly-defined", "--root-name", "waybill-fixture-root", "--path"])
        .arg(root)
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", f("waybill.cdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", f("waybill.spdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", f("waybill.spdx3.json").display()))
        .args(extra)
        .env("WAYBILL_NIXPKGS_CACHE", cache.path())
        .env("WAYBILL_STACK_SNAPSHOT_CACHE", snapshots)
        .env("WAYBILL_HACKAGE_URL", "http://127.0.0.1:9");
    let stub_dir = tempfile::tempdir().unwrap();
    // Without a stub, `nix` is kept off PATH so nothing real is evaluated.
    let p = stub_dir.path().join("nix");
    std::fs::write(&p, stub_nix.unwrap_or("#!/bin/sh\nexit 127\n")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    cmd.env("PATH", format!("{}:/usr/bin:/bin", stub_dir.path().display()));
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    common::parity::assert_parity(out.path());
    let cdx: Value = serde_json::from_slice(&std::fs::read(f("waybill.cdx.json")).unwrap()).unwrap();
    let errors = common::cdx_schema::cdx_validation_errors(&cdx);
    assert!(errors.is_empty(), "CycloneDX schema: {errors:#?}");
    Docs { cdx, _out: out }
}

fn components(cdx: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    let mut stack: Vec<&Value> = cdx["components"].as_array().into_iter().flatten().collect();
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

/// The one Hackage component named `name`.
fn hackage<'a>(d: &'a Docs, name: &str) -> &'a Value {
    let hits: Vec<&Value> = components(&d.cdx)
        .into_iter()
        .filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with(&format!("pkg:hackage/{name}"))) && c["name"] == name)
        .collect();
    assert_eq!(hits.len(), 1, "{name}: {hits:#?}");
    hits[0]
}

fn prop(c: &Value, name: &str) -> Option<String> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name).and_then(|p| p["value"].as_str()).map(str::to_string)
}

fn c219(d: &Docs) -> Option<Value> {
    d.cdx["metadata"]["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == C219)
        .and_then(|p| p["value"].as_str())
        .map(|s| serde_json::from_str(s).unwrap())
}

/// The committed table's version, read independently of the binary.
fn table(release: &str, lib: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/scan_fs/package_db/nix/haskell_packages/ghc_boot_libraries.tsv");
    std::fs::read_to_string(p)
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .find(|f| f.len() > 2 && f[0] == release && f[1] == lib)
        .map(|f| f[2].to_string())
        .unwrap_or_else(|| panic!("no {lib} for {release} in the table"))
}

/// A boot library versioned from `release` without the closure.
fn assert_versioned(d: &Docs, name: &str, release: &str) {
    let c = hackage(d, name);
    assert_eq!(c["version"], table(release, name), "{name}");
    assert_eq!(prop(c, C218).as_deref(), Some(format!("ghc-{release}").as_str()), "{name} C218");
    assert_eq!(prop(c, TIER).as_deref(), Some("source"), "{name}: FR-004, source without the closure");
    for gone in [C170, C171, C151] {
        assert_eq!(prop(c, gone), None, "{name} must carry no {gone}");
    }
}

/// A boot library left versionless, as today.
fn assert_compiler_supplied(d: &Docs, name: &str) {
    let c = hackage(d, name);
    assert!(c["version"].is_null() || c["version"] == "", "{name}: {:?}", c["version"]);
    assert_eq!(prop(c, C170).as_deref(), Some("compiler-supplied"), "{name}");
    assert_eq!(prop(c, C218), None, "{name}");
}

const HP: &str = "pkgs.haskellPackages";
const DEPS: &str = "base, process, file-io";

/// The `HP`/`DEPS` flake project, scanned three ways: evaluated with a stub
/// answering ghc-9.10.3, not evaluated (no `nix`), and with a failing
/// evaluation.
struct FlakeScans {
    p: tempfile::TempDir,
    eval: Docs,
    plain: Docs,
    failed: Docs,
}

#[test]
fn the_flake_project_scans_pass_every_check() {
    let p = flake_project(HP, DEPS);
    let eval = scan(p.path(), Some(&stub(Some(&compiler("9.10.3")))), &["--nix-eval"]);
    let plain = scan(p.path(), None, &[]);
    let failed = scan(p.path(), Some(&stub(None)), &["--nix-eval"]);
    common::checks::run(
        &FlakeScans { p, eval, plain, failed },
        &[
            ("s1678_eval_versions_boot_libraries", s1678_eval_versions_boot_libraries),
            ("s1678_eval_drops_other_series_boot_names", s1678_eval_drops_other_series_boot_names),
            ("s1678_eval_degrades_with_a_reason", s1678_eval_degrades_with_a_reason),
            ("i1707_c249_names_the_evaluated_compiler", i1707_c249_names_the_evaluated_compiler),
            ("i1707_no_compiler_no_c249", i1707_no_compiler_no_c249),
        ],
    );
}

fn s1678_eval_versions_boot_libraries(f: &FlakeScans) {
    let d = &f.eval;
    assert_versioned(d, "base", "9.10.3");
    assert_versioned(d, "process", "9.10.3");
    assert_eq!(
        c219(d).unwrap(),
        serde_json::json!({
            "compilers": {"ghc-9.10.3": "in-table"}, "project": "ghc-9.10.3", "schema": 1,
            "sets": ["haskellPackages"], "source": "nix-eval", "system": "x86_64-linux",
            "table": c219(d).unwrap()["table"],
        })
    );
}

/// FR-003 / acceptance 2: a boot library only of another series leaves the
/// boot set and takes the package set's version. CONTROL: without the
/// compiler it is `compiler-supplied`, so the change is the compiler's.
fn s1678_eval_drops_other_series_boot_names(scans: &FlakeScans) {
    let d = &scans.eval;
    let f = hackage(d, "file-io");
    assert_eq!(f["version"], "0.1.6");
    assert_eq!(prop(f, C218), None);
    let control = &scans.plain;
    assert_compiler_supplied(control, "file-io");
}

/// Acceptance 3: the one named stock set's compiler, not `haskellPackages`'.
#[test]
fn s1678_eval_named_set_is_used() {
    let p = flake_project("pkgs.haskell.packages.ghc96", DEPS);
    let answer = stub(None).replace(
        "echo 'error: something went wrong' >&2; exit 1",
        &format!(
            "case \"$*\" in *'packages ? \"ghc96\"'*) echo '{}'; exit 0;; esac\necho '{}'; exit 0",
            compiler("9.6.6"),
            compiler("9.10.3")
        ),
    );
    let d = scan(p.path(), Some(&answer), &["--nix-eval"]);
    assert_versioned(&d, "base", "9.6.6");
    let v = c219(&d).unwrap();
    assert_eq!(v["project"], "ghc-9.6.6");
    assert_eq!(v["sets"], serde_json::json!(["ghc96"]));
}

/// FR-006: a set the pinned nixpkgs lacks establishes nothing.
#[test]
fn s1678_eval_non_stock_set_establishes_nothing() {
    let p = flake_project("pkgs.haskell.packages.ghc9122-patched", DEPS);
    let d = scan(p.path(), Some(&stub(Some(r#"{"_waybill_compiler":{"defined":false,"version":null}}"#))), &["--nix-eval"]);
    assert_compiler_supplied(&d, "base");
    let v = c219(&d).unwrap();
    assert_eq!(v["reason"], "non-stock-package-set");
    assert_eq!(v["sets"], serde_json::json!(["ghc9122-patched"]));
    assert!(v["project"].is_null());
}

/// Acceptance 4: no evaluation leaves today's output, plus the reason.
/// The not-requested and failed scans are the shared ones; the offline one
/// is this check's own.
fn s1678_eval_degrades_with_a_reason(f: &FlakeScans) {
    let offline = scan(f.p.path(), None, &["--nix-eval", "--offline"]);
    for (extra, d, reason) in [
        (&[][..], &f.plain, "not-requested"),
        (&["--nix-eval", "--offline"][..], &offline, "offline"),
        (&["--nix-eval"][..], &f.failed, "evaluation-failed"),
    ] {
        for lib in ["base", "process", "file-io"] {
            assert_compiler_supplied(d, lib);
        }
        assert_eq!(c219(d).unwrap()["reason"], reason, "{extra:?}");
    }
}

/// A release the table lacks is established and reported, not used.
#[test]
fn s1678_eval_absent_from_table() {
    let p = flake_project(HP, DEPS);
    let d = scan(p.path(), Some(&stub(Some(&compiler("9.99.1")))), &["--nix-eval"]);
    assert_compiler_supplied(&d, "base");
    let v = c219(&d).unwrap();
    assert_eq!(v["compilers"], serde_json::json!({"ghc-9.99.1": "absent-from-table"}));
    assert_eq!(v["project"], "ghc-9.99.1");
    assert!(v.get("reason").is_none());
}

/// `Win32` ships only on Windows; the evaluation's system is Linux.
#[test]
fn s1678_eval_win32_only_on_windows() {
    let p = flake_project(HP, "base, Win32");
    let d = scan(p.path(), Some(&stub(Some(&compiler("9.10.3")))), &["--nix-eval"]);
    assert_versioned(&d, "base", "9.10.3");
    assert_compiler_supplied(&d, "Win32");
}

// ---------------------------------------------------------------------
// User Story 3 — Stack
// ---------------------------------------------------------------------

const C151_SNAPSHOT: &str =
    "declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read";
const C151_BOOT: &str = "supplied by the GHC the Stack snapshot names; compiler not established";
const C151_NO_LOCK: &str = "declared in stack.yaml / .cabal; no stack.yaml.lock fallback";

/// A synthetic snapshot file, as stackage-snapshots lays one out.
fn snapshot_body(compiler: &str) -> String {
    format!("packages:\n- hackage: waybill-fixture-snap-1.0.0@sha256:00,1\nresolver:\n  compiler: {compiler}\n  name: waybill-fixture\n")
}

fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// A `stack.yaml.lock` pinning `body` at an unresolvable URL, so the only
/// way a test sees the snapshot is the seeded cache.
fn lock_for(body: &str) -> String {
    format!(
        "snapshots:\n- completed:\n    sha256: {}\n    size: {}\n    url: https://waybill-fixture.invalid/lts/24/35.yaml\n  original: lts-24.35\npackages: []\n",
        sha256(body.as_bytes()),
        body.len()
    )
}

/// A snapshot cache holding `body` under its digest.
fn seeded(body: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join(format!("{}.yaml", sha256(body.as_bytes()))), body).unwrap();
    d
}

fn cabal_file(name: &str, deps: &str) -> String {
    format!(
        "cabal-version: 2.4\nname: {name}\nversion: 0.1.0.0\nlicense: BSD-3-Clause\n\n\
         library\n    exposed-modules: Fixture\n    build-depends: {deps}\n    default-language: Haskell2010\n"
    )
}

/// A Stack project at the root: `stack.yaml`, optionally its lock, and a
/// `.cabal` declaring `deps`.
fn stack_project(stack_yaml: &str, lock: Option<&str>, deps: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("stack.yaml"), stack_yaml).unwrap();
    if let Some(l) = lock {
        std::fs::write(d.path().join("stack.yaml.lock"), l).unwrap();
    }
    std::fs::write(d.path().join("waybill-fixture-app.cabal"), cabal_file("waybill-fixture-app", deps)).unwrap();
    d
}

const STACK_DEPS: &str = "base, process, waybill-fixture-dep";

/// No component in a locked project is told the lock is missing (SC-003).
fn assert_never_no_lock(d: &Docs) {
    for c in components(&d.cdx) {
        if let Some(r) = prop(c, C151) {
            assert!(!r.contains("no stack.yaml.lock"), "{}: {r}", c["name"]);
        }
    }
}

/// The locked Stack project with its snapshot in a seeded cache, and its
/// online scan.
struct StackScan {
    p: tempfile::TempDir,
    cache: tempfile::TempDir,
    online: Docs,
}

#[test]
fn the_seeded_stack_project_scan_passes_every_check() {
    let body = snapshot_body("ghc-9.10.3");
    let p = stack_project("resolver: lts-24.35\n", Some(&lock_for(&body)), STACK_DEPS);
    let cache = seeded(&body);
    let online = scan_with(p.path(), None, &[], Some(cache.path()));
    common::checks::run(
        &StackScan { p, cache, online },
        &[
            ("s1678_stack_snapshot_versions_boot_libraries", s1678_stack_snapshot_versions_boot_libraries),
            ("s1678_stack_offline_seeded_cache_matches_online", s1678_stack_offline_seeded_cache_matches_online),
            ("i1707_c249_names_the_stack_compiler", i1707_c249_names_the_stack_compiler),
        ],
    );
}

fn s1678_stack_snapshot_versions_boot_libraries(s: &StackScan) {
    let d = &s.online;
    assert_versioned(d, "base", "9.10.3");
    assert_versioned(d, "process", "9.10.3");
    assert_eq!(hackage(d, "base")["version"], "4.20.2.0", "SC-003");
    assert_eq!(hackage(d, "process")["version"], "1.6.26.1", "SC-003");
    assert_eq!(prop(hackage(d, "waybill-fixture-dep"), C151).as_deref(), Some(C151_SNAPSHOT));
    assert_never_no_lock(d);
    let v = c219(d).unwrap();
    assert_eq!(v["source"], "stack-snapshot");
    assert_eq!(v["project"], "ghc-9.10.3");
    assert_eq!(v["evidence"], "stack.yaml.lock");
    assert!(v["system"].as_str().unwrap().contains('-'), "{v}");
}

#[test]
fn s1678_stack_offline_empty_cache_gives_reason() {
    let body = snapshot_body("ghc-9.10.3");
    let p = stack_project("resolver: lts-24.35\n", Some(&lock_for(&body)), STACK_DEPS);
    let d = scan(p.path(), None, &["--offline"]);
    for lib in ["base", "process"] {
        assert_compiler_supplied(&d, lib);
        assert_eq!(prop(hackage(&d, lib), C151).as_deref(), Some(C151_BOOT), "{lib}");
    }
    assert_never_no_lock(&d);
    assert_eq!(c219(&d).unwrap()["reason"], "offline");
}

fn s1678_stack_offline_seeded_cache_matches_online(s: &StackScan) {
    let online = &s.online;
    let offline = scan_with(s.p.path(), None, &["--offline"], Some(s.cache.path()));
    for lib in ["base", "process"] {
        assert_eq!(hackage(online, lib)["purl"], hackage(&offline, lib)["purl"], "{lib}");
    }
    assert_eq!(c219(online), c219(&offline));
}

/// FR-007 step 1: `compiler:` wins, and nothing is read from the snapshot
/// (the cache is empty and the scan offline).
#[test]
fn s1678_stack_compiler_key_wins() {
    let body = snapshot_body("ghc-9.10.3");
    let p = stack_project("resolver: lts-24.35\ncompiler: ghc-9.6.6\n", Some(&lock_for(&body)), STACK_DEPS);
    let d = scan(p.path(), None, &["--offline"]);
    assert_versioned(&d, "base", "9.6.6");
    let v = c219(&d).unwrap();
    assert_eq!((v["source"].as_str(), v["evidence"].as_str()), (Some("stack-compiler-key"), Some("stack.yaml")));
}

/// FR-007 step 2: a compiler-only resolver.
#[test]
fn s1678_stack_compiler_only_resolver() {
    let body = snapshot_body("ghc-9.10.3");
    let p = stack_project("resolver: ghc-9.8.4\n", Some(&lock_for(&body)), STACK_DEPS);
    let d = scan(p.path(), None, &["--offline"]);
    assert_versioned(&d, "base", "9.8.4");
    assert_eq!(c219(&d).unwrap()["source"], "stack-compiler-resolver");
}

/// A cached file that does not match the lock is discarded, not used.
#[test]
fn s1678_stack_mismatched_cache_entry_is_not_trusted() {
    let body = snapshot_body("ghc-9.10.3");
    let p = stack_project("resolver: lts-24.35\n", Some(&lock_for(&body)), STACK_DEPS);
    let cache = tempfile::tempdir().unwrap();
    std::fs::write(cache.path().join(format!("{}.yaml", sha256(body.as_bytes()))), snapshot_body("ghc-9.6.6")).unwrap();
    let d = scan_with(p.path(), None, &["--offline"], Some(cache.path()));
    assert_compiler_supplied(&d, "base");
    assert_eq!(c219(&d).unwrap()["reason"], "offline");
}

/// Without a lock nothing changes: no C219, today's reason text.
#[test]
fn s1678_stack_no_lock_is_unchanged() {
    let p = stack_project("resolver: lts-24.35\n", None, STACK_DEPS);
    let d = scan(p.path(), None, &[]);
    assert_eq!(c219(&d), None);
    for lib in ["base", "process", "waybill-fixture-dep"] {
        let c = hackage(&d, lib);
        assert_eq!(prop(c, C151).as_deref(), Some(C151_NO_LOCK), "{lib}");
        assert_eq!(prop(c, C170), None, "{lib}");
    }
}

/// FR-007, last paragraph: evaluation and a Stack lock disagree. The lock's
/// compiler versions the package it governs, evaluation's the other, and
/// C219 lists both.
#[test]
fn s1678_stack_and_eval_disagree() {
    let body = snapshot_body("ghc-9.6.6");
    let p = flake_project(HP, "process");
    std::fs::remove_file(p.path().join("waybill-fixture-app.cabal")).unwrap();
    std::fs::write(p.path().join("cabal.project"), "packages: app other\n").unwrap();
    std::fs::write(p.path().join("stack.yaml"), "resolver: lts-22.44\npackages:\n- app\n").unwrap();
    std::fs::write(p.path().join("stack.yaml.lock"), lock_for(&body)).unwrap();
    for (dir, deps) in [("app", "base"), ("other", "process")] {
        std::fs::create_dir_all(p.path().join(dir)).unwrap();
        std::fs::write(p.path().join(dir).join(format!("waybill-fixture-{dir}.cabal")), cabal_file(&format!("waybill-fixture-{dir}"), deps)).unwrap();
    }
    let cache = seeded(&body);
    let d = scan_with(p.path(), Some(&stub(Some(&compiler("9.10.3")))), &["--nix-eval"], Some(cache.path()));
    assert_versioned(&d, "base", "9.6.6");
    assert_versioned(&d, "process", "9.10.3");
    let v = c219(&d).unwrap();
    assert!(v["project"].is_null() && v.get("reason").is_none(), "{v}");
    let projects: Vec<(String, String)> = v["projects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["source"].as_str().unwrap().to_string(), p["release"].as_str().unwrap().to_string()))
        .collect();
    assert_eq!(
        projects,
        vec![("stack-snapshot".to_string(), "ghc-9.6.6".to_string()), ("nix-eval".to_string(), "ghc-9.10.3".to_string())]
    );
}

/// Two Stack projects whose locks name different releases, and their scan.
#[test]
fn the_two_locks_scan_passes_every_check() {
    let d0 = tempfile::tempdir().unwrap();
    for (dir, ghc) in [("a", "ghc-9.6.6"), ("b", "ghc-9.10.3")] {
        let p = d0.path().join(dir);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("stack.yaml"), format!("resolver: lts-24.35\ncompiler: {ghc}\n")).unwrap();
        std::fs::write(p.join("stack.yaml.lock"), lock_for(&snapshot_body(ghc))).unwrap();
        std::fs::write(p.join(format!("waybill-fixture-{dir}.cabal")), cabal_file(&format!("waybill-fixture-{dir}"), "base")).unwrap();
    }
    let d = scan(d0.path(), None, &["--offline"]);
    common::checks::run(
        &d,
        &[
            ("s1678_two_locks_two_compilers", s1678_two_locks_two_compilers),
            ("i1707_c249_names_every_established_release", i1707_c249_names_every_established_release),
        ],
    );
}

/// Research R11: one library under two locks naming different releases is
/// left versionless, and both releases are listed.
fn s1678_two_locks_two_compilers(d: &Docs) {
    assert_compiler_supplied(d, "base");
    let v = c219(d).unwrap();
    assert_eq!(v["projects"].as_array().map(Vec::len), Some(2), "{v}");
    assert!(v.get("reason").is_none(), "{v}");
}

/// Invariant I9 (milestone 1276 / #1283): a boot library the compiler
/// supplies carries no non-runtime scope. On the corpus, `exceptions`
/// declared only by a test suite failed I9 until the Stack pass's boot names
/// joined the exemption.
#[test]
fn s1678_stack_boot_library_keeps_runtime_scope() {
    let body = snapshot_body("ghc-9.10.3");
    let p = stack_project("resolver: lts-24.35\n", Some(&lock_for(&body)), "waybill-fixture-dep");
    std::fs::write(
        p.path().join("waybill-fixture-app.cabal"),
        "cabal-version: 2.4\nname: waybill-fixture-app\nversion: 0.1.0.0\nlicense: BSD-3-Clause\n\n\
         library\n    exposed-modules: Fixture\n    build-depends: waybill-fixture-dep\n    default-language: Haskell2010\n\n\
         test-suite spec\n    type: exitcode-stdio-1.0\n    main-is: Spec.hs\n    build-depends: exceptions\n    default-language: Haskell2010\n",
    )
    .unwrap();
    let cache = seeded(&body);
    let d = scan_with(p.path(), None, &[], Some(cache.path()));
    let e = hackage(&d, "exceptions");
    assert_eq!(prop(e, C218).as_deref(), Some("ghc-9.10.3"), "CONTROL: the Stack pass versioned it");
    assert_ne!(e["scope"], "excluded", "a compiler-supplied library is not absent from the artifact: {e:#}");
    // CONTROL: a non-boot test-only dependency is still marked.
    std::fs::write(
        p.path().join("waybill-fixture-app.cabal"),
        "cabal-version: 2.4\nname: waybill-fixture-app\nversion: 0.1.0.0\nlicense: BSD-3-Clause\n\n\
         library\n    exposed-modules: Fixture\n    build-depends: waybill-fixture-dep\n    default-language: Haskell2010\n\n\
         test-suite spec\n    type: exitcode-stdio-1.0\n    main-is: Spec.hs\n    build-depends: waybill-fixture-test-only\n    default-language: Haskell2010\n",
    )
    .unwrap();
    let d = scan_with(p.path(), None, &[], Some(cache.path()));
    assert_eq!(hackage(&d, "waybill-fixture-test-only")["scope"], "excluded", "CONTROL: test-only scope is emitted");
}

/// Research R5 / Stack's documentation: only `stack.yaml` governs by default.
/// An alternative `stack-ghc96.yaml` and its own lock, naming another
/// compiler, change nothing.
#[test]
fn s1678_stack_alternative_files_are_not_read() {
    let body = snapshot_body("ghc-9.10.3");
    let p = stack_project("resolver: lts-24.35\n", Some(&lock_for(&body)), STACK_DEPS);
    std::fs::write(p.path().join("stack-ghc96.yaml"), "resolver: lts-22.44\ncompiler: ghc-9.6.6\n").unwrap();
    std::fs::write(p.path().join("stack-ghc96.yaml.lock"), lock_for(&snapshot_body("ghc-9.6.6"))).unwrap();
    let cache = seeded(&body);
    let d = scan_with(p.path(), None, &[], Some(cache.path()));
    assert_versioned(&d, "base", "9.10.3");
    assert_eq!(c219(&d).unwrap()["evidence"], "stack.yaml.lock");
}

const C249: &str = "waybill:compiler-advisory-identity";

fn c249(d: &Docs) -> Option<Value> {
    d.cdx["metadata"]["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == C249)
        .and_then(|p| p["value"].as_str())
        .map(|s| serde_json::from_str(s).unwrap())
}

fn c249_naming(compilers: &[&str]) -> Value {
    serde_json::json!({"compilers": compilers, "ecosystem": "GHC", "reason": "no-purl-type", "schema": 1})
}

/// #1707: a compiler established without the closure is disclosed the way a
/// closure's is: its advisories are in OSV's `GHC` ecosystem, which no purl
/// reaches.
fn i1707_c249_names_the_evaluated_compiler(f: &FlakeScans) {
    let d = &f.eval;
    assert_eq!(c249(d), Some(c249_naming(&["ghc-9.10.3"])));
}

fn i1707_c249_names_the_stack_compiler(s: &StackScan) {
    let d = &s.online;
    assert_eq!(c249(d), Some(c249_naming(&["ghc-9.10.3"])));
}

/// Every release established, as C219's `projects` lists them.
fn i1707_c249_names_every_established_release(d: &Docs) {
    assert_eq!(c249(d), Some(c249_naming(&["ghc-9.10.3", "ghc-9.6.6"])));
}

/// CONTROL: no source established a compiler, so C219 carries a reason and
/// there is no C249: nothing is named.
fn i1707_no_compiler_no_c249(f: &FlakeScans) {
    for (extra, d) in [(&[][..], &f.plain), (&["--nix-eval"][..], &f.failed)] {
        assert!(c219(d).unwrap().get("reason").is_some(), "CONTROL: C219 is present, with a reason");
        assert_eq!(c249(d), None, "{extra:?}");
    }
}
