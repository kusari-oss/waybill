//! Spec 1719 (#1483 item 5, part 3a): the scan command's passes after the
//! closure join, as declared passes.
//!
//! Every expected file under `tests/fixtures/command_passes/` was written by
//! this test at the base commit, before any production change
//! (`WAYBILL_UPDATE_COMMAND_PASSES=1`). Its cases are what no committed suite
//! pins byte for byte (research R9):
//!
//! - the `--root-cpe` refusal: its exact message and status, and that it
//!   writes nothing;
//! - `--no-nixpkgs-security` under `--nix-closure`, against the stub `nix`,
//!   with the security declarations on as the control. The call log is
//!   saved in order (SC-004);
//! - the second `--tier` and `--exclude-scope` over the file tier's
//!   components.
//!
//! Each case scans once. Trees use `waybill-fixture-*` names.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    (dir, root)
}

/// A dpkg root with one package and its os-release (from
/// `tests/operator_cpe.rs`).
fn dpkg_tree(root: &Path) {
    put(root, "etc/os-release", b"ID=debian\nVERSION_ID=\"12\"\n");
    put(
        root,
        "var/lib/dpkg/status",
        b"Package: waybill-fixture-osdep\nStatus: install ok installed\nVersion: 1.0.0\n\
          Architecture: amd64\nMaintainer: Fixture\nDescription: fixture\n\n",
    );
}

/// An npm project with one runtime and one development dependency, a
/// design-tier Python requirement, and a script only the file tier reports.
fn filters_tree(root: &Path) {
    put(
        root,
        "package.json",
        br#"{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-run":"1.0.0"},"devDependencies":{"waybill-fixture-dev":"2.0.0"}}"#,
    );
    put(
        root,
        "package-lock.json",
        br#"{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-run":"1.0.0"},"devDependencies":{"waybill-fixture-dev":"2.0.0"}},"node_modules/waybill-fixture-run":{"version":"1.0.0","resolved":"https://registry.npmjs.org/waybill-fixture-run/-/waybill-fixture-run-1.0.0.tgz","integrity":"sha512-AAAA"},"node_modules/waybill-fixture-dev":{"version":"2.0.0","dev":true,"resolved":"https://registry.npmjs.org/waybill-fixture-dev/-/waybill-fixture-dev-2.0.0.tgz","integrity":"sha512-BBBB"}}}"#,
    );
    put(root, "tools/py/requirements.txt", b"waybill-fixture-py>=1.0\n");
    put(root, "tools/run.sh", b"#!/bin/sh\necho waybill-fixture\n");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(root.join("tools/run.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The closure suites' Haskell flake project (spec 1277).
fn closure_tree(root: &Path) {
    let base = fixtures_dir().join("closure_role_scope/project");
    for rel in ["flake.nix", "flake.lock", "waybill-fixture-roleproj.cabal", "src/Main.hs", "src/Lib.hs"] {
        put(root, rel, &std::fs::read(base.join(rel)).unwrap());
    }
}

// ---------------------------------------------------------------------
// The stub `nix` (from `tests/nix_closure_cataloger.rs`'s `SERVE`)
// ---------------------------------------------------------------------

/// The nixpkgs revision the closure project's `flake.lock` pins.
const REV: &str = "a799d3e3886da994fa307f817a6bc705ae538eeb";

fn stub_script(log: &Path, closure: &Path) -> String {
    format!(
        r##"#!/bin/sh
echo "$*" >> '{log}'
case "$*" in
  "config show"*) echo 'allow-dirty = true'; echo 'allow-import-from-derivation = false' ;;
  *builtins.currentSystem*) printf '%s' 'aarch64-darwin' ;;
  "derivation show"*"#packages.aarch64-darwin.default") cat '{closure}' ;;
  *"#packages.aarch64-darwin") echo '["default"]' ;;
  *"#packages") echo '["aarch64-darwin"]' ;;
  "derivation show"*) echo "error: flake does not provide attribute" >&2; exit 1 ;;
  "path-info"*) echo "error: path '/nix/store/stub' is not valid" >&2; exit 1 ;;
  "eval"*) echo 'error: evaluation failed' >&2; exit 1 ;;
  *) echo 'stub nix: unhandled invocation' >&2; exit 1 ;;
