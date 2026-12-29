//! Spec 1701 (#1483 slice 3d): the Nix closure read runs through the
//! cataloger interface, and the scan command does not call it.
//!
//! Every expected file under `tests/fixtures/nix_closure_cataloger/` was
//! written by this test at the base commit, before any production change
//! (`WAYBILL_UPDATE_NIX_CLOSURE_BASELINE=1`). Predicted changes are in
//! `specs/1701-nix-tiers-catalogers/measurements/predictions.md`.
//!
//! **No real `nix` is ever run.** A stub is the only `nix` on `PATH` (it
//! comes first, and the rest of `PATH` is `/usr/bin:/bin`). It answers from a
//! committed closure fixture and a canned evaluation answer, and logs every
//! invocation; the log is part of each baseline, so the branch must make the
//! same `nix` calls as the base.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, tar};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

/// The nixpkgs revision the fixture project's `flake.lock` pins.
const REV: &str = "a799d3e3886da994fa307f817a6bc705ae538eeb";

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The closure suites' Haskell flake project (spec 1277), copied so that
/// nothing can write to the committed one.
fn project_files() -> Vec<(String, Vec<u8>)> {
    let base = fixtures_dir().join("closure_role_scope/project");
    ["flake.nix", "flake.lock", "waybill-fixture-roleproj.cabal", "src/Main.hs", "src/Lib.hs"]
        .iter()
        .map(|rel| ((*rel).to_string(), std::fs::read(base.join(rel)).unwrap()))
        .collect()
}

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn project_tree(root: &Path) {
    for (rel, bytes) in project_files() {
        put(root, &rel, &bytes);
    }
}

/// The project without its flake: `flake.lock` and the `.cabal` file only.
fn no_flake_tree(root: &Path) {
    for (rel, bytes) in project_files() {
        if rel != "flake.nix" {
            put(root, &rel, &bytes);
        }
    }
}

/// A tar holding the project, and nothing else at the top.
fn flake_in_tar_tree(root: &Path) {
    let members: Vec<common::archives::Member> =
        project_files().iter().map(|(rel, bytes)| file(rel, bytes)).collect();
    put(root, "dist/waybill-fixture-flake.tar", &tar(&members));
}

fn closure_fixture() -> String {
    std::fs::read_to_string(fixtures_dir().join("nix_closure_members/member_roles.json")).unwrap()
}

// ---------------------------------------------------------------------
// The stub
// ---------------------------------------------------------------------

/// What the stub's `derivation show` of the project's attribute does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Closure {
    /// Prints the fixture closure.
    Serve,
    /// Fails, as an evaluation error does.
    Fail,
    /// Sleeps past any budget the test sets.
    Hang,
}

/// What the stub answers to an evaluation that is not the host system or
/// an attribute listing (the `--nix-eval` package-set query, the licence and
/// meta evaluations).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Eval {
    /// The compiler answer spec 1678's suite uses.
    Compiler,
    /// Fails.
    Fail,
}

#[derive(Clone, Copy)]
struct Stub {
    closure: Closure,
    eval: Eval,
    /// What `nix config show` says about import-from-derivation.
    ifd_allowed: bool,
}

const SERVE: Stub = Stub { closure: Closure::Serve, eval: Eval::Fail, ifd_allowed: false };

fn stub_script(stub: Stub, log: &Path, closure: &Path) -> String {
    let show = match stub.closure {
        Closure::Serve => format!("cat '{}'", closure.display()),
        Closure::Fail => "echo \"error: attribute 'default' missing\" >&2; exit 1".to_string(),
        Closure::Hang => "sleep 30".to_string(),
    };
    let eval = match stub.eval {
        Eval::Compiler => r#"echo '{"_waybill_compiler":{"defined":true,"version":"9.6.6"}}'"#.to_string(),
        Eval::Fail => "echo 'error: evaluation failed' >&2; exit 1".to_string(),
    };
    let ifd = if stub.ifd_allowed { "true" } else { "false" };
    format!(
        r##"#!/bin/sh
echo "$*" >> '{log}'
case "$*" in
  "config show"*) echo 'allow-dirty = true'; echo 'allow-import-from-derivation = {ifd}' ;;
  *builtins.currentSystem*) printf '%s' 'aarch64-darwin' ;;
  "derivation show"*"#packages.aarch64-darwin.default") {show} ;;
  *"#packages.aarch64-darwin") echo '["default"]' ;;
  *"#packages") echo '["aarch64-darwin"]' ;;
  "derivation show"*) echo "error: flake does not provide attribute" >&2; exit 1 ;;
  "path-info"*) echo "error: path '/nix/store/stub' is not valid" >&2; exit 1 ;;
  "eval"*) {eval} ;;
  *) echo 'stub nix: unhandled invocation' >&2; exit 1 ;;
