//! Spec 1974 (#2030, #2032, #2033, #2034): Go modules the reader loses.
//!
//! Every case's three documents were saved at the base commit, before any
//! production change (`WAYBILL_UPDATE_GO_MODULE_LOSSES=1` rewrites them),
//! so the change each story makes is a reviewable diff of these files.
//! Scans run with no `go` on `PATH` and an empty module cache.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::put;
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

// ---------------------------------------------------------------------
// Modules
// ---------------------------------------------------------------------

const FX: &str = "example.com/waybill-fixture";

/// Two `go.sum` lines (the module and its `go.mod`) for `path@version`,
/// with fake but well-formed `h1:` hashes.
fn sum_lines(path: &str, version: &str) -> String {
    format!(
        "{path} {version} h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\n{path} {version}/go.mod h1:BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB=\n"
    )
}

/// A module `<FX>-<name>` in `dir` requiring each `(path, version, indirect)`,
/// with a `go.sum` listing them when `with_sum`, plus `extra_sum`.
fn module(root: &Path, dir: &str, name: &str, requires: &[(&str, &str, bool)], with_sum: bool, extra_sum: &str) {
    let mut go_mod = format!("module {FX}-{name}\n\ngo 1.22\n");
    if !requires.is_empty() {
        go_mod.push_str("\nrequire (\n");
        for (p, v, indirect) in requires {
            go_mod.push_str(&format!("\t{p} {v}{}\n", if *indirect { " // indirect" } else { "" }));
        }
        go_mod.push_str(")\n");
    }
    put(root, &format!("{dir}/go.mod"), go_mod.as_bytes());
    put(root, &format!("{dir}/main.go"), b"package main\n\nfunc main() {}\n");
    if with_sum {
        let mut sum: String = requires.iter().map(|(p, v, _)| sum_lines(p, v)).collect();
        sum.push_str(extra_sum);
        put(root, &format!("{dir}/go.sum"), sum.as_bytes());
    }
}

fn dep(name: &str) -> String {
    format!("{FX}-{name}")
}

/// Every case, by name: builds the tree under `root`.
fn build(case: &str, root: &Path) {
    let shared = dep("shared");
    match case {
        "hidden-dirs" => {
            module(root, "app", "app", &[(&shared, "v1.0.0", false)], true, "");
            module(root, ".citools/lint", "lint", &[(&dep("lint-dep"), "v1.0.0", false), (&shared, "v1.0.0", false)], true, "");
            module(root, "_tools/gen", "gen", &[(&dep("gen-dep"), "v1.0.0", false)], true, "");
            module(root, ".github/tool", "citool", &[(&dep("ci-dep"), "v1.0.0", false)], true, "");
            module(root, "testdata/fixture", "fixture", &[(&dep("never"), "v1.0.0", false)], true, "");
            module(root, ".cache/mod", "cachemod", &[(&dep("never"), "v1.0.0", false)], true, "");
            module(root, "cache/example.com/waybill-fixture-cached@v1.0.0", "cached", &[(&dep("never"), "v1.0.0", false)], true, "");
            // Control: `@` without `v<semver>` is not a module-cache shape.
            module(root, "stores/pkg@1.0.0", "store", &[(&dep("store-dep"), "v1.0.0", false)], true, "");
        }
        "no-gosum" => {
            module(root, "m", "m", &[(&dep("direct"), "v1.2.0", false), (&dep("indirect"), "v0.3.0", true)], false, "");
        }
        "with-gosum" => {
            module(root, "m", "m", &[(&dep("direct"), "v1.2.0", false), (&dep("indirect"), "v0.3.0", true)], true, "");
        }
        "workspace-no-gosum" => {
            put(root, "go.work", b"go 1.22\n\nuse (\n\t./a\n\t./shared\n)\n");
            module(root, "a", "a", &[(&shared, "v1.0.0", false), (&dep("ext"), "v1.0.0", false)], false, "");
            module(root, "shared", "shared", &[], false, "");
        }
        "replace-local" => {
            let mut go_mod = format!("module {FX}-m\n\ngo 1.22\n\nrequire {} v1.0.0\n\nreplace {} => ../dep\n", dep("dep"), dep("dep"));
            go_mod.push('\n');
            put(root, "m/go.mod", go_mod.as_bytes());
            put(root, "m/main.go", b"package main\n\nfunc main() {}\n");
            module(root, "dep", "dep", &[], false, "");
        }
        "incompatible" => {
            let jwt = dep("jwt");
            let v5 = format!("{jwt}/v5");
            module(root, "m", "m", &[(&jwt, "v3.2.2+incompatible", false), (&v5, "v5.4.0", false)], true, "");
        }
        "residue" => {
            let jwt = dep("jwt");
            let v5 = format!("{jwt}/v5");
            module(root, "m", "m", &[(&v5, "v5.4.0", false)], true, &sum_lines(&jwt, "v3.2.2+incompatible"));
        }
        "symlinked-hidden" => {
            module(root, "tools/lint", "symlint", &[(&dep("sym-dep"), "v1.0.0", false)], true, "");
            std::os::unix::fs::symlink("tools", root.join(".tools")).unwrap();
        }
        other => panic!("no case {other}"),
    }
}

