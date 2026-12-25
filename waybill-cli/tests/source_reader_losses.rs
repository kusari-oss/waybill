//! Spec 2007: a reader that skips part of an input says so (#2156), for the
//! source and lock readers. Trees built in code, as `measurements/probe.py`
//! builds them. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::io::Write;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// Bytes no `read_to_string` accepts.
const BAD: &[u8] = b"waybill-fixture\n\xff\xfe\n";

fn put(root: &Path, rel: &str, data: impl AsRef<[u8]>) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn copy(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dst = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            std::fs::create_dir_all(&dst).unwrap();
            copy(&e.path(), &dst);
        } else {
            std::fs::copy(e.path(), dst).unwrap();
        }
    }
}

/// An `--offline` CycloneDX scan of `root`, with a fresh `HOME`.
fn scan(root: &Path) -> Value {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", d.path())
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.path().join("empty"))
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", out.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan {} failed: {}", root.display(), String::from_utf8_lossy(&o.stderr));
    serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap()
}

fn prop(cdx: &Value, name: &str) -> Option<String> {
    cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str().map(str::to_string)
}

/// The C255 entries, as (cataloger, reason, file).
fn c255(cdx: &Value) -> Vec<(String, String, String)> {
    let Some(raw) = prop(cdx, "waybill:cataloger-failures") else { return Vec::new() };
    let v: Vec<Value> = serde_json::from_str(&raw).unwrap();
    let s = |f: &Value, k: &str| f[k].as_str().unwrap_or_default().to_string();
    v.iter().map(|f| (s(f, "cataloger"), s(f, "reason"), s(f, "file"))).collect()
}

/// The C341 items, as (reason, declaration, file).
fn c341(cdx: &Value) -> Vec<(String, String, String)> {
    let Some(raw) = prop(cdx, "waybill:unnamed-declarations") else { return Vec::new() };
    let v: Vec<Value> = serde_json::from_str(&raw).unwrap();
    let s = |f: &Value, k: &str| f[k].as_str().unwrap_or_default().to_string();
    let mut out: Vec<_> = v.iter().map(|f| (s(f, "reason"), s(f, "declaration"), s(f, "file"))).collect();
    out.sort();
    out
}

fn c104(cdx: &Value) -> String {
    prop(cdx, "waybill:graph-completeness").unwrap()
}

/// A tree built by `build`, scanned once.
fn scanned(build: impl FnOnce(&Path)) -> Value {
    let t = tempfile::tempdir().unwrap();
    build(t.path());
    scan(t.path())
}

/// The document records exactly `want` in C255 and is not `complete`.
fn assert_lost(cdx: &Value, want: &[(&str, &str, &str)]) {
    let got = c255(cdx);
    let want: Vec<(String, String, String)> =
        want.iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect();
    assert_eq!(got, want);
    assert_ne!(c104(cdx), "complete");
}

/// The document records exactly `want` in C341 and is not `complete`.
fn assert_unnamed(cdx: &Value, want: &[(&str, &str, &str)]) {
    let mut want: Vec<(String, String, String)> =
        want.iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect();
    want.sort();
    assert_eq!(c341(cdx), want);
    assert_ne!(c104(cdx), "complete");
}

fn pex(reqs: &[(&str, &str)]) -> String {
    let reqs: Vec<Value> = reqs
        .iter()
        .map(|(n, v)| {
            serde_json::json!({"project_name": n, "version": v, "requires_dists": [], "artifacts": [
                {"algorithm": "sha256", "hash": "d".repeat(64), "url": "https://files.pythonhosted.org/x.whl"}]})
        })
        .collect();
    serde_json::json!({"pex_version": "2.10.0", "requirements": ["waybill-fixture-core==1.0.0"],
        "locked_resolves": [{"locked_requirements": reqs}]})
    .to_string()
}

const PANTS_TOML: &str = "[GLOBAL]\npants_version = \"2.31.0\"\n\n[python]\nenable_resolves = true\n";
const LOCK: &str = "3rdparty/python/default.lock";

