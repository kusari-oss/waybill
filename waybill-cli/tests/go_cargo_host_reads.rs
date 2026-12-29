//! Spec 1990: a Go or cargo project's document depends only on its tree
//! unless the operator opts in to the host's module or cargo caches; what a
//! host cache contributes is recorded; an image's modules are never described
//! from the scanning host (#2129, #2134).
//!
//! The probe's fixtures (`specs/1990-go-cargo-host-reads/measurements/
//! go-host-probe.sh`), built at run time with synthetic `waybill-fixture-*`
//! names: a `file://` module proxy holding three modules, a tree whose main
//! package imports one of them and requires another it never imports, and a
//! warm module cache filled from the proxy by the real `go` toolchain. No
//! network. Tests that need `go` skip, saying so, when it is absent.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const MODULES: [&str; 3] = ["dep", "indirect", "unused"];

fn go() -> Option<PathBuf> {
    let out = Command::new("go").arg("env").arg("GOROOT").output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(PathBuf::from(String::from_utf8(out.stdout).ok()?.trim()).join("bin"))
}

macro_rules! need_go {
    () => {
        match go() {
            Some(bin) => bin,
            None => {
                eprintln!("skipped: no go on PATH");
                return;
            }
        }
    };
}

/// The proxy, the tree and a warm cache, under one temporary directory.
struct Fixture {
    dir: tempfile::TempDir,
    go_bin: PathBuf,
}

impl Fixture {
    fn proxy(&self) -> PathBuf {
        self.dir.path().join("proxy")
    }
    fn tree(&self) -> PathBuf {
        self.dir.path().join("tree")
    }
    /// A warm module cache (a fresh copy, so a scan cannot change the one
    /// another scan reads).
    fn warm_copy(&self, at: &Path) -> PathBuf {
        copy_tree(&self.dir.path().join("warm"), at);
        at.to_path_buf()
    }
    fn empty(&self, name: &str) -> PathBuf {
        let p = self.dir.path().join(name);
        std::fs::create_dir_all(&p).unwrap();
        p
    }
}

fn mod_text(m: &str) -> String {
    match m {
        "dep" => "module example.invalid/waybill-fixture-dep\n\ngo 1.21\n\nrequire example.invalid/waybill-fixture-indirect v1.0.0\n".into(),
        other => format!("module example.invalid/waybill-fixture-{other}\n\ngo 1.21\n"),
    }
}

fn mod_files(m: &str) -> Vec<(String, String)> {
    match m {
        "dep" => vec![("dep.go".into(), "package dep\n\nimport _ \"example.invalid/waybill-fixture-indirect\"\n\nfunc Dep() {}\n".into())],
        other => vec![(format!("{other}.go"), format!("package {other}\n"))],
    }
}

fn fixture(go_bin: PathBuf) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let proxy = dir.path().join("proxy");
    for m in MODULES {
        let v = proxy.join(format!("example.invalid/waybill-fixture-{m}/@v"));
        std::fs::create_dir_all(&v).unwrap();
        std::fs::write(v.join("list"), "v1.0.0\n").unwrap();
        std::fs::write(v.join("v1.0.0.mod"), mod_text(m)).unwrap();
        std::fs::write(v.join("v1.0.0.info"), r#"{"Version":"v1.0.0","Time":"2026-01-01T00:00:00Z"}"#).unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(v.join("v1.0.0.zip")).unwrap());
        let prefix = format!("example.invalid/waybill-fixture-{m}@v1.0.0/");
        let opts = zip::write::FileOptions::default();
        z.start_file(format!("{prefix}go.mod"), opts).unwrap();
        z.write_all(mod_text(m).as_bytes()).unwrap();
        for (f, body) in mod_files(m) {
            z.start_file(format!("{prefix}{f}"), opts).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    let tree = dir.path().join("tree");
    std::fs::create_dir_all(&tree).unwrap();
    std::fs::write(
        tree.join("go.mod"),
        "module example.invalid/waybill-fixture-app\n\ngo 1.21\n\nrequire (\n\texample.invalid/waybill-fixture-dep v1.0.0\n\texample.invalid/waybill-fixture-unused v1.0.0\n)\n\nrequire example.invalid/waybill-fixture-indirect v1.0.0 // indirect\n",
    )
    .unwrap();
    std::fs::write(tree.join("main.go"), "package main\n\nimport dep \"example.invalid/waybill-fixture-dep\"\n\nfunc main() { dep.Dep() }\n").unwrap();
    // The warm cache and go.sum, from the proxy, with the real toolchain.
    let warm = dir.path().join("warm");
    let gohome = dir.path().join("gohome");
    std::fs::create_dir_all(&gohome).unwrap();
    let goenv = |cmd: &mut Command| {
        cmd.env_clear()
            .env("PATH", format!("{}:/usr/bin:/bin", go_bin.display()))
            .env("HOME", &gohome)
            .env("GOMODCACHE", &warm)
            .env("GOPROXY", format!("file://{}", proxy.display()))
            .env("GOSUMDB", "off")
            .env("GOFLAGS", "-mod=mod -modcacherw")
            .env("GOTOOLCHAIN", "local")
            .current_dir(&tree);
    };
    let mut sums = Vec::new();
    for m in MODULES {
        let mut cmd = Command::new(go_bin.join("go"));
        goenv(&mut cmd);
        let out = cmd.args(["mod", "download", "-json", &format!("example.invalid/waybill-fixture-{m}@v1.0.0")]).output().unwrap();
        assert!(out.status.success(), "go mod download {m}: {}", String::from_utf8_lossy(&out.stderr));
        let d: Value = serde_json::from_slice(&out.stdout).unwrap();
        sums.push(format!("{} {} {}", d["Path"].as_str().unwrap(), d["Version"].as_str().unwrap(), d["Sum"].as_str().unwrap()));
        sums.push(format!("{} {}/go.mod {}", d["Path"].as_str().unwrap(), d["Version"].as_str().unwrap(), d["GoModSum"].as_str().unwrap()));
    }
    sums.sort();
    std::fs::write(tree.join("go.sum"), sums.join("\n") + "\n").unwrap();
    let mut cmd = Command::new(go_bin.join("go"));
    goenv(&mut cmd);
    let out = cmd.args(["list", "all"]).output().unwrap();
    assert!(out.status.success(), "go list all: {}", String::from_utf8_lossy(&out.stderr));
    Fixture { dir, go_bin }
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
            let mut perms = std::fs::metadata(&target).unwrap().permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            std::fs::set_permissions(&target, perms).unwrap();
        }
    }
}