// ---------------------------------------------------------------------
// Scans
// ---------------------------------------------------------------------

struct Run {
    docs: Vec<(String, Value)>,
}

impl Run {
    fn doc(&self, name: &str) -> &Value {
        &self.docs.iter().find(|(n, _)| n == name).unwrap().1
    }
    fn cdx(&self) -> &Value {
        self.doc("o.cdx.json")
    }
    fn spdx23(&self) -> &Value {
        self.doc("o.spdx.json")
    }
    fn spdx3(&self) -> &Value {
        self.doc("o.spdx3.json")
    }
}

/// A directory on no host's `PATH`: no `go` and no `git`.
const NO_TOOLS_PATH: &str = "/nonexistent-bin-dir-for-spec-1974";

fn scan(target: &Path, home: &Path, modcache: &Path) -> Run {
    let out = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    cmd.env("HOME", home)
        .env("PATH", NO_TOOLS_PATH)
        .env("GOMODCACHE", modcache)
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env_remove("RUST_LOG")
        .env_remove("WAYBILL_CYCLONEDX_VERSION")
        .env_remove("WAYBILL_PKG_ALIAS")
        .args(["--offline", "sbom", "scan", "--no-deep-hash", "--no-deps-dev", "--no-clearly-defined", "--path"])
        .arg(target)
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"]);
    for (fmt, name) in [("cyclonedx-json", "o.cdx.json"), ("spdx-2.3-json", "o.spdx.json"), ("spdx-3-json", "o.spdx3.json")] {
        cmd.arg("--output").arg(format!("{fmt}={}", out.path().join(name).display()));
    }
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    let mut docs: Vec<(String, Value)> = std::fs::read_dir(out.path())
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap())
        })
        .collect();
    docs.sort_by(|a, b| a.0.cmp(&b.0));
    Run { docs }
}

fn run_case(case: &str) -> (Run, Vec<(String, &'static str)>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(case, &root);
    let home = tempfile::tempdir().unwrap();
    let modcache = tempfile::tempdir().unwrap();
    let run = scan(&root, home.path(), modcache.path());
    (run, masks(&[(&root, "<root>"), (modcache.path(), "<modcache>")]))
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

fn baselines_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/go_module_losses")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_GO_MODULE_LOSSES").is_some()
}

/// The saved baseline is `want`, this run's document is `actual`
/// (`assert_eq!`'s left and right).
fn check(name: &str, actual: &str) {
    let path = baselines_dir().join(name);
    if updating() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(want, actual, "{name} differs from the saved baseline (left: baseline, right: this run)");
}

