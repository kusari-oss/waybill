//! Spec 1675 (#1763) — overlay pins, end to end.
//!
//! A Nix-built Haskell project whose overlay replaces a package-set attribute
//! builds the overlay's version; the document reported the pinned set's.
//! Each test writes a project — the m926 `resolvable` fixture's `flake.lock`
//! and `flake.nix`, a `.cabal` declaring `waybill-fixture-liba`, and an
//! overlay under `nix/` — seeds the package-set cache, scans with no network,
//! and checks CycloneDX, SPDX 2.3 and SPDX 3 with `assert_parity`.
//!
//! The seeded set carries `waybill-fixture-liba` 1.2.3 depending on
//! `waybill-fixture-mid`; the overlay pins 1.5.0, and a cabal2nix file's own
//! dependency list names `waybill-fixture-leaf` instead, so the transitive
//! walk following the overlay is observable.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const REV: &str = "a799d3e3886da994fa307f817a6bc705ae538eeb";
const SHA_B32: &str = "1zym9yia0is8wxfd6d1ldwvvghwxg4ww3y4lrxnyb2nk60ig29ly";
const SHA_HEX: &str = "9e26f12230d38ae56dcf94f8c139799dc3b7376f3434d35ce74847a0a24fd5ff";
const GIT_REV: &str = "0123456789abcdef0123456789abcdef01234567";
const C169: &str = "waybill:nixpkgs-resolved-via";

const PACKAGES: &str = r#"
  waybill-fixture-liba = callPackage ({ mkDerivation }: mkDerivation {
      pname = "waybill-fixture-liba";
      version = "1.2.3";
      sha256 = "091h1ifc1srv803rrkzc8mgvhpsnw6cn6r0mqqs44ss1shjaan6r";
      libraryHaskellDepends = [ waybill-fixture-mid ];
  }) { };
  waybill-fixture-mid = callPackage ({ mkDerivation }: mkDerivation {
      pname = "waybill-fixture-mid";
      version = "0.5.0";
      sha256 = "091h1ifc1srv803rrkzc8mgvhpsnw6cn6r0mqqs44ss1shjaan6r";
  }) { };
  waybill-fixture-leaf = callPackage ({ mkDerivation }: mkDerivation {
      pname = "waybill-fixture-leaf";
      version = "0.9.0";
      sha256 = "091h1ifc1srv803rrkzc8mgvhpsnw6cn6r0mqqs44ss1shjaan6r";
  }) { };
"#;

fn seed_cache() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let rev = dir.path().join(REV);
    std::fs::create_dir_all(&rev).unwrap();
    std::fs::write(rev.join("hackage-packages.nix"), PACKAGES).unwrap();
    for s in ["9.4.x", "9.6.x", "9.8.x", "9.10.x", "9.12.x"] {
        std::fs::write(rev.join(format!("configuration-ghc-{s}.nix")), "self: super: { }\n").unwrap();
    }
    std::fs::write(rev.join("configuration-common.nix"), "{ pkgs, haskellLib }: self: super: { }\n").unwrap();
    dir
}

fn resolvable(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nix_haskell/resolvable").join(file)
}

fn cabal(deps: &str) -> String {
    format!(
        "cabal-version: 2.4\nname: waybill-fixture-app\nversion: 0.1.0.0\nlicense: BSD-3-Clause\n\nlibrary\n    exposed-modules: Fixture\n    build-depends: {deps}\n    default-language: Haskell2010\n"
    )
}

fn cabal2nix(version: &str, src: &str) -> String {
    format!(
        "{{ mkDerivation, base, lib, fetchgit, waybill-fixture-leaf }}:\nmkDerivation {{\n  pname = \"waybill-fixture-liba\";\n  version = {version};\n  {src}\n  libraryHaskellDepends = [ waybill-fixture-leaf ];\n  license = lib.licenses.bsd3;\n}}\n"
    )
}

/// The overlay file: `final: prev:` over the ghc96 set, binding `bindings`.
fn overlay(bindings: &str) -> String {
    format!(
        "final: prev: {{\n  haskell = prev.haskell // {{\n    packages = prev.haskell.packages // {{\n      ghc96 = prev.haskell.packages.ghc96.override {{\n        overrides = hfinal: hprev: {{\n{bindings}\n        }};\n      }};\n    }};\n  }};\n}}\n"
    )
}