/// Every file under `root`, relative path to content: to show a cache is
/// unchanged.
fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                out.insert(p.strip_prefix(root).unwrap().to_string_lossy().into_owned(), std::fs::read(&p).unwrap_or_default());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
    normalized: [String; 3],
    stderr: String,
}

/// One scan of `target` (`--path` or `--image`), all three formats, with
/// `HOME` and the given variables; the Go and cargo variables not given are
/// removed. `with_go` false leaves `go` off PATH.
fn scan(fx: &Fixture, target: &[&str], home: &Path, env: &[(&str, &str)], with_go: bool, args: &[&str]) -> Scan {
    let out = fx.dir.path().join(format!("out-{}", rand_suffix()));
    std::fs::create_dir_all(&out).unwrap();
    let paths = ["o.cdx.json", "o.spdx.json", "o.spdx3.json"].map(|f| out.join(f));
    let path_var = if with_go { format!("{}:/usr/bin:/bin", fx.go_bin.display()) } else { "/usr/bin:/bin".to_string() };
    let mut cmd = Command::new(common::bin());
    cmd.env_remove("GOMODCACHE")
        .env_remove("GOPATH")
        .env_remove("GOENV")
        .env_remove("GOFLAGS")
        .env_remove("GOPROXY")
        .env_remove("CARGO_HOME")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("WAYBILL_NO_GO_MOD_WHY")
        .env("PATH", path_var)
        .env("HOME", home)
        .env("WAYBILL_DEPS_DEV_NO_CACHE", "1")
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1");
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.args(target)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", paths[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", paths[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", paths[2].display()))
        .args(args);
    let o = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "scan {target:?} failed: {stderr}");
    let raw = paths.clone().map(|p| std::fs::read_to_string(p).unwrap());
    let root = fx.tree();
    let normalized = [
        common::normalize::normalize_cdx_for_golden(&raw[0], &root),
        common::normalize::normalize_spdx23_for_golden(&raw[1], &root),
        common::normalize::normalize_spdx3_for_golden(&raw[2], &root),
    ];
    let parse = |s: &str| -> Value { serde_json::from_str(s).unwrap() };
    Scan { cdx: parse(&raw[0]), spdx2: parse(&raw[1]), spdx3: parse(&raw[2]), normalized, stderr }
}

fn rand_suffix() -> String {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    N.fetch_add(1, Ordering::Relaxed).to_string()
}

fn path_scan(fx: &Fixture) -> Vec<String> {
    vec!["--offline".into(), "sbom".into(), "scan".into(), "--path".into(), fx.tree().display().to_string()]
}

fn online_scan(fx: &Fixture) -> Vec<String> {
    vec![
        "sbom".into(),
        "scan".into(),
        "--path".into(),
        fx.tree().display().to_string(),
        "--no-deps-dev".into(),
        "--no-clearly-defined".into(),
        "--enrich-no-cache".into(),
    ]
}

fn strs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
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

fn module<'a>(cdx: &'a Value, m: &str) -> &'a Value {
    let name = format!("example.invalid/waybill-fixture-{m}");
    components(cdx).into_iter().find(|c| c["name"] == name.as_str()).unwrap_or_else(|| panic!("no module {name}"))
}