fn jvm_lock(version: &str, deps: &str, meta_version: u32) -> String {
    format!(
        "# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---\n# {{\n#   \"version\": {meta_version},\n#   \"generated_with_requirements\": [\"dev.waybill.fixture:core:1.0.0\"]\n# }}\n# --- END PANTS LOCKFILE METADATA ---\n\n[[entries]]\ndirectDependencies = []\ndependencies = {deps}\nfile_name = \"core-1.0.0.jar\"\n\n[entries.coord]\ngroup = \"dev.waybill.fixture\"\nartifact = \"core\"\nversion = \"{version}\"\n\n[entries.file_digest]\nfingerprint = \"{}1\"\nserialized_bytes_length = 12345\n",
        "0".repeat(63)
    )
}
const JVM_LOCK: &str = "3rdparty/jvm/default.lock";

// ---------------------------------------------------------------------------
// pants (pex)
// ---------------------------------------------------------------------------

/// F, E, N, U and D2 for the pex reader.
#[test]
fn the_pex_reader_names_what_it_did_not_read() {
    let lock = |reqs: &'static [(&'static str, &'static str)]| {
        move |t: &Path| {
            put(t, "pants.toml", PANTS_TOML);
            put(t, LOCK, pex(reqs));
        }
    };
    assert_lost(&scanned(lock(&[("waybill-fixture-core", "1.0.0"), ("  ", "1.0.0")])), &[("pants", "unreadable-entry", LOCK)]);
    assert_lost(&scanned(lock(&[("waybill-fixture-core", "1.0.0"), ("waybill-fixture-a", "")])), &[("pants", "unreadable-entry", LOCK)]);
    assert_unnamed(
        &scanned(lock(&[("waybill-fixture-core", "1.0.0"), ("waybill-fixture-a", "1.0.0%ff")])),
        &[("name-not-a-purl", "waybill-fixture-a 1.0.0%ff", LOCK)],
    );
    assert_unnamed(
        &scanned(|t| {
            put(t, "pants.toml", format!("{PANTS_TOML}\n[python.resolves.waybill-fixture-r]\npath = \"build-support/r.lock\"\n"));
            put(t, "build-support/r.lock", pex(&[("waybill-fixture-core", "1.0.0")]));
        }),
        &[("form-not-read", "waybill-fixture-r = { path = \"build-support/r.lock\" }", "pants.toml")],
    );
    assert_lost(
        &scanned(|t| put(t, "pants.toml", format!("{PANTS_TOML}\n[python.resolves]\nghost = \"3rdparty/python/ghost.lock\"\n"))),
        &[("pants", "unreadable-entry", "3rdparty/python/ghost.lock")],
    );
}

/// D3: a pants lockfile neither Pex nor uv is pants's, not pip's.
#[test]
fn a_pants_lockfile_that_does_not_parse_is_named_by_pants() {
    assert_lost(
        &scanned(|t| copy(&fixture("pants_pex/corrupt_lockfile"), t)),
        &[("pants", "unreadable-entry", LOCK)],
    );
    // An empty lockfile: pip's parser reads it as TOML of no version and
    // records nothing, so the record is pants's own.
    assert_lost(
        &scanned(|t| {
            put(t, "pants.toml", PANTS_TOML);
            put(t, LOCK, "");
        }),
        &[("pants", "unreadable-entry", LOCK)],
    );
}

/// D3: what pip's uv parser records about a pants lockfile is pants's, also
/// when the parse succeeds and only an entry is lost.
#[test]
fn a_pants_lockfile_read_as_uv_names_pants_for_its_lost_entry() {
    let uv = "version = 1\nrequires-python = \">=3.9\"\n\n[[package]]\nname = \"waybill-fixture-core\"\nversion = \"1.0.0\"\nsource = { registry = \"https://pypi.org/simple\" }\n\n[[package]]\nversion = \"1.0.0\"\nsource = { registry = \"https://pypi.org/simple\" }\n";
    assert_lost(
        &scanned(|t| {
            put(t, "pants.toml", PANTS_TOML);
            put(t, LOCK, uv);
        }),
        &[("pants", "unreadable-entry", LOCK)],
    );
}

