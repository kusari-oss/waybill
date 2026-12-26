//! Spec 2012: the pip reader reads setuptools metadata (setup.py #2076,
//! setup.cfg) and a Pipfile without its lock (#2125). Trees built in code, as
//! `measurements/probe.py` builds them. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

const P: &str = "waybill-fixture";
const SETUP: &str = "from setuptools import setup\n";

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

fn prop(v: &Value, name: &str) -> Option<String> {
    v["properties"].as_array().into_iter().flatten().find(|p| p["name"] == name).and_then(|p| p["value"].as_str()).map(str::to_string)
}

fn pypi<'a>(doc: &'a Value, name: &str) -> Option<&'a Value> {
    let want = format!("pkg:pypi/{P}-{name}@");
    doc["components"].as_array().into_iter().flatten().find(|c| c["purl"].as_str().is_some_and(|p| p.starts_with(&want)))
}

fn purl(doc: &Value, name: &str) -> String {
    pypi(doc, name).unwrap_or_else(|| panic!("no {name}: {}", doc["components"]))["purl"].as_str().unwrap().to_string()
}

fn subject(doc: &Value) -> String {
    doc["metadata"]["component"]["purl"].as_str().unwrap_or_default().to_string()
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

fn meta(doc: &Value, name: &str) -> Option<String> {
    prop(&doc["metadata"], name)
}

/// C341's `(declaration, file, reason)` items.
fn unnamed(doc: &Value) -> Vec<(String, String, String)> {
    meta(doc, "waybill:unnamed-declarations")
        .map(|s| serde_json::from_str::<Vec<Value>>(&s).unwrap())
        .unwrap_or_default()
        .iter()
        .map(|d| (d["declaration"].as_str().unwrap().into(), d["file"].as_str().unwrap().into(), d["reason"].as_str().unwrap().into()))
        .collect()
}

fn reason(c: &Value) -> Option<String> {
    prop(c, "waybill:unresolved-reason")
}

// --- setup.py (#2076) -------------------------------------------------------

#[test]
fn a_literal_setup_py_is_the_project_with_its_declarations() {
    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        "setup.py",
        &format!("{SETUP}REQ = [\"{P}-a>=1\", \"{P}-b==2.0\"]\nsetup(\n    name=\"{P}-setup\",\n    version=\"0.3.0\",\n    install_requires=REQ,\n    extras_require={{\"test\": [\"{P}-t\"]}},\n)\n"),
    );
    let doc = scan(t.path());
    assert_eq!(subject(&doc), format!("pkg:pypi/{P}-setup@0.3.0"));
    assert_eq!(purl(&doc, "b"), format!("pkg:pypi/{P}-b@2.0"), "an exact pin gives the version");
    assert_eq!(reason(pypi(&doc, "a").unwrap()).as_deref(), Some("declared in setup.py; no uv.lock / poetry.lock / Pipfile.lock fallback"));
    assert_eq!(pypi(&doc, "t").unwrap()["scope"], "excluded", "an extra is optional");
    assert_eq!(
        depends_on(&doc, &subject(&doc)),
        [format!("pkg:pypi/{P}-a@unresolved"), format!("pkg:pypi/{P}-b@2.0"), format!("pkg:pypi/{P}-t@unresolved")]
    );
    assert!(meta(&doc, "waybill:graph-completeness-reason").is_none_or(|r| !r.contains("inputs-without-reader")), "D6");
}

