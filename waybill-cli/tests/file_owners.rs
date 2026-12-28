//! Spec 1973 (#2026, #2027, #2028 in part): which project a file found at a
//! path belongs to, and where a flake's edges go.
//!
//! Every case's three documents were saved at the base commit, before any
//! production change (`WAYBILL_UPDATE_FILE_OWNERS=1` rewrites them), so the
//! change each story makes is a reviewable diff of these files. The
//! assertions per story are below the baselines.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::put;
use common::git_fixture::GitFixture;
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

// ---------------------------------------------------------------------
// Flake locks
// ---------------------------------------------------------------------

const REV_A: &str = "0123456789abcdef0123456789abcdef01234567";
const REV_B: &str = "89abcdef0123456789abcdef0123456789abcdef";
const REV_C: &str = "fedcba9876543210fedcba9876543210fedcba98";
const REV_D: &str = "456789abcdef0123456789abcdef0123456789ab";
const NAR: &str = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
const OWNER: &str = "waybill-fixture";
const OTHER: &str = "waybill-other";

/// One node of a `flake.lock` (v7), a `github` input. `inputs` is the JSON
/// object of its own inputs, or empty.
fn node(key: &str, owner: &str, repo: &str, rev: &str, inputs: &str) -> String {
    let inputs = if inputs.is_empty() { String::new() } else { format!(r#""inputs": {inputs}, "#) };
    format!(
        r#""{key}": {{ {inputs}"locked": {{ "lastModified": 1700000000, "narHash": "{NAR}", "owner": "{owner}", "repo": "{repo}", "rev": "{rev}", "type": "github" }}, "original": {{ "owner": "{owner}", "repo": "{repo}", "type": "github" }} }}"#
    )
}

/// A `flake.lock` of `nodes` whose root node takes `root_inputs` (a JSON
/// object).
fn lock(nodes: &[String], root_inputs: &str) -> String {
    let mut all = nodes.to_vec();
    all.push(format!(r#""root": {{ "inputs": {root_inputs} }}"#));
    format!("{{ \"nodes\": {{ {} }}, \"root\": \"root\", \"version\": 7 }}\n", all.join(", "))
}

/// Root inputs `nixpkgs` and `utils`; `utils` takes `nixpkgs` through
/// `follows` (US2 scenario 3).
fn lock_with_follows() -> String {
    lock(
        &[node("nixpkgs", OWNER, "nixpkgs", REV_A, ""), node("utils", OWNER, "utils", REV_B, r#"{ "nixpkgs": ["nixpkgs"] }"#)],
        r#"{ "nixpkgs": "nixpkgs", "utils": "utils" }"#,
    )
}

/// One root input, `nixpkgs` at `rev`.
fn lock_one(rev: &str) -> String {
    lock(&[node("nixpkgs", OWNER, "nixpkgs", rev, "")], r#"{ "nixpkgs": "nixpkgs" }"#)
}

/// `utils` at `utils_rev` takes `nixpkgs` at `nixpkgs_rev` (US2 scenario 1).
fn lock_utils(utils_rev: &str, nixpkgs_rev: &str) -> String {
    lock(
        &[
            node("nixpkgs", OWNER, "nixpkgs", nixpkgs_rev, ""),
            node("utils", OWNER, "utils", utils_rev, r#"{ "nixpkgs": "nixpkgs" }"#),
        ],
        r#"{ "utils": "utils" }"#,
    )
}

/// Two revisions of `nixpkgs` under two node names; `utils` takes the one
/// whose package URL sorts first (US2 scenario 2).
fn lock_two_revisions() -> String {
    lock(
        &[
            node("nixpkgs", OWNER, "nixpkgs", REV_A, ""),
            node("nixpkgs_2", OWNER, "nixpkgs", REV_B, ""),
            node("utils", OWNER, "utils", REV_C, r#"{ "nixpkgs": "nixpkgs" }"#),
        ],
        r#"{ "nixpkgs": "nixpkgs_2", "utils": "utils" }"#,
    )
}

/// Two repositories named `flake-compat` under two node names; `hooks`
/// takes the one whose package URL sorts first (US2 scenario 4,
/// nix-closure-slacklinker's shape).
fn lock_two_repos() -> String {
    lock(
        &[
            node("flake-compat", OWNER, "flake-compat", REV_A, ""),
            node("flake-compat_2", OTHER, "flake-compat", REV_B, ""),
            node("hooks", OWNER, "hooks", REV_C, r#"{ "flake-compat": "flake-compat" }"#),
        ],
        r#"{ "flake-compat": "flake-compat_2", "hooks": "hooks" }"#,
    )
}

fn gh(owner: &str, repo: &str, rev: &str) -> String {
    format!("pkg:github/{owner}/{repo}@{rev}")
}

// ---------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------

/// A crate `name` with its own `Cargo.lock` in `dir`.
fn crate_with_lock(root: &Path, dir: &str, name: &str) {
    let p = |rel: &str| if dir.is_empty() { rel.to_string() } else { format!("{dir}/{rel}") };
    put(root, &p("Cargo.toml"), format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n").as_bytes());
    put(root, &p("src/lib.rs"), b"");
    put(root, &p("Cargo.lock"), format!("version = 3\n\n[[package]]\nname = \"{name}\"\nversion = \"0.1.0\"\n").as_bytes());
}

/// A cargo virtual workspace at `root` with members `dirs` (each a crate
/// named `waybill-fixture-<last segment>`) and one shared `Cargo.lock`.
fn virtual_workspace(root: &Path, dirs: &[&str]) {
    let members: Vec<String> = dirs.iter().map(|d| format!("\"{d}\"")).collect();
    put(root, "Cargo.toml", format!("[workspace]\nmembers = [{}]\nresolver = \"2\"\n", members.join(", ")).as_bytes());
    let mut lock = String::from("version = 3\n");
    for d in dirs {
        let name = format!("waybill-fixture-{}", d.rsplit('/').next().unwrap());
        put(root, &format!("{d}/Cargo.toml"), format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n").as_bytes());
        put(root, &format!("{d}/src/lib.rs"), b"");
        lock.push_str(&format!("\n[[package]]\nname = \"{name}\"\nversion = \"0.1.0\"\n"));
    }
    put(root, "Cargo.lock", lock.as_bytes());
}

const PACKAGE_JSON: &str = r#"{"name":"waybill-fixture-web","version":"1.0.0"}"#;
const PACKAGE_LOCK: &str = r#"{"name":"waybill-fixture-web","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-web","version":"1.0.0"}}}"#;

const PYPROJECT: &str = "[project]\nname = \"waybill-fixture-py\"\nversion = \"1.0.0\"\ndependencies = []\n";

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Every case, by name: builds the tree under `root`.
fn build(case: &str, root: &Path) {
    match case {
        "crate-flake" => {
            virtual_workspace(root, &["tools/a", "tools/b"]);
            put(root, "tools/a/flake.lock", lock_with_follows().as_bytes());
        }
        "go-flake" => {
            put(root, "svc/go.mod", b"module example.com/waybill-fixture-svc\n\ngo 1.22\n");
            put(root, "svc/main.go", b"package main\n\nfunc main() {}\n");
            put(root, "svc/flake.lock", lock_one(REV_C).as_bytes());
        }
        "haskell-flake" => {
            let base = fixtures_dir().join("closure_role_scope/project");
            for rel in ["waybill-fixture-roleproj.cabal", "flake.lock"] {
                put(root, rel, &std::fs::read(base.join(rel)).unwrap());
            }
        }
        "two-projects-flake" => {
            crate_with_lock(root, "pair", "waybill-fixture-pair");
            put(root, "pair/package.json", PACKAGE_JSON.as_bytes());
            put(root, "pair/package-lock.json", PACKAGE_LOCK.as_bytes());
            put(root, "pair/flake.lock", lock_one(REV_A).as_bytes());
        }
        "two-locks" => {
            crate_with_lock(root, "crate", "waybill-fixture-app");
            put(root, "a/flake.lock", lock_utils(REV_B, REV_A).as_bytes());
            put(root, "b/flake.lock", lock_utils(REV_D, REV_C).as_bytes());
        }
        "one-lock-two-revisions" => {
            crate_with_lock(root, "crate", "waybill-fixture-app");
            put(root, "infra/flake.lock", lock_two_revisions().as_bytes());
        }
        "one-lock-two-repos" => {
            crate_with_lock(root, "crate", "waybill-fixture-app");
            put(root, "infra/flake.lock", lock_two_repos().as_bytes());
        }
        "lone-flake" => {
            crate_with_lock(root, "crate", "waybill-fixture-app");
            put(root, "infra/flake.lock", lock_with_follows().as_bytes());
        }
        "flake-under-project" => {
            crate_with_lock(root, "a", "waybill-fixture-a");
            put(root, "a/nix/flake.lock", lock_one(REV_A).as_bytes());
        }
        "flake-above-project" => {
            crate_with_lock(root, "pkgs/a", "waybill-fixture-a");
            put(root, "flake.lock", lock_one(REV_A).as_bytes());
        }
        "virtual-ws-reqs" => {
            virtual_workspace(root, &["crate-a", "crate-b"]);
            put(root, "requirements.txt", b"waybill-fixture-pydep==1.0.0\n");
            put(root, "dev-requirements.txt", b"waybill-fixture-devdep==2.0.0\n");
        }
        "rooted-ws-reqs" => {
            put(
                root,
                "Cargo.toml",
                b"[package]\nname = \"waybill-fixture-rootpkg\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\nmembers = [\"member\"]\n",
            );
            put(root, "src/lib.rs", b"");
            put(root, "member/Cargo.toml", b"[package]\nname = \"waybill-fixture-member\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
            put(root, "member/src/lib.rs", b"");
            put(
                root,
                "Cargo.lock",
                b"version = 3\n\n[[package]]\nname = \"waybill-fixture-member\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"waybill-fixture-rootpkg\"\nversion = \"0.1.0\"\n",
            );
            put(root, "requirements.txt", b"waybill-fixture-pydep==1.0.0\n");
        }
        "py-dev-reqs" => {
            put(root, "pyproject.toml", PYPROJECT.as_bytes());
            put(root, "dev-requirements.txt", b"waybill-fixture-devdep==2.0.0\n");
            put(root, "requirements-test.txt", b"waybill-fixture-testdep==3.0.0\n");
            put(root, ".ci/lint_requirements.txt", b"waybill-fixture-cidep==4.0.0\n");
        }
        other => panic!("no case {other}"),
    }
}

// ---------------------------------------------------------------------
// Scans
// ---------------------------------------------------------------------

struct Run {
    /// (file name, document), sorted by name.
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

/// A directory on no host's `PATH`: no `go` and no `git`, so every
/// subprocess degrades the same way on every host.
const NO_TOOLS_PATH: &str = "/nonexistent-bin-dir-for-spec-1973";

/// One offline scan of `target`; `path` is the `PATH` it runs with.
fn scan_with(target: &Path, path: &str, home: &Path) -> Run {
    let out = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    cmd.env("HOME", home)
        .env("PATH", path)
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

/// A case's tree, scanned; the masks for its paths.
fn run_case(case: &str) -> (Run, Vec<(String, &'static str)>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(case, &root);
    let home = tempfile::tempdir().unwrap();
    let run = scan_with(&root, NO_TOOLS_PATH, home.path());
    (run, masks(&[(&root, "<root>")]))
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

fn baselines_dir() -> PathBuf {
    fixtures_dir().join("file_owners")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_FILE_OWNERS").is_some()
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

/// Each given path (and its canonical form), longest first, then the
/// system temp directory without its trailing separator.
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

/// Each mask applied, then `tempfile`'s random names (six characters after
/// `.tmp`).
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
    "crate-flake",
    "go-flake",
    "haskell-flake",
    "two-projects-flake",
    "two-locks",
    "one-lock-two-revisions",
    "one-lock-two-repos",
    "lone-flake",
    "flake-under-project",
    "flake-above-project",
    "virtual-ws-reqs",
    "rooted-ws-reqs",
    "py-dev-reqs",
];

/// A case's scan and its masks.
type Scanned = (Run, Vec<(String, &'static str)>);

/// One scan of each of [`CASES`], with its masks.
struct Cases(BTreeMap<&'static str, Scanned>);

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
            ("us1_a_crate_beside_its_flake_owns_it_and_its_siblings_do_not", us1_a_crate_beside_its_flake_owns_it_and_its_siblings_do_not),
            ("us1_a_go_module_beside_its_flake_owns_it", us1_a_go_module_beside_its_flake_owns_it),
            ("us1_a_haskell_project_beside_its_flake_still_owns_it", us1_a_haskell_project_beside_its_flake_still_owns_it),
            ("us1_every_project_in_the_flakes_directory_owns_it", us1_every_project_in_the_flakes_directory_owns_it),
            ("us1_a_flake_with_no_project_is_the_subjects", us1_a_flake_with_no_project_is_the_subjects),
            ("us1_a_project_above_a_flake_owns_it_when_nothing_nearer_does", us1_a_project_above_a_flake_owns_it_when_nothing_nearer_does),
            ("us1_a_project_below_a_flake_does_not_own_it", us1_a_project_below_a_flake_does_not_own_it),
            ("us2_each_locks_edges_reach_its_own_revisions", us2_each_locks_edges_reach_its_own_revisions),
            ("us3_every_requirements_file_the_pip_reader_reads_is_the_projects", us3_every_requirements_file_the_pip_reader_reads_is_the_projects),
            ("us4_a_virtual_workspace_roots_requirements_are_the_subjects", us4_a_virtual_workspace_roots_requirements_are_the_subjects),
            ("us4_a_root_package_owns_its_root_requirements", us4_a_root_package_owns_its_root_requirements),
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

/// The CycloneDX `dependencies` entry of `bom_ref`.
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

/// The package URL of the one component (or subject) whose package URL
/// starts with `prefix`.
fn purl_starting(cdx: &Value, prefix: &str) -> String {
    let mut all: Vec<&Value> = cdx_components(cdx);
    all.push(&cdx["metadata"]["component"]);
    let hits: BTreeSet<String> =
        all.iter().filter_map(|c| c["purl"].as_str()).filter(|p| p.starts_with(prefix)).map(str::to_string).collect();
    assert_eq!(hits.len(), 1, "{prefix}: {hits:?}");
    hits.into_iter().next().unwrap()
}

fn subject_ref(cdx: &Value) -> String {
    cdx["metadata"]["component"]["bom-ref"].as_str().unwrap().to_string()
}

/// The bom-refs the CycloneDX root reaches through `dependencies` and
/// containment, to a fixed point.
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
    let mut queue = VecDeque::from([subject_ref(cdx)]);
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

/// Every flake component (`pkg:github/...` from a `flake.lock`): reachable,
/// and its orphan reason.
fn flake_reach(cdx: &Value) -> BTreeMap<String, (bool, Option<String>)> {
    let reach = cdx_reachable(cdx);
    cdx_components(cdx)
        .into_iter()
        .filter(|c| prop(c, "waybill:source-files").is_some_and(|s| s.contains("flake.lock")))
        .map(|c| {
            let p = c["purl"].as_str().unwrap().to_string();
            (p, (reach.contains(c["bom-ref"].as_str().unwrap()), prop(c, "waybill:orphan-reason").map(str::to_string)))
        })
        .collect()
}

fn spdx23_id(doc: &Value, purl: &str) -> String {
    doc["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["externalRefs"].as_array().into_iter().flatten().any(|r| r["referenceLocator"] == purl))
        .unwrap_or_else(|| panic!("no SPDX 2.3 package for {purl}"))["SPDXID"]
        .as_str()
        .unwrap()
        .to_string()
}

fn spdx3_id(doc: &Value, purl: &str) -> String {
    doc["@graph"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["software_packageUrl"] == purl)
        .unwrap_or_else(|| panic!("no SPDX 3 package for {purl}"))["spdxId"]
        .as_str()
        .unwrap()
        .to_string()
}

/// FR-008: `owner` depends on `input` with build scope, in all three formats.
/// `owner` is a package URL, or `None` for the document's subject.
fn assert_build_edge(run: &Run, owner: Option<&str>, input: &str, label: &str) {
    let cdx = run.cdx();
    let from = owner.map_or_else(|| subject_ref(cdx), str::to_string);
    assert!(deps_of(cdx, &from).contains(input), "{label}: CycloneDX {from} does not depend on {input}");
    let c = cdx_components(cdx).into_iter().find(|c| c["purl"] == input).unwrap();
    assert_eq!(c["scope"], "excluded", "{label}: CycloneDX scope of {input}");

    let s2 = run.spdx23();
    let from2 = match owner {
        Some(p) => spdx23_id(s2, p),
        None => s2["documentDescribes"][0].as_str().unwrap().to_string(),
    };
    let to2 = spdx23_id(s2, input);
    assert!(
        s2["relationships"].as_array().unwrap().iter().any(|r| r["spdxElementId"] == to2.as_str()
            && r["relationshipType"] == "BUILD_DEPENDENCY_OF"
            && r["relatedSpdxElement"] == from2.as_str()),
        "{label}: SPDX 2.3 has no {to2} BUILD_DEPENDENCY_OF {from2}"
    );

    let s3 = run.spdx3();
    let graph = s3["@graph"].as_array().unwrap();
    let from3 = match owner {
        Some(p) => spdx3_id(s3, p),
        None => graph.iter().find(|e| e["type"] == "SpdxDocument").unwrap()["rootElement"][0].as_str().unwrap().to_string(),
    };
    let to3 = spdx3_id(s3, input);
    assert!(
        graph.iter().any(|e| e["type"] == "LifecycleScopedRelationship"
            && e["relationshipType"] == "dependsOn"
            && e["scope"] == "build"
            && e["from"] == from3.as_str()
            && e["to"].as_array().into_iter().flatten().any(|t| t == to3.as_str())),
        "{label}: SPDX 3 has no build-scoped dependsOn {from3} -> {to3}"
    );
}

/// `owner` (a package URL) does not depend on `input` in CycloneDX.
fn assert_no_edge(cdx: &Value, owner: &str, input: &str, label: &str) {
    assert!(!deps_of(cdx, owner).contains(input), "{label}: {owner} depends on {input}");
}

// ---------------------------------------------------------------------
// User Story 1: a flake belongs to the project beside it (#2026)
// ---------------------------------------------------------------------

fn us1_a_crate_beside_its_flake_owns_it_and_its_siblings_do_not(cases: &Cases) {
    let run = cases.run("crate-flake");
    let a = purl_starting(run.cdx(), "pkg:cargo/waybill-fixture-a@");
    let b = purl_starting(run.cdx(), "pkg:cargo/waybill-fixture-b@");
    for input in [gh(OWNER, "nixpkgs", REV_A), gh(OWNER, "utils", REV_B)] {
        assert_build_edge(run, Some(&a), &input, "crate-flake");
        assert_no_edge(run.cdx(), &b, &input, "crate-flake");
        assert_no_edge(run.cdx(), &subject_ref(run.cdx()), &input, "crate-flake: the subject");
    }
}

fn us1_a_go_module_beside_its_flake_owns_it(cases: &Cases) {
    let run = cases.run("go-flake");
    let svc = purl_starting(run.cdx(), "pkg:golang/example.com/waybill-fixture-svc@");
    assert_build_edge(run, Some(&svc), &gh(OWNER, "nixpkgs", REV_C), "go-flake");
}

fn us1_a_haskell_project_beside_its_flake_still_owns_it(cases: &Cases) {
    let run = cases.run("haskell-flake");
    for (p, (reached, reason)) in flake_reach(run.cdx()) {
        assert!(reached && reason.is_none(), "haskell-flake: {p}");
    }
}

fn us1_every_project_in_the_flakes_directory_owns_it(cases: &Cases) {
    let run = cases.run("two-projects-flake");
    let input = gh(OWNER, "nixpkgs", REV_A);
    for prefix in ["pkg:cargo/waybill-fixture-pair@", "pkg:npm/waybill-fixture-web@"] {
        let p = purl_starting(run.cdx(), prefix);
        if p == run.cdx()["metadata"]["component"]["purl"] {
            assert_build_edge(run, None, &input, "two-projects-flake: the promoted root");
        } else {
            assert_build_edge(run, Some(&p), &input, "two-projects-flake");
        }
    }
}

fn us1_a_flake_with_no_project_is_the_subjects(cases: &Cases) {
    let run = cases.run("lone-flake");
    for input in [gh(OWNER, "nixpkgs", REV_A), gh(OWNER, "utils", REV_B)] {
        assert_build_edge(run, None, &input, "lone-flake");
    }
    for (p, (reached, reason)) in flake_reach(run.cdx()) {
        assert!(reached && reason.is_none(), "lone-flake: {p} reached={reached} reason={reason:?}");
    }
}

fn us1_a_project_above_a_flake_owns_it_when_nothing_nearer_does(cases: &Cases) {
    let run = cases.run("flake-under-project");
    let a = purl_starting(run.cdx(), "pkg:cargo/waybill-fixture-a@");
    let input = gh(OWNER, "nixpkgs", REV_A);
    if a == run.cdx()["metadata"]["component"]["purl"] {
        assert_build_edge(run, None, &input, "flake-under-project: the promoted root");
    } else {
        assert_build_edge(run, Some(&a), &input, "flake-under-project");
    }
}

fn us1_a_project_below_a_flake_does_not_own_it(cases: &Cases) {
    let run = cases.run("flake-above-project");
    let input = gh(OWNER, "nixpkgs", REV_A);
    let a = purl_starting(run.cdx(), "pkg:cargo/waybill-fixture-a@");
    if a != run.cdx()["metadata"]["component"]["purl"] {
        assert_no_edge(run.cdx(), &a, &input, "flake-above-project");
    }
    assert_build_edge(run, None, &input, "flake-above-project");
}

/// FR-002: a directory holding only a git submodule gives the flake to the
/// submodule. Not a baseline: the submodule's commit depends on the clock.
#[test]
fn us1_a_submodule_owns_a_flake_in_its_directory() {
    let fx = GitFixture::new();
    fx.repo("dep");
    fx.write("dep/flake.lock", &lock_one(REV_A));
    let dep = fx.path("dep");
    fx.git(&dep, &["add", "flake.lock"]);
    fx.git(&dep, &["commit", "-q", "-m", "flake"]);
    fx.repo("app");
    fx.add_submodule("app", "dep", "third_party/waybill-fixture-dep");
    let app = fx.path("app");
    crate_with_lock(&app, "crate", "waybill-fixture-app");
    let path = std::env::var("PATH").unwrap_or_default();
    let run = scan_with(&app, &path, &fx.home());
    let cdx = run.cdx();
    let sub = cdx_components(cdx)
        .into_iter()
        .find(|c| prop(c, "waybill:source-mechanism") == Some("git-submodule"))
        .expect("a submodule component");
    let sub_ref = sub["bom-ref"].as_str().unwrap();
    assert!(deps_of(cdx, sub_ref).contains(&gh(OWNER, "nixpkgs", REV_A)), "{:?}", deps_of(cdx, sub_ref));
}

// ---------------------------------------------------------------------
// User Story 2: a flake's edges land on the revision its lock pins (#2027)
// ---------------------------------------------------------------------

/// `follows` resolved: a string names a node; an array is a path from the
/// root node.
fn resolve<'a>(lock: &'a Value, edge: &'a Value) -> &'a str {
    if let Some(s) = edge.as_str() {
        return s;
    }
    let mut cur = lock["root"].as_str().unwrap();
    for seg in edge.as_array().unwrap() {
        let next = &lock["nodes"][cur]["inputs"][seg.as_str().unwrap()];
        cur = resolve(lock, next);
    }
    cur
}

fn node_purl(lock: &Value, key: &str) -> String {
    let l = &lock["nodes"][key]["locked"];
    gh(l["owner"].as_str().unwrap(), l["repo"].as_str().unwrap(), l["rev"].as_str().unwrap())
}

/// `flake_edges.py` in Rust: every node-to-input edge of each lock, against
/// the document's `dependencies`. Returns the edges that are not right.
fn wrong_edges(cdx: &Value, locks: &[String]) -> Vec<(String, String)> {
    let mut bad = Vec::new();
    for text in locks {
        let lock: Value = serde_json::from_str(text).unwrap();
        let root = lock["root"].as_str().unwrap();
        for (key, node) in lock["nodes"].as_object().unwrap() {
            if key == root {
                continue;
            }
            let src = node_purl(&lock, key);
            for edge in node["inputs"].as_object().into_iter().flatten().map(|(_, e)| e) {
                let tgt = node_purl(&lock, resolve(&lock, edge));
                if !deps_of(cdx, &src).contains(&tgt) {
                    bad.push((src.clone(), tgt));
                }
            }
        }
    }
    bad
}

fn us2_each_locks_edges_reach_its_own_revisions(cases: &Cases) {
    for (case, locks) in [
        ("two-locks", vec![lock_utils(REV_B, REV_A), lock_utils(REV_D, REV_C)]),
        ("one-lock-two-revisions", vec![lock_two_revisions()]),
        ("crate-flake", vec![lock_with_follows()]),
        ("one-lock-two-repos", vec![lock_two_repos()]),
    ] {
        let run = cases.run(case);
        let bad = wrong_edges(run.cdx(), &locks);
        assert!(bad.is_empty(), "{case}: edges not on their own lock's node: {bad:?}");
    }
}

// ---------------------------------------------------------------------
// User Story 3: every requirements file the scan reads is connected (#2028)
// ---------------------------------------------------------------------

fn us3_every_requirements_file_the_pip_reader_reads_is_the_projects(cases: &Cases) {
    let run = cases.run("py-dev-reqs");
    let cdx = run.cdx();
    let reach = cdx_reachable(cdx);
    for name in ["devdep@2.0.0", "testdep@3.0.0", "cidep@4.0.0"] {
        let purl = format!("pkg:pypi/waybill-fixture-{name}");
        let c = cdx_components(cdx).into_iter().find(|c| c["purl"] == purl.as_str()).unwrap_or_else(|| panic!("{purl} missing"));
        assert!(reach.contains(c["bom-ref"].as_str().unwrap()), "{purl} is unreachable");
        assert!(prop(c, "waybill:orphan-reason").is_none(), "{purl} has an orphan reason");
    }
}

// ---------------------------------------------------------------------
// User Story 4: a file at a virtual-workspace root (FR-003, FR-004)
// ---------------------------------------------------------------------

fn us4_a_virtual_workspace_roots_requirements_are_the_subjects(cases: &Cases) {
    let run = cases.run("virtual-ws-reqs");
    let cdx = run.cdx();
    let root = subject_ref(cdx);
    for dep in ["pkg:pypi/waybill-fixture-pydep@1.0.0", "pkg:pypi/waybill-fixture-devdep@2.0.0"] {
        assert!(deps_of(cdx, &root).contains(dep), "the subject does not depend on {dep}");
        for c in ["pkg:cargo/waybill-fixture-crate-a@", "pkg:cargo/waybill-fixture-crate-b@"] {
            assert_no_edge(cdx, &purl_starting(cdx, c), dep, "virtual-ws-reqs");
        }
    }
}

fn us4_a_root_package_owns_its_root_requirements(cases: &Cases) {
    let run = cases.run("rooted-ws-reqs");
    let cdx = run.cdx();
    let rootpkg = purl_starting(cdx, "pkg:cargo/waybill-fixture-rootpkg@");
    let dep = "pkg:pypi/waybill-fixture-pydep@1.0.0";
    let from = if rootpkg == cdx["metadata"]["component"]["purl"] { subject_ref(cdx) } else { rootpkg };
    assert!(deps_of(cdx, &from).contains(dep), "{from} does not depend on {dep}");
    assert_no_edge(cdx, &purl_starting(cdx, "pkg:cargo/waybill-fixture-member@"), dep, "rooted-ws-reqs");
}