fn prop(c: &Value, key: &str) -> Option<String> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == key).map(|p| p["value"].as_str().unwrap().to_string())
}

fn c104(cdx: &Value) -> Option<String> {
    cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == "waybill:graph-completeness").map(|p| p["value"].as_str().unwrap().to_string())
}

/// The empty-host profile: partial, every module from go.sum, no C345.
fn assert_empty_profile(s: &Scan, what: &str) {
    assert_eq!(c104(&s.cdx).as_deref(), Some("partial"), "{what}: C104");
    for m in MODULES {
        let c = module(&s.cdx, m);
        assert_eq!(prop(c, "waybill:go-transitive-source").as_deref(), Some("go-sum-fallback"), "{what}: {m}'s source");
        assert_eq!(prop(c, "waybill:management-source"), None, "{what}: {m} carries C345");
    }
}

const WARNING: &str = "--go-host-cache to use it";

// ---------------------------------------------------------------------------
// User Story 1: a default Go scan gives one document per commit (FR-001 to
// FR-004, FR-009).
// ---------------------------------------------------------------------------

/// T006: without the flag, no host cache changes the document, offline, with
/// or without `go` on PATH; the warning names the flag when a host cache
/// exists, and never reaches the document.
fn us1_an_offline_go_scan_reads_no_host_cache(sh: &Shared) {
    let (fx, target, empty) = (&sh.fx, &sh.target, &sh.empty);
    // One empty-HOME document per toolchain state: C196 (`go-mod-why-reason`)
    // says whether `go` was on PATH (`no-toolchain`), a record of the host's
    // toolchain that is unchanged by this spec, not of its module cache.
    let cold = |with_go: bool| scan(fx, &strs(target), empty, &[], with_go, &[]);
    let (cold_go, cold_no_go) = (&sh.cold, cold(false));
    for c in [cold_go, &cold_no_go] {
        assert_empty_profile(c, "empty HOME");
        assert!(!c.stderr.contains(WARNING), "empty HOME: a warning with no host cache");
    }
    let warm_home = fx.empty("home-warm");
    fx.warm_copy(&warm_home.join("go/pkg/mod"));
    let gomodcache = fx.warm_copy(&fx.dir.path().join("gomodcache"));
    let gopath = fx.empty("gopath");
    fx.warm_copy(&gopath.join("pkg/mod"));
    type Case<'a> = (&'a str, PathBuf, Vec<(&'a str, String)>);
    let cases: Vec<Case> = vec![
        ("warm HOME", warm_home.clone(), vec![]),
        ("warm GOMODCACHE", empty.clone(), vec![("GOMODCACHE", gomodcache.display().to_string())]),
        ("warm GOPATH", empty.clone(), vec![("GOPATH", gopath.display().to_string())]),
    ];
    for (what, home, env) in &cases {
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        for with_go in [true, false] {
            let s = scan(fx, &strs(target), home, &env, with_go, &[]);
            let what = format!("{what}, go on PATH: {with_go}");
            assert_empty_profile(&s, &what);
            assert_same(if with_go { cold_go } else { &cold_no_go }, &s, &what);
            // Without `go`, the cache is still found from the environment.
            assert!(s.stderr.contains(WARNING), "{what}: no warning naming {WARNING}");
        }
    }
}

/// T006: online (the network shut with `GOPROXY=off`), the same.
#[test]
fn us1_an_online_go_scan_reads_no_host_cache() {
    let go_bin = need_go!();
    let fx = fixture(go_bin);
    let target = online_scan(&fx);
    let env = [("GOPROXY", "off"), ("GOFLAGS", "-mod=mod")];
    let cold = scan(&fx, &strs(&target), &fx.empty("home-empty"), &env, true, &[]);
    assert_empty_profile(&cold, "online, empty HOME");
    let warm_home = fx.empty("home-warm");
    fx.warm_copy(&warm_home.join("go/pkg/mod"));
    let warm = scan(&fx, &strs(&target), &warm_home, &env, true, &[]);
    assert_empty_profile(&warm, "online, warm HOME");
    assert_same(&cold, &warm, "online, warm HOME");
}

/// T006 (analyze U1): Go's configuration file is not read either.
fn us1_gos_configuration_file_is_not_read(sh: &Shared) {
    let (fx, target, empty) = (&sh.fx, &sh.target, &sh.empty);
    let cold = &sh.cold;
    let cache = fx.warm_copy(&fx.dir.path().join("gomodcache"));
    let goenv = fx.dir.path().join("goenv");
    std::fs::write(&goenv, format!("GOMODCACHE={}\nGOFLAGS=-mod=vendor\n", cache.display())).unwrap();
    let s = scan(fx, &strs(target), empty, &[("GOENV", goenv.to_str().unwrap())], true, &[]);
    assert_empty_profile(&s, "a GOENV file naming the warm cache");
    assert_same(cold, &s, "a GOENV file naming the warm cache");
}

/// T006 (FR-003): `--warm-go-cache` without the flag leaves the host's cache
/// byte-unchanged.
#[test]
fn us1_warm_go_cache_never_writes_the_host_cache() {
    let go_bin = need_go!();
    let fx = fixture(go_bin);
    let home = fx.empty("home-warm");
    let host_cache = fx.warm_copy(&home.join("go/pkg/mod"));
    // A module the host does not hold, so `go mod download` has something
    // to fetch from the proxy.
    std::fs::remove_dir_all(host_cache.join("cache/download/example.invalid/waybill-fixture-unused")).unwrap();
    let before = snapshot(&host_cache);
    let proxy = format!("file://{}", fx.proxy().display());
    let env = [("GOPROXY", proxy.as_str()), ("GOSUMDB", "off"), ("GOFLAGS", "-mod=mod")];
    let target = online_scan(&fx);
    scan(&fx, &strs(&target), &home, &env, true, &["--warm-go-cache=per-workspace"]);
    assert_eq!(snapshot(&host_cache), before, "--warm-go-cache wrote into the host's module cache");
}

// ---------------------------------------------------------------------------
// User Story 2: an image's modules are never described from the scanning
// host (FR-005).
// ---------------------------------------------------------------------------

/// A one-layer `docker save` archive holding each `(directory, at)` pair's
/// files under `at` (the probe's layout).
fn image_tar(out: &Path, dirs: &[(&Path, &str)]) -> PathBuf {
    use sha2::Digest;
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.push(p);
            }
        }
    }
    fn add(t: &mut tar::Builder<Vec<u8>>, name: &str, body: &[u8], mode: u32) {
        let mut h = tar::Header::new_gnu();
        h.set_size(body.len() as u64);
        h.set_mode(mode);
        h.set_mtime(0);
        h.set_cksum();
        t.append_data(&mut h, name, body).unwrap();
    }
    let mut layer = tar::Builder::new(Vec::new());
    for (dir, at) in dirs {
        let mut files = Vec::new();
        walk(dir, &mut files);
        for f in files {
            let rel = f.strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/");
            add(&mut layer, &format!("{at}/{rel}"), &std::fs::read(&f).unwrap(), 0o644);
        }
    }
    let layer = layer.into_inner().unwrap();
    let hex = |b: &[u8]| sha2::Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    let dig = hex(&layer);
    let cfg = serde_json::json!({"architecture": "amd64", "os": "linux", "rootfs": {"type": "layers", "diff_ids": [format!("sha256:{dig}")]}}).to_string();
    let cdig = hex(cfg.as_bytes());
    let man = serde_json::json!([{"Config": format!("{cdig}.json"), "RepoTags": ["waybill-fixture-app:1"], "Layers": [format!("{dig}/layer.tar")]}]).to_string();
    let mut image = tar::Builder::new(Vec::new());
    add(&mut image, &format!("{dig}/layer.tar"), &layer, 0o644);
    add(&mut image, &format!("{cdig}.json"), cfg.as_bytes(), 0o644);
    add(&mut image, "manifest.json", man.as_bytes(), 0o644);
    std::fs::write(out, image.into_inner().unwrap()).unwrap();
    out.to_path_buf()
}