#[test]
fn a_value_setup_py_computes_is_recorded_not_guessed() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "computed/setup.py", &format!("{SETUP}import mod\nsetup(name=\"{P}-comp\", version=mod.v, install_requires=open(\"r\").read().split())\n"));
    put(t.path(), "rebound/setup.py", &format!("{SETUP}R = [\"{P}-r1\"]\nR = R + [\"{P}-r2\"]\nsetup(name=\"{P}-rebound\", version=\"1\", install_requires=R)\n"));
    put(t.path(), "splat/setup.py", &format!("{SETUP}kw = dict(install_requires=[\"{P}-k\"])\nsetup(name=\"{P}-splat\", version=\"1\", **kw)\n"));
    let doc = scan(t.path());
    let u = unnamed(&doc);
    for (decl, file) in [
        ("install_requires", "computed/setup.py"),
        ("version", "computed/setup.py"),
        ("install_requires", "rebound/setup.py"),
        ("install_requires", "splat/setup.py"),
    ] {
        assert!(u.contains(&(decl.into(), file.into(), "form-not-read".into())), "{decl} in {file}: {u:?}");
    }
    assert!(pypi(&doc, "comp").unwrap()["purl"].as_str().unwrap().ends_with("@0.0.0-unknown"), "a version not read");
    assert!(pypi(&doc, "r1").is_none() && pypi(&doc, "r2").is_none() && pypi(&doc, "k").is_none(), "nothing guessed");
    assert_ne!(meta(&doc, "waybill:graph-completeness").as_deref(), Some("complete"));
}

#[test]
fn a_setup_py_that_is_not_a_packaging_file_is_not_read() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "setup.py", &format!("def setup(**kw):\n    pass\nsetup(name=\"{P}-not\", install_requires=[\"{P}-x\"])\n"));
    // A requirements file makes the directory a project root anyway.
    put(t.path(), "requirements.txt", &format!("{P}-req==1.0\n"));
    let doc = scan(t.path());
    assert!(pypi(&doc, "req").is_some());
    assert!(pypi(&doc, "not").is_none() && pypi(&doc, "x").is_none());
    assert!(unnamed(&doc).is_empty());
}

// --- setup.cfg ----------------------------------------------------------------

#[test]
fn setup_cfg_is_read_and_setup_py_overrides_it() {
    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        "cfg/setup.cfg",
        &format!("[metadata]\nname = {P}-cfg\nversion = 0.9\n\n[options]\ninstall_requires =\n    {P}-g>=1  # why\n    {P}-h\n\n[options.extras_require]\ntest =\n    {P}-ct\n"),
    );
    put(t.path(), "cfg/pyproject.toml", "[build-system]\nrequires = [\"setuptools\"]\nbuild-backend = \"setuptools.build_meta\"\n");
    put(t.path(), "both/setup.cfg", &format!("[metadata]\nname = {P}-both\nversion = 1.0\n\n[options]\ninstall_requires =\n    {P}-from-cfg\n"));
    put(t.path(), "both/setup.py", &format!("{SETUP}setup(install_requires=[\"{P}-from-py\"])\n"));
    put(t.path(), "tool/setup.cfg", "[flake8]\nmax-line-length = 100\n");
    let doc = scan(t.path());
    let cfg = purl(&doc, "cfg");
    assert_eq!(cfg, format!("pkg:pypi/{P}-cfg@0.9"));
    assert_eq!(depends_on(&doc, &cfg).len(), 3);
    assert_eq!(reason(pypi(&doc, "g").unwrap()).as_deref(), Some("declared in setup.cfg; no uv.lock / poetry.lock / Pipfile.lock fallback"));
    assert!(pypi(&doc, "from-py").is_some(), "setup.py's keyword wins");
    assert!(pypi(&doc, "from-cfg").is_none());
    assert_eq!(reason(pypi(&doc, "from-py").unwrap()).as_deref(), Some("declared in setup.py; no uv.lock / poetry.lock / Pipfile.lock fallback"));
    assert_eq!(purl(&doc, "both"), format!("pkg:pypi/{P}-both@1.0"), "the name and version are setup.cfg's");
}