esac
"##,
        log = log.display(),
    )
}

/// Where `nix` comes from for one scan.
#[derive(Clone, Copy)]
enum Nix {
    /// The stub.
    Stub(Stub),
    /// A `nix` that is not installed (exit 127).
    Absent,
}

// ---------------------------------------------------------------------
// Scans
// ---------------------------------------------------------------------

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    warnings: Vec<String>,
    /// The stub's log: one line per `nix` invocation, masked.
    calls: Vec<String>,
    masks: Vec<String>,
    status: i32,
    written: bool,
    stderr: String,
}

fn seed_cache(dir: &Path) {
    let rev = dir.join(REV);
    std::fs::create_dir_all(&rev).unwrap();
    std::fs::write(rev.join("hackage-packages.nix"), "{ }\n").unwrap();
    for s in ["9.4.x", "9.6.x", "9.8.x", "9.10.x", "9.12.x"] {
        std::fs::write(rev.join(format!("configuration-ghc-{s}.nix")), "{ }\n").unwrap();
    }
}

fn scan(root: &Path, nix: Nix, extra: &[&str]) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    seed_cache(cache.path());
    let snapshots = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let log = bin.path().join("calls.log");
    let closure = bin.path().join("closure.json");
    std::fs::write(&closure, closure_fixture()).unwrap();
    let script = match nix {
        Nix::Stub(stub) => stub_script(stub, &log, &closure),
        Nix::Absent => "#!/bin/sh\nexit 127\n".to_string(),
    };
    {
        use std::os::unix::fs::PermissionsExt;
        let p = bin.path().join("nix");
        std::fs::write(&p, script).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    cmd.env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env("WAYBILL_NIXPKGS_CACHE", cache.path())
        .env("WAYBILL_STACK_SNAPSHOT_CACHE", snapshots.path())
        .env("WAYBILL_HACKAGE_URL", "http://127.0.0.1:9")
        .env_remove("RUST_BACKTRACE")
        .env_remove("RUST_LIB_BACKTRACE")
        .env_remove("WAYBILL_FINGERPRINTS_CORPUS")
        .env_remove("NIX_STORE_DIR")
        // The stub first; nothing else on PATH is named `nix`.
        .env("PATH", format!("{}:/usr/bin:/bin", bin.path().display()))
        .args(["sbom", "scan", "--no-deep-hash", "--no-deps-dev", "--no-clearly-defined", "--path"])
        .arg(root)
        .args(["--root-name", "waybill-fixture-root", "--root-version", "1"])
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .args(extra);
    let o = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).to_string();
    let written = files.iter().all(|f| f.is_file());
    let read = |p: &PathBuf| -> Value {
        if written { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() } else { Value::Null }
    };
    let mut masks = Vec::new();
    // Where a path is already canonical (Linux's `/tmp`), its two spellings
    // are one string, and it is the given one: `<root>`.
    let given_root = root.to_path_buf();
    for (path, name) in [
        // The two spellings of the root are told apart, so a change in which
        // one is handed to `nix` shows in the call logs (spec 1701: the
        // scan's own root is canonical, the closure has always been given
        // the root as the operator gave it).
        (std::fs::canonicalize(root).unwrap(), "<root-real>"),
        (root.to_path_buf(), "<root>"),
        (std::fs::canonicalize(cache.path()).unwrap(), "<cache>"),
        (cache.path().to_path_buf(), "<cache>"),
        (std::fs::canonicalize(bin.path()).unwrap(), "<bin>"),
        (bin.path().to_path_buf(), "<bin>"),
    ] {
        if name == "<root-real>" && path == given_root {
            continue;
        }
        let text = path.to_str().unwrap().to_string();
        masks.push(format!("{text}\u{0}{name}"));
        masks.push(format!("{}\u{0}{name}", text.trim_start_matches('/')));
    }
    let masked_lines = |text: &str, filter: &dyn Fn(&str) -> Option<String>| -> Vec<String> {
        let mut v: Vec<String> = text.lines().filter_map(filter).map(|l| masked(&masks, &l)).collect();
        v.sort();
        v
    };
    let warnings = masked_lines(&stderr, &|l: &str| l.split_once(" WARN ").map(|(_, rest)| rest.to_string()));
    let calls = std::fs::read_to_string(&log).unwrap_or_default();
    let calls = masked_lines(&calls, &|l: &str| Some(l.to_string()));
    Run {
        cdx: read(&files[0]),
        spdx: read(&files[1]),
        spdx3: read(&files[2]),
        warnings,
        calls,
        masks,
        status: o.status.code().expect("the scan was killed by a signal"),
        written,
        stderr,
    }
}