fn image_scan(image: &Path) -> Vec<String> {
    vec!["--offline".into(), "sbom".into(), "scan".into(), "--image".into(), image.display().to_string()]
}

/// T012: the image scanned with a warm host `HOME`, with and without
/// `--go-host-cache`, equals the image scanned with an empty `HOME`; no
/// warning, since there is nothing the operator could opt in to.
#[test]
fn us2_an_images_modules_never_come_from_the_host() {
    let go_bin = need_go!();
    let fx = fixture(go_bin);
    let image = image_tar(&fx.dir.path().join("image.tar"), &[(&fx.tree(), "app")]);
    let target = image_scan(&image);
    let cold = scan(&fx, &strs(&target), &fx.empty("home-empty"), &[], true, &[]);
    assert_empty_profile(&cold, "image, empty HOME");
    let warm_home = fx.empty("home-warm");
    fx.warm_copy(&warm_home.join("go/pkg/mod"));
    for args in [&[][..], &["--go-host-cache"][..]] {
        let s = scan(&fx, &strs(&target), &warm_home, &[], true, args);
        let what = format!("image, warm HOME, {args:?}");
        assert_empty_profile(&s, &what);
        assert_same(&cold, &s, &what);
        assert!(!s.stderr.contains(WARNING), "{what}: a warning on an image scan");
    }
}

