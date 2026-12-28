//! Spec 1972 (#2022, #1980, #2014): which component a document is about,
//! and what its root reaches.
//!
//! Every case's three documents were saved at the base commit `f5a72129`,
//! before any production change (`WAYBILL_UPDATE_SUBJECT_AND_REACH=1`
//! rewrites them), so the change each story makes is a reviewable diff of
//! these files. The assertions per story are below the baselines.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{put, zip};
use common::synthetic_image::{build_synthetic_image, ImageFile};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

// ---------------------------------------------------------------------
// JARs
// ---------------------------------------------------------------------

fn props(group: &str, artifact: &str, version: &str) -> String {
    format!("groupId={group}\nartifactId={artifact}\nversion={version}\n")
}

fn pom_path(group: &str, artifact: &str) -> String {
    format!("META-INF/maven/{group}/{artifact}/pom.properties")
}

/// A JAR with one coordinate.
fn plain_jar(group: &str, artifact: &str, version: &str) -> Vec<u8> {
    let p = props(group, artifact, version);
    zip(&[(&pom_path(group, artifact), p.as_bytes())])
}

/// A JAR with one coordinate and a `Main-Class` manifest.
fn executable_jar(group: &str, artifact: &str, version: &str) -> Vec<u8> {
    let p = props(group, artifact, version);
    let manifest = "Manifest-Version: 1.0\nMain-Class: dev.waybill.fixture.Main\n";
    zip(&[("META-INF/MANIFEST.MF", manifest.as_bytes()), (&pom_path(group, artifact), p.as_bytes())])
}

/// A fat JAR: its own coordinate and one vendored coordinate.
fn fat_jar(group: &str, artifact: &str, version: &str) -> Vec<u8> {
    let own = props(group, artifact, version);
    let vendored = props("dev.waybill.fixture", "waybill-fixture-vendored", "3.0");
    zip(&[
        (&pom_path(group, artifact), own.as_bytes()),
        (&pom_path("dev.waybill.fixture", "waybill-fixture-vendored"), vendored.as_bytes()),
    ])
}

const GROUP: &str = "dev.waybill.fixture";

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

const REV_A: &str = "0123456789abcdef0123456789abcdef01234567";
const REV_B: &str = "89abcdef0123456789abcdef0123456789abcdef";
const REV_C: &str = "fedcba9876543210fedcba9876543210fedcba98";
const NAR: &str = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

fn flake_node(repo: &str, rev: &str, inputs: &str) -> String {
    format!(
        r#""{repo}": {{ {inputs}"locked": {{ "lastModified": 1700000000, "narHash": "{NAR}", "owner": "waybill-fixture", "repo": "{repo}", "rev": "{rev}", "type": "github" }}, "original": {{ "owner": "waybill-fixture", "repo": "{repo}", "type": "github" }} }}"#
    )
}