/// A project: `resolvable`'s flake files, the `.cabal`, and `files`.
fn project(deps: &str, files: &[(&str, String)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for f in ["flake.lock", "flake.nix"] {
        std::fs::copy(resolvable(f), d.path().join(f)).unwrap();
    }
    std::fs::write(d.path().join("waybill-fixture-app.cabal"), cabal(deps)).unwrap();
    for (path, body) in files {
        let p = d.path().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
    d
}

struct Docs {
    cdx: Value,
    _out: tempfile::TempDir,
}

/// Scan `root` in three formats, assert parity, return CycloneDX.
fn scan(root: &Path, stub_nix: Option<&str>, extra: &[&str]) -> Docs {
    let cache = seed_cache();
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
        .env("WAYBILL_HACKAGE_URL", "http://127.0.0.1:9");
    let stub_dir = tempfile::tempdir().unwrap();
    if let Some(script) = stub_nix {
        let p = stub_dir.path().join("nix");
        std::fs::write(&p, script).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        cmd.env("PATH", format!("{}:/usr/bin:/bin", stub_dir.path().display()));
    }
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    common::parity::assert_parity(out.path());
    let cdx = serde_json::from_slice(&std::fs::read(f("waybill.cdx.json")).unwrap()).unwrap();
    Docs { cdx, _out: out }
}

fn component<'a>(cdx: &'a Value, name: &str) -> Option<&'a Value> {
    cdx["components"].as_array()?.iter().find(|c| c["name"] == name && c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:hackage/")))
}

fn prop(c: &Value, name: &str) -> Option<String> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str().map(str::to_string)
}

fn c169(c: &Value) -> Value {
    serde_json::from_str(&prop(c, C169).unwrap_or_else(|| panic!("no C169 on {c}"))).unwrap()
}

fn liba(d: &Docs) -> &Value {
    component(&d.cdx, "waybill-fixture-liba").expect("waybill-fixture-liba is a component")
}

fn sha256(c: &Value) -> Option<String> {
    c["hashes"].as_array()?.iter().find(|h| h["alg"] == "SHA-256")?["content"].as_str().map(str::to_string)
}

/// CONTROL: with no overlay, the package set's 1.2.3 is what is emitted.
fn control_without_overlay(d: &Docs) {
    assert_eq!(liba(d)["version"], "1.2.3", "CONTROL: the seeded set resolves liba");
    assert_eq!(c169(liba(d))["source"], "nixpkgs");
}

fn s1675_a_cabal2nix_file_reached_by_call_package_sets_the_version(base: &Docs) {
    control_without_overlay(base);
    let p = project(
        "waybill-fixture-liba",
        &[
            ("nix/overlay.nix", overlay("          waybill-fixture-liba = hfinal.callPackage ./deps/liba.nix { };")),
            ("nix/deps/liba.nix", cabal2nix("\"1.5.0\"", &format!("sha256 = \"{SHA_B32}\";"))),
        ],
    );
    let d = scan(p.path(), None, &[]);
    let c = liba(&d);
    assert_eq!(c["version"], "1.5.0");
    assert_eq!(c["purl"], "pkg:hackage/waybill-fixture-liba@1.5.0");
    let via = c169(c);
    assert_eq!(via["source"], "repository-overlay");
    assert_eq!(via["form"], "cabal2nix-file");
    assert_eq!(via["file"], "nix/deps/liba.nix");
    assert_eq!(via["src"], "hackage");
    assert_eq!(via["superseded"], "1.2.3");
    assert!(via.get("confidence").is_none(), "outcome A writes no static-read marker");
    assert_eq!(sha256(c).as_deref(), Some(SHA_HEX), "a Hackage tarball's hash is the pin's");
    assert!(prop(c, "waybill:nixpkgs-version-disagreement").is_none());
    // The walk follows the overlay's dependency list, not the replaced one.
    assert!(component(&d.cdx, "waybill-fixture-leaf").is_some(), "leaf: the overlay's relation");
    assert!(component(&d.cdx, "waybill-fixture-mid").is_none(), "mid: only the replaced version's relation");
}

