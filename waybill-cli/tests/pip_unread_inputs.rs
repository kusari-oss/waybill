//! Spec 2011: the pip reader reads the requirements files and locks it passed
//! over in silence: `-r` includes (#1583), requirements file names (#2041) and
//! `pylock.toml` (#2039). Trees built in code, as `measurements/probe.py`
//! builds them. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

const P: &str = "waybill-fixture";

fn put(root: &Path, rel: &str, data: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

fn scan(root: &Path, extra: &[&str]) -> Value {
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
        .args(extra)
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&std::fs::read(out).unwrap()).unwrap()
}

fn prop(v: &Value, name: &str) -> Option<String> {
    v["properties"].as_array().into_iter().flatten().find(|p| p["name"] == name).and_then(|p| p["value"].as_str()).map(str::to_string)
}

/// The component whose PURL starts with `pkg:<eco>/waybill-fixture-<name>`.
fn comp<'a>(doc: &'a Value, eco: &str, name: &str) -> Option<&'a Value> {
    let want = format!("pkg:{eco}/{P}-{name}");
    doc["components"].as_array().into_iter().flatten().find(|c| {
        c["purl"].as_str().is_some_and(|p| p == want || p.starts_with(&format!("{want}@")) || p.starts_with(&format!("{want}?")))
    })
}

fn pypi<'a>(doc: &'a Value, name: &str) -> Option<&'a Value> {
    comp(doc, "pypi", name)
}

fn files(c: &Value) -> Vec<String> {
    serde_json::from_str(&prop(c, "waybill:source-files").unwrap()).unwrap()
}

fn label(c: &Value) -> Option<String> {
    prop(c, "waybill:python-req-file-scope")
}

/// `(scope, C155)`: CycloneDX's `scope` and the requirements-file label.
fn scope(c: &Value) -> (Option<String>, Option<String>) {
    (c["scope"].as_str().map(str::to_string), label(c))
}

fn meta_list(doc: &Value, name: &str) -> Vec<Value> {
    prop(&doc["metadata"], name).map(|s| serde_json::from_str(&s).unwrap()).unwrap_or_default()
}

fn unnamed(doc: &Value) -> Vec<(String, String)> {
    meta_list(doc, "waybill:unnamed-declarations")
        .iter()
        .map(|d| (d["declaration"].as_str().unwrap().to_string(), d["reason"].as_str().unwrap().to_string()))
        .collect()
}

fn failures(doc: &Value) -> Vec<(String, String)> {
    meta_list(doc, "waybill:cataloger-failures")
        .iter()
        .map(|d| (d["file"].as_str().unwrap_or_default().to_string(), d["reason"].as_str().unwrap().to_string()))
        .collect()
}

// --- #1583: `-r` includes -------------------------------------------------

#[test]
fn an_include_of_another_name_is_read_as_the_including_file_declares_it() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "requirements.txt", "-r deps/pinned.txt\n");
    put(t.path(), "deps/pinned.txt", &format!("{P}-pinned==1.0\n"));
    let doc = scan(t.path(), &[]);
    let c = pypi(&doc, "pinned").expect("the included file is read");
    assert_eq!(scope(c), (None, None), "runtime, as its includer");
    assert_eq!(files(c), ["deps/pinned.txt", "requirements.txt"]);
}

#[test]
fn an_unknown_file_takes_its_includers_scope_and_others_keep_their_own() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "requirements.txt", "-r requirements/base.txt\n");
    put(t.path(), "requirements/base.txt", &format!("{P}-base==1.0\n"));
    put(t.path(), "requirements-dev.txt", &format!("-r requirements.txt\n{P}-dev==1.0\n"));
    put(t.path(), "requirements-docs.txt", &format!("-r requirements-dev.txt\n{P}-docs==1.0\n"));
    let doc = scan(t.path(), &[]);
    let base = pypi(&doc, "base").unwrap();
    assert_eq!(scope(base), (None, None), "D1: `unknown` gives way to a runtime includer");
    assert_eq!(files(base), ["requirements.txt", "requirements/base.txt"]);
    let dev = pypi(&doc, "dev").unwrap();
    assert_eq!(scope(dev), (Some("excluded".into()), Some("dev".into())), "D1: a known scope stays its own");
    assert_eq!(files(dev), ["requirements-dev.txt"], "and no includer joins its files");
}

