//! Spec 1997: Erlang and Elixir projects are where they are, with what they
//! declare (#1873, #1298, #1299). Trees built in code, as the spec's probe
//! builds them. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
}

fn fresh() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}


fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn app(name: &str) -> String {
    format!("{{application, {name}, [{{vsn, \"1.0.0\"}}, {{applications, [kernel, stdlib]}}]}}.\n")
}

fn hex(name: &str, version: &str, deps: &str) -> String {
    let h = "HASH";
    format!("  \"{name}\": {{:hex, :{name}, \"{version}\", \"{h}\", [:mix], [{deps}], \"hexpm\", \"{h}\"}},\n")
}

fn dep(name: &str, optional: bool) -> String {
    format!("{{:{name}, \"~> 1.0\", [hex: :{name}, repo: \"hexpm\", optional: {optional}]}}")
}

const MIX_EXS: &str = "defmodule WaybillFixtureApp.MixProject do\n  use Mix.Project\n  def project do\n    [app: :waybill_fixture_app, version: \"1.0.0\", deps: deps()]\n  end\n  defp deps do\n    [\n      {:waybill_fixture_web, \"~> 1.0\"},\n      {:waybill_fixture_lint, \"~> 2.0\", only: [:dev, :test], runtime: false}\n    ]\n  end\nend\n";

/// The probe's trees (`specs/1997-beam-readers/measurements/probe.sh`),
/// built here; lockfiles in the shapes the tools write.
fn tree(work: &Path, name: &str) -> PathBuf {
    let root = work.join(name);
    match name {
        "erl-umbrella" => {
            put(&root, "rebar.config", "{deps, []}.\n");
            for a in ["one", "two"] {
                put(&root, &format!("apps/{a}/rebar.config"), "{deps, []}.\n");
                put(&root, &format!("apps/{a}/src/waybill_fixture_{a}.app.src"), &app(&format!("waybill_fixture_{a}")));
            }
        }
        "rebar-profile" | "rebar-nolock" => {
            put(&root, "rebar.config", "{deps, [{waybill_fixture_runtime, \"1.5.0\"}]}.\n{profiles, [{test, [{deps, [{waybill_fixture_testdep, \"0.9.2\"}]}]}]}.\n");
            put(&root, "src/waybill_fixture_app.app.src", &app("waybill_fixture_app"));
            if name == "rebar-profile" {
                put(&root, "rebar.lock", "{\"1.2.0\",\n[{<<\"waybill_fixture_runtime\">>,{pkg,<<\"waybill_fixture_runtime\">>,<<\"1.5.0\">>},0}]}.\n");
            }
        }
        "rebar-profile-locked" => {
            // A lock that also holds the test-profile dependency (hand-made;
            // rebar3 does not write this): the lock's entry stands.
            put(&root, "rebar.config", "{deps, [{waybill_fixture_runtime, \"1.5.0\"}]}.\n{profiles, [{test, [{deps, [{waybill_fixture_testdep, \"0.9.2\"}]}]}]}.\n");
            put(&root, "src/waybill_fixture_app.app.src", &app("waybill_fixture_app"));
            put(&root, "rebar.lock", "{\"1.2.0\",\n[{<<\"waybill_fixture_runtime\">>,{pkg,<<\"waybill_fixture_runtime\">>,<<\"1.5.0\">>},0},\n {<<\"waybill_fixture_testdep\">>,{pkg,<<\"waybill_fixture_testdep\">>,<<\"0.9.2\">>},0}]}.\n");
        }
        "mix-edges" => {
            put(&root, "mix.exs", MIX_EXS);
            let lock = [
                hex("waybill_fixture_json", "1.4.0", ""),
                hex("waybill_fixture_lint", "2.0.0", &dep("waybill_fixture_lint_core", false)),
                hex("waybill_fixture_lint_core", "3.0.0", ""),
                hex("waybill_fixture_plug", "1.2.0", ""),
                // `missing` is required and absent: a real miss (C115). `extra`
                // is optional and absent: legitimately so, not named.
                hex(
                    "waybill_fixture_web",
                    "1.0.0",
                    &[dep("waybill_fixture_plug", false), dep("waybill_fixture_json", true), dep("waybill_fixture_missing", false), dep("waybill_fixture_extra", true)].join(", "),
                ),
            ]
            .concat();
            put(&root, "mix.lock", &format!("%{{\n{lock}}}\n").replace("HASH", "0000000000000000000000000000000000000000000000000000000000000000"));
        }
        other => panic!("no tree {other}"),
    }
    root
}