#[test]
fn s1675_packages_from_directory_with_a_git_source_gets_vcs_url_and_no_hash() {
    let p = project(
        "waybill-fixture-liba",
        &[
            ("nix/overlay.nix", overlay("          ").replace(
                "overrides = hfinal: hprev: {\n          \n        };",
                "overrides = final.lib.composeExtensions (old.overrides or (_: _: { })) (hlib.packagesFromDirectory { directory = ./deps; });",
            )),
            (
                "nix/deps/waybill-fixture-liba.nix",
                cabal2nix("\"1.5.0\"", &format!("src = fetchgit {{ url = \"https://example.invalid/liba\"; rev = \"{GIT_REV}\"; sha256 = \"{SHA_B32}\"; }};")),
            ),
        ],
    );
    let d = scan(p.path(), None, &[]);
    let c = liba(&d);
    assert_eq!(c["version"], "1.5.0");
    assert_eq!(
        c["purl"].as_str().unwrap(),
        format!("pkg:hackage/waybill-fixture-liba@1.5.0?vcs_url=git+https://example.invalid/liba%40{GIT_REV}")
    );
    let via = c169(c);
    assert_eq!((via["form"].as_str(), via["src"].as_str()), (Some("packages-from-directory"), Some("git")));
    assert_eq!(sha256(c), None, "a git checkout's sha256 is not the release's");
    let refs = c["externalReferences"].as_array().cloned().unwrap_or_default();
    assert!(
        refs.iter().any(|r| r["type"] == "vcs" && r["url"] == format!("git+https://example.invalid/liba@{GIT_REV}")),
        "{refs:?}"
    );
}

#[test]
fn s1675_call_hackage_pins_the_version_without_a_hash_and_keeps_the_sets_relations() {
    let p = project(
        "waybill-fixture-liba",
        &[("nix/overlay.nix", overlay("          waybill-fixture-liba = hprev.callHackage \"waybill-fixture-liba\" \"1.5.0\" { };"))],
    );
    let d = scan(p.path(), None, &[]);
    let c = liba(&d);
    assert_eq!(c["version"], "1.5.0");
    assert_eq!(c169(c)["form"], "call-hackage");
    assert_eq!(sha256(c), None, "callHackage names no hash, and never the set's");
    assert!(component(&d.cdx, "waybill-fixture-mid").is_some(), "an inline pin names no relations");
}

#[test]
fn s1675_call_hackage_direct_pins_version_and_hash() {
    let p = project(
        "waybill-fixture-liba",
        &[(
            "nix/overlay.nix",
            overlay(&format!(
                "          waybill-fixture-liba = hfinal.callHackageDirect {{ pkg = \"waybill-fixture-liba\"; ver = \"1.5.0\"; sha256 = \"{SHA_B32}\"; }} {{ }};"
            )),
        )],
    );
    let d = scan(p.path(), None, &[]);
    let c = liba(&d);
    assert_eq!(c["version"], "1.5.0");
    assert_eq!(c169(c)["form"], "call-hackage-direct");
    assert_eq!(sha256(c).as_deref(), Some(SHA_HEX));
}

#[test]
fn s1675_a_pin_at_the_package_set_version_records_provenance_only() {
    let p = project(
        "waybill-fixture-liba",
        &[("nix/overlay.nix", overlay("          waybill-fixture-liba = hprev.callHackage \"waybill-fixture-liba\" \"1.2.3\" { };"))],
    );
    let d = scan(p.path(), None, &[]);
    let via = c169(liba(&d));
    assert_eq!(via["source"], "repository-overlay");
    assert!(via.get("superseded").is_none(), "{via}");
}

/// T015a — an overlay pin outranks `--nix-eval`. The stub passes the
/// pre-flight and evaluates liba at 1.3.0; the pin is 1.5.0. This is the
/// test mutation M5 (pins applied before evaluation) must fail.
#[test]
fn s1675_an_overlay_pin_outranks_an_evaluated_version() {
    let stub = "#!/bin/sh\n\
        if [ \"$1\" = config ]; then echo 'allow-import-from-derivation = false'; exit 0; fi\n\
        if [ \"$1\" = eval ]; then\n\
          case \"$*\" in *--raw*) echo x86_64-linux; exit 0;; esac\n\
          echo '{\"waybill-fixture-liba\":\"1.3.0\"}'; exit 0\n\
        fi\n\
        exit 1\n";
    let p = project(
        "waybill-fixture-liba",
        &[("nix/overlay.nix", overlay("          waybill-fixture-liba = hprev.callHackage \"waybill-fixture-liba\" \"1.5.0\" { };"))],
    );
    // CONTROL: without the overlay, evaluation's 1.3.0 is what is emitted.
    let bare = project("waybill-fixture-liba", &[]);
    assert_eq!(liba(&scan(bare.path(), Some(stub), &["--nix-eval"]))["version"], "1.3.0", "CONTROL: the stub's evaluation applies");
    let d = scan(p.path(), Some(stub), &["--nix-eval"]);
    let c = liba(&d);
    assert_eq!(c["version"], "1.5.0");
    assert_eq!(c169(c)["superseded"], "1.3.0", "the evaluated version is the one superseded");
    assert!(prop(c, "waybill:nix-eval-superseded-version").is_none(), "no C177 naming a version the component lacks");
}