#[test]
fn runtime_wins_among_includers_and_a_scoped_includer_scopes_alone() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "requirements.txt", "--requirement deps/shared.txt\n");
    put(t.path(), "requirements-dev.txt", "--requirement=deps/shared.txt\n-r deps/devonly.txt\n");
    put(t.path(), "deps/shared.txt", &format!("{P}-shared==1.0\n"));
    put(t.path(), "deps/devonly.txt", &format!("{P}-devonly==1.0\n"));
    let doc = scan(t.path(), &[]);
    assert_eq!(scope(pypi(&doc, "shared").unwrap()), (None, None));
    assert_eq!(files(pypi(&doc, "shared").unwrap()), ["deps/shared.txt", "requirements-dev.txt", "requirements.txt"]);
    assert_eq!(scope(pypi(&doc, "devonly").unwrap()), (Some("excluded".into()), Some("dev".into())));
}

#[test]
fn includes_chain_and_a_cycle_is_read_once() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "requirements.txt", "-r deps/a.txt\n");
    put(t.path(), "deps/a.txt", &format!("-r b.txt\n{P}-a==1.0\n"));
    put(t.path(), "deps/b.txt", &format!("-r a.txt\n{P}-b==1.0\n"));
    let doc = scan(t.path(), &[]);
    assert_eq!(files(pypi(&doc, "b").unwrap()), ["deps/a.txt", "deps/b.txt", "requirements.txt"], "every file that reaches it");
    assert_eq!(files(pypi(&doc, "a").unwrap()), ["deps/a.txt", "deps/b.txt", "requirements.txt"]);
}

#[test]
fn an_include_that_cannot_be_read_is_recorded() {
    let outer = tempfile::tempdir().unwrap();
    let t = outer.path().join("proj");
    put(outer.path(), "outside.txt", &format!("{P}-outside==1.0\n"));
    put(outer.path(), "elsewhere/linked.txt", &format!("{P}-linked==1.0\n"));
    put(&t, "requirements.txt", "-r ../outside.txt\n-r link.txt\n-r https://example.invalid/r.txt\n-r nothere.txt\n-r ../gone.txt\n");
    std::os::unix::fs::symlink(outer.path().join("elsewhere/linked.txt"), t.join("link.txt")).unwrap();
    let doc = scan(&t, &[]);
    assert!(pypi(&doc, "outside").is_none() && pypi(&doc, "linked").is_none(), "nothing outside the scan root is read");
    let u = unnamed(&doc);
    assert!(u.contains(&("-r ../outside.txt".into(), "path-outside-scan-root".into())), "{u:?}");
    assert!(u.contains(&("-r link.txt".into(), "path-outside-scan-root".into())), "a link out: {u:?}");
    assert!(u.contains(&("-r https://example.invalid/r.txt".into(), "form-not-read".into())), "{u:?}");
    assert!(failures(&doc).contains(&("nothere.txt".into(), "unreadable-entry".into())), "{:?}", failures(&doc));
    // A missing target outside the root is outside, not missing: the document
    // names no path beyond the scan root.
    assert!(u.contains(&("-r ../gone.txt".into(), "path-outside-scan-root".into())), "{u:?}");
    assert_eq!(failures(&doc).len(), 1, "only nothere.txt: {:?}", failures(&doc));
}

#[test]
fn an_include_under_an_excluded_directory_is_not_read() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "requirements.txt", &format!("-r vendor/pins.txt\n{P}-own==1.0\n"));
    put(t.path(), "vendor/pins.txt", &format!("{P}-vendored==1.0\n"));
    let doc = scan(t.path(), &["--exclude-path", "vendor"]);
    assert!(pypi(&doc, "own").is_some());
    assert!(pypi(&doc, "vendored").is_none());
    let base = scan(t.path(), &[]);
    assert!(pypi(&base, "vendored").is_some(), "control: read without the exclusion");
}

#[test]
fn constraints_add_nothing_and_are_not_read_as_declarations() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "requirements/base.txt", &format!("-c pins.txt\n{P}-base==1.0\n"));
    put(t.path(), "requirements/pins.txt", &format!("{P}-pinned-c==1.0\n"));
    put(t.path(), "requirements/constraints.txt", &format!("{P}-named-c==1.0\n"));
    put(t.path(), "requirements-constraints.txt", &format!("{P}-old-rule==1.0\n"));
    put(t.path(), "requirements.txt", "-c requirements-constraints.txt\n");
    let doc = scan(t.path(), &[]);
    assert!(pypi(&doc, "base").is_some());
    assert!(pypi(&doc, "pinned-c").is_none(), "D4: a `-c` target no `-r` names");
    assert!(pypi(&doc, "named-c").is_none(), "D4: a constraints file by name");
    assert!(pypi(&doc, "old-rule").is_some(), "a name read before spec 2011 is read as before");
}