fn masks(paths: &[(&Path, &'static str)]) -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    let mut add = |p: &Path, n: &'static str| {
        out.push((p.to_str().unwrap().to_string(), n));
        if let Ok(c) = std::fs::canonicalize(p) {
            out.push((c.to_str().unwrap().to_string(), n));
        }
    };
    for (p, n) in paths {
        add(p, n);
    }
    let tmp = std::env::temp_dir();
    add(Path::new(tmp.to_str().unwrap().trim_end_matches('/')), "<tmp>");
    out.sort_by_key(|m| std::cmp::Reverse(m.0.len()));
    out
}

fn masked(masks: &[(String, &'static str)], text: &str) -> String {
    let mut s = text.to_string();
    for (path, name) in masks {
        s = s.replace(path.as_str(), name);
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    while let Some(i) = rest.find(".tmp") {
        out.push_str(&rest[..i + 4]);
        let tail = &rest[i + 4..];
        let n = tail.chars().take_while(char::is_ascii_alphanumeric).count();
        if n == 6 {
            out.push_str("<rand>");
            rest = &tail[n..];
        } else {
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

const CASES: &[&str] = &[
    "hidden-dirs",
    "no-gosum",
    "with-gosum",
    "workspace-no-gosum",
    "replace-local",
    "incompatible",
    "residue",
    "symlinked-hidden",
];

/// A case's scan and its masks.
type Scanned = (Run, Vec<(String, &'static str)>);

/// One scan of each of [`CASES`], with its masks.
struct Cases(std::collections::BTreeMap<&'static str, Scanned>);

impl Cases {
    fn run(&self, case: &str) -> &Run {
        &self.0[case].0
    }
}

fn every_case_matches_its_baseline(cases: &Cases) {
    for case in CASES {
        let (run, masks) = &cases.0[case];
        for (name, doc) in &run.docs {
            let v = mask_nondeterministic(doc);
            let text = masked(masks, &(serde_json::to_string_pretty(&v).unwrap() + "\n"));
            check(&format!("{case}/{name}"), &text);
        }
    }
}

/// Spec 2022: the baselines and the user-story tests below, each formerly its
/// own test scanning cases the baselines also scanned, run as checks against
/// one scan of each case; a failure names every check that failed.
#[test]
fn baselines() {
    let cases = Cases(CASES.iter().map(|case| (*case, run_case(case))).collect());
    crate::common::checks::run(
        &cases,
        &[
            ("baselines", every_case_matches_its_baseline),
            ("us1_hidden_modules_are_read_and_non_runtime", us1_hidden_modules_are_read_and_non_runtime),
            ("us1_a_symlinked_hidden_directory_reads_its_module_once", us1_a_symlinked_hidden_directory_reads_its_module_once),
            ("us2_a_module_with_no_go_sum_lists_its_requirements", us2_a_module_with_no_go_sum_lists_its_requirements),
            ("us2_a_workspace_member_and_a_local_replace_are_not_downloads", us2_a_workspace_member_and_a_local_replace_are_not_downloads),
            ("us3_a_required_incompatible_version_is_kept_and_residue_is_not", us3_a_required_incompatible_version_is_kept_and_residue_is_not),
        ],
    );
}

// ---------------------------------------------------------------------
// Reading documents
// ---------------------------------------------------------------------

fn cdx_components(cdx: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    let mut stack: Vec<&Value> = cdx["components"].as_array().into_iter().flatten().collect();
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

/// The component (or subject) whose package URL is `purl`.
fn component<'a>(cdx: &'a Value, purl: &str) -> Option<&'a Value> {
    let subject = &cdx["metadata"]["component"];
    if subject["purl"] == purl {
        return Some(subject);
    }
    cdx_components(cdx).into_iter().find(|c| c["purl"] == purl)
}

fn golang_purls(cdx: &Value) -> Vec<String> {
    let mut all: Vec<String> = cdx_components(cdx)
        .into_iter()
        .chain(std::iter::once(&cdx["metadata"]["component"]))
        .filter_map(|c| c["purl"].as_str())
        .filter(|p| p.starts_with("pkg:golang/"))
        .map(str::to_string)
        .collect();
    all.sort();
    all
}

fn gp(path: &str, version: &str) -> String {
    format!("pkg:golang/{path}@{}", version.replace('+', "%2B"))
}

fn deps_of(cdx: &Value, bom_ref: &str) -> BTreeSet<String> {
    cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"] == bom_ref)
        .flat_map(|d| d["dependsOn"].as_array().into_iter().flatten())
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

fn cdx_reachable(cdx: &Value) -> BTreeSet<String> {
    let edges: HashMap<&str, Vec<&str>> = cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| {
            let to = d["dependsOn"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            (d["ref"].as_str().unwrap(), to)
        })
        .collect();
    let mut children: HashMap<String, Vec<String>> = HashMap::new();
    for c in cdx_components(cdx) {
        let r = c["bom-ref"].as_str().unwrap_or("").to_string();
        for n in c["components"].as_array().into_iter().flatten() {
            children.entry(r.clone()).or_default().push(n["bom-ref"].as_str().unwrap_or("").to_string());
        }
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut queue = VecDeque::from([cdx["metadata"]["component"]["bom-ref"].as_str().unwrap().to_string()]);
    while let Some(r) = queue.pop_front() {
        if !seen.insert(r.clone()) {
            continue;
        }
        for t in edges.get(r.as_str()).into_iter().flatten() {
            queue.push_back((*t).to_string());
        }
        for n in children.get(&r).into_iter().flatten() {
            queue.push_back(n.clone());
        }
    }
    seen
}

/// A `waybill:` annotation's value on the SPDX 2.3 package for `purl`.
fn spdx23_annotation(doc: &Value, purl: &str, key: &str) -> Option<String> {
    let pkg = doc["packages"]
        .as_array()?
        .iter()
        .find(|p| p["externalRefs"].as_array().into_iter().flatten().any(|r| r["referenceLocator"] == purl))?;
    pkg["annotations"].as_array()?.iter().find_map(|a| {
        let v: Value = serde_json::from_str(a["comment"].as_str()?).ok()?;
        (v["field"] == key).then(|| v["value"].as_str().map(str::to_string).unwrap_or_else(|| v["value"].to_string()))
    })
}

/// A `waybill:` annotation's value on the SPDX 3 package for `purl`.
fn spdx3_annotation(doc: &Value, purl: &str, key: &str) -> Option<String> {
    let graph = doc["@graph"].as_array()?;
    let id = graph.iter().find(|e| e["software_packageUrl"] == purl)?["spdxId"].as_str()?.to_string();
    graph.iter().filter(|e| e["type"] == "Annotation" && e["subject"] == id.as_str()).find_map(|a| {
        let v: Value = serde_json::from_str(a["statement"].as_str()?).ok()?;
        (v["field"] == key).then(|| v["value"].as_str().map(str::to_string).unwrap_or_else(|| v["value"].to_string()))
    })
}

const DERIVATION: &str = "waybill:lifecycle-scope-derivation";

// ---------------------------------------------------------------------
// User Story 1: modules under `.` and `_` directories (#2030, #2034)
// ---------------------------------------------------------------------

/// FR-001: a hidden module and the dependencies only it contributes are
/// read, non-runtime, with a derivation saying why; a dependency a module
/// outside also requires stays runtime; FR-002's directories stay unread.
fn us1_hidden_modules_are_read_and_non_runtime(cases: &Cases) {
    let run = cases.run("hidden-dirs");
    let cdx = run.cdx();
    let reach = cdx_reachable(cdx);
    for (purl, derivation) in [
        (gp(&dep("lint-dep"), "v1.0.0"), "hidden-directory"),
        (gp(&dep("gen-dep"), "v1.0.0"), "hidden-directory"),
        (gp(&dep("ci-dep"), "v1.0.0"), "ci-directory"),
    ] {
        let c = component(cdx, &purl).unwrap_or_else(|| panic!("{purl} missing; have {:?}", golang_purls(cdx)));
        assert_eq!(c["scope"], "excluded", "{purl}: CycloneDX scope");
        assert_eq!(prop(c, DERIVATION), Some(derivation), "{purl}: C62");
        assert_eq!(spdx23_annotation(run.spdx23(), &purl, DERIVATION).as_deref(), Some(derivation), "{purl}: SPDX 2.3 C62");
        assert_eq!(spdx3_annotation(run.spdx3(), &purl, DERIVATION).as_deref(), Some(derivation), "{purl}: SPDX 3 C62");
        assert!(reach.contains(c["bom-ref"].as_str().unwrap()), "{purl} is unreachable");
    }
    for (name, derivation) in [("lint", "hidden-directory"), ("gen", "hidden-directory"), ("citool", "ci-directory")] {
        let main = golang_purls(cdx).into_iter().find(|p| p.contains(&format!("{FX}-{name}@"))).unwrap_or_else(|| panic!("{name}'s main module missing"));
        let c = component(cdx, &main).unwrap();
        assert_eq!(prop(c, DERIVATION), Some(derivation), "{main}");
        assert_eq!(spdx23_annotation(run.spdx23(), &main, DERIVATION).as_deref(), Some(derivation), "{main}: SPDX 2.3 C62");
        assert_eq!(spdx3_annotation(run.spdx3(), &main, DERIVATION).as_deref(), Some(derivation), "{main}: SPDX 3 C62");
        assert!(reach.contains(c["bom-ref"].as_str().unwrap()), "{main} is unreachable");
    }
    let shared = component(cdx, &gp(&dep("shared"), "v1.0.0")).unwrap();
    assert_ne!(shared["scope"], "excluded", "the shared module is also app's, so stays runtime");
    let all = golang_purls(cdx);
    assert!(!all.iter().any(|p| p.contains("waybill-fixture-never")), "FR-002: {all:?}");
    assert!(all.contains(&gp(&dep("store-dep"), "v1.0.0")), "`pkg@1.0.0` is not a module-cache name: {all:?}");
}

/// A module reached through a symlinked dot-directory is read once.
fn us1_a_symlinked_hidden_directory_reads_its_module_once(cases: &Cases) {
    let run = cases.run("symlinked-hidden");
    let all = golang_purls(run.cdx());
    let n = |needle: &str| all.iter().filter(|p| p.contains(needle)).count();
    assert_eq!(n("waybill-fixture-symlint@"), 1, "{all:?}");
    assert_eq!(n("waybill-fixture-sym-dep@"), 1, "{all:?}");
}

// ---------------------------------------------------------------------
// User Story 2: a module with no `go.sum` (#2032)
// ---------------------------------------------------------------------

fn us2_a_module_with_no_go_sum_lists_its_requirements(cases: &Cases) {
    let run = cases.run("no-gosum");
    let cdx = run.cdx();
    let main = golang_purls(cdx).into_iter().find(|p| p.contains(&format!("{FX}-m@"))).unwrap();
    let main_ref = component(cdx, &main).unwrap()["bom-ref"].as_str().unwrap().to_string();
    for (purl, direct) in [(gp(&dep("direct"), "v1.2.0"), true), (gp(&dep("indirect"), "v0.3.0"), false)] {
        let c = component(cdx, &purl).unwrap_or_else(|| panic!("{purl} missing; have {:?}", golang_purls(cdx)));
        assert_eq!(prop(c, "waybill:sbom-tier"), Some("design"), "{purl}");
        assert!(c["hashes"].as_array().is_none_or(Vec::is_empty), "{purl}: no hash claimed");
        // FR-003 as amended: the edges and reason a `go.sum` gives too.
        assert_eq!(deps_of(cdx, &main_ref).contains(c["bom-ref"].as_str().unwrap()), direct, "{purl}: a main-module edge only to a direct requirement");
        let reason = (!direct).then_some("unresolved-indirect-require");
        assert_eq!(prop(c, "waybill:orphan-reason"), reason, "{purl}");
    }
    assert!(prop(component(cdx, &main).unwrap(), "waybill:unresolved-declared-dep").is_none(), "its requirements resolve now");
    // FR-003a: the Go inventory is not claimed complete.
    let gc = cdx["metadata"]["properties"].as_array().unwrap().iter().find(|p| p["name"] == "waybill:graph-completeness").unwrap();
    assert_ne!(gc["value"], "complete", "FR-003a: C104");
}

fn us2_a_workspace_member_and_a_local_replace_are_not_downloads(cases: &Cases) {
    let ws = cases.run("workspace-no-gosum");
    let all = golang_purls(ws.cdx());
    assert!(!all.contains(&gp(&dep("shared"), "v1.0.0")), "the member is its main module, not a download: {all:?}");
    let ext = component(ws.cdx(), &gp(&dep("ext"), "v1.0.0")).unwrap_or_else(|| panic!("ext missing: {all:?}"));
    assert_eq!(prop(ext, "waybill:sbom-tier"), Some("design"));

    let rl = cases.run("replace-local");
    let all = golang_purls(rl.cdx());
    assert!(!all.contains(&gp(&dep("dep"), "v1.0.0")), "a local replacement is the scan's own module: {all:?}");
}

// ---------------------------------------------------------------------
// User Story 3: `+incompatible` beside `/vN` (#2033)
// ---------------------------------------------------------------------

fn us3_a_required_incompatible_version_is_kept_and_residue_is_not(cases: &Cases) {
    let run = cases.run("incompatible");
    let cdx = run.cdx();
    let jwt = dep("jwt");
    let old = gp(&jwt, "v3.2.2+incompatible");
    let v5 = gp(&format!("{jwt}/v5"), "v5.4.0");
    let all = golang_purls(cdx);
    assert!(all.contains(&old) && all.contains(&v5), "both required versions: {all:?}");
    let main = all.iter().find(|p| p.contains(&format!("{FX}-m@"))).unwrap();
    let main_ref = component(cdx, main).unwrap()["bom-ref"].as_str().unwrap().to_string();
    let deps = deps_of(cdx, &main_ref);
    assert!(deps.contains(&old) && deps.contains(&v5), "{deps:?}");

    let res = cases.run("residue");
    let all = golang_purls(res.cdx());
    assert!(all.contains(&v5) && !all.contains(&old), "#256's residue is still dropped: {all:?}");
}