/// T015b — a local freeze pin outranks an overlay pin (FR-010).
#[test]
fn s1675_a_local_pin_outranks_an_overlay_pin() {
    let p = project(
        "waybill-fixture-liba",
        &[
            ("cabal.project.freeze", "constraints: any.waybill-fixture-liba ==1.1.0\n".to_string()),
            ("nix/overlay.nix", overlay("          waybill-fixture-liba = hprev.callHackage \"waybill-fixture-liba\" \"1.5.0\" { };")),
        ],
    );
    let d = scan(p.path(), None, &[]);
    let c = liba(&d);
    assert_eq!(c["version"], "1.1.0");
    assert!(!prop(c, C169).unwrap_or_default().contains("repository-overlay"));
}

/// T015c — a package only the overlay carries gets its version.
#[test]
fn s1675_a_package_only_the_overlay_carries_gets_its_version() {
    let p = project(
        "waybill-fixture-liba, waybill-fixture-overlayonly",
        &[("nix/overlay.nix", overlay("          waybill-fixture-overlayonly = hprev.callHackage \"waybill-fixture-overlayonly\" \"0.1.0\" { };"))],
    );
    let d = scan(p.path(), None, &[]);
    let c = component(&d.cdx, "waybill-fixture-overlayonly").unwrap();
    assert_eq!(c["version"], "0.1.0");
    let via = c169(c);
    assert_eq!(via["source"], "repository-overlay");
    assert!(via.get("superseded").is_none());
    assert!(prop(c, "waybill:unresolved-reason").is_none());
    assert!(prop(c, "waybill:haskell-version-unresolved-reason").is_none());
}

// ---------------------------------------------------------------- US3

#[test]
fn s1675_a_non_literal_version_is_disclosed_not_used() {
    let p = project(
        "waybill-fixture-liba",
        &[
            ("nix/overlay.nix", overlay("          waybill-fixture-liba = hfinal.callPackage ./deps/liba.nix { };")),
            ("nix/deps/liba.nix", cabal2nix("\"1.${minor}.0\"", "")),
        ],
    );
    let d = scan(p.path(), None, &[]);
    let c = liba(&d);
    assert_eq!(c["version"], "1.2.3");
    let via = c169(c);
    assert_eq!(via["source"], "nixpkgs");
    assert_eq!(via["overlay-unread"], serde_json::json!({"reason": "non-literal-version", "files": ["nix/deps/liba.nix"]}));
}

#[test]
fn s1675_several_pins_are_disclosed_not_used() {
    let p = project(
        "waybill-fixture-liba",
        &[
            ("nix/a.nix", overlay("          waybill-fixture-liba = hprev.callHackage \"waybill-fixture-liba\" \"1.5.0\" { };")),
            ("nix/b.nix", overlay("          waybill-fixture-liba = hprev.callHackage \"waybill-fixture-liba\" \"1.6.0\" { };")),
        ],
    );
    let d = scan(p.path(), None, &[]);
    let c = liba(&d);
    assert_eq!(c["version"], "1.2.3");
    assert_eq!(c169(c)["overlay-unread"], serde_json::json!({"reason": "several-pins", "files": ["nix/a.nix", "nix/b.nix"]}));
}

/// #1779 — a shared overlay and the project's own overlay pin the same
/// version: that version is built, and the document says so, naming both.
fn i1779_pins_that_agree_set_the_version(base: &Docs) {
    control_without_overlay(base);
    let p = project(
        "waybill-fixture-liba",
        &[
            ("nix/a.nix", overlay("          waybill-fixture-liba = hprev.callHackage \"waybill-fixture-liba\" \"1.5.0\" { };")),
            ("nix/b.nix", overlay("          waybill-fixture-liba = hfinal.callPackage ./deps/liba.nix { };")),
            ("nix/deps/liba.nix", cabal2nix("\"1.5.0\"", &format!("sha256 = \"{SHA_B32}\";"))),
        ],
    );
    let d = scan(p.path(), None, &[]);
    let c = liba(&d);
    assert_eq!(c["purl"], "pkg:hackage/waybill-fixture-liba@1.5.0");
    let via = c169(c);
    assert_eq!(via["source"], "repository-overlay");
    assert_eq!(via["form"], "cabal2nix-file");
    assert_eq!(via["file"], "nix/deps/liba.nix");
    assert_eq!(via["agreeing-pins"], serde_json::json!(["nix/a.nix"]));
    assert_eq!(via["superseded"], "1.2.3");
    assert!(via.get("overlay-unread").is_none());
    assert_eq!(sha256(c).as_deref(), Some(SHA_HEX), "the inline pin names no hash, so the file's stands");
    assert!(component(&d.cdx, "waybill-fixture-leaf").is_some(), "the walk follows the file's relations");
}