/// FR-006: a broken `pants.toml` is named by the readers that found inputs
/// of their own, and by no other.
#[test]
fn a_broken_pants_toml_is_named_by_readers_with_inputs() {
    assert_lost(
        &scanned(|t| copy(&fixture("pants_pex/malformed_pants_toml"), t)),
        &[("pants", "unreadable-entry", "pants.toml")],
    );
    let both = scanned(|t| {
        put(t, "pants.toml", "not = valid = toml =\n");
        put(t, LOCK, pex(&[("waybill-fixture-core", "1.0.0")]));
        put(t, JVM_LOCK, jvm_lock("1.0.0", "[]", 1));
    });
    let mut readers: Vec<String> = c255(&both).into_iter().filter(|(_, _, f)| f == "pants.toml").map(|(c, _, _)| c).collect();
    readers.sort();
    assert_eq!(readers, ["pants", "pants_jvm"]);
    let jvm_only = scanned(|t| {
        put(t, "pants.toml", "not = valid = toml =\n");
        put(t, JVM_LOCK, jvm_lock("1.0.0", "[]", 1));
    });
    assert_lost(&jvm_only, &[("pants_jvm", "unreadable-entry", "pants.toml")]);
}

// ---------------------------------------------------------------------------
// pants (jvm, go, shell)
// ---------------------------------------------------------------------------

/// F, E, N, V and D2 for the coursier reader.
#[test]
fn the_jvm_reader_names_what_it_did_not_read() {
    let lock = |text: String| move |t: &Path| put(t, JVM_LOCK, &text);
    assert_lost(&scanned(lock(jvm_lock("", "[]", 1))), &[("pants_jvm", "unreadable-entry", JVM_LOCK)]);
    assert_lost(
        &scanned(lock(jvm_lock("1.0.0", "[\"dev.waybill.fixture:waybill-fixture-core\"]", 1))),
        &[("pants_jvm", "unreadable-entry", JVM_LOCK)],
    );
    assert_unnamed(
        &scanned(lock(jvm_lock("1.0.0%ff", "[]", 1))),
        &[("name-not-a-purl", "dev.waybill.fixture:core:1.0.0%ff", JVM_LOCK)],
    );
    assert_lost(&scanned(lock(jvm_lock("1.0.0", "[]", 2))), &[("pants_jvm", "unsupported-lockfile-version", JVM_LOCK)]);
    assert_lost(&scanned(|t| copy(&fixture("pants_coursier_jvm/corrupt_lockfile"), t)), &[("pants_jvm", "unreadable-entry", JVM_LOCK)]);
    assert_lost(
        &scanned(|t| {
            put(t, "pants.toml", "[jvm.resolves]\nghost = \"3rdparty/jvm/ghost.lock\"\n");
            put(t, JVM_LOCK, jvm_lock("1.0.0", "[]", 1));
        }),
        &[("pants_jvm", "unreadable-entry", "3rdparty/jvm/ghost.lock")],
    );
}

/// N for the go reader's toolchain pin; FR-006 for its `pants.toml`.
#[test]
fn the_go_reader_names_its_toolchain_pin() {
    assert_unnamed(
        &scanned(|t| {
            put(t, "pants.toml", "[golang]\nexpected_version = \"1.21%ff\"\n");
            put(t, "BUILD", "go_mod(name=\"mod\")\n");
        }),
        &[("name-not-a-purl", "go 1.21%ff", "pants.toml")],
    );
    assert_lost(
        &scanned(|t| {
            put(t, "pants.toml", "not = valid = toml =\n");
            put(t, "BUILD", "go_binary(name=\"bin\")\n");
            put(t, "cargo/BUILD", "cargo_binary(name=\"not-go\")\n");
        }),
        &[("pants_go", "unreadable-entry", "pants.toml")],
    );
}