/// Each mask is `<path>\0<name>`; longer paths first, so a path that is a
/// suffix of another (macOS: `/var` under `/private/var`) does not mask half
/// of it.
fn masked(masks: &[String], line: &str) -> String {
    let mut pairs: Vec<(&str, &str)> = masks.iter().filter_map(|m| m.split_once('\u{0}')).collect();
    pairs.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
    let mut line = line.to_string();
    for (path, name) in pairs {
        if !path.is_empty() {
            line = line.replace(path, name);
        }
    }
    mask_archive_scratch(&line)
}

fn mask_archive_scratch(line: &str) -> String {
    const MARK: &str = "waybill-archives-";
    let Some(at) = line.find(MARK) else { return line.to_string() };
    let start = line[..at].rfind(|c: char| c.is_whitespace() || c == '"' || c == '\'').map_or(0, |i| i + 1);
    let end = line[at..].find('/').map_or(line.len(), |i| at + i);
    format!("{}<archives>{}", &line[..start], &line[end..])
}

fn stable(run: &Run, doc: &Value) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    text.lines().map(|l| masked(&run.masks, l)).collect::<Vec<_>>().join("\n") + "\n"
}

fn fixtures() -> PathBuf {
    fixtures_dir().join("nix_closure_cataloger")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_NIX_CLOSURE_BASELINE").is_some()
}

fn check(name: &str, actual: &str) {
    let path = fixtures().join(name);
    if updating() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(want, actual, "{name} differs from the saved baseline");
}

fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    (dir, root)
}

fn documents(run: &Run) -> [String; 6] {
    [
        stable(run, &run.cdx),
        stable(run, &run.spdx),
        stable(run, &run.spdx3),
        run.warnings.join("\n") + "\n",
        format!("{}\n", run.status),
        run.calls.join("\n") + "\n",
    ]
}

/// Scans once (spec 2022 D2: the saved baseline is the repeat check),
/// requires the three formats to hold the same packages, and compares the documents, warnings, exit
/// status and `nix` calls with the saved baseline.
fn case(name: &str, build: impl Fn(&Path), nix: Nix, extra: &[&str]) -> Run {
    let (_dir, root) = tree(build);
    let run = scan(&root, nix, extra);
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(&run);
    assert_same_packages(name, &run);
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt", "nix-calls.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
    run
}

fn components(doc: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    let mut stack: Vec<&Value> = doc["components"].as_array().into_iter().flatten().collect();
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name).and_then(|p| p["value"].as_str())
}

fn purls(doc: &Value) -> Vec<String> {
    let mut v: Vec<String> = components(doc).iter().filter_map(|c| c["purl"].as_str()).map(str::to_string).collect();
    v.sort();
    v.dedup();
    v
}