/// #1780 — a project vendoring one version per compiler selects it with a
/// rebind; the document carries the vendored version and names its file.
fn i1780_a_rebind_to_a_vendored_version_sets_it(base: &Docs) {
    control_without_overlay(base);
    let p = project(
        "waybill-fixture-liba",
        &[
            ("nix/overlay.nix", overlay("          ").replace(
                "overrides = hfinal: hprev: {\n          \n        };",
                "overrides = final.lib.composeManyExtensions [ (hlib.packagesFromDirectory { directory = ./deps; }) (hfinal: hprev: { waybill-fixture-liba = hfinal.waybill-fixture-liba_1_5_0; }) ];",
            )),
            ("nix/deps/waybill-fixture-liba_1_5_0.nix", cabal2nix("\"1.5.0\"", &format!("sha256 = \"{SHA_B32}\";"))),
        ],
    );
    let d = scan(p.path(), None, &[]);
    let c = liba(&d);
    assert_eq!(c["purl"], "pkg:hackage/waybill-fixture-liba@1.5.0");
    let via = c169(c);
    assert_eq!(via["source"], "repository-overlay");
    assert_eq!(via["form"], "packages-from-directory");
    assert_eq!(via["file"], "nix/deps/waybill-fixture-liba_1_5_0.nix");
    assert_eq!(via["rebound-from"], "waybill-fixture-liba_1_5_0");
    assert_eq!(via["superseded"], "1.2.3");
    assert_eq!(sha256(c).as_deref(), Some(SHA_HEX));
    assert!(component(&d.cdx, "waybill-fixture-leaf").is_some(), "the walk follows the vendored file's relations");
}

/// The document with the two fields that legitimately differ between runs
/// removed.
fn canonical(v: &Value) -> String {
    let mut m = v.clone();
    if let Some(o) = m.as_object_mut() {
        o.remove("serialNumber");
        if let Some(md) = o.get_mut("metadata").and_then(|m| m.as_object_mut()) {
            md.remove("timestamp");
        }
    }
    serde_json::to_string(&m).unwrap()
}

fn s1675_an_unreferenced_file_and_a_pin_outside_an_overlay_change_nothing(base: &Docs) {
    let want = canonical(&base.cdx);
    let unreferenced = project("waybill-fixture-liba", &[("nix/deps/liba.nix", cabal2nix("\"1.5.0\"", ""))]);
    let outside = project(
        "waybill-fixture-liba",
        &[("nix/shell.nix", "let x = pkgs.haskellPackages.callHackage \"waybill-fixture-liba\" \"1.5.0\" { }; in x\n".to_string())],
    );
    for p in [&unreferenced, &outside] {
        assert_eq!(canonical(&scan(p.path(), None, &[]).cdx), want);
    }
}

/// Spec 2022: the checks above that read the project without an overlay,
/// each formerly its own test scanning it, run against one scan; a failure
/// names every check that failed.
#[test]
fn the_project_without_an_overlay_passes_every_check() {
    let p = project("waybill-fixture-liba", &[]);
    let base = scan(p.path(), None, &[]);
    crate::common::checks::run(
        &base,
        &[
            ("s1675_a_cabal2nix_file_reached_by_call_package_sets_the_version", s1675_a_cabal2nix_file_reached_by_call_package_sets_the_version),
            ("i1779_pins_that_agree_set_the_version", i1779_pins_that_agree_set_the_version),
            ("i1780_a_rebind_to_a_vendored_version_sets_it", i1780_a_rebind_to_a_vendored_version_sets_it),
            ("s1675_an_unreferenced_file_and_a_pin_outside_an_overlay_change_nothing", s1675_an_unreferenced_file_and_a_pin_outside_an_overlay_change_nothing),
        ],
    );
}