// --- #2041: names -----------------------------------------------------------

#[test]
fn names_no_rule_scopes_are_read_as_unknown() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "reuse-requirements.txt", &format!("{P}-reuse==1.0\n"));
    put(t.path(), "requirements/base.txt", &format!("{P}-rbase==1.0\n"));
    put(t.path(), "requirements/dev.txt", &format!("{P}-rdev==1.0\n"));
    put(t.path(), "tests/requirements/units.txt", &format!("{P}-units==1.0\n"));
    put(t.path(), "requirements-3.12.txt", &format!("{P}-old==1.0\n"));
    put(t.path(), "notes.txt", &format!("{P}-notes==1.0\n"));
    let doc = scan(t.path(), &[]);
    assert_eq!(scope(pypi(&doc, "reuse").unwrap()), (None, Some("unknown".into())));
    assert_eq!(scope(pypi(&doc, "rbase").unwrap()), (None, Some("unknown".into())));
    assert_eq!(scope(pypi(&doc, "rdev").unwrap()), (Some("excluded".into()), Some("dev".into())));
    assert_eq!(scope(pypi(&doc, "units").unwrap()), (Some("excluded".into()), Some("test".into())));
    assert_eq!(scope(pypi(&doc, "old").unwrap()), (None, None), "an older name keeps its scope");
    assert!(pypi(&doc, "notes").is_none());
}

#[test]
fn unknown_gives_way_to_a_runtime_file_and_survives_a_scoped_one() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "requirements.txt", &format!("{P}-both-runtime==1.0\n"));
    put(t.path(), "reuse-requirements.txt", &format!("{P}-both-runtime==1.0\n{P}-both-dev==1.0\n"));
    put(t.path(), "requirements-dev.txt", &format!("{P}-both-dev==1.0\n"));
    put(t.path(), "sub/requirements.txt", &format!("{P}-across==1.0\n"));
    put(t.path(), "other/fixed-requirements.txt", &format!("{P}-across==1.0\n"));
    let doc = scan(t.path(), &[]);
    assert_eq!(scope(pypi(&doc, "both-runtime").unwrap()), (None, None), "one directory");
    assert_eq!(scope(pypi(&doc, "both-dev").unwrap()), (None, Some("unknown".into())));
    assert_eq!(scope(pypi(&doc, "across").unwrap()), (None, None), "two project roots");
}

// --- #2039: pylock.toml -----------------------------------------------------

fn pylock_sources() -> String {
    let (c, d, e) = ("c".repeat(64), "d".repeat(40), "e".repeat(64));
    format!(
        r#"lock-version = "1.0"

[[packages]]
name = "{P}-idx"
version = "1.0.0"
index = "https://pypi.example.invalid/simple"
dependencies = [{{ name = "{P}-dir" }}]
wheels = [{{ url = "https://pypi.example.invalid/{P}_idx-1.0.0-py3-none-any.whl", hashes = {{ sha256 = "{c}" }} }}]

[[packages]]
name = "{P}-pypi"
version = "4.0.0"
index = "https://pypi.org/simple/"
sdist = {{ url = "https://files.pythonhosted.org/{P}-pypi-4.0.0.tar.gz", hashes = {{ sha256 = "{c}" }} }}

[[packages]]
name = "{P}-git"
version = "2.0.0"
vcs = {{ type = "git", url = "https://user:tok@example.invalid/x.git", commit-id = "{d}" }}

[[packages]]
name = "{P}-dir"
directory = {{ path = "./local" }}

[[packages]]
name = "{P}-arch"
version = "3.0.0"
archive = {{ url = "https://example.invalid/{P}-arch-3.0.0.tar.gz", hashes = {{ sha256 = "{e}" }} }}
"#
    )
}

