//! Spec 2015 (#2075): Deno's `deno.json` / `deno.jsonc`, import map and
//! `deno.lock`. Trees built in code, as `measurements/probe.py` builds them.
//! Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};

fn put(root: &Path, rel: &str, data: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

fn scan(root: &Path) -> Value {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", d.path())
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.path().join("empty"))
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", out.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&std::fs::read(out).unwrap()).unwrap()
}

fn meta(doc: &Value, name: &str) -> Option<String> {
    doc["metadata"]["properties"].as_array().into_iter().flatten().find(|p| p["name"] == name).and_then(|p| p["value"].as_str()).map(str::to_string)
}

fn purls(doc: &Value) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(cs: &Value, out: &mut Vec<String>) {
        for c in cs.as_array().into_iter().flatten() {
            if let Some(p) = c["purl"].as_str() {
                out.push(p.to_string());
            }
            walk(&c["components"], out);
        }
    }
    walk(&doc["components"], &mut out);
    out.sort();
    out
}

fn subject_ref(doc: &Value) -> String {
    doc["metadata"]["component"]["bom-ref"].as_str().unwrap().to_string()
}

fn depends_on(doc: &Value, from: &str) -> Vec<String> {
    let mut out: Vec<String> = doc["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"].as_str() == Some(from))
        .flat_map(|d| d["dependsOn"].as_array().cloned().unwrap_or_default())
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    out.sort();
    out
}

/// The refs whose own dependency list the compositions claim `aggregate`.
fn claimed(doc: &Value, aggregate: &str) -> Vec<String> {
    let mut out: Vec<String> = doc["compositions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["aggregate"] == aggregate)
        .flat_map(|c| c["dependencies"].as_array().cloned().unwrap_or_default())
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    out.sort();
    out
}

/// C255's `(file, reason)` items, or C341's `(declaration, reason)`.
fn records(doc: &Value, row: &str, first: &str) -> Vec<(String, String)> {
    meta(doc, row)
        .map(|s| serde_json::from_str::<Vec<Value>>(&s).unwrap())
        .unwrap_or_default()
        .iter()
        .map(|d| (d[first].as_str().unwrap().to_string(), d["reason"].as_str().unwrap().to_string()))
        .collect()
}

fn sha(c: char) -> String {
    std::iter::repeat_n(c, 64).collect()
}

/// A canonical SRI value: the last character before `==` carries 2 bits, so
/// it ends in `A` (strict decoders reject other low bits).
fn sri(c: char) -> String {
    format!("sha512-{}A==", std::iter::repeat_n(c, 85).collect::<String>())
}

const A: &str = "pkg:jsr/%40waybill-fixture/a@1.2.0";
const B: &str = "pkg:jsr/%40waybill-fixture/b@0.3.1";
const N: &str = "pkg:npm/waybill-fixture-n@2.0.0";
const MM: &str = "pkg:npm/waybill-fixture-m@1.0.0";

fn config() -> Value {
    json!({"imports": {"@waybill-fixture/a": "jsr:@waybill-fixture/a@^1", "waybill-fixture-n": "npm:waybill-fixture-n@2.0.0"}})
}

fn v5() -> Value {
    json!({"version": "5",
        "specifiers": {"jsr:@waybill-fixture/a@^1": "1.2.0", "jsr:@waybill-fixture/b@^0.3": "0.3.1", "npm:waybill-fixture-n@2.0.0": "2.0.0"},
        "jsr": {"@waybill-fixture/a@1.2.0": {"integrity": sha('a'), "dependencies": ["jsr:@waybill-fixture/b@^0.3"]},
                "@waybill-fixture/b@0.3.1": {"integrity": sha('b')}},
        "npm": {"waybill-fixture-n@2.0.0": {"integrity": sri('n'), "dependencies": ["waybill-fixture-m"]},
                "waybill-fixture-m@1.0.0": {"integrity": sri('m')}},
        "workspace": {"dependencies": ["jsr:@waybill-fixture/a@^1", "npm:waybill-fixture-n@2.0.0"]}})
}

fn nested(version: &str) -> Value {
    json!({"version": version,
        "packages": {"specifiers": {"jsr:@waybill-fixture/a@^1": "jsr:@waybill-fixture/a@1.2.0", "npm:waybill-fixture-n@2.0.0": "npm:waybill-fixture-n@2.0.0"},
                     "jsr": {"@waybill-fixture/a@1.2.0": {"integrity": sha('a')}},
                     "npm": {"waybill-fixture-n@2.0.0": {"integrity": sri('n'), "dependencies": {"waybill-fixture-m": "waybill-fixture-m@1.0.0"}},
                             "waybill-fixture-m@1.0.0": {"integrity": sri('m'), "dependencies": {}}}},
        "workspace": {"dependencies": ["jsr:@waybill-fixture/a@^1", "npm:waybill-fixture-n@2.0.0"]}})
}

fn project(lock: Option<Value>, cfg: Value) -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "deno.json", &cfg.to_string());
    if let Some(l) = lock {
        put(t.path(), "deno.lock", &l.to_string());
    }
    t
}