/// T012 (US2 scenario 2): an image's own module cache is the artifact's, and
/// is read with or without the flag.
#[test]
fn us2_an_images_own_cache_is_read() {
    let go_bin = need_go!();
    let fx = fixture(go_bin);
    let own = fx.warm_copy(&fx.dir.path().join("own-cache"));
    let image = image_tar(&fx.dir.path().join("image.tar"), &[(&fx.tree(), "app"), (&own, "root/go/pkg/mod")]);
    let target = image_scan(&image);
    let empty = fx.empty("home-empty");
    let without = scan(&fx, &strs(&target), &empty, &[], true, &[]);
    let with = scan(&fx, &strs(&target), &empty, &[], true, &["--go-host-cache"]);
    for (s, what) in [(&without, "without the flag"), (&with, "with the flag")] {
        let dep = module(&s.cdx, "dep");
        assert_eq!(prop(dep, "waybill:go-transitive-source").as_deref(), Some("module-cache"), "{what}: dep's edges");
    }
    assert_same(&without, &with, "an image's own cache, with and without the flag");
}

// ---------------------------------------------------------------------------
// User Story 3: an online cargo scan gives one document per commit
// (FR-006).
// ---------------------------------------------------------------------------

/// The crates `cargo metadata` puts in `serde_derive`'s build closure, when
/// the host's cargo home can resolve them (the probe's cargo rows).
const PROC_MACRO_CRATES: [&str; 5] = ["proc-macro2", "quote", "serde_derive", "syn", "unicode-ident"];

fn real_home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap())
}

/// `optional_dep/cargo` copied out, scanned online with `HOME`, the
/// toolchain's own `RUSTUP_HOME`, and `CARGO_HOME` if given; CycloneDX and
/// stderr.
fn cargo_scan(home: &Path, cargo_home: Option<&Path>, args: &[&str]) -> (Value, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let tree = dir.path().join("tree");
    copy_tree(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/optional_dep/cargo"), &tree);
    let out = dir.path().join("o.cdx.json");
    let mut cmd = Command::new(common::bin());
    cmd.env_remove("CARGO_HOME")
        .env_remove("WAYBILL_OFFLINE")
        .env("HOME", home)
        .env("RUSTUP_HOME", std::env::var_os("RUSTUP_HOME").unwrap_or_else(|| real_home().join(".rustup").into()))
        .env("WAYBILL_DEPS_DEV_NO_CACHE", "1")
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("RUST_LOG", "info")
        .env("NO_COLOR", "1");
    if let Some(c) = cargo_home {
        cmd.env("CARGO_HOME", c);
    }
    let o = cmd
        .args(["sbom", "scan", "--path"])
        .arg(&tree)
        .args(["--no-deep-hash", "--no-deps-dev", "--no-clearly-defined", "--enrich-no-cache", "--output"])
        .arg(&out)
        .args(args)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "cargo scan failed: {stderr}");
    let raw = std::fs::read_to_string(&out).unwrap();
    let normalized = common::normalize::normalize_cdx_for_golden(&raw, &tree);
    (serde_json::from_str(&raw).unwrap(), normalized, stderr)
}

fn crate_scope(cdx: &Value, name: &str) -> (Option<String>, Option<String>) {
    let c = components(cdx).into_iter().find(|c| c["name"] == name).unwrap_or_else(|| panic!("no crate {name}"));
    (c["scope"].as_str().map(str::to_string), prop(c, "waybill:lifecycle-scope"))
}

const SKIPPED: &str = "cargo metadata skipped under the absence of --cargo-host-cache";

/// T014: without `--cargo-host-cache`, an online scan does not run `cargo
/// metadata`, so the host's cargo home cannot change the document.
#[test]
fn us3_an_online_cargo_scan_reads_no_cargo_home() {
    if Command::new("cargo").arg("--version").output().map(|o| !o.status.success()).unwrap_or(true) {
        eprintln!("skipped: no cargo on PATH");
        return;
    }
    let empty = tempfile::tempdir().unwrap();
    let (cold, cold_norm, cold_err) = cargo_scan(empty.path(), None, &[]);
    let host_cargo_home = std::env::var_os("CARGO_HOME").map(PathBuf::from).unwrap_or_else(|| real_home().join(".cargo"));
    let (warm, warm_norm, warm_err) = cargo_scan(empty.path(), Some(&host_cargo_home), &[]);
    for (err, what) in [(&cold_err, "empty HOME"), (&warm_err, "the host's CARGO_HOME")] {
        assert!(err.contains(SKIPPED), "{what}: no record that cargo metadata was skipped");
        assert!(!err.contains("cargo metadata failed"), "{what}: cargo metadata ran");
    }
    for name in PROC_MACRO_CRATES {
        assert_eq!(crate_scope(&cold, name), (None, None), "empty HOME: {name}");
        assert_eq!(crate_scope(&warm, name), (None, None), "the host's CARGO_HOME: {name}");
    }
    assert_eq!(cold_norm, warm_norm, "the host's CARGO_HOME changed the document");
    // Research R6: the operator hears why, on stderr only.
    assert!(!cold_err.contains("--cargo-host-cache to use it"), "empty HOME: a warning with no cargo home");
    assert!(warm_err.contains("--cargo-host-cache to use it"), "the host's CARGO_HOME: no warning naming the flag");
}