/// F, E, N, U and D2 for the shell reader.
#[test]
fn the_shell_reader_names_what_it_did_not_read() {
    assert_lost(&scanned(|t| copy(&fixture("pants_shell/malformed_build_partial"), t)), &[("pants_shell", "unreadable-entry", "scripts/BUILD")]);
    assert_unnamed(
        &scanned(|t| {
            put(t, "scripts/BUILD", "shell_source(name=\"a\", source=SRC)\nshell_source(name=\"b\", source=\"waybill-fixture-b.sh\")\n");
            put(t, "scripts/waybill-fixture-b.sh", "#!/bin/sh\n");
        }),
        &[("form-not-read", "name=\"a\", source=SRC", "scripts/BUILD")],
    );
    assert_lost(
        &scanned(|t| copy(&fixture("pants_shell/missing_source_file"), t)),
        &[("pants_shell", "unreadable-entry", "scripts/waybill-fixture-nonexistent.sh")],
    );
    assert_unnamed(
        &scanned(|t| {
            put(t, "pants.toml", "[shellcheck]\nversion = \"v0.9.0%ff\"\n");
            put(t, "scripts/BUILD", "shell_source(name=\"a\", source=\"waybill-fixture-a.sh\")\n");
            put(t, "scripts/waybill-fixture-a.sh", "#!/bin/sh\n");
        }),
        &[("name-not-a-purl", "shellcheck v0.9.0%ff", "pants.toml")],
    );
    assert_lost(
        &scanned(|t| {
            put(t, "scripts/BUILD", "shell_sources(name=\"s\", sources=[\"waybill-fixture-[.sh\", \"*.sh\"])\n");
            put(t, "scripts/waybill-fixture-a.sh", "#!/bin/sh\n");
        }),
        &[("pants_shell", "unreadable-entry", "scripts/BUILD")],
    );
    assert_unnamed(
        &scanned(|t| {
            put(t, "scripts/BUILD", "shell_sources(name=\"s\", sources=[\"*.sh\"])\n");
            put(t, "scripts/waybill-fixture-%ff.sh", "#!/bin/sh\n");
        }),
        &[("name-not-a-purl", "waybill-fixture-%ff.sh", "scripts/waybill-fixture-%ff.sh")],
    );
}

// ---------------------------------------------------------------------------
// bazel, elixir, erlang, haskell
// ---------------------------------------------------------------------------

#[test]
fn bazel_elixir_and_erlang_name_what_they_did_not_read() {
    assert_lost(&scanned(|t| put(t, "MODULE.bazel", BAD)), &[("bazel", "unreadable-entry", "MODULE.bazel")]);
    assert_lost(&scanned(|t| put(t, "WORKSPACE.bazel", BAD)), &[("bazel", "unreadable-entry", "WORKSPACE.bazel")]);
    let mix = |lock: &'static [u8]| {
        move |t: &Path| {
            copy(&fixture("declared_ranges/mix-lock"), t);
            put(t, "mix.lock", lock);
        }
    };
    assert_lost(&scanned(mix(BAD)), &[("elixir", "unreadable-entry", "mix.lock")]);
    assert_lost(&scanned(mix(b"not a mix lock\n")), &[("elixir", "unreadable-entry", "mix.lock")]);
    assert_unnamed(
        &scanned(|t| {
            copy(&fixture("declared_ranges/mix-lock"), t);
            let h = "1".repeat(64);
            put(t, "mix.lock", format!("%{{\n  \"\": {{:hex, :waybill_fixture_lib, \"1.4.2\", \"{h}\", [:mix], [], \"hexpm\", \"{h}\"}}\n}}\n"));
        }),
        &[("name-not-a-purl", "", "mix.lock")],
    );
    assert_unnamed(
        &scanned(|t| {
            put(t, "mix.exs", "defmodule WaybillFixture.MixProject do\n  use Mix.Project\n  def project do\n    [app: :waybill_fixture_app, version: \"1.0.0\", deps: deps()]\n  end\n  defp deps do\n    [{:waybill_fixture_dep, git: \"https://example.invalid/waybill-fixture-dep%ff.git\"}]\n  end\nend\n")
        }),
        &[("name-not-a-purl", "waybill_fixture_dep", "mix.exs")],
    );
    assert_lost(&scanned(|t| put(t, "mix.exs", BAD)), &[("elixir", "unreadable-entry", "mix.exs")]);
    let rebar = |lock: &'static str| {
        move |t: &Path| {
            copy(&fixture("scope_propagation/rebar"), t);
            put(t, "rebar.lock", lock);
        }
    };
    assert_lost(&scanned(rebar("this is not a rebar lock\n")), &[("erlang", "unreadable-entry", "rebar.lock")]);
    assert_unnamed(
        &scanned(rebar("{\"1.2.0\",\n[\n  {<<\"waybill_fixture_dep\">>,{pkg,<<\"waybill_fixture_dep\">>,<<\"1.0.0%ff\">>},0}\n]}.\n")),
        &[("name-not-a-purl", "waybill_fixture_dep", "rebar.lock")],
    );
    assert_lost(&scanned(|t| put(t, "rebar.config", BAD)), &[("erlang", "unreadable-entry", "rebar.config")]);
}