/// The C151 reason of the component with this package URL.
fn reason(doc: &Value, purl: &str) -> Option<String> {
    doc["components"].as_array()?.iter().find(|c| c["purl"] == purl)?["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == "waybill:unresolved-reason")?["value"]
        .as_str()
        .map(str::to_string)
}

/// D3, D4, D5: version 5's packages, their hashes, the lock's edges, and
/// the workspace's direct set under the project.
#[test]
fn a_version_5_lock_gives_its_packages_and_edges() {
    let t = project(Some(v5()), config());
    let doc = scan(t.path());
    assert_eq!(purls(&doc), [A, B, MM, N]);
    assert_eq!(depends_on(&doc, &subject_ref(&doc)), [A, N]);
    assert_eq!(depends_on(&doc, A), [B]);
    assert_eq!(depends_on(&doc, N), [MM]);
    let hashed = doc["components"].as_array().unwrap().iter().filter(|c| c["hashes"].as_array().is_some_and(|h| !h.is_empty())).count();
    assert_eq!(hashed, 4);
    assert!(meta(&doc, "waybill:inputs-without-reader").is_none());
}

/// D7: versions 3 and 4 in the nested shape, with npm's dependency map.
#[test]
fn nested_locks_are_read_by_shape() {
    for v in ["3", "4"] {
        let t = project(Some(nested(v)), config());
        let doc = scan(t.path());
        assert_eq!(purls(&doc), [A, MM, N], "version {v}");
        assert_eq!(depends_on(&doc, N), [MM], "version {v}");
    }
}

/// D6: deno.land modules are one component per version; another host is
/// one C341 record per host and first segment.
#[test]
fn remote_modules_are_grouped_and_other_hosts_recorded() {
    let remote = json!({
        "https://deno.land/std@0.200.0/path/mod.ts": sha('1'), "https://deno.land/std@0.200.0/path/join.ts": sha('2'),
        "https://deno.land/x/waybill_fixture_x@v1.4.0/mod.ts": sha('3'),
        "https://esm.sh/waybill-fixture-e@3.0.0/index.js": sha('4'), "https://esm.sh/waybill-fixture-e@3.0.0/util.js": sha('5')});
    let t = project(Some(json!({"version": "2", "remote": remote})), json!({"imports": {}}));
    let doc = scan(t.path());
    let std = "pkg:generic/std@0.200.0?download_url=https://deno.land/std@0.200.0";
    let x = "pkg:generic/waybill_fixture_x@v1.4.0?download_url=https://deno.land/x/waybill_fixture_x@v1.4.0";
    assert_eq!(purls(&doc), [std, x]);
    assert_eq!(depends_on(&doc, &subject_ref(&doc)), [std, x]);
    assert_eq!(records(&doc, "waybill:unnamed-declarations", "declaration"), [("esm.sh/waybill-fixture-e@3.0.0".to_string(), "form-not-read".to_string())]);
    assert!(claimed(&doc, "unknown").contains(&std.to_string()));
}

/// D5: with no lock, every import is a design-tier declaration with its range.
#[test]
fn a_config_without_a_lock_declares_its_imports() {
    let t = project(None, config());
    let doc = scan(t.path());
    assert_eq!(purls(&doc), ["pkg:jsr/%40waybill-fixture/a", "pkg:npm/waybill-fixture-n"]);
    assert_eq!(reason(&doc, "pkg:jsr/%40waybill-fixture/a").as_deref(), Some("declared in deno.json; no deno.lock"));
}

/// D5: an import the lock does not resolve is declared as such.
#[test]
fn an_import_the_lock_does_not_resolve_is_declared() {
    let mut cfg = config();
    cfg["imports"]["@waybill-fixture/z"] = json!("jsr:@waybill-fixture/z@^5");
    let t = project(Some(v5()), cfg);
    let doc = scan(t.path());
    assert_eq!(reason(&doc, "pkg:jsr/%40waybill-fixture/z").as_deref(), Some("declared in deno.json; not in deno.lock"));
    assert!(depends_on(&doc, &subject_ref(&doc)).contains(&"pkg:jsr/%40waybill-fixture/z".to_string()));
}

/// D1: `deno.jsonc`, a lock the config names elsewhere, and `"lock": false`.
#[test]
fn config_forms_and_lock_locations() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "deno.jsonc", "{\n  // a comment\n  \"imports\": {\"waybill-fixture-n\": \"npm:waybill-fixture-n@2.0.0\",},\n}\n");
    put(t.path(), "deno.lock", &v5().to_string());
    assert_eq!(purls(&scan(t.path())), [A, B, MM, N]);

    let mut cfg = config();
    cfg["lock"] = json!("locks/deno.lock");
    let t = project(None, cfg);
    put(t.path(), "locks/deno.lock", &v5().to_string());
    assert_eq!(purls(&scan(t.path())), [A, B, MM, N]);

    let mut cfg = config();
    cfg["lock"] = json!(false);
    let t = project(Some(v5()), cfg);
    assert_eq!(purls(&scan(t.path())), ["pkg:jsr/%40waybill-fixture/a", "pkg:npm/waybill-fixture-n"]);
}