esac
"##,
        log = log.display(),
        closure = closure.display(),
    )
}

/// Writes the stub `nix`, its closure and an empty log into `bin`.
fn install_stub(bin: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let log = bin.join("calls.log");
    let closure = bin.join("closure.json");
    std::fs::copy(fixtures_dir().join("nix_closure_members/member_roles.json"), &closure).unwrap();
    let nix = bin.join("nix");
    std::fs::write(&nix, stub_script(&log, &closure)).unwrap();
    std::fs::set_permissions(&nix, std::fs::Permissions::from_mode(0o755)).unwrap();
    log
}

fn seed_cache(dir: &Path) {
    let rev = dir.join(REV);
    std::fs::create_dir_all(&rev).unwrap();
    std::fs::write(rev.join("hackage-packages.nix"), "{ }\n").unwrap();
    for s in ["9.4.x", "9.6.x", "9.8.x", "9.10.x", "9.12.x"] {
        std::fs::write(rev.join(format!("configuration-ghc-{s}.nix")), "{ }\n").unwrap();
    }
}

// ---------------------------------------------------------------------
// Scans
// ---------------------------------------------------------------------

/// The INFO messages the group emits (FR-012), compared sorted: the
/// order of three of them changes by design (research R8).
const INFO_MESSAGES: &[&str] = &[
    "applied --tier filter",
    "applied --exclude-scope filter",
    "non-runtime lifecycle scope propagation",
    "file-tier walker complete",
    "source-provenance references emitted",
    "orphan-reason classification complete",
    "re-tiered closure-resolved components",
    "GHC boot-library dependency edges drawn",
    "bootstrap compiler's boot libraries marked",
    "artifact-presence classification",
    "patch attribution",
    "nixpkgs-declarations",
];

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    /// Masked WARN lines, sorted.
    warnings: Vec<String>,
    /// The group's INFO lines, masked, sorted.
    info: Vec<String>,
    /// Lines that are not log lines (the error a refused scan prints).
    plain: Vec<String>,
    /// The stub's log, in call order, masked.
    calls: Vec<String>,
    /// The output directory's file names, sorted.
    files: Vec<String>,
    status: i32,
    written: bool,
    stderr: String,
    masks: Vec<(String, &'static str)>,
}