/// F, E, K and U for the haskell reader.
#[test]
fn the_haskell_reader_names_what_it_did_not_read() {
    let cabal = std::fs::read_to_string(fixture("dependency_claims/flat-cabal-freeze/waybill-fixture-app.cabal")).unwrap();
    let stack_lock = std::fs::read_to_string(fixture("dependency_claims/flat-stack-lock/stack.yaml.lock")).unwrap();
    assert_lost(
        &scanned(|t| {
            put(t, "waybill-fixture-app.cabal", &cabal);
            put(t, "cabal.project.freeze", "index-state: hackage.haskell.org 2024-01-01T00:00:00Z\n");
        }),
        &[("haskell", "unreadable-entry", "cabal.project.freeze")],
    );
    let stack = |lock: String| {
        move |t: &Path| {
            copy(&fixture("dependency_claims/flat-stack-lock"), t);
            put(t, "stack.yaml.lock", &lock);
        }
    };
    assert_lost(&scanned(stack("packages: []\n".to_string())), &[("haskell", "unreadable-entry", "stack.yaml.lock")]);
    assert_lost(
        &scanned(stack(stack_lock.replace("original:\n      hackage: waybill-fixture-dep-1.0.0", "original:\n      hackage: waybillfixturedep"))),
        &[("haskell", "unreadable-entry", "stack.yaml.lock")],
    );
    assert_unnamed(
        &scanned(stack(format!(
            "{stack_lock}  - completed:\n      name: waybill-fixture-gitdep\n    original:\n      git: https://user:secret@example.invalid/waybill-fixture-gitdep.git\n      commit: {}\n",
            "0".repeat(40)
        ))),
        &[("form-not-read", "https://example.invalid/waybill-fixture-gitdep.git", "stack.yaml.lock")],
    );
    assert_lost(
        &scanned(|t| {
            put(t, "waybill-fixture-a.cabal", &cabal);
            put(t, "waybill-fixture-b.cabal", cabal.replace("waybill-fixture-app", "waybill-fixture-b"));
        }),
        &[("haskell", "lockfile-not-read", "waybill-fixture-b.cabal")],
    );
    assert_lost(&scanned(|t| put(t, "waybill-fixture-app.cabal", BAD)), &[("haskell", "unreadable-entry", "waybill-fixture-app.cabal")]);
}

// ---------------------------------------------------------------------------
// kotlin, scala, swift, vcpkg
// ---------------------------------------------------------------------------

