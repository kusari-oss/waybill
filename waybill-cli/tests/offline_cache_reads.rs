//! Spec 1991: an offline scan's document depends only on the tree and on
//! what the tree pins, unless the operator opts in to a cache whose answers
//! the tree does not pin; what a cache contributes is recorded (#2132).
//!
//! The deps.dev disk cache is seeded at run time in its own format
//! (`enrich/deps_dev_disk_cache.rs`): no network. The tree is a cargo project
//! with three crates.io dependencies, two of which the cache answers.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};
use sha2::Digest;

/// The deps.dev cache's entry for `cargo` `name` `version`, fetched `age`
/// seconds ago, with deps.dev's one-hour bound.
fn seed_deps_dev(dir: &Path, name: &str, version: &str, record: Value, age: u64) -> u64 {
    let key = format!("cargo\u{1f}{name}\u{1f}{version}");
    let digest = sha2::Sha256::digest(key.as_bytes());
    let file: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect::<String>() + ".json";
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let fetched_at = now - age;
    std::fs::create_dir_all(dir).unwrap();
    let entry = json!({"v": 1, "key": key, "fetched_at": fetched_at, "max_age_secs": 3600, "record": record});
    std::fs::write(dir.join(file), serde_json::to_vec(&entry).unwrap()).unwrap();
    fetched_at
}

const CRATES: [(&str, &str); 3] = [("waybill-fixture-a", "1.0.0"), ("waybill-fixture-b", "2.0.0"), ("waybill-fixture-c", "3.0.0")];

fn record(name: &str) -> Value {
    json!({"licenses": ["MIT"], "links": [{"label": "SOURCE_REPO", "url": format!("https://github.com/waybill-fixture/{name}")}]})
}

/// A cargo project depending on the three crates, locked to crates.io.
fn cargo_tree(root: &Path) {
    std::fs::create_dir_all(root.join("src")).unwrap();
    let deps: String = CRATES.iter().map(|(n, v)| format!("{n} = \"{v}\"\n")).collect();
    std::fs::write(
        root.join("Cargo.toml"),
        format!("[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n{deps}"),
    )
    .unwrap();
    std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
    let mut lock = String::from("version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndependencies = [\n");
    for (n, _) in CRATES {
        lock.push_str(&format!(" \"{n}\",\n"));
    }
    lock.push_str("]\n");
    for (n, v) in CRATES {
        lock.push_str(&format!(
            "\n[[package]]\nname = \"{n}\"\nversion = \"{v}\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"{}\"\n",
            "0".repeat(64)
        ));
    }
    std::fs::write(root.join("Cargo.lock"), lock).unwrap();
}

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
    normalized: [String; 3],
}