/// T014 (research R7): with the flag and a populated cargo home, `cargo
/// metadata` runs and puts the proc-macro crates in the build scope. Local
/// only: set `WAYBILL_TEST_CARGO_HOME` to a cargo home holding the fixture's
/// crates.
#[test]
#[ignore = "spec 2022 D5: needs a populated cargo home: WAYBILL_TEST_CARGO_HOME"]
fn us3_with_the_flag_cargo_metadata_reads_the_cargo_home() {
    let Some(cargo_home) = std::env::var_os("WAYBILL_TEST_CARGO_HOME").map(PathBuf::from) else {
        eprintln!("skipped: WAYBILL_TEST_CARGO_HOME is not set");
        return;
    };
    let empty = tempfile::tempdir().unwrap();
    let (cdx, _, err) = cargo_scan(empty.path(), Some(&cargo_home), &["--cargo-host-cache"]);
    assert!(!err.contains(SKIPPED), "cargo metadata was skipped with the flag");
    for name in PROC_MACRO_CRATES {
        assert_eq!(crate_scope(&cdx, name), (Some("excluded".into()), Some("build".into())), "{name}");
    }
}

// ---------------------------------------------------------------------------
// User Story 4: under the opt-in, the host's contribution is recorded
// (FR-004, FR-007).
// ---------------------------------------------------------------------------

fn c345(c: &Value) -> Vec<Value> {
    prop(c, "waybill:management-source").map(|v| serde_json::from_str::<Vec<Value>>(&v).unwrap()).unwrap_or_default()
}

fn module_cache_record(m: &str) -> Value {
    serde_json::json!({"source": "go-module-cache", "from": format!("cache/download/example.invalid/waybill-fixture-{m}/@v/v1.0.0.mod"), "decided": ["dependencies"]})
}

/// The SPDX 2.3 package's and the SPDX 3 element's C345 values, by name.
fn spdx_c345(s: &Scan, name: &str) -> (Vec<Value>, Vec<Value>) {
    fn from_comments<'a>(items: impl Iterator<Item = &'a Value>) -> Vec<Value> {
        items
            .filter_map(|a| a["comment"].as_str().or_else(|| a["statement"].as_str()))
            .filter_map(|c| serde_json::from_str::<Value>(c).ok())
            .filter(|v| v["field"] == "waybill:management-source")
            .flat_map(|v| match &v["value"] {
                Value::Array(a) => a.clone(),
                Value::String(t) => serde_json::from_str::<Vec<Value>>(t).unwrap_or_default(),
                _ => vec![],
            })
            .collect()
    }
    let pkg = s.spdx2["packages"].as_array().unwrap().iter().find(|p| p["name"] == name).unwrap_or_else(|| panic!("no SPDX 2.3 package {name}"));
    let two = from_comments(pkg["annotations"].as_array().into_iter().flatten());
    let graph = s.spdx3["@graph"].as_array().unwrap();
    let el = graph.iter().find(|e| e["name"] == name && e["spdxId"].is_string() && e["type"] == "software_Package").unwrap_or_else(|| panic!("no SPDX 3 package {name}"));
    let id = el["spdxId"].clone();
    let three = from_comments(graph.iter().filter(|e| e["type"] == "Annotation" && e["subject"] == id));
    (two, three)
}