#[test]
fn kotlin_scala_swift_and_vcpkg_name_what_they_did_not_read() {
    assert_unnamed(
        &scanned(|t| {
            put(t, "build.gradle.kts", "plugins { java }\ndependencies {\n    implementation(\"org.waybill.fixture:waybill-fixture-lib\")\n    implementation(libs.waybill.fixture.other)\n    implementation(\"org.waybill.fixture:waybill-fixture-ok:1.0.0\")\n}\n")
        }),
        &[
            ("form-not-read", "libs.waybill.fixture.other", "build.gradle.kts"),
            ("form-not-read", "org.waybill.fixture:waybill-fixture-lib", "build.gradle.kts"),
        ],
    );
    assert_lost(&scanned(|t| put(t, "build.gradle.kts", BAD)), &[("kotlin_dsl", "unreadable-entry", "build.gradle.kts")]);
    let sbt = std::fs::read_to_string(fixture("declared_ranges/sbt/build.sbt")).unwrap();
    assert_lost(
        &scanned(|t| {
            put(t, "build.sbt", &sbt);
            put(t, "build.sbt.lock", "{ \"lockVersion\": 1, \"modules\": [ ");
        }),
        &[("scala", "unreadable-entry", "build.sbt.lock")],
    );
    let gate = scanned(|t| {
        put(t, "build.sbt", &sbt);
        put(t, "build.sbt.lock", "{\"unrelated\":\"json\"}");
    });
    assert!(c255(&gate).is_empty(), "spec 1654: a JSON file of another shape is not an sbt lock");
    assert_lost(&scanned(|t| put(t, "build.sbt", BAD)), &[("scala", "unreadable-entry", "build.sbt")]);
    assert_lost(
        &scanned(|t| put(t, "build.sbt", "organization := \"waybill%ff\"\nname := \"waybill-fixture-app\"\nversion := \"1.0.0\"\n")),
        &[("scala", "unreadable-entry", "build.sbt")],
    );
    let pin = serde_json::json!({"identity": "waybill-fixture-dep", "kind": "remoteSourceControl",
        "location": "https://github.com/waybill-fixture/waybill-fixture-dep.git", "state": {"revision": "0".repeat(40), "version": "1.0.0"}});
    let swift = |resolved: String| {
        move |t: &Path| {
            copy(&fixture("dependency_claims/flat-package-resolved"), t);
            put(t, "Package.resolved", &resolved);
        }
    };
    let mut bad_rev = pin.clone();
    bad_rev["state"]["revision"] = "not-a-sha".into();
    assert_lost(&scanned(swift(serde_json::json!({"pins": [bad_rev], "version": 2}).to_string())), &[("swift", "unreadable-entry", "Package.resolved")]);
    let mut bad_loc = pin.clone();
    bad_loc["location"] = "https://example.invalid/waybill-fixture-dep".into();
    assert_unnamed(
        &scanned(swift(serde_json::json!({"pins": [bad_loc], "version": 2}).to_string())),
        &[("name-not-a-purl", "https://example.invalid/waybill-fixture-dep", "Package.resolved")],
    );
    assert_lost(&scanned(swift("{ \"pins\": [ ".to_string())), &[("swift", "unreadable-entry", "Package.resolved")]);
    assert_lost(&scanned(swift("{\"version\":4,\"pins\":[]}".to_string())), &[("swift", "unsupported-lockfile-version", "Package.resolved")]);
    assert_lost(
        &scanned(|t| {
            put(t, "vcpkg.json", "{\"name\":\"waybill-fixture-app\",\"version\":\"1.0.0\",\"dependencies\":[\"waybill-fixture-port\"],\"vcpkg-configuration\":{\"overlay-ports\":[\"./overlays/waybill-fixture-port\"]}}");
            put(t, "overlays/waybill-fixture-port/vcpkg.json", "{ \"name\": \"waybill-fixture-port\", ");
        }),
        &[("vcpkg", "unreadable-entry", "overlays/waybill-fixture-port/vcpkg.json")],
    );
    assert_lost(&scanned(|t| put(t, "vcpkg.json", "{ \"name\": ")), &[("vcpkg", "unreadable-entry", "vcpkg.json")]);
    // An overlay port under `ports/` is not also read as a project, so only
    // the overlay reader names it.
    assert_lost(
        &scanned(|t| {
            put(t, "vcpkg.json", "{\"name\":\"waybill-fixture-app\",\"version\":\"1.0.0\",\"dependencies\":[\"waybill-fixture-port\"],\"vcpkg-configuration\":{\"overlay-ports\":[\"./ports/waybill-fixture-port\"]}}");
            put(t, "ports/waybill-fixture-port/vcpkg.json", "{ \"name\": \"waybill-fixture-port\", ");
        }),
        &[("vcpkg", "unreadable-entry", "ports/waybill-fixture-port/vcpkg.json")],
    );
}

