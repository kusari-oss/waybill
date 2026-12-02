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

mod common;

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
    let cache = seed_cache();
    let snapshots = tempfile::tempdir().unwrap();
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
        .env("WAYBILL_STACK_SNAPSHOT_CACHE", snapshots.path())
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

#[test]
fn s1678_eval_versions_boot_libraries() {
    let p = flake_project(HP, DEPS);
    let d = scan(p.path(), Some(&stub(Some(&compiler("9.10.3")))), &["--nix-eval"]);
    assert_versioned(&d, "base", "9.10.3");
    assert_versioned(&d, "process", "9.10.3");
    assert_eq!(
        c219(&d).unwrap(),
        serde_json::json!({
            "compilers": {"ghc-9.10.3": "in-table"}, "project": "ghc-9.10.3", "schema": 1,
            "sets": ["haskellPackages"], "source": "nix-eval", "system": "x86_64-linux",
            "table": c219(&d).unwrap()["table"],
        })
    );
}

/// FR-003 / acceptance 2: a boot library only of another series leaves the
/// boot set and takes the package set's version. CONTROL: without the
/// compiler it is `compiler-supplied`, so the change is the compiler's.
#[test]
fn s1678_eval_drops_other_series_boot_names() {
    let p = flake_project(HP, DEPS);
    let d = scan(p.path(), Some(&stub(Some(&compiler("9.10.3")))), &["--nix-eval"]);
    let f = hackage(&d, "file-io");
    assert_eq!(f["version"], "0.1.6");
    assert_eq!(prop(f, C218), None);
    let control = scan(p.path(), None, &[]);
    assert_compiler_supplied(&control, "file-io");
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
#[test]
fn s1678_eval_degrades_with_a_reason() {
    let p = flake_project(HP, DEPS);
    for (extra, stub_nix, reason) in [
        (&[][..], None, "not-requested"),
        (&["--nix-eval", "--offline"][..], None, "offline"),
        (&["--nix-eval"][..], Some(stub(None)), "evaluation-failed"),
    ] {
        let d = scan(p.path(), stub_nix.as_deref(), extra);
        for lib in ["base", "process", "file-io"] {
            assert_compiler_supplied(&d, lib);
        }
        assert_eq!(c219(&d).unwrap()["reason"], reason, "{extra:?}");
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