/// T017 (US4 scenarios 1–2): with `--go-host-cache`, the warm `HOME`,
/// `$GOMODCACHE` and `$GOPATH` rows give the warm graph, and each fact the
/// host's cache decided carries C345, in all three formats, with no host
/// path in any.
#[test]
fn us4_the_host_caches_contribution_is_recorded() {
    let go_bin = need_go!();
    let fx = fixture(go_bin);
    let target = path_scan(&fx);
    let empty = fx.empty("home-empty");
    let warm_home = fx.empty("home-warm");
    fx.warm_copy(&warm_home.join("go/pkg/mod"));
    let gomodcache = fx.warm_copy(&fx.dir.path().join("gomodcache"));
    let gopath = fx.empty("gopath");
    fx.warm_copy(&gopath.join("pkg/mod"));
    type Row<'a> = (&'a str, &'a Path, Vec<(&'a str, String)>);
    let rows: Vec<Row> = vec![
        ("warm HOME", &warm_home, vec![]),
        ("warm GOMODCACHE", &empty, vec![("GOMODCACHE", gomodcache.display().to_string())]),
        ("warm GOPATH", &empty, vec![("GOPATH", gopath.display().to_string())]),
    ];
    for (what, home, env) in &rows {
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let s = scan(&fx, &strs(&target), home, &env, true, &["--go-host-cache"]);
        assert_eq!(c104(&s.cdx).as_deref(), Some("complete"), "{what}: C104");
        assert!(!s.stderr.contains(WARNING), "{what}: the warning with the flag");
        let dep = module(&s.cdx, "dep");
        let deps = s.cdx["dependencies"].as_array().unwrap();
        let dep_ref = dep["bom-ref"].as_str().unwrap();
        let edge = deps.iter().find(|d| d["ref"] == dep_ref).and_then(|d| d["dependsOn"].as_array()).cloned().unwrap_or_default();
        assert!(edge.iter().any(|r| r.as_str().is_some_and(|r| r.contains("waybill-fixture-indirect"))), "{what}: no dep → indirect edge");
        let unused = module(&s.cdx, "unused");
        assert_eq!(prop(unused, "waybill:build-inclusion").as_deref(), Some("not-needed"), "{what}: unused");
        for m in MODULES {
            let c = module(&s.cdx, m);
            assert_eq!(prop(c, "waybill:go-transitive-source").as_deref(), Some("module-cache"), "{what}: {m}'s source");
            // `unused`'s build inclusion is go mod why's `not-needed`.
            // `dep` and `indirect` are needed, but the cache resolved them,
            // so no `unknown` marker would apply either way: the verdict
            // decided nothing. Sorted by `from`.
            let mut want = vec![module_cache_record(m)];
            if m == "unused" {
                want.push(serde_json::json!({"source": "go-module-cache", "from": "go mod why", "decided": ["build-inclusion"]}));
            }
            let got = c345(c);
            assert_eq!(got, want, "{what}: {m}'s C345");
            let name = format!("example.invalid/waybill-fixture-{m}");
            let (two, three) = spdx_c345(&s, &name);
            assert_eq!(two, got, "{what}: {m}'s SPDX 2.3 C345");
            assert_eq!(three, got, "{what}: {m}'s SPDX 3 C345");
        }
        for (i, f) in ["CycloneDX", "SPDX 2.3", "SPDX 3"].iter().enumerate() {
            for p in [&warm_home, &gomodcache, &gopath] {
                assert!(!s.normalized[i].contains(&p.display().to_string()), "{what}: the {f} document names {}", p.display());
            }
        }
    }
}

/// T017: the flag with an empty cache gives the no-flag document.
fn us4_the_flag_with_an_empty_cache_changes_nothing(sh: &Shared) {
    let (fx, target, empty) = (&sh.fx, &sh.target, &sh.empty);
    let without = &sh.cold;
    let with = scan(fx, &strs(target), empty, &[], true, &["--go-host-cache"]);
    assert_same(without, &with, "the flag with an empty cache");
}

/// One fixture and its empty-`HOME`, `go`-on-PATH, flag-off scan, which
/// `us1_an_offline_go_scan_reads_no_host_cache`,
/// `us1_gos_configuration_file_is_not_read` and
/// `us4_the_flag_with_an_empty_cache_changes_nothing` each built and ran.
struct Shared {
    fx: Fixture,
    target: Vec<String>,
    empty: PathBuf,
    cold: Scan,
}

/// Spec 2022: those three checks run against one fixture and one cold scan;
/// a failure names every check that failed.
#[test]
fn the_shared_scan_passes_every_check() {
    let go_bin = need_go!();
    let fx = fixture(go_bin);
    let target = path_scan(&fx);
    let empty = fx.empty("home-empty");
    let cold = scan(&fx, &strs(&target), &empty, &[], true, &[]);
    let sh = Shared { fx, target, empty, cold };
    common::checks::run(
        &sh,
        &[
            ("us1_an_offline_go_scan_reads_no_host_cache", us1_an_offline_go_scan_reads_no_host_cache),
            ("us1_gos_configuration_file_is_not_read", us1_gos_configuration_file_is_not_read),
            ("us4_the_flag_with_an_empty_cache_changes_nothing", us4_the_flag_with_an_empty_cache_changes_nothing),
        ],
    );
}

/// T017: under `--cargo-host-cache`, each crate whose scope came from `cargo
/// metadata` records it. Local only, as `us3_with_the_flag_...`.
#[test]
#[ignore = "spec 2022 D5: needs a populated cargo home: WAYBILL_TEST_CARGO_HOME"]
fn us4_cargo_metadatas_scopes_are_recorded() {
    let Some(cargo_home) = std::env::var_os("WAYBILL_TEST_CARGO_HOME").map(PathBuf::from) else {
        eprintln!("skipped: WAYBILL_TEST_CARGO_HOME is not set");
        return;
    };
    let empty = tempfile::tempdir().unwrap();
    let (cdx, _, _) = cargo_scan(empty.path(), Some(&cargo_home), &["--cargo-host-cache"]);
    let record = serde_json::json!([{"source": "cargo-home", "from": "cargo metadata", "decided": ["scope"]}]);
    for c in components(&cdx).into_iter().filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:cargo/"))) {
        let name = c["name"].as_str().unwrap();
        let want = if PROC_MACRO_CRATES.contains(&name) { record.as_array().unwrap().clone() } else { vec![] };
        assert_eq!(c345(c), want, "{name}'s C345");
    }
}