/// A `flake.lock`: the root node takes `nixpkgs` and `utils`; `utils` takes
/// `systems`. With `orphan`, a fourth node nothing references.
fn flake_lock(orphan: bool) -> String {
    let mut nodes = vec![
        flake_node("nixpkgs", REV_A, ""),
        flake_node("utils", REV_B, r#""inputs": { "systems": "systems" }, "#),
        flake_node("systems", REV_C, ""),
        r#""root": { "inputs": { "nixpkgs": "nixpkgs", "utils": "utils" } }"#.to_string(),
    ];
    if orphan {
        nodes.push(flake_node("orphan", REV_A, ""));
    }
    format!("{{ \"nodes\": {{ {} }}, \"root\": \"root\", \"version\": 7 }}\n", nodes.join(", "))
}

const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";
const CHECKSUM: &str = "3c2f6d0bf1d2e5a3c4b5a6978877665544332211ffeeddccbbaa998877665544";

/// A cargo crate `waybill-fixture-app`, depending on one crates.io crate
/// unless `no_deps`.
fn cargo_crate(root: &Path, dir: &str, no_deps: bool) {
    let p = |rel: &str| if dir.is_empty() { rel.to_string() } else { format!("{dir}/{rel}") };
    put(root, &p("Cargo.toml"), b"[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    put(root, &p("src/main.rs"), b"fn main() {}\n");
    let lock = if no_deps {
        "version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\n".to_string()
    } else {
        format!(
            "version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndependencies = [\n \"waybill-fixture-dep\",\n]\n\n[[package]]\nname = \"waybill-fixture-dep\"\nversion = \"1.2.0\"\nsource = \"{CRATES_IO}\"\nchecksum = \"{CHECKSUM}\"\n"
        )
    };
    put(root, &p("Cargo.lock"), lock.as_bytes());
}

const GO_SUM_LIB: &str = "github.com/waybill-fixture/lib v1.0.0 h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\ngithub.com/waybill-fixture/lib v1.0.0/go.mod h1:BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB=\n";

/// A Go module with one direct requirement, `extra_require` added to its
/// `require` block and `extra_sum` to its `go.sum`.
fn go_module(root: &Path, dir: &str, name: &str, extra_require: &str, extra_sum: &str) {
    let go_mod = format!(
        "module example.com/{name}\n\ngo 1.22\n\nrequire (\n\tgithub.com/waybill-fixture/lib v1.0.0\n{extra_require})\n"
    );
    put(root, &format!("{dir}/go.mod"), go_mod.as_bytes());
    put(root, &format!("{dir}/go.sum"), format!("{GO_SUM_LIB}{extra_sum}").as_bytes());
    put(root, &format!("{dir}/main.go"), b"package main\n\nfunc main() {}\n");
}

fn x_text_sum(v: &str) -> String {
    format!(
        "golang.org/x/text {v} h1:CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC=\ngolang.org/x/text {v}/go.mod h1:DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD=\n"
    )
}

const GEMFILE_LOCK: &str = "GEM\n  remote: https://rubygems.org/\n  specs:\n    waybill-fixture-a (1.0.0)\n      waybill-fixture-b (>= 1.0)\n    waybill-fixture-b (1.1.0)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  waybill-fixture-a\n\nBUNDLED WITH\n   2.5.0\n";

/// Every case, by name: builds the tree under `root`.
fn build(case: &str, root: &Path) {
    match case {
        "cellar" => {
            put(root, "appA/lib/waybill-fixture-cli-1.0.jar", &executable_jar(GROUP, "waybill-fixture-cli", "1.0"));
            put(root, "appB/lib/waybill-fixture-tool-2.0.jar", &fat_jar(GROUP, "waybill-fixture-tool", "2.0"));
        }
        "root-target" => {
            put(root, "target/waybill-fixture-app-1.0.0.jar", &plain_jar(GROUP, "waybill-fixture-app", "1.0.0"));
        }
        "target-name" => {
            put(root, "lib/waybill-fixture-root-1.0.jar", &plain_jar(GROUP, "waybill-fixture-root", "1.0"));
            put(root, "other/waybill-fixture-root-2.0.jar", &plain_jar("dev.waybill.other", "waybill-fixture-root", "2.0"));
        }
        "nested-target" => {
            put(root, "sub/target/waybill-fixture-sub-1.0.jar", &plain_jar(GROUP, "waybill-fixture-sub", "1.0"));
        }
        "projects" => {
            cargo_crate(root, "crate", false);
            go_module(root, "gomod", "waybill-fixture-svc", "", "");
            put(root, "infra/flake.lock", flake_lock(false).as_bytes());
        }
        "lockfile-only" => {
            put(root, "Gemfile.lock", GEMFILE_LOCK.as_bytes());
        }
        "lone-module-no-deps" => {
            // A crate with no dependencies, and a lockfile no project
            // encloses: until spec 1972 the promoted crate, having no edges,
            // attached the stray gems.
            cargo_crate(root, "app", true);
            put(root, "other/Gemfile.lock", GEMFILE_LOCK.as_bytes());
        }
        "flake-unreferenced" => {
            cargo_crate(root, "crate", false);
            put(root, "infra/flake.lock", flake_lock(true).as_bytes());
        }
        "anchored" => {
            // Projects, and requirements declared at the scan root: spec
            // 1537's anchor, which the root reaches whatever the gate.
            cargo_crate(root, "crate", false);
            go_module(root, "gomod", "waybill-fixture-svc", "", "");
            put(root, "requirements.txt", b"waybill-fixture-pinned==1.0.0\n");
        }
        "go-indirect" => {
            go_module(root, "a", "waybill-fixture-a", "\tgolang.org/x/text v0.3.0 // indirect\n", &x_text_sum("v0.3.0"));
            go_module(root, "b", "waybill-fixture-b", "\tgolang.org/x/text v0.2.0\n", &x_text_sum("v0.2.0"));
        }
        other => panic!("no case {other}"),
    }
}

fn image(case: &str) -> (tempfile::TempDir, PathBuf) {
    let mut files = vec![ImageFile {
        path: "opt/app/waybill-fixture-cli-1.0.jar",
        content: executable_jar(GROUP, "waybill-fixture-cli", "1.0"),
    }];
    if case == "image-two-jars" {
        files.push(ImageFile {
            path: "opt/app/waybill-fixture-tool-2.0.jar",
            content: fat_jar(GROUP, "waybill-fixture-tool", "2.0"),
        });
    }
    build_synthetic_image(&files)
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
const NO_TOOLS_PATH: &str = "/nonexistent-bin-dir-for-spec-1972";

/// One offline scan of `target` (`--path`, or `--image` when `image`), with
/// `extra` arguments.
fn scan(target: &Path, image: bool, extra: &[&str]) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    cmd.env("HOME", home.path())
        .env("PATH", NO_TOOLS_PATH)
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env_remove("RUST_LOG")
        .env_remove("WAYBILL_CYCLONEDX_VERSION")
        .env_remove("WAYBILL_PKG_ALIAS")
        .args(["--offline", "sbom", "scan", "--no-deep-hash", "--no-deps-dev", "--no-clearly-defined"])
        .arg(if image { "--image" } else { "--path" })
        .arg(target)
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"]);
    for (fmt, name) in [("cyclonedx-json", "o.cdx.json"), ("spdx-2.3-json", "o.spdx.json"), ("spdx-3-json", "o.spdx3.json")] {
        cmd.arg("--output").arg(format!("{fmt}={}", out.path().join(name).display()));
    }
    cmd.args(extra);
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

/// The root flags each variant passes.
fn variant_args(variant: &str) -> Vec<&'static str> {
    match variant {
        "none" => vec![],
        "root-name" => vec!["--root-name", "waybill-fixture-named"],
        "root-purl" => vec!["--root-purl", "pkg:cargo/waybill-fixture-app@0.1.0"],
        other => panic!("no variant {other}"),
    }
}

/// A case's tree, scanned with a variant's flags; the masks for its paths.
fn run_case(case: &str, variant: &str) -> (Run, Vec<(String, &'static str)>) {
    let args = variant_args(variant);
    if case.starts_with("image-") {
        let (dir, tarball) = image(case);
        let run = scan(&tarball, true, &args);
        return (run, masks(&[(dir.path(), "<image>")]));
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(case, &root);
    let run = scan(&root, false, &args);
    (run, masks(&[(&root, "<root>")]))
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/subject_and_reach")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_SUBJECT_AND_REACH").is_some()
}

/// The saved baseline is `want`, this run's document is `actual`
/// (`assert_eq!`'s left and right).
fn check(name: &str, actual: &str) {
    let path = fixtures().join(name);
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

/// A scan and its masks.
type Scanned = (Run, Vec<(String, &'static str)>);

/// Scans of cases, one per (case, variant), with their masks: what the
/// baselines and the user-story checks below read (spec 2022: each such scan
/// was made by a baseline test and again by the stories' tests).
struct Cases(BTreeMap<(&'static str, &'static str), Scanned>);

impl Cases {
    fn scan(pairs: &[(&'static str, &'static str)]) -> Cases {
        Cases(pairs.iter().map(|&(case, variant)| ((case, variant), run_case(case, variant))).collect())
    }

    /// `case`'s scan under `variant`, and its masks.
    fn entry(&self, case: &str, variant: &str) -> &Scanned {
        self.0
            .iter()
            .find(|((c, v), _)| *c == case && *v == variant)
            .map(|(_, e)| e)
            .unwrap_or_else(|| panic!("{case}/{variant} was not scanned"))
    }

    fn run(&self, case: &str, variant: &str) -> &Run {
        &self.entry(case, variant).0
    }
}

/// `case`'s scan under `variant`, compared with its saved baseline.
fn baseline<'a>(cases: &'a Cases, case: &str, variant: &str) -> &'a Run {
    let (run, masks) = cases.entry(case, variant);
    for (name, doc) in &run.docs {
        let v = mask_nondeterministic(doc);
        let text = masked(masks, &(serde_json::to_string_pretty(&v).unwrap() + "\n"));
        check(&format!("{case}/{variant}/{name}"), &text);
    }
    run
}

/// [`baseline`] for each variant of `case`; then FR-007 (US3): naming the
/// root changes no component's reach, `none` against each other variant.
/// Spec 2022: `us3_naming_the_root_changes_nothing` ran these scans again.
fn baselines_with_the_same_reach(cases: &Cases, case: &str, variants: &[&str]) {
    let runs: Vec<&Run> = variants.iter().map(|v| baseline(cases, case, v)).collect();
    for (b, rb) in variants.iter().zip(&runs).skip(1) {
        assert_same_reach(case, variants[0], runs[0], b, rb);
    }
}

fn baseline_cellar(cases: &Cases) {
    baseline(cases, "cellar", "none");
}

fn baseline_root_target(cases: &Cases) {
    baseline(cases, "root-target", "none");
}

fn baseline_target_name(cases: &Cases) {
    baseline(cases, "target-name", "none");
}

fn baseline_nested_target(cases: &Cases) {
    baseline(cases, "nested-target", "none");
}

fn baseline_image_one_jar(cases: &Cases) {
    baseline(cases, "image-one-jar", "none");
}

fn baseline_image_two_jars(cases: &Cases) {
    baseline(cases, "image-two-jars", "none");
}

fn baseline_projects(cases: &Cases) {
    baselines_with_the_same_reach(cases, "projects", &["none", "root-name", "root-purl"]);
}

fn baseline_lockfile_only(cases: &Cases) {
    baselines_with_the_same_reach(cases, "lockfile-only", &["none", "root-name"]);
}

fn baseline_lone_module_no_deps(cases: &Cases) {
    baselines_with_the_same_reach(cases, "lone-module-no-deps", &["none", "root-name"]);
}

fn baseline_flake_unreferenced(cases: &Cases) {
    baseline(cases, "flake-unreferenced", "none");
}

fn baseline_go_indirect(cases: &Cases) {
    baselines_with_the_same_reach(cases, "go-indirect", &["none", "root-name"]);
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

/// Every `pkg:maven` package URL among the CycloneDX components (not the
/// subject).
fn maven_components(cdx: &Value) -> BTreeSet<String> {
    cdx_components(cdx)
        .into_iter()
        .filter_map(|c| c["purl"].as_str())
        .filter(|p| p.starts_with("pkg:maven/"))
        .map(str::to_string)
        .collect()
}

/// The bom-refs the CycloneDX root reaches through `dependencies`, the root
/// included; a reached component's nested components count as reached.
fn cdx_reachable(cdx: &Value) -> BTreeSet<String> {
    let root = cdx["metadata"]["component"]["bom-ref"].as_str().unwrap().to_string();
    let edges: HashMap<&str, Vec<&str>> = cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| {
            let to = d["dependsOn"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            (d["ref"].as_str().unwrap(), to)
        })
        .collect();
    // Edges and containment to a fixed point, as the classifier reaches.
    let mut children: HashMap<String, Vec<String>> = HashMap::new();
    for c in cdx_components(cdx) {
        let r = c["bom-ref"].as_str().unwrap_or("").to_string();
        for n in c["components"].as_array().into_iter().flatten() {
            children.entry(r.clone()).or_default().push(n["bom-ref"].as_str().unwrap_or("").to_string());
        }
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut queue = VecDeque::from([root]);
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

/// Each component's package URL (or bom-ref) mapped to its orphan reason,
/// and whether it is reachable, from the CycloneDX document.
fn cdx_reach_and_reasons(cdx: &Value) -> BTreeMap<String, (bool, Option<String>)> {
    let reach = cdx_reachable(cdx);
    cdx_components(cdx)
        .into_iter()
        .filter(|c| prop(c, "waybill:component-tier") != Some("file"))
        .map(|c| {
            let key = c["purl"].as_str().or(c["bom-ref"].as_str()).unwrap().to_string();
            let reached = reach.contains(c["bom-ref"].as_str().unwrap());
            (key, (reached, prop(c, "waybill:orphan-reason").map(str::to_string)))
        })
        .collect()
}


fn subject_purl(run: &Run) -> String {
    run.cdx()["metadata"]["component"]["purl"].as_str().unwrap().to_string()
}

// ---------------------------------------------------------------------
// User Story 1: a directory is not one of its JARs (#2022)
// ---------------------------------------------------------------------

const CLI: &str = "pkg:maven/dev.waybill.fixture/waybill-fixture-cli@1.0";
const TOOL: &str = "pkg:maven/dev.waybill.fixture/waybill-fixture-tool@2.0";

fn us1_a_directory_of_applications_is_not_one_of_its_jars(cases: &Cases) {
    let run = cases.run("cellar", "none");
    assert_eq!(subject_purl(run), "pkg:generic/waybill-fixture-root@0.0.0");
    let maven = maven_components(run.cdx());
    assert!(maven.contains(CLI) && maven.contains(TOOL), "{maven:?}");
}

fn us1_the_roots_own_target_jar_is_the_subject(cases: &Cases) {
    let run = cases.run("root-target", "none");
    assert_eq!(subject_purl(run), "pkg:maven/dev.waybill.fixture/waybill-fixture-app@1.0.0");
    assert!(maven_components(run.cdx()).is_empty(), "the subject is not also a component");
}

fn us1_a_target_name_match_is_the_subject_and_a_second_stays_a_component(cases: &Cases) {
    let run = cases.run("target-name", "none");
    let first = "pkg:maven/dev.waybill.fixture/waybill-fixture-root@1.0";
    let second = "pkg:maven/dev.waybill.other/waybill-fixture-root@2.0";
    let subject = subject_purl(run);
    assert!(subject == first || subject == second, "{subject}");
    let other = if subject == first { second } else { first };
    let maven = maven_components(run.cdx());
    assert!(maven.contains(other) && !maven.contains(&subject), "{maven:?}");
}

fn us1_a_nested_projects_target_jar_is_a_component(cases: &Cases) {
    let run = cases.run("nested-target", "none");
    assert_eq!(subject_purl(run), "pkg:generic/waybill-fixture-root@0.0.0");
    assert!(maven_components(run.cdx()).contains("pkg:maven/dev.waybill.fixture/waybill-fixture-sub@1.0"));
}

fn us1_an_image_keeps_its_jars_and_stays_the_subject(cases: &Cases) {
    for (case, want) in [("image-one-jar", vec![CLI]), ("image-two-jars", vec![CLI, TOOL])] {
        let run = cases.run(case, "none");
        assert_eq!(subject_purl(run), "pkg:generic/waybill-perf:latest@0.0.0", "{case}");
        let maven = maven_components(run.cdx());
        for p in want {
            assert!(maven.contains(p), "{case}: {p} missing from {maven:?}");
        }
    }
}

// ---------------------------------------------------------------------
// User Story 2: one subject in every format (#1980)
// ---------------------------------------------------------------------

fn us2_one_subject_in_every_format(cases: &Cases) {
    let run = cases.run("root-target", "none");
    let purl = "pkg:maven/dev.waybill.fixture/waybill-fixture-app@1.0.0";
    let cdx = run.cdx();
    assert_eq!(cdx["metadata"]["component"]["bom-ref"], purl);
    assert!(
        cdx["dependencies"].as_array().unwrap().iter().any(|d| d["ref"] == purl),
        "the root's dependencies entry uses the subject's reference"
    );
    let spdx = run.spdx23();
    let described = spdx["documentDescribes"][0].as_str().unwrap();
    let pkg = spdx["packages"].as_array().unwrap().iter().find(|p| p["SPDXID"] == described).unwrap();
    assert!(
        pkg["externalRefs"].as_array().unwrap().iter().any(|r| r["referenceLocator"] == purl),
        "SPDX 2.3 describes {pkg}"
    );
    let spdx3 = run.spdx3();
    let graph = spdx3["@graph"].as_array().unwrap();
    let doc = graph.iter().find(|e| e["type"] == "SpdxDocument").unwrap();
    let root = doc["rootElement"][0].as_str().unwrap();
    let root_pkg = graph.iter().find(|e| e["spdxId"] == root).unwrap();
    assert_eq!(root_pkg["software_packageUrl"], purl);
}

// ---------------------------------------------------------------------
// User Story 3: naming the root changes nothing (#2014)
// ---------------------------------------------------------------------

/// FR-007: the same reachability and reasons for every component both
/// documents list (with `--root-purl` the crate is the root, not a
/// component).
fn assert_same_reach(case: &str, a: &str, ra: &Run, b: &str, rb: &Run) {
    let ma = cdx_reach_and_reasons(ra.cdx());
    let mb = cdx_reach_and_reasons(rb.cdx());
    for (k, va) in &ma {
        if let Some(vb) = mb.get(k) {
            assert_eq!(va, vb, "{case}: {k} differs between {a} (left) and {b} (right)");
        }
    }
}

/// FR-006: in a scan with projects, what no project reaches is not tied to
/// the root, and each one is explained.
fn us3_a_stray_component_is_unreachable_with_a_reason(cases: &Cases) {
    // Spec 1973: `projects`' flake is now the subject's, so its stray
    // components were its inputs; `flake-unreferenced` keeps one.
    for (case, v) in [("flake-unreferenced", "none"), ("lone-module-no-deps", "none")] {
        let run = cases.run(case, v);
        let reach = cdx_reach_and_reasons(run.cdx());
        let stray: Vec<_> = reach.iter().filter(|(_, (r, _))| !r).collect();
        assert!(!stray.is_empty(), "{case}: nothing stray");
        for (k, (_, reason)) in stray {
            assert!(reason.is_some(), "{case}: {k} is unreachable with no reason");
        }
    }
}

/// FR-006a: with no project, or in an image, the root reaches every
/// graph-top, named or not.
fn us3_without_a_project_the_root_reaches_every_graph_top(cases: &Cases) {
    for (case, v) in [("lockfile-only", "none"), ("lockfile-only", "root-name"), ("image-one-jar", "none")] {
        let run = cases.run(case, v);
        for (k, (reached, _)) in cdx_reach_and_reasons(run.cdx()) {
            assert!(reached, "{case}/{v}: {k} is unreachable");
        }
    }
}

// ---------------------------------------------------------------------
// User Story 4: reasons say why
// ---------------------------------------------------------------------

fn reason_of(run: &Run, purl: &str) -> Option<String> {
    cdx_reach_and_reasons(run.cdx()).get(purl).and_then(|(_, r)| r.clone())
}

fn flake(repo: &str, rev: &str) -> String {
    format!("pkg:github/waybill-fixture/{repo}@{rev}")
}

/// FR-010, since spec 1973: a flake no project owns is the subject's, so
/// its referenced inputs are reached and carry no reason, named or not.
fn us4_a_flake_no_project_owns_is_the_subjects(cases: &Cases) {
    for v in ["none", "root-name"] {
        let run = cases.run("projects", v);
        let reach = cdx_reach_and_reasons(run.cdx());
        for (repo, rev) in [("nixpkgs", REV_A), ("utils", REV_B), ("systems", REV_C)] {
            assert_eq!(reach.get(&flake(repo, rev)), Some(&(true, None)), "{v}: {repo}");
        }
    }
}

/// FR-010: only a node nothing references is `unreferenced-lock-node`.
fn us4_an_unreferenced_flake_node_keeps_its_label(cases: &Cases) {
    let run = cases.run("flake-unreferenced", "none");
    assert_eq!(reason_of(run, &flake("orphan", REV_A)).as_deref(), Some("unreferenced-lock-node"));
    // Spec 1973: a referenced input is the subject's now.
    assert_eq!(reason_of(run, &flake("nixpkgs", REV_A)), None);
}

/// FR-011: a `go.mod`'s `// indirect` requirement is not a stale `go.sum`
/// entry because another module requires another version.
fn us4_an_indirect_requirement_is_not_a_stale_go_sum_entry(cases: &Cases) {
    for v in ["none", "root-name"] {
        let run = cases.run("go-indirect", v);
        assert_eq!(
            reason_of(run, "pkg:golang/golang.org/x/text@v0.3.0").as_deref(),
            Some("unresolved-indirect-require"),
            "{v}"
        );
    }
}

/// Spec 2022: the cellar baseline and US1's check of it share one scan; a failure names every check that failed.
#[test]
fn the_cellar_scan_passes_every_check() {
    let cases = Cases::scan(&[("cellar", "none")]);
    crate::common::checks::run(
        &cases,
        &[
            ("baseline_cellar", baseline_cellar),
            ("us1_a_directory_of_applications_is_not_one_of_its_jars", us1_a_directory_of_applications_is_not_one_of_its_jars),
        ],
    );
}

/// Spec 2022: the root-target baseline, US1's and US2's checks of it share one scan; a failure names every check that failed.
#[test]
fn the_root_target_scan_passes_every_check() {
    let cases = Cases::scan(&[("root-target", "none")]);
    crate::common::checks::run(
        &cases,
        &[
            ("baseline_root_target", baseline_root_target),
            ("us1_the_roots_own_target_jar_is_the_subject", us1_the_roots_own_target_jar_is_the_subject),
            ("us2_one_subject_in_every_format", us2_one_subject_in_every_format),
        ],
    );
}

/// Spec 2022: the target-name baseline and US1's check of it share one scan; a failure names every check that failed.
#[test]
fn the_target_name_scan_passes_every_check() {
    let cases = Cases::scan(&[("target-name", "none")]);
    crate::common::checks::run(
        &cases,
        &[
            ("baseline_target_name", baseline_target_name),
            ("us1_a_target_name_match_is_the_subject_and_a_second_stays_a_component", us1_a_target_name_match_is_the_subject_and_a_second_stays_a_component),
        ],
    );
}

/// Spec 2022: the nested-target baseline and US1's check of it share one scan; a failure names every check that failed.
#[test]
fn the_nested_target_scan_passes_every_check() {
    let cases = Cases::scan(&[("nested-target", "none")]);
    crate::common::checks::run(
        &cases,
        &[
            ("baseline_nested_target", baseline_nested_target),
            ("us1_a_nested_projects_target_jar_is_a_component", us1_a_nested_projects_target_jar_is_a_component),
        ],
    );
}

/// Spec 2022: the two image baselines, the lockfile-only baselines and the US1 and US3 checks that read them share one scan of each; a failure names every check that failed.
#[test]
fn the_image_and_lockfile_only_scans_pass_every_check() {
    let cases = Cases::scan(&[("image-one-jar", "none"), ("image-two-jars", "none"), ("lockfile-only", "none"), ("lockfile-only", "root-name")]);
    crate::common::checks::run(
        &cases,
        &[
            ("baseline_image_one_jar", baseline_image_one_jar),
            ("baseline_image_two_jars", baseline_image_two_jars),
            ("baseline_lockfile_only", baseline_lockfile_only),
            ("us1_an_image_keeps_its_jars_and_stays_the_subject", us1_an_image_keeps_its_jars_and_stays_the_subject),
            ("us3_without_a_project_the_root_reaches_every_graph_top", us3_without_a_project_the_root_reaches_every_graph_top),
        ],
    );
}

/// Spec 2022: the flake-unreferenced and lone-module baselines and the US3 and US4 checks that read them share one scan of each; a failure names every check that failed.
#[test]
fn the_stray_component_scans_pass_every_check() {
    let cases = Cases::scan(&[("flake-unreferenced", "none"), ("lone-module-no-deps", "none"), ("lone-module-no-deps", "root-name")]);
    crate::common::checks::run(
        &cases,
        &[
            ("baseline_flake_unreferenced", baseline_flake_unreferenced),
            ("baseline_lone_module_no_deps", baseline_lone_module_no_deps),
            ("us3_a_stray_component_is_unreachable_with_a_reason", us3_a_stray_component_is_unreachable_with_a_reason),
            ("us4_an_unreferenced_flake_node_keeps_its_label", us4_an_unreferenced_flake_node_keeps_its_label),
        ],
    );
}

/// Spec 2022: the projects baselines and US4's check of them share one scan of each variant; a failure names every check that failed.
#[test]
fn the_projects_scans_pass_every_check() {
    let cases = Cases::scan(&[("projects", "none"), ("projects", "root-name"), ("projects", "root-purl")]);
    crate::common::checks::run(
        &cases,
        &[
            ("baseline_projects", baseline_projects),
            ("us4_a_flake_no_project_owns_is_the_subjects", us4_a_flake_no_project_owns_is_the_subjects),
        ],
    );
}

/// Spec 2022: the go-indirect baselines and US4's check of them share one scan of each variant; a failure names every check that failed.
#[test]
fn the_go_indirect_scans_pass_every_check() {
    let cases = Cases::scan(&[("go-indirect", "none"), ("go-indirect", "root-name")]);
    crate::common::checks::run(
        &cases,
        &[
            ("baseline_go_indirect", baseline_go_indirect),
            ("us4_an_indirect_requirement_is_not_a_stale_go_sum_entry", us4_an_indirect_requirement_is_not_a_stale_go_sum_entry),
        ],
    );
}

/// FR-009: spec 1537's anchors are still reached, with and without a root
/// flag, in a scan whose projects close the gate.
#[test]
fn us3_anchors_are_still_reached() {
    for v in ["none", "root-name"] {
        let (run, _) = run_case("anchored", v);
        let reach = cdx_reach_and_reasons(run.cdx());
        assert_eq!(
            reach.get("pkg:pypi/waybill-fixture-pinned@1.0.0").map(|(r, _)| *r),
            Some(true),
            "{v}: {reach:?}"
        );
    }
}