/// An `--offline` scan of `target` (`--path` or `--image`) in all three
/// formats, with a fresh `HOME` and `XDG_CONFIG_HOME`, the deps.dev cache at
/// `cache`, and every other cache of waybill's at an empty directory.
fn scan(work: &Path, target: &[&str], cache: &Path, args: &[&str]) -> Scan {
    let n = {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        N.fetch_add(1, Ordering::Relaxed)
    };
    let d = work.join(format!("scan-{n}"));
    for sub in ["home", "config", "empty", "out"] {
        std::fs::create_dir_all(d.join(sub)).unwrap();
    }
    let out = |f: &str| d.join("out").join(f);
    let o = Command::new(common::bin())
        .env("HOME", d.join("home"))
        .env("XDG_CONFIG_HOME", d.join("config"))
        .env_remove("WAYBILL_DEPS_DEV_NO_CACHE")
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", cache)
        .env("WAYBILL_STACK_SNAPSHOT_CACHE", d.join("empty"))
        .env("WAYBILL_NIXPKGS_CACHE", d.join("empty"))
        .env("WAYBILL_IDENTITY_CACHE_DIR", d.join("empty"))
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .arg("--offline")
        .args(["sbom", "scan"])
        .args(target)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", out("o.cdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", out("o.spdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", out("o.spdx3.json").display()))
        .args(args)
        .output()
        .unwrap();
    assert!(o.status.success(), "scan {target:?} failed: {}", String::from_utf8_lossy(&o.stderr));
    for sub in ["home", "config"] {
        let left: Vec<_> = walk(&d.join(sub));
        assert!(left.is_empty(), "the scan wrote into {sub}: {left:?}");
    }
    let raw = ["o.cdx.json", "o.spdx.json", "o.spdx3.json"].map(|f| std::fs::read_to_string(out(f)).unwrap());
    let root = Path::new(target[1]);
    let normalized = [
        common::normalize::normalize_cdx_for_golden(&raw[0], root),
        common::normalize::normalize_spdx23_for_golden(&raw[1], root),
        common::normalize::normalize_spdx3_for_golden(&raw[2], root),
    ];
    let p = |s: &str| -> Value { serde_json::from_str(s).unwrap() };
    Scan { cdx: p(&raw[0]), spdx2: p(&raw[1]), spdx3: p(&raw[2]), normalized }
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

fn assert_same(a: &Scan, b: &Scan, what: &str) {
    for (i, f) in ["CycloneDX", "SPDX 2.3", "SPDX 3"].iter().enumerate() {
        assert_eq!(a.normalized[i], b.normalized[i], "{what}: the {f} documents differ");
    }
}

fn components(cdx: &Value) -> Vec<&Value> {
    fn walk<'a>(cs: &'a Value, out: &mut Vec<&'a Value>) {
        for c in cs.as_array().into_iter().flatten() {
            out.push(c);
            walk(&c["components"], out);
        }
    }
    let mut out = vec![&cdx["metadata"]["component"]];
    walk(&cdx["components"], &mut out);
    out
}

fn component<'a>(cdx: &'a Value, name: &str) -> &'a Value {
    components(cdx).into_iter().find(|c| c["name"] == name).unwrap_or_else(|| panic!("no component {name}"))
}

fn prop(c: &Value, key: &str) -> Option<String> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == key).map(|p| p["value"].as_str().unwrap().to_string())
}

const C340: &str = "waybill:host-cache-facts";

fn c340(c: &Value) -> Option<Value> {
    prop(c, C340).map(|v| serde_json::from_str(&v).unwrap())
}

/// The SPDX 2.3 package's and the SPDX 3 element's C340 values, by name.
fn spdx_c340(s: &Scan, name: &str) -> (Option<Value>, Option<Value>) {
    fn from<'a>(items: impl Iterator<Item = &'a Value>) -> Option<Value> {
        items
            .filter_map(|a| a["comment"].as_str().or_else(|| a["statement"].as_str()))
            .filter_map(|t| serde_json::from_str::<Value>(t).ok())
            .find(|v| v["field"] == C340)
            .map(|v| v["value"].clone())
    }
    let pkg = s.spdx2["packages"].as_array().unwrap().iter().find(|p| p["name"] == name).unwrap();
    let two = from(pkg["annotations"].as_array().into_iter().flatten());
    let graph = s.spdx3["@graph"].as_array().unwrap();
    let id = graph.iter().find(|e| e["name"] == name && e["type"] == "software_Package").unwrap()["spdxId"].clone();
    let three = from(graph.iter().filter(|e| e["type"] == "Annotation" && e["subject"] == id));
    (two, three)
}

struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        cargo_tree(&dir.path().join("tree"));
        Fixture { dir }
    }
    fn tree(&self) -> PathBuf {
        self.dir.path().join("tree")
    }
    fn target(&self) -> Vec<String> {
        vec!["--path".into(), self.tree().display().to_string()]
    }
    /// A cache answering `a` and `b`, fetched `age` seconds ago; their
    /// `fetched_at` values.
    fn seeded(&self, name: &str, age: u64) -> (PathBuf, Vec<u64>) {
        let dir = self.dir.path().join(name);
        let times = CRATES[..2].iter().map(|(n, v)| seed_deps_dev(&dir, n, v, record(n), age)).collect();
        (dir, times)
    }
    fn empty(&self, name: &str) -> PathBuf {
        let p = self.dir.path().join(name);
        std::fs::create_dir_all(&p).unwrap();
        p
    }
}

fn strs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