/// T029 (mutation R03): under the flag, a module cache inside the scanned
/// root is the tree's own; its edges are read and not recorded as the host's.
#[test]
fn us4_an_in_root_cache_is_not_recorded_as_the_hosts() {
    let go_bin = need_go!();
    let fx = fixture(go_bin);
    let tree = fx.dir.path().join("tree-with-cache");
    copy_tree(&fx.tree(), &tree);
    fx.warm_copy(&tree.join("go/pkg/mod"));
    let target = vec!["--offline".to_string(), "sbom".into(), "scan".into(), "--path".into(), tree.display().to_string()];
    let s = scan(&fx, &strs(&target), &fx.empty("home-empty"), &[], true, &["--go-host-cache"]);
    let dep = module(&s.cdx, "dep");
    assert_eq!(prop(dep, "waybill:go-transitive-source").as_deref(), Some("module-cache"), "the in-root cache was not read");
    assert!(
        c345(dep).iter().all(|e| e["source"] != "go-module-cache" || e["from"] == "go mod why"),
        "an in-root cache's .mod recorded as the host's: {:?}",
        c345(dep)
    );
}

/// T029 (mutation K02): an online scan without `--cargo-host-cache` names
/// that as the reason a declared-optional dependency has no activation
/// evidence, not `--offline`.
#[test]
fn us3_an_online_skip_is_not_called_offline() {
    if Command::new("cargo").arg("--version").output().map(|o| !o.status.success()).unwrap_or(true) {
        eprintln!("skipped: no cargo on PATH");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let tree = dir.path().join("tree");
    let put = |rel: &str, body: &str| {
        let p = tree.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    };
    // A workspace with one member, so the manifest alone does not decide
    // feature activation (as `read_only_scan`'s cargo cases).
    put("Cargo.toml", "[workspace]\nmembers = [\"app\"]\nresolver = \"2\"\n");
    put("app/Cargo.toml", "[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nwaybill-fixture-opt = { path = \"../opt\", optional = true }\n");
    put("app/src/main.rs", "fn main() {}\n");
    put("opt/Cargo.toml", "[package]\nname = \"waybill-fixture-opt\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    put("opt/src/lib.rs", "");
    let o = Command::new("cargo").args(["generate-lockfile", "--offline"]).current_dir(&tree).output().unwrap();
    assert!(o.status.success(), "cargo generate-lockfile: {}", String::from_utf8_lossy(&o.stderr));
    let out = dir.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env_remove("WAYBILL_OFFLINE")
        .env("WAYBILL_DEPS_DEV_NO_CACHE", "1")
        .args(["sbom", "scan", "--path"])
        .arg(&tree)
        .args(["--no-deep-hash", "--no-deps-dev", "--no-clearly-defined", "--enrich-no-cache", "--output"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let cdx: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    let opt = components(&cdx).into_iter().find(|c| c["name"] == "waybill-fixture-opt").unwrap_or_else(|| panic!("no optional crate"));
    assert_eq!(prop(opt, "waybill:cargo-activation-evidence").as_deref(), Some("absent-no-cargo-host-cache"));
}

/// A `go` child runs in its tree or in the scan's scratch directory, never
/// in waybill's own working directory: a fake `go` that writes into its
/// working directory leaves nothing in the caller's (found at close-out:
/// `go env GOMODCACHE` ran there and left `marker`).
#[test]
fn a_go_child_never_runs_in_the_callers_directory() {
    let go_bin = need_go!();
    let fx = fixture(go_bin);
    let fake = fx.empty("fake-go");
    std::fs::write(
        fake.join("go"),
        "#!/bin/sh\nif [ \"$1\" = version ]; then echo 'go version go1.27.3 waybill-fixture'; exit 0; fi\necho x > waybill-fixture-marker\nexit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(fake.join("go"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let caller = fx.empty("caller");
    let warm_home = fx.empty("home-warm");
    fx.warm_copy(&warm_home.join("go/pkg/mod"));
    let out = fx.dir.path().join("caller-out.cdx.json");
    let o = Command::new(common::bin())
        .current_dir(&caller)
        // The fake also writes into the tree, where `go list` runs; that is
        // spec 1975's check, not this one.
        .env_remove("WAYBILL_CHECK_SCAN_ROOT_UNCHANGED")
        .env("PATH", format!("{}:/usr/bin:/bin", fake.display()))
        .env("HOME", &warm_home)
        .env_remove("GOMODCACHE")
        .env_remove("GOPATH")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(fx.tree())
        .args(["--no-deep-hash", "--output"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let left: Vec<_> = std::fs::read_dir(&caller).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert!(left.is_empty(), "a go child wrote into the caller's directory: {left:?}");
}