/// D5: an import map inside the root is read; one outside is recorded.
#[test]
fn import_maps() {
    let t = project(None, json!({"importMap": "./import_map.json"}));
    put(t.path(), "import_map.json", &config().to_string());
    assert_eq!(purls(&scan(t.path())), ["pkg:jsr/%40waybill-fixture/a", "pkg:npm/waybill-fixture-n"]);

    let t = project(None, json!({"importMap": "../outside.json"}));
    let doc = scan(t.path());
    assert_eq!(records(&doc, "waybill:unnamed-declarations", "declaration"), [("importMap: ../outside.json".to_string(), "form-not-read".to_string())]);
}

/// D2: a named config is the JSR main module and the subject; workspace
/// members depend on their own lists.
#[test]
fn named_projects_and_members() {
    let mut cfg = config();
    cfg["name"] = json!("@waybill-fixture/app");
    cfg["version"] = json!("0.9.0");
    let t = project(Some(v5()), cfg);
    let doc = scan(t.path());
    assert_eq!(doc["metadata"]["component"]["purl"], "pkg:jsr/%40waybill-fixture/app@0.9.0");
    assert_eq!(depends_on(&doc, &subject_ref(&doc)), [A, N]);

    let t = tempfile::tempdir().unwrap();
    put(t.path(), "deno.json", &json!({"workspace": ["./a", "./b"]}).to_string());
    put(t.path(), "a/deno.json", &json!({"name": "@waybill-fixture/ma", "version": "1.0.0"}).to_string());
    put(t.path(), "b/deno.json", &json!({"name": "@waybill-fixture/mb", "version": "1.0.0"}).to_string());
    let mut lock = v5();
    lock["workspace"] = json!({"members": {"a": {"dependencies": ["jsr:@waybill-fixture/a@^1"]}, "b": {"dependencies": ["npm:waybill-fixture-n@2.0.0"]}}});
    put(t.path(), "deno.lock", &lock.to_string());
    let doc = scan(t.path());
    assert_eq!(depends_on(&doc, "pkg:jsr/%40waybill-fixture/ma@1.0.0"), [A]);
    assert_eq!(depends_on(&doc, "pkg:jsr/%40waybill-fixture/mb@1.0.0"), [N]);
}

/// D2: a project with no name, below the root and beside another project,
/// still reaches the subject.
#[test]
fn a_nameless_project_beside_another_reaches_the_subject() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "pyproject.toml", "[project]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndependencies = []\n");
    put(t.path(), "svc/deno.json", &config().to_string());
    put(t.path(), "svc/deno.lock", &v5().to_string());
    let doc = scan(t.path());
    let reason = meta(&doc, "waybill:graph-completeness-reason").unwrap_or_default();
    assert!(!reason.contains("orphaned-components-detected"), "{reason}");
    assert!(purls(&doc).contains(&A.to_string()));
}