fn rfc3339(secs: u64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp(secs as i64, 0).unwrap().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

// ---------------------------------------------------------------------------
// User Story 1: an offline scan does not depend on answers the tree does not
// pin (FR-001, FR-002, FR-003).
// ---------------------------------------------------------------------------

/// T006 (FR-001): without the flag, a cache filled by earlier online scans
/// changes nothing offline.
fn us1_without_the_flag_an_offline_scan_reads_no_deps_dev_cache(sh: &Shared) {
    let (fx, cold) = (&sh.fx, &sh.cold);
    let (cache, _) = fx.seeded("cache", 60);
    let warm = scan(fx.dir.path(), &strs(&fx.target()), &cache, &[]);
    assert_eq!(prop(component(&cold.cdx, "waybill-fixture-a"), "waybill:deps-dev-match"), None, "the cold scan matched");
    assert_same(cold, &warm, "a seeded deps.dev cache, offline, without the flag");
}

/// T006 (FR-002): with the flag, each cached answer used is recorded in C340
/// with when it was fetched, in all three formats; an unanswered component
/// carries none.
#[test]
fn us1_with_the_flag_each_cached_answer_is_recorded() {
    let fx = Fixture::new();
    let (cache, times) = fx.seeded("cache", 60);
    let s = scan(fx.dir.path(), &strs(&fx.target()), &cache, &["--deps-dev-offline-cache"]);
    for (i, (name, _)) in CRATES[..2].iter().enumerate() {
        let c = component(&s.cdx, name);
        assert!(prop(c, "waybill:deps-dev-match").is_some(), "{name}: no deps.dev match");
        assert!(c["licenses"].to_string().contains("MIT"), "{name}: no licence");
        assert!(c["externalReferences"].to_string().contains("waybill-fixture"), "{name}: no reference");
        let want = json!([{"cache": "deps-dev", "fields": ["deps-dev-match", "external-references", "licenses"], "fetched": rfc3339(times[i])}]);
        assert_eq!(c340(c), Some(want.clone()), "{name}: CycloneDX C340");
        let (two, three) = spdx_c340(&s, name);
        assert_eq!(two, Some(want.clone()), "{name}: SPDX 2.3 C340");
        assert_eq!(three, Some(want), "{name}: SPDX 3 C340");
    }
    let c = component(&s.cdx, "waybill-fixture-c");
    assert_eq!(c340(c), None, "an unanswered crate carries C340");
    assert_eq!(prop(c, "waybill:deps-dev-match"), None);
}

/// T006: an entry past its freshness bound is a miss, with or without the
/// flag.
fn us1_an_expired_answer_is_a_miss(sh: &Shared) {
    let (fx, cold) = (&sh.fx, &sh.cold);
    // Its own directory: the other checks seed the same fixture's `cache`.
    let (cache, _) = fx.seeded("cache-expired", 7200);
    for args in [&[][..], &["--deps-dev-offline-cache"][..]] {
        let s = scan(fx.dir.path(), &strs(&fx.target()), &cache, args);
        assert_same(cold, &s, &format!("an expired cache, {args:?}"));
    }
}

/// T006: `--enrich-no-cache` wins over the flag.
fn us1_enrich_no_cache_wins(sh: &Shared) {
    let (fx, cold) = (&sh.fx, &sh.cold);
    // Its own directory: the other checks seed the same fixture's `cache`.
    let (cache, _) = fx.seeded("cache-enrich", 60);
    let s = scan(fx.dir.path(), &strs(&fx.target()), &cache, &["--deps-dev-offline-cache", "--enrich-no-cache"]);
    assert_same(cold, &s, "--enrich-no-cache with the flag");
}

/// One fixture and its offline scan with an empty deps.dev cache and no
/// flag, which the three checks above each built and ran.
struct Shared {
    fx: Fixture,
    cold: Scan,
}

/// Spec 2022: those checks run against one fixture and one cold scan; a
/// failure names every check that failed.
#[test]
fn the_cold_scan_passes_every_check() {
    let fx = Fixture::new();
    let cold = scan(fx.dir.path(), &strs(&fx.target()), &fx.empty("cache-empty"), &[]);
    common::checks::run(
        &Shared { fx, cold },
        &[
            ("us1_without_the_flag_an_offline_scan_reads_no_deps_dev_cache", us1_without_the_flag_an_offline_scan_reads_no_deps_dev_cache),
            ("us1_an_expired_answer_is_a_miss", us1_an_expired_answer_is_a_miss),
            ("us1_enrich_no_cache_wins", us1_enrich_no_cache_wins),
        ],
    );
}

/// A one-layer `docker save` archive holding `dir`'s files under `app/`.
fn image_tar(dir: &Path, out: &Path) {
    fn add(t: &mut tar::Builder<Vec<u8>>, name: &str, body: &[u8]) {
        let mut h = tar::Header::new_gnu();
        h.set_size(body.len() as u64);
        h.set_mode(0o644);
        h.set_mtime(0);
        h.set_cksum();
        t.append_data(&mut h, name, body).unwrap();
    }
    let mut layer = tar::Builder::new(Vec::new());
    let mut files = walk(dir);
    files.sort();
    for f in files {
        let rel = f.strip_prefix(dir).unwrap().to_string_lossy().into_owned();
        add(&mut layer, &format!("app/{rel}"), &std::fs::read(&f).unwrap());
    }
    let layer = layer.into_inner().unwrap();
    let hex = |b: &[u8]| sha2::Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    let dig = hex(&layer);
    let cfg = json!({"architecture": "amd64", "os": "linux", "rootfs": {"type": "layers", "diff_ids": [format!("sha256:{dig}")]}}).to_string();
    let cdig = hex(cfg.as_bytes());
    let man = json!([{"Config": format!("{cdig}.json"), "RepoTags": ["waybill-fixture-app:1"], "Layers": [format!("{dig}/layer.tar")]}]).to_string();
    let mut image = tar::Builder::new(Vec::new());
    add(&mut image, &format!("{dig}/layer.tar"), &layer);
    add(&mut image, &format!("{cdig}.json"), cfg.as_bytes());
    add(&mut image, "manifest.json", man.as_bytes());
    std::fs::write(out, image.into_inner().unwrap()).unwrap();
}

/// T006 (analyze C1): the same for an image scan.
#[test]
fn us1_an_offline_image_scan_reads_no_deps_dev_cache() {
    let fx = Fixture::new();
    let (cache, _) = fx.seeded("cache", 60);
    let image = fx.dir.path().join("image.tar");
    image_tar(&fx.tree(), &image);
    let target = vec!["--image".to_string(), image.display().to_string()];
    let cold = scan(fx.dir.path(), &strs(&target), &fx.empty("cache-empty"), &[]);
    let warm = scan(fx.dir.path(), &strs(&target), &cache, &[]);
    assert_same(&cold, &warm, "an image, a seeded deps.dev cache, offline, without the flag");
}

// ---------------------------------------------------------------------------
// User Story 3: an offline Go scan writes nothing of Go's into the user's
// home directory (FR-006, FR-007).
// ---------------------------------------------------------------------------

fn go_on_path() -> bool {
    Command::new("go").arg("version").output().map(|o| o.status.success()).unwrap_or(false)
}

/// A Go module requiring and importing one module no cache holds. Measured
/// (plan-time.md): waybill's `go list all` on such a tree writes Go's build
/// cache (57 files) even though it then fails offline. A tree with no
/// requirement, or with an empty `go.sum`, writes none, which would make the
/// build-cache checks vacuous.
fn go_tree(root: &Path) {
    std::fs::create_dir_all(root).unwrap();
    std::fs::write(
        root.join("go.mod"),
        "module example.invalid/waybill-fixture-app\n\ngo 1.21\n\nrequire example.invalid/waybill-fixture-dep v1.0.0\n",
    )
    .unwrap();
    // `go.sum` lines (with placeholder hashes) make waybill run the `go`
    // children at all; with an empty `go.sum` it runs none (measured).
    let h1 = format!("h1:{}=", "A".repeat(43));
    std::fs::write(
        root.join("go.sum"),
        format!("example.invalid/waybill-fixture-dep v1.0.0 {h1}\nexample.invalid/waybill-fixture-dep v1.0.0/go.mod {h1}\n"),
    )
    .unwrap();
    std::fs::write(root.join("main.go"), "package main\n\nimport _ \"example.invalid/waybill-fixture-dep\"\n\nfunc main() {}\n").unwrap();
}

/// A scan of `tree` with a fresh `HOME` and `XDG_CONFIG_HOME`, `PATH` led by
/// `path_first`; returns those two directories, for inspection.
fn scan_go(work: &Path, tree: &Path, offline: bool, path_first: Option<&Path>, env: &[(&str, String)], args: &[&str]) -> (PathBuf, PathBuf) {
    let n = {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        N.fetch_add(1, Ordering::Relaxed)
    };
    let d = work.join(format!("go-scan-{n}"));
    let (home, config) = (d.join("home"), d.join("config"));
    for p in [&home, &config] {
        std::fs::create_dir_all(p).unwrap();
    }
    let path = match path_first {
        Some(p) => format!("{}:{}", p.display(), std::env::var("PATH").unwrap_or_default()),
        None => std::env::var("PATH").unwrap_or_default(),
    };
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", &home)
        .env("XDG_CONFIG_HOME", &config)
        .env("PATH", path)
        .env_remove("GOMODCACHE")
        .env_remove("GOPATH")
        .env_remove("GOCACHE")
        .env_remove("GOENV")
        .env_remove("GOFLAGS")
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z");
    for (k, v) in env {
        cmd.env(k, v);
    }
    if offline {
        cmd.arg("--offline");
    }
    cmd.args(["sbom", "scan", "--path"]).arg(tree).args(["--no-deep-hash", "--no-deps-dev", "--no-clearly-defined", "--output"]);
    cmd.arg(d.join("o.cdx.json")).args(args);
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    (home, config)
}

fn rel(root: &Path, files: Vec<PathBuf>) -> Vec<String> {
    files.iter().map(|f| f.strip_prefix(root).unwrap().display().to_string()).collect()
}

/// T011 (FR-006): an offline Go scan, without `--go-host-cache`, leaves
/// `HOME` and `XDG_CONFIG_HOME` empty: no build cache, no telemetry.
#[test]
fn us3_an_offline_go_scan_writes_nothing_under_home() {
    if !go_on_path() {
        eprintln!("skipped: no go on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    go_tree(&dir.path().join("tree"));
    let (home, config) = scan_go(dir.path(), &dir.path().join("tree"), true, None, &[], &[]);
    assert_eq!(rel(&home, walk(&home)), Vec::<String>::new(), "the scan wrote under HOME");
    assert_eq!(rel(&config, walk(&config)), Vec::<String>::new(), "the scan wrote under XDG_CONFIG_HOME");
}

/// T011 (FR-006): online, the build cache is still the scan's own: no
/// `go-build` under `HOME`.
#[test]
fn us3_an_online_go_scan_writes_no_build_cache_under_home() {
    if !go_on_path() {
        eprintln!("skipped: no go on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    go_tree(&dir.path().join("tree"));
    let (home, config) = scan_go(dir.path(), &dir.path().join("tree"), false, None, &[("GOPROXY", "off".into())], &[]);
    let written: Vec<String> = rel(&home, walk(&home)).into_iter().chain(rel(&config, walk(&config))).collect();
    assert!(!written.iter().any(|f| f.contains("go-build")), "a build cache under HOME: {written:?}");
}

/// A fake `go` that answers `go version` and logs each call as
/// `args|HOME|XDG_CONFIG_HOME|GOCACHE`, then fails.
fn logging_go(dir: &Path, log: &Path) -> PathBuf {
    let bin = dir.join("fake-go");
    std::fs::create_dir_all(&bin).unwrap();
    let script = format!(
        "#!/bin/sh\necho \"$*|$HOME|$XDG_CONFIG_HOME|$GOCACHE\" >> '{}'\nif [ \"$1\" = version ]; then echo 'go version go1.27.3 waybill-fixture'; exit 0; fi\nexit 1\n",
        log.display()
    );
    std::fs::write(bin.join("go"), script).unwrap();
    std::fs::set_permissions(bin.join("go"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    bin
}

struct Call {
    args: String,
    home: String,
    config: String,
    gocache: String,
}

fn calls(log: &Path) -> Vec<Call> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            Call { args: f[0].into(), home: f[1].into(), config: f[2].into(), gocache: f[3].into() }
        })
        .collect()
}

/// A child that may reach the network on an online scan: every one but the
/// `go version` and `go env` probes (`go list` and `go mod why` fetch modules
/// online too).
fn may_fetch(args: &str, offline: bool) -> bool {
    !offline && !args.starts_with("version") && !args.starts_with("env")
}

/// T011 (FR-006, FR-007, analyze U1): which children see a scratch `HOME`,
/// `XDG_CONFIG_HOME` and `GOCACHE`. Offline children get scratch ones; the
/// online fetchers keep the user's `HOME`; under `--go-host-cache` every child
/// sees the user's.
#[test]
fn us3_each_go_child_gets_the_environment_it_should() {
    let dir = tempfile::tempdir().unwrap();
    let tree = dir.path().join("tree");
    go_tree(&tree);
    for (label, offline, args) in [
        ("offline", true, &[][..]),
        ("online", false, &["--warm-go-cache=per-workspace"][..]),
        ("online, --go-host-cache", false, &["--go-host-cache", "--warm-go-cache=per-workspace"][..]),
    ] {
        let log = dir.path().join(format!("calls-{}.log", label.replace([' ', ',', '-'], "_")));
        let fake = logging_go(dir.path(), &log);
        let (home, config) = scan_go(dir.path(), &tree, offline, Some(&fake), &[("GOPROXY", "off".into())], args);
        let (home, config) = (home.display().to_string(), config.display().to_string());
        let cs = calls(&log);
        assert!(cs.iter().any(|c| c.args.starts_with("version")), "{label}: no go version probe ran: {:?}", cs.iter().map(|c| &c.args).collect::<Vec<_>>());
        let host = label.contains("--go-host-cache");
        for c in &cs {
            if host {
                assert_eq!(c.home, home, "{label}: `{}` lost the user's HOME", c.args);
                assert_eq!(c.gocache, "", "{label}: `{}` got a GOCACHE", c.args);
            } else if may_fetch(&c.args, offline) {
                assert_eq!(c.home, home, "{label}: `{}` lost the user's HOME (credentials)", c.args);
                assert!(c.gocache.contains("waybill-scratch-"), "{label}: `{}` has GOCACHE {:?}", c.args, c.gocache);
            } else {
                assert!(c.home.contains("waybill-scratch-"), "{label}: `{}` has HOME {:?}", c.args, c.home);
                assert!(c.config.contains("waybill-scratch-") && c.config != config, "{label}: `{}` has XDG_CONFIG_HOME {:?}", c.args, c.config);
                assert!(c.gocache.contains("waybill-scratch-"), "{label}: `{}` has GOCACHE {:?}", c.args, c.gocache);
            }
        }
        if !offline {
            assert!(cs.iter().any(|c| may_fetch(&c.args, offline)), "{label}: no online fetcher ran: {:?}", cs.iter().map(|c| &c.args).collect::<Vec<_>>());
        }
        assert!(!cs.iter().any(|c| c.args.starts_with("env") && !host), "{label}: `go env` ran without the gate");
    }
}

// ---------------------------------------------------------------------------
// User Story 4: nothing is left behind (FR-008).
// ---------------------------------------------------------------------------

/// T015 found `waybill repo report` leaving the per-scan scratch directory in
/// `$TMPDIR` on a Go tree: only `sbom scan` held the guard that removes it.
#[test]
fn us4_repo_report_leaves_no_scratch_directory() {
    if !go_on_path() {
        eprintln!("skipped: no go on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    go_tree(&dir.path().join("tree"));
    let tmp = dir.path().join("tmp");
    let home = dir.path().join("home");
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let o = Command::new(common::bin())
        .env("TMPDIR", &tmp)
        .env("HOME", &home)
        .args(["repo", "report", "--path"])
        .arg(dir.path().join("tree"))
        .arg("--output")
        .arg(dir.path().join("report.json"))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let left: Vec<_> = std::fs::read_dir(&tmp).unwrap().flatten().map(|e| e.file_name()).collect();
    assert!(left.is_empty(), "repo report left {left:?} in TMPDIR");
}