fn scan(root: &Path, closure: bool, extra: &[&str]) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    seed_cache(cache.path());
    let snapshots = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let log = closure.then(|| install_stub(bin.path()));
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
        .env_remove("RUST_LOG")
        .env_remove("RUST_BACKTRACE")
        .env_remove("RUST_LIB_BACKTRACE")
        .env_remove("WAYBILL_FINGERPRINTS_CORPUS")
        .env_remove("WAYBILL_FAIL_ON_LOST_READER")
        .env_remove("NIX_STORE_DIR")
        // The stub first; nothing else on PATH is named `nix`.
        .env("PATH", format!("{}:/usr/bin:/bin", bin.path().display()));
    // A closure scan needs the network flag off; every other scan is offline.
    if !closure {
        cmd.arg("--offline");
    }
    cmd.args(["sbom", "scan", "--no-deep-hash", "--no-deps-dev", "--no-clearly-defined", "--path"])
        .arg(root)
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
    let mut masks: Vec<(String, &'static str)> = Vec::new();
    for (path, name) in [
        (std::fs::canonicalize(root).unwrap(), "<root>"),
        (root.to_path_buf(), "<root>"),
        (std::fs::canonicalize(cache.path()).unwrap(), "<cache>"),
        (cache.path().to_path_buf(), "<cache>"),
        (std::fs::canonicalize(bin.path()).unwrap(), "<bin>"),
        (bin.path().to_path_buf(), "<bin>"),
        (std::fs::canonicalize(out.path()).unwrap(), "<out>"),
        (out.path().to_path_buf(), "<out>"),
    ] {
        masks.push((path.to_str().unwrap().to_string(), name));
    }
    // Longer first, so a path that is a suffix of another is not half masked.
    masks.sort_by_key(|m| std::cmp::Reverse(m.0.len()));
    let mask = |l: &str| masked(&masks, l);
    let after = |l: &str, level: &str| l.split_once(&format!(" {level} ")).map(|(_, rest)| rest.to_string());
    let mut warnings: Vec<String> = stderr.lines().filter_map(|l| after(l, "WARN")).map(|l| mask(&l)).collect();
    warnings.sort();
    let mut info: Vec<String> = stderr
        .lines()
        .filter_map(|l| after(l, "INFO"))
        .filter(|rest| INFO_MESSAGES.iter().any(|m| rest.contains(m)))
        .map(|l| mask_elapsed(&mask(&l)))
        .collect();
    info.sort();
    let plain: Vec<String> = stderr
        .lines()
        .filter(|l| !l.trim().is_empty() && ![" INFO ", " WARN ", " DEBUG ", " ERROR "].iter().any(|m| l.contains(m)))
        .map(mask)
        .collect();
    let calls = log
        .map(|l| std::fs::read_to_string(l).unwrap_or_default().lines().map(mask).collect())
        .unwrap_or_default();
    let mut names: Vec<String> =
        std::fs::read_dir(out.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    Run {
        cdx: read(&files[0]),
        spdx: read(&files[1]),
        spdx3: read(&files[2]),
        warnings,
        info,
        plain,
        calls,
        files: names,
        status: o.status.code().expect("the scan was killed by a signal"),
        written,
        stderr,
        masks,
    }
}

fn masked(masks: &[(String, &'static str)], line: &str) -> String {
    let mut s = line.to_string();
    for (path, name) in masks {
        s = s.replace(path.as_str(), name);
    }
    s
}

/// Elapsed times differ run to run.
fn mask_elapsed(line: &str) -> String {
    line.split(' ')
        .map(|w| match w.split_once('=') {
            Some((k, _)) if k.contains("elapsed") || k.ends_with("_ms") => format!("{k}=<elapsed>"),
            _ => w.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn stable(run: &Run, doc: &Value) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    masked(&run.masks, &(serde_json::to_string_pretty(&v).unwrap() + "\n"))
}

fn fixtures() -> PathBuf {
    fixtures_dir().join("command_passes")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_COMMAND_PASSES").is_some()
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

fn lines(v: &[String]) -> String {
    v.join("\n") + "\n"
}

/// Saves everything a case observes: the documents when written, the
/// warnings, the group's INFO lines, the non-log lines, the files written,
/// the status and, for closure scans, the `nix` calls in order.
fn save(name: &str, run: &Run) {
    if run.written {
        check(&format!("{name}.cdx.json"), &stable(run, &run.cdx));
        check(&format!("{name}.spdx.json"), &stable(run, &run.spdx));
        check(&format!("{name}.spdx3.json"), &stable(run, &run.spdx3));
    }
    check(&format!("{name}.warnings.txt"), &lines(&run.warnings));
    check(&format!("{name}.info.txt"), &lines(&run.info));
    check(&format!("{name}.stderr.txt"), &lines(&run.plain));
    check(&format!("{name}.files.txt"), &lines(&run.files));
    check(&format!("{name}.status.txt"), &format!("{}\n", run.status));
    if !run.calls.is_empty() {
        check(&format!("{name}.nix-calls.txt"), &lines(&run.calls));
    }
}

fn purls(doc: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack: Vec<&Value> = doc["components"].as_array().into_iter().flatten().collect();
    while let Some(c) = stack.pop() {
        out.push(c["purl"].as_str().or(c["name"].as_str()).unwrap_or_default().to_string());
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out.sort();
    out
}

const ROOT_CPE: &str = "cpe:2.3:a:waybill-fixture:x:1:*:*:*:*:*:*:*";

// ---------------------------------------------------------------------
// Cases
// ---------------------------------------------------------------------

/// US2 scenario 2 (FR-003): `--root-cpe` with no named subject ends the scan
/// with its message, status 1, and nothing written. Control: the same scan
/// with a named subject writes its documents.
#[test]
fn root_cpe_without_a_named_subject_writes_nothing() {
    let (_d, root) = tree(dpkg_tree);
    let refused = scan(&root, false, &["--root-cpe", ROOT_CPE]);
    assert_eq!(refused.status, 1, "{}", refused.stderr);
    assert!(refused.files.is_empty(), "a refused scan wrote {:?}", refused.files);
    assert!(refused.plain.iter().any(|l| l.contains("no named subject")), "{}", refused.stderr);
    save("root-cpe-no-subject", &refused);

    let named = scan(
        &root,
        false,
        &["--root-name", "waybill-fixture-x", "--root-version", "1", "--root-cpe", ROOT_CPE],
    );
    assert!(named.written, "control: {}", named.stderr);
    assert_eq!(named.status, 0);
    save("root-cpe-named", &named);
}

/// FR-012, SC-004: `--no-nixpkgs-security` under `--nix-closure`, against
/// the stub. Control: the declarations run without the flag, and the stub's
/// log shows their calls.
#[test]
fn closure_scans_with_and_without_the_security_declarations() {
    let (_d, root) = tree(closure_tree);
    let base = ["--root-name", "waybill-fixture-root", "--root-version", "1", "--nix-closure"];
    let off = scan(&root, true, &[&base[..], &["--no-nixpkgs-security"]].concat());
    let on = scan(&root, true, &base);
    for (name, run) in [("closure-no-nixpkgs-security", &off), ("closure-nixpkgs-security", &on)] {
        assert!(run.written, "{name}: {}", run.stderr);
        assert!(!run.calls.is_empty(), "{name}: the stub was not called");
        save(name, run);
    }
    assert!(
        on.calls.len() > off.calls.len(),
        "control: the declarations call nix\non: {:?}\noff: {:?}",
        on.calls,
        off.calls
    );
    assert!(on.info.iter().any(|l| l.contains("nixpkgs-declarations")), "control: {:?}", on.info);
    assert!(!off.info.iter().any(|l| l.contains("nixpkgs-declarations")), "{:?}", off.info);
}

/// FR-005: the second `--tier` and `--exclude-scope` act after the resolved
/// phase. The file tier reports `tools/run.sh`; only the second `--tier`
/// call can remove it, because the first ran before the file tier did
/// (#1360). Control: without the filters, all three components are there.
#[test]
fn the_filters_act_on_what_the_file_tier_added() {
    let (_d, root) = tree(filters_tree);
    let named = ["--root-name", "waybill-fixture-root", "--root-version", "1", "--file-inventory", "orphan"];
    let plain = scan(&root, false, &named);
    let all = purls(&plain.cdx);
    for want in ["run.sh", "pkg:npm/waybill-fixture-dev@2.0.0", "pkg:pypi/waybill-fixture-py"] {
        assert!(all.iter().any(|p| p == want), "control: {want} missing from {all:?}");
    }
    let filtered =
        scan(&root, false, &[&named[..], &["--tier", "source-only", "--exclude-scope", "dev"]].concat());
    assert!(filtered.written, "{}", filtered.stderr);
    let kept = purls(&filtered.cdx);
    for gone in ["run.sh", "pkg:npm/waybill-fixture-dev@2.0.0", "pkg:pypi/waybill-fixture-py"] {
        assert!(!kept.iter().any(|p| p == gone), "{gone} survived the filters: {kept:?}");
    }
    assert!(kept.iter().any(|p| p == "pkg:npm/waybill-fixture-run@1.0.0"), "{kept:?}");
    save("filters-with-file-tier", &filtered);
}

/// For timing (T018): writes the closure project and the stub `nix` into
/// `$WAYBILL_EMIT_DIR` (`project/`, `bin/`). Asserts nothing.
#[test]
#[ignore = "writes a timing fixture; run by measurements/timing.sh"]
fn emit_closure_tree() {
    let Some(dir) = std::env::var_os("WAYBILL_EMIT_DIR") else { return };
    let dir = PathBuf::from(dir);
    closure_tree(&dir.join("project"));
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    install_stub(&bin);
    seed_cache(&dir.join("cache"));
}