fn command(work: &Path) -> (Command, PathBuf) {
    let n = {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        N.fetch_add(1, Ordering::Relaxed)
    };
    let d = work.join(format!("scan-{n}"));
    for sub in ["home", "config", "empty", "out", "cwd"] {
        std::fs::create_dir_all(d.join(sub)).unwrap();
    }
    let mut c = Command::new(common::bin());
    c.env("HOME", d.join("home"))
        .env("XDG_CONFIG_HOME", d.join("config"))
        .env_remove("XDG_CACHE_HOME")
        .env_remove("WAYBILL_INCLUDE_LEGACY_RPMDB")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.join("empty"))
        .env("WAYBILL_STACK_SNAPSHOT_CACHE", d.join("empty"))
        .env("WAYBILL_NIXPKGS_CACHE", d.join("empty"))
        .env("WAYBILL_IDENTITY_CACHE_DIR", d.join("empty"))
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .current_dir(d.join("cwd"));
    (c, d)
}

/// An `--offline` scan of `root` in all three formats, with a fresh `HOME`
/// and every cache of waybill's at an empty directory (the probe's
/// invocation).
fn scan(work: &Path, root: &Path, extra: &[&str]) -> Scan {
    let (mut c, d) = command(work);
    let out = |f: &str| d.join("out").join(f);
    let o = c
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .args(extra)
        .arg("--output")
        .arg(format!("cyclonedx-json={}", out("o.cdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", out("o.spdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", out("o.spdx3.json").display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan {} failed: {}", root.display(), String::from_utf8_lossy(&o.stderr));
    let raw = ["o.cdx.json", "o.spdx.json", "o.spdx3.json"].map(|f| std::fs::read_to_string(out(f)).unwrap());
    let p = |s: &str| -> Value { serde_json::from_str(s).unwrap() };
    Scan {
        cdx: p(&raw[0]),
        spdx2: p(&raw[1]),
        spdx3: p(&raw[2]),
    }
}


fn components(doc: &Value) -> Vec<&Value> {
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        for c in v.get("components").and_then(Value::as_array).into_iter().flatten() {
            out.push(c);
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    if let Some(subject) = doc["metadata"].get("component") {
        out.push(subject);
        walk(subject, &mut out);
    }
    walk(doc, &mut out);
    out
}

fn purls(doc: &Value) -> BTreeSet<String> {
    components(doc).iter().filter_map(|c| c["purl"].as_str()).map(str::to_string).collect()
}


fn doc_prop<'a>(doc: &'a Value, name: &str) -> Option<&'a str> {
    doc["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == name)?.get("value")?.as_str()
}

fn c104(doc: &Value) -> (String, String) {
    (
        doc_prop(doc, "waybill:graph-completeness").unwrap_or("-").to_string(),
        doc_prop(doc, "waybill:graph-completeness-reason").unwrap_or("").to_string(),
    )
}







fn prop<'a>(doc: &'a Value, purl: &str, name: &str) -> Option<&'a str> {
    components(doc).into_iter().find(|c| c["purl"] == purl)?["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

fn depends_on(doc: &Value, from: &str) -> Vec<String> {
    let mut v: Vec<String> = doc["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"] == from)
        .flat_map(|d| d["dependsOn"].as_array().cloned().unwrap_or_default())
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect();
    v.sort();
    v
}

/// The work directory, and its `rebar-nolock` tree scanned once: two checks
/// read it (spec 2022).
struct NoLock {
    w: tempfile::TempDir,
    scan: Scan,
}

fn s1997_us1_an_erlang_project_is_at_its_own_directory(n: &NoLock) {
    let w = &n.w;
    let s = scan(w.path(), &tree(w.path(), "erl-umbrella"), &[]);
    assert_eq!(doc_prop(&s.cdx, "waybill:workspaces-detected"), Some(r#"["apps/one","apps/two"]"#));
    assert_eq!(prop(&s.cdx, "pkg:hex/waybill_fixture_one@1.0.0", "waybill:workspace-member"), Some(r#"["apps/one"]"#));
    let solo = &n.scan;
    assert_eq!(prop(&solo.cdx, "pkg:hex/waybill_fixture_app@1.0.0", "waybill:workspace-member"), Some(r#"["."]"#));
    for doc in [&s.cdx, &s.spdx2, &s.spdx3] {
        assert!(!doc.to_string().contains("apps/one/src\\\""), "a project is still named by its src/");
    }
}

#[test]
fn s1997_us1_split_names_the_project_directory() {
    let w = fresh();
    let root = tree(w.path(), "erl-umbrella");
    let (mut c, d) = command(w.path());
    let o = c
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(&root)
        .args(["--split", "--output-dir"])
        .arg(d.join("out"))
        .args(["--format", "cyclonedx-json"])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let manifest = std::fs::read_to_string(d.join("out/split-manifest.json")).unwrap();
    assert!(manifest.contains("\"apps/one\"") && manifest.contains("\"apps/two\""), "{manifest}");
    assert!(!manifest.contains("/src\""), "{manifest}");
}

#[test]
fn s1997_us2_mix_lock_dependencies_are_edges() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "mix-edges"), &[]);
    assert_eq!(
        depends_on(&s.cdx, "pkg:hex/waybill_fixture_web@1.0.0"),
        vec!["pkg:hex/waybill_fixture_json@1.4.0".to_string(), "pkg:hex/waybill_fixture_plug@1.2.0".to_string()]
    );
    assert_eq!(depends_on(&s.cdx, "pkg:hex/waybill_fixture_lint@2.0.0"), vec!["pkg:hex/waybill_fixture_lint_core@3.0.0".to_string()]);
    // The dev-only scope propagates; what the runtime dependency reaches does not.
    assert_eq!(prop(&s.cdx, "pkg:hex/waybill_fixture_lint_core@3.0.0", "waybill:lifecycle-scope"), Some("development"));
    assert_eq!(prop(&s.cdx, "pkg:hex/waybill_fixture_plug@1.2.0", "waybill:lifecycle-scope"), None);
    // A required dependency the lock lacks is named; an optional one is not.
    let c115 = prop(&s.cdx, "pkg:hex/waybill_fixture_web@1.0.0", "waybill:unresolved-declared-dep").unwrap_or_default();
    assert!(c115.contains("waybill_fixture_missing"), "{c115}");
    assert!(!c115.contains("waybill_fixture_extra"), "{c115}");
}

fn s1997_us3_a_profile_dependency_is_not_dropped_by_a_lock(n: &NoLock) {
    let w = &n.w;
    let with = scan(w.path(), &tree(w.path(), "rebar-profile"), &[]);
    let without = &n.scan;
    const TESTDEP: &str = "pkg:hex/waybill_fixture_testdep@0.9.2";
    let scope = |doc: &Value| components(doc).into_iter().find(|c| c["purl"] == TESTDEP).map(|c| c["scope"].clone());
    assert!(purls(&with.cdx).contains(TESTDEP), "{:?}", purls(&with.cdx));
    assert_eq!(scope(&with.cdx), scope(&without.cdx), "the scope a scan without the lock gives");
    assert!(depends_on(&with.cdx, "pkg:hex/waybill_fixture_app@1.0.0").contains(&TESTDEP.to_string()));
    assert_eq!(c104(&with.cdx).0, "partial", "{:?}", c104(&with.cdx));
}

/// D3: a profile dependency the lock also holds keeps the lock's entry.
#[test]
fn s1997_us3_a_locked_profile_dependency_keeps_the_lock_entry() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "rebar-profile-locked"), &[]);
    let testdeps: Vec<&Value> = components(&s.cdx).into_iter().filter(|c| c["name"] == "waybill_fixture_testdep").collect();
    assert_eq!(testdeps.len(), 1, "{testdeps:?}");
    assert_eq!(testdeps[0]["purl"], "pkg:hex/waybill_fixture_testdep@0.9.2");
    assert!(testdeps[0].get("scope").is_none() || testdeps[0]["scope"] == "required", "{:?}", testdeps[0]["scope"]);
    assert_eq!(prop(&s.cdx, "pkg:hex/waybill_fixture_testdep@0.9.2", "waybill:sbom-tier"), Some("source"));
    // Not also emitted from the profile: no `rebar.config` source, no range.
    let files = prop(&s.cdx, "pkg:hex/waybill_fixture_testdep@0.9.2", "waybill:source-files").unwrap_or_default();
    assert!(!files.contains("rebar.config"), "{files}");
    assert_eq!(prop(&s.cdx, "pkg:hex/waybill_fixture_testdep@0.9.2", "waybill:requirement-ranges"), None);
}

/// Spec 2022: the checks above, each formerly its own test building and scanning
/// `rebar-nolock`, run
/// against one scan; a failure names every check that failed.
#[test]
fn the_rebar_nolock_tree_passes_every_check() {
    let w = fresh();
    let scan = scan(w.path(), &tree(w.path(), "rebar-nolock"), &[]);
    let n = NoLock { w, scan };
    crate::common::checks::run(
        &n,
        &[
            ("s1997_us1_an_erlang_project_is_at_its_own_directory", s1997_us1_an_erlang_project_is_at_its_own_directory),
            ("s1997_us3_a_profile_dependency_is_not_dropped_by_a_lock", s1997_us3_a_profile_dependency_is_not_dropped_by_a_lock),
        ],
    );
}