#[test]
fn a_setup_cfg_directive_is_recorded() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "setup.cfg", &format!("[metadata]\nname = {P}-attr\nversion = attr: pkg.__version__\n\n[options]\ninstall_requires = file: reqs.txt\n"));
    let doc = scan(t.path());
    assert_eq!(subject(&doc), format!("pkg:pypi/{P}-attr@0.0.0-unknown"));
    let u = unnamed(&doc);
    assert!(u.contains(&("version".into(), "setup.cfg".into(), "form-not-read".into())), "{u:?}");
    assert!(u.contains(&("install_requires".into(), "setup.cfg".into(), "form-not-read".into())), "{u:?}");
}

// --- pyproject.toml beside setuptools (D1) -------------------------------------

#[test]
fn setuptools_fills_only_what_pyproject_leaves_dynamic() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "dyn/pyproject.toml", &format!("[project]\nname = \"{P}-dyn\"\nversion = \"2.0\"\ndynamic = [\"dependencies\"]\n"));
    put(t.path(), "dyn/setup.py", &format!("{SETUP}setup(install_requires=[\"{P}-dyndep==3.0\"])\n"));
    put(t.path(), "static/pyproject.toml", &format!("[project]\nname = \"{P}-static\"\nversion = \"1.0\"\ndependencies = [\"{P}-pp\"]\n"));
    put(t.path(), "static/setup.py", &format!("{SETUP}setup(install_requires=[\"{P}-ignored\"])\n"));
    put(t.path(), "tooldyn/pyproject.toml", &format!("[project]\nname = \"{P}-tooldyn\"\nversion = \"1.0\"\ndynamic = [\"dependencies\"]\n\n[tool.setuptools.dynamic]\ndependencies = {{ file = [\"reqs.txt\"] }}\n"));
    put(t.path(), "tooldyn/setup.py", &format!("{SETUP}setup(install_requires=[\"{P}-not-setuptools-choice\"])\n"));
    let doc = scan(t.path());
    let dyn_ = purl(&doc, "dyn");
    assert_eq!(depends_on(&doc, &dyn_), [format!("pkg:pypi/{P}-dyndep@3.0")]);
    assert!(pypi(&doc, "pp").is_some());
    assert!(pypi(&doc, "ignored").is_none(), "a static [project] list wins");
    assert!(pypi(&doc, "not-setuptools-choice").is_none(), "[tool.setuptools.dynamic] wins");
    assert!(unnamed(&doc).is_empty(), "{:?}", unnamed(&doc));
}

// --- Pipfile (#2125) ------------------------------------------------------------

#[test]
fn a_pipfile_without_its_lock_is_read_by_section() {
    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        "Pipfile",
        &format!("[[source]]\nurl = \"https://pypi.org/simple\"\nname = \"pypi\"\n\n[packages]\n{P}-pf = \"==1.0\"\n{P}-range = \">=2\"\n{P}-any = \"*\"\n{P}-tbl = {{version = \"==4.0\", extras = [\"x\"]}}\n{P}-git = {{git = \"https://user:tok@example.invalid/x.git\", ref = \"abc\"}}\n{P}-path = {{path = \"./local\"}}\n\n[dev-packages]\n{P}-pfdev = \"*\"\n\n[docs]\n{P}-docs = \"*\"\n{P}-pf = \"*\"\n\n[requires]\npython_version = \"3.12\"\n"),
    );
    let doc = scan(t.path());
    assert_eq!(purl(&doc, "pf"), format!("pkg:pypi/{P}-pf@1.0"));
    assert_eq!(pypi(&doc, "pf").unwrap()["scope"], Value::Null, "runtime wins over another category");
    assert_eq!(purl(&doc, "tbl"), format!("pkg:pypi/{P}-tbl@4.0"));
    let range = pypi(&doc, "range").unwrap();
    assert_eq!(reason(range).as_deref(), Some("declared in Pipfile; no Pipfile.lock"));
    assert_eq!(prop(range, "waybill:requirement-ranges").as_deref(), Some("[\">=2\"]"));
    assert_eq!(pypi(&doc, "pfdev").unwrap()["scope"], "excluded");
    assert_eq!(prop(pypi(&doc, "pfdev").unwrap(), "waybill:lifecycle-scope").as_deref(), Some("development"));
    assert_eq!(prop(pypi(&doc, "docs").unwrap(), "waybill:optional-derivation").as_deref(), Some("pipfile-category:docs"));
    let git = pypi(&doc, "git").unwrap();
    assert_eq!(prop(git, "waybill:source-url").as_deref(), Some("https://example.invalid/x.git@abc"), "credentials removed");
    assert_eq!(prop(pypi(&doc, "path").unwrap(), "waybill:source-type").as_deref(), Some("local"));
    let purls: Vec<&str> = doc["components"].as_array().unwrap().iter().filter_map(|c| c["purl"].as_str()).collect();
    assert!(!purls.iter().any(|p| p.contains("python") || p.ends_with("/pypi")), "[requires] and [[source]] are not packages: {purls:?}");
    assert!(meta(&doc, "waybill:graph-completeness-reason").is_none_or(|r| !r.contains("inputs-without-reader")), "D6");
}