fn spdx_purls(doc: &Value) -> Vec<String> {
    let mut out: Vec<String> = doc["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            p["externalRefs"].as_array()?.iter().find(|r| r["referenceType"] == "purl")?["referenceLocator"]
                .as_str()
                .map(str::to_string)
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn spdx3_purls(doc: &Value) -> Vec<String> {
    let mut out: Vec<String> = doc["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["software_packageUrl"].as_str().map(str::to_string))
        .collect();
    out.sort();
    out.dedup();
    out
}

fn assert_same_packages(name: &str, run: &Run) {
    let mut cdx = purls(&run.cdx);
    if let Some(root) = run.cdx["metadata"]["component"]["purl"].as_str() {
        cdx.push(root.to_string());
        cdx.sort();
        cdx.dedup();
    }
    assert_eq!(cdx, spdx_purls(&run.spdx), "{name}: CycloneDX and SPDX 2.3 hold different packages");
    assert_eq!(cdx, spdx3_purls(&run.spdx3), "{name}: CycloneDX and SPDX 3 hold different packages");
}

// ---------------------------------------------------------------------
// Baselines (User Stories 1 and 3)
// ---------------------------------------------------------------------

macro_rules! baseline {
    ($test:ident, $name:literal, $build:expr, $nix:expr, $extra:expr) => {
        #[test]
        fn $test() {
            case($name, $build, $nix, $extra);
        }
    };
}

const COMPILER: Stub = Stub { closure: Closure::Serve, eval: Eval::Compiler, ifd_allowed: false };

baseline!(tree_no_flags, "no-flags", project_tree, Nix::Stub(SERVE), &[]);
baseline!(tree_closure_only, "closure-only", project_tree, Nix::Stub(SERVE), &["--nix-closure"]);
baseline!(tree_eval_only, "eval-only", project_tree, Nix::Stub(COMPILER), &["--nix-eval"]);
baseline!(tree_eval_and_closure, "eval-and-closure", project_tree, Nix::Stub(COMPILER), &["--nix-eval", "--nix-closure"]);
baseline!(
    tree_closure_ifd_allowed,
    "closure-ifd-allowed",
    project_tree,
    Nix::Stub(Stub { ifd_allowed: true, ..SERVE }),
    &["--nix-closure", "--nix-allow-ifd"]
);
baseline!(
    tree_closure_ifd_refused,
    "closure-ifd-refused",
    project_tree,
    Nix::Stub(Stub { ifd_allowed: true, ..SERVE }),
    &["--nix-closure"]
);
baseline!(tree_closure_no_nix, "closure-no-nix", project_tree, Nix::Absent, &["--nix-closure"]);
baseline!(
    tree_closure_eval_error,
    "closure-eval-error",
    project_tree,
    Nix::Stub(Stub { closure: Closure::Fail, ..SERVE }),
    &["--nix-closure"]
);
baseline!(
    tree_closure_timeout,
    "closure-timeout",
    project_tree,
    Nix::Stub(Stub { closure: Closure::Hang, ..SERVE }),
    &["--nix-closure", "--nix-closure-timeout-secs", "1"]
);
baseline!(tree_no_flake, "no-flake", no_flake_tree, Nix::Stub(SERVE), &["--nix-closure"]);
baseline!(tree_eval_no_nix, "eval-no-nix", project_tree, Nix::Absent, &["--nix-eval"]);
baseline!(tree_flake_in_tar, "flake-in-tar", flake_in_tar_tree, Nix::Stub(SERVE), &["--nix-closure"]);
// The closure is read whether or not the package readers run.
baseline!(tree_no_package_db_closure, "no-package-db-closure", project_tree, Nix::Stub(SERVE), &["--no-package-db", "--nix-closure"]);

/// `--offline` refuses the closure before any `nix` process starts.
#[test]
fn tree_offline_closure() {
    let run = case("offline-closure", project_tree, Nix::Stub(SERVE), &["--offline", "--nix-closure"]);
    assert!(run.calls.is_empty(), "nix was invoked offline: {:?}", run.calls);
}

/// `--nix-closure-require-root-contents` with a closure whose root's
/// contents the store cannot show: the scan ends with an error. Saved: the
/// lines that are not log lines, the status, and the `nix` calls.
#[test]
fn require_root_contents_missing_is_an_error() {
    let (_d, root) = tree(project_tree);
    let run = scan(&root, Nix::Stub(SERVE), &["--nix-closure", "--nix-closure-require-root-contents"]);
    let error: Vec<String> = run
        .stderr
        .lines()
        .filter(|l| !l.trim().is_empty() && ![" INFO ", " WARN ", " DEBUG ", " ERROR "].iter().any(|m| l.contains(m)))
        .map(|l| masked(&run.masks, l))
        .collect();
    check("require-root-contents-missing.stderr.txt", &(error.join("\n") + "\n"));
    check("require-root-contents-missing.status.txt", &format!("{}\n", run.status));
    check("require-root-contents-missing.nix-calls.txt", &(run.calls.join("\n") + "\n"));
}

// ---------------------------------------------------------------------
// What the baselines show (checked on the documents themselves)
// ---------------------------------------------------------------------

fn degraded(run: &Run) -> Option<String> {
    prop(&run.cdx["metadata"], "waybill:nix-closure-degraded").map(str::to_string)
}

/// The project tree's `--nix-closure` scans that both checks below read,
/// each run once: with the closure served, with no `nix`, and with a failing
/// evaluation.
struct ClosureScans {
    _d: tempfile::TempDir,
    root: PathBuf,
    served: Run,
    absent: Run,
    failing: Run,
}

#[test]
fn the_shared_closure_scans_pass_every_check() {
    let (_d, root) = tree(project_tree);
    let served = scan(&root, Nix::Stub(SERVE), &["--nix-closure"]);
    let absent = scan(&root, Nix::Absent, &["--nix-closure"]);
    let failing = scan(&root, Nix::Stub(Stub { closure: Closure::Fail, ..SERVE }), &["--nix-closure"]);
    let scans = ClosureScans { _d, root, served, absent, failing };
    crate::common::checks::run(
        &scans,
        &[
            ("the_closure_trees_show_what_they_should", the_closure_trees_show_what_they_should),
            ("a_degraded_closure_is_recorded_once", a_degraded_closure_is_recorded_once),
        ],
    );
}

fn the_closure_trees_show_what_they_should(scans: &ClosureScans) {
    let (root, served) = (&scans.root, &scans.served);
    assert!(degraded(served).is_none(), "{:?}", degraded(served));
    assert!(prop(&served.cdx["metadata"], "waybill:nix-closure").is_some(), "control: the closure was read");
    assert!(served.calls.iter().any(|c| c.starts_with("derivation show")), "{:?}", served.calls);
    let off = scan(root, Nix::Stub(SERVE), &[]);
    assert!(off.calls.iter().all(|c| !c.starts_with("derivation show")), "the closure ran unasked: {:?}", off.calls);
    assert!(prop(&off.cdx["metadata"], "waybill:nix-closure").is_none());
    let absent = &scans.absent;
    assert!(degraded(absent).is_some(), "control: an absent nix is recorded");
    let failing = &scans.failing;
    assert!(degraded(failing).is_some(), "control: a failing evaluation is recorded");
}

/// An archive member's scan never runs the closure: the stub is asked for
/// the scan root's closure only.
#[test]
fn an_archive_members_scan_runs_no_closure() {
    let (_d, root) = tree(flake_in_tar_tree);
    let run = scan(&root, Nix::Stub(SERVE), &["--nix-closure"]);
    let shows: Vec<&String> = run.calls.iter().filter(|c| c.starts_with("derivation show")).collect();
    assert!(shows.iter().all(|c| c.contains("<root>#") || c.contains("<root-real>#")), "{shows:?}");
    assert!(run.calls.iter().all(|c| !c.contains("<archives>")), "a member ran nix: {:?}", run.calls);
    // Control: the member's manifest was read, so the archive was opened.
    assert!(
        purls(&run.cdx).iter().any(|p| p.contains("waybill-fixture-roleproj")),
        "control: the archive was not opened: {:?}",
        purls(&run.cdx)
    );
}

#[test]
fn repo_report_runs_no_closure() {
    let (_d, root) = tree(project_tree);
    let home = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let log = bin.path().join("calls.log");
    let closure = bin.path().join("closure.json");
    std::fs::write(&closure, closure_fixture()).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        let p = bin.path().join("nix");
        std::fs::write(&p, stub_script(SERVE, &log, &closure)).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("NO_COLOR", "1")
        .env("PATH", format!("{}:/usr/bin:/bin", bin.path().display()))
        .args(["repo", "report", "--path"])
        .arg(&root)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let calls = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(!calls.contains("derivation show"), "repo report ran the closure: {calls}");
}

/// Spec 1701 (US3, FR-011): a closure that cannot be read is recorded once,
/// in C190, with its reason; C255 never names the closure read. The
/// operator's choices are not failures either. (That a `CatalogError` from
/// a cataloger does reach C255 is spec 1692's
/// `s1700_a_resolved_phase_failure_is_recorded_and_loses_the_output` and
/// its siblings in `catalog/dispatch.rs`.)
fn a_degraded_closure_is_recorded_once(scans: &ClosureScans) {
    let root = &scans.root;
    let failures = |run: &Run| prop(&run.cdx["metadata"], "waybill:cataloger-failures").map(str::to_string);
    // "no nix" and "evaluation error" are the shared scans.
    let timeout = scan(
        root,
        Nix::Stub(Stub { closure: Closure::Hang, ..SERVE }),
        &["--nix-closure", "--nix-closure-timeout-secs", "1"],
    );
    let offline = scan(root, Nix::Stub(SERVE), &["--offline", "--nix-closure"]);
    let ifd_refused = scan(root, Nix::Stub(Stub { ifd_allowed: true, ..SERVE }), &["--nix-closure"]);
    let cases: [(&str, &Run, &str); 5] = [
        ("no nix", &scans.absent, "tool-unusable"),
        ("evaluation error", &scans.failing, "evaluation-failed"),
        ("timeout", &timeout, "budget-exceeded"),
        ("offline", &offline, "offline-requested"),
        ("IFD refused", &ifd_refused, ""),
    ];
    for (name, run, reason) in cases {
        let c190 = degraded(run).unwrap_or_else(|| panic!("{name}: no C190"));
        if !reason.is_empty() {
            let v: Value = serde_json::from_str(&c190).unwrap();
            assert_eq!(v["reason"], reason, "{name}: {c190}");
        }
        assert!(
            failures(run).is_none_or(|f| !f.contains("nix_closure")),
            "{name}: C255 records the closure too: {:?}",
            failures(run)
        );
    }
    // Control: a closure that was read has no C190.
    assert!(degraded(&scans.served).is_none());
}