/// D7: losses.
#[test]
fn an_unread_lock_is_recorded() {
    for (body, why) in [(json!({"version": "99"}).to_string(), "unsupported-lockfile-version"), ("{ not json".to_string(), "unreadable-entry")] {
        let t = project(None, config());
        put(t.path(), "deno.lock", &body);
        let doc = scan(t.path());
        assert_eq!(records(&doc, "waybill:cataloger-failures", "file"), [("deno.lock".to_string(), why.to_string())]);
        assert_eq!(reason(&doc, "pkg:jsr/%40waybill-fixture/a").as_deref(), Some("declared in deno.json; deno.lock not read"));
    }
}

/// D4: a bare npm name the lock holds at two versions leaves the list unread.
#[test]
fn an_ambiguous_bare_name_leaves_the_list_unread() {
    let mut lock = v5();
    lock["npm"]["waybill-fixture-m@1.1.0"] = json!({"integrity": sri('q')});
    let t = project(Some(lock), config());
    let doc = scan(t.path());
    assert!(depends_on(&doc, N).is_empty());
    assert_eq!(claimed(&doc, "unknown"), [N]);
}

/// D1: a lock with no config is its directory's.
#[test]
fn a_lock_without_a_config_is_read() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "deno.lock", &v5().to_string());
    assert_eq!(purls(&scan(t.path())), [A, B, MM, N]);
}

/// A component property's value.
fn prop<'a>(doc: &'a Value, purl: &str, name: &str) -> Option<&'a str> {
    doc["components"].as_array()?.iter().find(|c| c["purl"] == purl)?["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == name)?["value"]
        .as_str()
}

/// D4: a key's peer suffix is not part of the package's identity.
#[test]
fn a_peer_suffix_is_not_the_version() {
    let mut lock = v5();
    let n = lock["npm"]["waybill-fixture-n@2.0.0"].clone();
    lock["npm"].as_object_mut().unwrap().remove("waybill-fixture-n@2.0.0");
    lock["npm"]["waybill-fixture-n@2.0.0_waybill-fixture-peer@1.0.0"] = n;
    lock["specifiers"]["npm:waybill-fixture-n@2.0.0"] = json!("2.0.0_waybill-fixture-peer@1.0.0");
    let t = project(Some(lock), config());
    let found = purls(&scan(t.path()));
    assert!(found.contains(&N.to_string()), "{found:?}");
    assert!(!found.iter().any(|p| p.contains("peer")), "{found:?}");
}

/// D6: a remote module claims its own dependencies `unknown`, and a project
/// below the root depends on its lock's modules.
#[test]
fn remote_modules_belong_to_their_project_and_claim_unknown() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "pyproject.toml", "[project]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndependencies = []\n");
    put(t.path(), "svc/deno.json", &json!({"imports": {}}).to_string());
    put(t.path(), "svc/deno.lock", &json!({"version": "2", "remote": {"https://deno.land/std@0.200.0/path/mod.ts": sha('1')}}).to_string());
    let doc = scan(t.path());
    let std = "pkg:generic/std@0.200.0?download_url=https://deno.land/std@0.200.0";
    assert_eq!(depends_on(&doc, "pkg:generic/svc"), [std]);
    assert!(claimed(&doc, "unknown").contains(&std.to_string()), "{}", doc["compositions"]);
}

/// D2: a workspace's project depends on its members' projects. Below the
/// root, beside another project, so the edge is the workspace's own and not
/// the subject's reach of every main module.
#[test]
fn a_workspace_depends_on_its_members() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "pyproject.toml", "[project]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndependencies = []\n");
    put(t.path(), "tools/deno.json", &json!({"workspace": ["./a", "./b"]}).to_string());
    put(t.path(), "tools/a/deno.json", &json!({"name": "@waybill-fixture/ma", "version": "1.0.0"}).to_string());
    put(t.path(), "tools/b/deno.json", &json!({"name": "@waybill-fixture/mb", "version": "1.0.0"}).to_string());
    let doc = scan(t.path());
    assert_eq!(depends_on(&doc, "pkg:generic/tools"), ["pkg:jsr/%40waybill-fixture/ma@1.0.0", "pkg:jsr/%40waybill-fixture/mb@1.0.0"]);
}

/// D5: a declaration keeps its range (C20).
#[test]
fn a_declaration_keeps_its_range() {
    let t = project(None, config());
    let doc = scan(t.path());
    assert_eq!(prop(&doc, "pkg:jsr/%40waybill-fixture/a", "waybill:requirement-ranges"), Some(r#"["^1"]"#));
}