// ---------------------------------------------------------------------------
// helm, maven: limits
// ---------------------------------------------------------------------------

/// `n` charts, each the only subchart of the one above.
fn nested_charts(t: &Path, n: usize) -> String {
    put(t, "Chart.yaml", "apiVersion: v2\nname: waybill-fixture-root\nversion: 1.0.0\n");
    let mut p = String::new();
    for i in 1..=n {
        p.push_str(&format!("charts/waybill-fixture-c{i}/"));
        put(t, &format!("{p}Chart.yaml"), format!("apiVersion: v2\nname: waybill-fixture-c{i}\nversion: 1.0.0\n"));
    }
    p
}

/// L, D7: the chart at the depth cap is named only when it has subcharts.
#[test]
fn helm_names_a_chart_whose_subcharts_are_past_its_depth_cap() {
    let mut at_cap = String::new();
    let deep = scanned(|t| {
        let p = nested_charts(t, 13);
        at_cap = format!("{}Chart.yaml", p.rsplit_once("charts/waybill-fixture-c13/").unwrap().0);
    });
    assert_lost(&deep, &[("helm", "limit-reached", at_cap.as_str())]);
    let to_cap = scanned(|t| {
        nested_charts(t, 12);
    });
    assert!(c255(&to_cap).is_empty(), "a chart at the cap with no subcharts loses nothing: {:?}", c255(&to_cap));
}

fn jar(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in entries {
        z.start_file(*name, opts).unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn pom(artifact: &str) -> Vec<u8> {
    format!("groupId=org.waybill.fixture\nartifactId={artifact}\nversion=1.0.0\n").into_bytes()
}

const OUTER: &str = "app/lib/waybill-fixture-outer-1.0.0.jar";

/// E and L for maven's nested archives.
#[test]
fn maven_names_a_jar_whose_nested_archives_it_did_not_read() {
    let outer_pom = pom("waybill-fixture-outer");
    let notzip = scanned(|t| {
        put(
            t,
            OUTER,
            jar(&[
                ("META-INF/maven/org.waybill.fixture/waybill-fixture-outer/pom.properties", &outer_pom),
                ("BOOT-INF/lib/waybill-fixture-broken-1.0.0.jar", b"not a zip archive"),
            ]),
        )
    });
    assert_lost(&notzip, &[("maven", "unreadable-entry", OUTER)]);
    let deep = scanned(|t| {
        let mut inner = jar(&[("META-INF/maven/org.waybill.fixture/waybill-fixture-deep/pom.properties", &pom("waybill-fixture-deep"))]);
        for k in (1..=7).rev() {
            let p = pom(&format!("waybill-fixture-l{k}"));
            inner = jar(&[
                (&format!("META-INF/maven/org.waybill.fixture/waybill-fixture-l{k}/pom.properties"), &p),
                (&format!("lib/waybill-fixture-l{}-1.0.0.jar", k + 1), &inner),
            ]);
        }
        put(
            t,
            OUTER,
            jar(&[
                ("META-INF/maven/org.waybill.fixture/waybill-fixture-outer/pom.properties", &outer_pom),
                ("lib/waybill-fixture-l1-1.0.0.jar", &inner),
            ]),
        )
    });
    assert_lost(&deep, &[("maven", "limit-reached", OUTER)]);
}

/// The control: inputs that read record nothing.
#[test]
fn inputs_that_read_record_nothing() {
    let cdx = scanned(|t| copy(&fixture("pants_pex/implicit_default_python"), t));
    assert!(c255(&cdx).is_empty());
    assert!(c341(&cdx).is_empty());
    assert_eq!(c104(&cdx), "complete");
}