#[test]
fn a_pylock_is_read_with_its_sources_hashes_and_edges() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "pylock.toml", &pylock_sources());
    let doc = scan(t.path(), &[]);
    let idx = pypi(&doc, "idx").unwrap();
    assert_eq!(idx["purl"], format!("pkg:pypi/{P}-idx@1.0.0"));
    assert_eq!(prop(idx, "waybill:python-lockfile-format").as_deref(), Some("pylock"));
    assert_eq!(prop(idx, "waybill:pypi-source-url").as_deref(), Some("https://pypi.example.invalid/simple"));
    assert_eq!(idx["hashes"][0]["content"], "c".repeat(64));
    assert_eq!(idx["externalReferences"][0]["type"], "distribution");
    assert!(prop(pypi(&doc, "pypi").unwrap(), "waybill:pypi-source-url").is_none(), "PyPI is the default index");
    let git = pypi(&doc, "git").unwrap();
    let purl = git["purl"].as_str().unwrap();
    assert!(purl.contains("vcs_url=git+https://example.invalid/x.git"), "{purl}");
    assert!(!purl.contains("tok") && !prop(git, "waybill:source-url").unwrap().contains("tok"), "credentials removed");
    assert_eq!(prop(git, "waybill:source-type").as_deref(), Some("git"));
    let dir = comp(&doc, "generic", "dir").unwrap();
    assert_eq!(dir["purl"], format!("pkg:generic/{P}-dir"), "no version, none invented");
    assert_eq!(prop(dir, "waybill:source-type").as_deref(), Some("local"));
    let arch = comp(&doc, "generic", "arch").unwrap();
    assert_eq!(prop(arch, "waybill:source-type").as_deref(), Some("url"));
    assert_eq!(arch["hashes"][0]["content"], "e".repeat(64));
    let edges = doc["dependencies"].as_array().unwrap();
    let from_idx = edges.iter().find(|d| d["ref"].as_str().unwrap().contains("-idx@")).unwrap();
    assert_eq!(from_idx["dependsOn"], serde_json::json!([format!("pkg:generic/{P}-dir")]));
}

#[test]
fn a_named_pylock_is_read_and_other_names_are_not() {
    let t = tempfile::tempdir().unwrap();
    let lock = |n: &str| format!("lock-version = \"1.0\"\n\n[[packages]]\nname = \"{P}-{n}\"\nversion = \"1.0\"\n");
    put(t.path(), "pylock.docs.toml", &lock("docs"));
    put(t.path(), "pylock.a.b.toml", &lock("dotted"));
    put(t.path(), "my-pylock.toml", &lock("prefixed"));
    let doc = scan(t.path(), &[]);
    assert!(pypi(&doc, "docs").is_some());
    assert!(pypi(&doc, "dotted").is_none() && pypi(&doc, "prefixed").is_none());
}

#[test]
fn a_pylock_that_cannot_be_read_is_recorded() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "v2/pylock.toml", &format!("lock-version = \"2.0\"\n\n[[packages]]\nname = \"{P}-v2\"\nversion = \"1.0\"\n"));
    put(t.path(), "bad/pylock.toml", "lock-version = \"1.0\"\n[[packages]\n");
    put(t.path(), "noname/pylock.toml", &format!("lock-version = \"1.0\"\n\n[[packages]]\nversion = \"1.0\"\n\n[[packages]]\nname = \"{P}-named\"\nversion = \"1.0\"\n"));
    let doc = scan(t.path(), &[]);
    assert!(pypi(&doc, "v2").is_none());
    assert!(pypi(&doc, "named").is_some(), "the rest of the lock is read");
    let f = failures(&doc);
    assert!(f.contains(&("v2/pylock.toml".into(), "unsupported-lockfile-version".into())), "{f:?}");
    assert!(f.contains(&("bad/pylock.toml".into(), "unreadable-entry".into())), "{f:?}");
    assert!(f.contains(&("noname/pylock.toml".into(), "unreadable-entry".into())), "{f:?}");
}

#[test]
fn a_pylock_pins_what_a_requirements_file_names() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "pylock.toml", &format!("lock-version = \"1.0\"\n\n[[packages]]\nname = \"{P}-alpha\"\nversion = \"1.0.0\"\n"));
    put(t.path(), "requirements.txt", &format!("{P}-alpha\n"));
    let doc = scan(t.path(), &[]);
    let c = pypi(&doc, "alpha").unwrap();
    assert_eq!(c["purl"], format!("pkg:pypi/{P}-alpha@1.0.0"));
    assert_eq!(files(c), ["pylock.toml", "requirements.txt"]);
    let unversioned = doc["components"].as_array().unwrap().iter().filter(|c| c["purl"] == format!("pkg:pypi/{P}-alpha")).count();
    assert_eq!(unversioned, 0, "one component, as with uv.lock");
}