#[test]
fn a_pipfile_beside_its_lock_names_what_the_lock_lacks() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "Pipfile", &format!("[packages]\n{P}-locked = \"*\"\n{P}-notlocked = \"*\"\n"));
    put(t.path(), "Pipfile.lock", &format!("{{\"_meta\":{{}},\"default\":{{\"{P}-locked\":{{\"version\":\"==1.0\"}}}},\"develop\":{{}}}}"));
    let doc = scan(t.path());
    assert_eq!(purl(&doc, "locked"), format!("pkg:pypi/{P}-locked@1.0"));
    assert_eq!(doc["components"].as_array().unwrap().iter().filter(|c| c["purl"].as_str().unwrap_or("").contains("-locked@")).count(), 1, "the lock covers it");
    assert_eq!(reason(pypi(&doc, "notlocked").unwrap()).as_deref(), Some("declared in Pipfile; not in Pipfile.lock"));
}

#[test]
fn a_pipfile_that_does_not_parse_is_recorded() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "Pipfile", "[packages\nx = \n");
    let doc = scan(t.path());
    let f = meta(&doc, "waybill:cataloger-failures").unwrap_or_default();
    assert!(f.contains("\"file\":\"Pipfile\"") && f.contains("unreadable-entry"), "{f}");
}

/// The maintainer's call (2026-12-25): a `Pipfile.lock` records no graph, so
/// each of its packages is a direct dependency of the project in its
/// directory. On the base, the entries the manifest did not name were orphans.
#[test]
fn a_pipfile_lock_beside_a_project_is_the_project_s() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "pyproject.toml", &format!("[project]\nname = \"{P}-proj\"\nversion = \"1.0\"\ndependencies = [\"{P}-direct\"]\n"));
    put(t.path(), "Pipfile", &format!("[packages]\n{P}-direct = \"*\"\n\n[dev-packages]\n{P}-devtool = \"*\"\n"));
    put(
        t.path(),
        "Pipfile.lock",
        &format!("{{\"_meta\":{{}},\"default\":{{\"{P}-direct\":{{\"version\":\"==1.0\"}},\"{P}-transitive\":{{\"version\":\"==2.0\"}}}},\"develop\":{{\"{P}-devtool\":{{\"version\":\"==3.0\"}}}}}}"),
    );
    let doc = scan(t.path());
    let proj = subject(&doc);
    assert_eq!(proj, format!("pkg:pypi/{P}-proj@1.0"));
    assert_eq!(
        depends_on(&doc, &proj),
        [format!("pkg:pypi/{P}-devtool@3.0"), format!("pkg:pypi/{P}-direct@1.0"), format!("pkg:pypi/{P}-transitive@2.0")]
    );
    assert!(meta(&doc, "waybill:graph-completeness-reason").is_none_or(|r| !r.contains("orphaned")), "no orphans");
}
