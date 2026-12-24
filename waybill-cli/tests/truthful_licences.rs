//! Spec 1979: a component's licence is what its own data says, read once and
//! written once (#2044, #2043, #2056, #2046, #2019).
//!
//! Every tree is written here, except the licence texts under
//! `tests/fixtures/truthful_licences/`. Each scan is offline with an empty
//! `HOME`, and by default with the deps.dev cache disabled, so no test reads
//! what another wrote (FR-018). A case that needs a lookup seeds its own cache
//! directory (`seed_deps_dev`): an `--offline` scan reads deps.dev answers
//! from that cache (#2019), so the lookup is tested end to end with no network.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use sha2::{Digest, Sha256};

const C263: &str = "waybill:licence-files";
const C294: &str = "waybill:license-source";
const C343: &str = "waybill:licence-disagreement";
const C344: &str = "waybill:vcpkg-port-version";

struct Docs {
    cdx: Value,
    spdx23: Value,
    spdx3: Value,
}

/// Scan `root` into three formats written outside it, offline, with an empty
/// `HOME`. `deps_dev` is the deps.dev cache directory to read, or none.
fn scan_with(root: &Path, deps_dev: Option<&Path>) -> Docs {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [out.path().join("o.cdx.json"), out.path().join("o.spdx.json"), out.path().join("o.spdx3.json")];
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", home.path())
        .env("GOMODCACHE", home.path())
        .env("GOPATH", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1");
    match deps_dev {
        Some(dir) => {
            cmd.env("WAYBILL_DEPS_DEV_CACHE_DIR", dir).env_remove("WAYBILL_DEPS_DEV_NO_CACHE");
        }
        None => {
            cmd.env("WAYBILL_DEPS_DEV_NO_CACHE", "1");
        }
    }
    let o = cmd
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        // Spec 1991 (#2132): an offline scan reads a deps.dev cache only with
        // this; these tests are about cached deps.dev licences.
        .args(deps_dev.map(|_| "--deps-dev-offline-cache"))
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "scan of {} failed ({:?}): {stderr}", root.display(), o.status.code());
    let read = |p: &Path| serde_json::from_slice::<Value>(&std::fs::read(p).unwrap()).unwrap();
    Docs { cdx: read(&files[0]), spdx23: read(&files[1]), spdx3: read(&files[2]) }
}

fn scan(root: &Path) -> Docs {
    scan_with(root, None)
}

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/truthful_licences").join(rel)
}

/// One deps.dev disk-cache entry, as `enrich/deps_dev_disk_cache.rs` stores
/// it: the file is the first 16 bytes of the SHA-256 of
/// `<system>\x1f<name>\x1f<version>` in hex, plus `.json`.
fn seed_deps_dev(dir: &Path, system: &str, name: &str, version: &str, licences: &[&str]) {
    let key = format!("{system}\u{1f}{name}\u{1f}{version}");
    let digest = Sha256::digest(key.as_bytes());
    let file: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect::<String>() + ".json";
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let entry = serde_json::json!({
        "v": 1,
        "key": key,
        "fetched_at": now,
        "max_age_secs": 86_400,
        "record": {"licenses": licences, "links": []},
    });
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(file), serde_json::to_vec(&entry).unwrap()).unwrap();
}

fn walk(cs: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    for c in cs.as_array().into_iter().flatten() {
        out.push(c);
        out.extend(walk(&c["components"]));
    }
    out
}

/// Every CycloneDX component, the subject included.
fn cdx_components(cdx: &Value) -> Vec<&Value> {
    let mut all = walk(&cdx["components"]);
    if cdx["metadata"]["component"].is_object() {
        all.push(&cdx["metadata"]["component"]);
    }
    all
}

/// The one CycloneDX component whose package URL starts with `prefix`.
fn component<'a>(cdx: &'a Value, prefix: &str) -> &'a Value {
    let found: Vec<&Value> =
        cdx_components(cdx).into_iter().filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with(prefix))).collect();
    assert_eq!(found.len(), 1, "one component for {prefix}: {:?}", found.iter().map(|c| &c["purl"]).collect::<Vec<_>>());
    found[0]
}

fn property<'a>(c: &'a Value, key: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == key).and_then(|p| p["value"].as_str())
}

/// A CycloneDX component's licences, as written: an `expression`, or each
/// entry's `id` or `name`.
fn cdx_licences(c: &Value) -> Vec<String> {
    c["licenses"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| {
            l["expression"].as_str().or_else(|| l["license"]["id"].as_str()).or_else(|| l["license"]["name"].as_str())
        })
        .map(str::to_string)
        .collect()
}

/// The SPDX 2.3 package whose purl starts with `prefix`, and its
/// `licenseDeclared`.
fn spdx23_declared<'a>(d: &'a Value, prefix: &str) -> &'a str {
    let p = d["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| {
            p["externalRefs"].as_array().into_iter().flatten().any(|r| {
                r["referenceType"] == "purl" && r["referenceLocator"].as_str().is_some_and(|l| l.starts_with(prefix))
            })
        })
        .unwrap_or_else(|| panic!("SPDX 2.3 package {prefix}"));
    p["licenseDeclared"].as_str().unwrap_or("")
}

/// The SPDX 3 package whose purl starts with `prefix`, and the expression of
/// its `hasDeclaredLicense` element.
fn spdx3_declared(d: &Value, prefix: &str) -> Option<String> {
    let graph = d["@graph"].as_array().unwrap();
    let pkg = graph
        .iter()
        .find(|e| e["software_packageUrl"].as_str().is_some_and(|p| p.starts_with(prefix)))
        .unwrap_or_else(|| panic!("SPDX 3 package {prefix}"));
    let id = pkg["spdxId"].as_str().unwrap();
    let rel = graph.iter().find(|e| e["relationshipType"] == "hasDeclaredLicense" && e["from"] == id)?;
    let to = rel["to"].as_array().and_then(|a| a.first()).and_then(Value::as_str)?;
    let lic = graph.iter().find(|e| e["spdxId"] == to)?;
    lic["simplelicensing_licenseExpression"].as_str().map(str::to_string)
}

/// A component annotation's value in SPDX 2.3: the package's
/// `waybill-annotation/v1` comment whose `field` is `key`.
fn spdx23_annotation(d: &Value, prefix: &str, key: &str) -> Option<Value> {
    let p = d["packages"].as_array()?.iter().find(|p| {
        p["externalRefs"].as_array().into_iter().flatten().any(|r| {
            r["referenceType"] == "purl" && r["referenceLocator"].as_str().is_some_and(|l| l.starts_with(prefix))
        })
    })?;
    p["annotations"].as_array()?.iter().find_map(|a| {
        let env: Value = serde_json::from_str(a["comment"].as_str()?).ok()?;
        (env["field"] == key).then(|| env["value"].clone())
    })
}

/// The same in SPDX 3: an `Annotation` on the package.
fn spdx3_annotation(d: &Value, prefix: &str, key: &str) -> Option<Value> {
    let graph = d["@graph"].as_array()?;
    let id = graph.iter().find(|e| e["software_packageUrl"].as_str().is_some_and(|p| p.starts_with(prefix)))?["spdxId"].as_str()?;
    graph.iter().filter(|e| e["type"] == "Annotation" && e["subject"] == id).find_map(|a| {
        let env: Value = serde_json::from_str(a["statement"].as_str()?).ok()?;
        (env["field"] == key).then(|| env["value"].clone())
    })
}

/// A component row's value, parsed when it is JSON, in each format.
fn row_all(d: &Docs, prefix: &str, key: &str) -> [Option<Value>; 3] {
    // A row whose value is an array or object is carried as JSON text in
    // some formats; a scalar stays a string.
    let parse = |v: Value| match v {
        Value::String(s) if s.starts_with('[') || s.starts_with('{') => {
            serde_json::from_str(&s).unwrap_or(Value::String(s))
        }
        other => other,
    };
    [
        property(component(&d.cdx, prefix), key).map(|s| parse(Value::String(s.to_string()))),
        spdx23_annotation(&d.spdx23, prefix, key).map(parse),
        spdx3_annotation(&d.spdx3, prefix, key).map(parse),
    ]
}

/// The declared licence of `prefix` in each format.
fn declared_all(d: &Docs, prefix: &str) -> [String; 3] {
    [
        cdx_licences(component(&d.cdx, prefix)).join(" | "),
        spdx23_declared(&d.spdx23, prefix).to_string(),
        spdx3_declared(&d.spdx3, prefix).unwrap_or_default(),
    ]
}

mod us1 {
    //! #2044: a choice of licences stays a choice, and a lookup never joins
    //! the package's own licence.
    use super::*;

    /// One npm dependency whose lockfile entry states `licence`.
    fn npm_tree(root: &Path, licence: &str) {
        write(root, "package.json", r#"{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-dual":"1.0.0"}}"#);
        write(
            root,
            "package-lock.json",
            &format!(
                r#"{{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{{"":{{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{{"waybill-fixture-dual":"1.0.0"}}}},"node_modules/waybill-fixture-dual":{{"version":"1.0.0","resolved":"https://registry.npmjs.org/waybill-fixture-dual/-/waybill-fixture-dual-1.0.0.tgz","license":"{licence}"}}}}}}"#
            ),
        );
    }

    const DUAL: &str = "pkg:npm/waybill-fixture-dual@1.0.0";

    #[test]
    fn us1_a_choice_spelled_twice_is_one_choice() {
        let t = tempfile::tempdir().unwrap();
        npm_tree(t.path(), "(MPL-2.0 OR Apache-2.0)");
        let cache = tempfile::tempdir().unwrap();
        seed_deps_dev(cache.path(), "npm", "waybill-fixture-dual", "1.0.0", &["Apache-2.0 OR MPL-2.0"]);
        let looked_up = scan_with(t.path(), Some(cache.path()));
        assert_eq!(declared_all(&looked_up, DUAL), ["(MPL-2.0 OR Apache-2.0)"; 3].map(String::from));
        let c = component(&looked_up.cdx, DUAL);
        assert!(c["licenses"][0]["expression"].is_string() && c["licenses"].as_array().unwrap().len() == 1, "{c}");
        assert_eq!(row_all(&looked_up, DUAL, C343), [None, None, None]);
        // FR-005: the same licence fields as a scan that looked nothing up.
        let plain = scan(t.path());
        assert_eq!(declared_all(&plain, DUAL), declared_all(&looked_up, DUAL));
        assert_eq!(component(&plain.cdx, DUAL)["licenses"], c["licenses"]);
    }

    #[test]
    fn us1_a_different_lookup_licence_is_recorded_not_joined() {
        let t = tempfile::tempdir().unwrap();
        npm_tree(t.path(), "MIT");
        let cache = tempfile::tempdir().unwrap();
        seed_deps_dev(cache.path(), "npm", "waybill-fixture-dual", "1.0.0", &["Apache-2.0"]);
        let d = scan_with(t.path(), Some(cache.path()));
        assert_eq!(declared_all(&d, DUAL), ["MIT"; 3].map(String::from));
        let want = Some(serde_json::json!([{"source": "deps-dev", "value": "Apache-2.0"}]));
        assert_eq!(row_all(&d, DUAL, C343), [want.clone(), want.clone(), want]);
        assert_eq!(row_all(&d, DUAL, C294)[0], None, "the package's own licence keeps its provenance");
    }

    #[test]
    fn us1_an_own_licence_that_does_not_parse_gives_way() {
        let t = tempfile::tempdir().unwrap();
        write(
            t.path(),
            "pom.xml",
            r#"<project xmlns="http://maven.apache.org/POM/4.0.0"><modelVersion>4.0.0</modelVersion><groupId>dev.waybill.fixture</groupId><artifactId>waybill-fixture-parent</artifactId><version>7.0.0</version><packaging>pom</packaging><licenses><license><name>The Apache Software License, Version 2.0</name></license></licenses></project>"#,
        );
        let purl = "pkg:maven/dev.waybill.fixture/waybill-fixture-parent@7.0.0";
        let plain = scan(t.path());
        assert_eq!(declared_all(&plain, purl)[0], "The Apache Software License, Version 2.0", "control: the own text");
        let cache = tempfile::tempdir().unwrap();
        seed_deps_dev(cache.path(), "maven", "dev.waybill.fixture:waybill-fixture-parent", "7.0.0", &["Apache-2.0"]);
        let d = scan_with(t.path(), Some(cache.path()));
        assert_eq!(declared_all(&d, purl), ["Apache-2.0"; 3].map(String::from));
        let want = Some(serde_json::json!([{"source": "package", "value": "The Apache Software License, Version 2.0"}]));
        assert_eq!(row_all(&d, purl, C343), [want.clone(), want.clone(), want]);
        let source = Some(Value::String("deps-dev".into()));
        assert_eq!(row_all(&d, purl, C294), [source.clone(), source.clone(), source]);
    }

    #[test]
    fn us1_another_ecosystem_is_the_same() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "pyproject.toml", "[project]\nname = \"waybill-fixture-py\"\nversion = \"1.0.0\"\nlicense = \"MIT OR Apache-2.0\"\n");
        let cache = tempfile::tempdir().unwrap();
        seed_deps_dev(cache.path(), "pypi", "waybill-fixture-py", "1.0.0", &["Apache-2.0 OR MIT"]);
        let d = scan_with(t.path(), Some(cache.path()));
        assert_eq!(declared_all(&d, "pkg:pypi/waybill-fixture-py@1.0.0"), ["MIT OR Apache-2.0"; 3].map(String::from));
    }
}

mod us2 {
    //! #2043: a locked composer package carries the licence its lock entry
    //! states.
    use super::*;

    fn lock_package(name: &str, licence: &str) -> String {
        let field = if licence.is_empty() { String::new() } else { format!(r#","license":{licence}"#) };
        format!(r#"{{"name":"{name}","version":"1.0.0","type":"library"{field}}}"#)
    }

    fn tree(root: &Path) {
        write(
            root,
            "composer.json",
            r#"{"name":"waybill-fixture/app","license":"proprietary","require":{"waybill-fixture/a":"1.0.0","waybill-fixture/b":"1.0.0","waybill-fixture/c":"1.0.0","waybill-fixture/d":"1.0.0","waybill-fixture/e":"1.0.0","waybill-fixture/f":"1.0.0"},"require-dev":{"waybill-fixture/g":"1.0.0"}}"#,
        );
        let packages = [
            lock_package("waybill-fixture/a", r#""MIT""#),
            lock_package("waybill-fixture/b", r#"["MIT"]"#),
            lock_package("waybill-fixture/c", r#"["MIT","Apache-2.0"]"#),
            lock_package("waybill-fixture/d", ""),
            lock_package("waybill-fixture/e", "[]"),
            lock_package("waybill-fixture/f", r#"["proprietary"]"#),
        ]
        .join(",");
        write(
            root,
            "composer.lock",
            &format!(
                r#"{{"content-hash":"0","packages":[{packages}],"packages-dev":[{}],"aliases":[],"minimum-stability":"stable"}}"#,
                lock_package("waybill-fixture/g", r#"["BSD-3-Clause"]"#)
            ),
        );
    }

    #[test]
    fn us2_each_lock_licence_shape() {
        let t = tempfile::tempdir().unwrap();
        tree(t.path());
        let d = scan(t.path());
        for (name, want) in [("a", "MIT"), ("b", "MIT"), ("c", "MIT OR Apache-2.0"), ("g", "BSD-3-Clause")] {
            let purl = format!("pkg:composer/waybill-fixture/{name}@1.0.0");
            assert_eq!(declared_all(&d, &purl), [want; 3].map(String::from), "{name}");
        }
        for name in ["d", "e"] {
            let c = component(&d.cdx, &format!("pkg:composer/waybill-fixture/{name}@1.0.0"));
            assert!(cdx_licences(c).is_empty(), "{name}: {c}");
        }
        // FR-007: a value that is not an SPDX identifier is handled as the
        // project's own `composer.json` licence is.
        let own = cdx_licences(component(&d.cdx, "pkg:composer/waybill-fixture/app"));
        assert!(!own.is_empty(), "control: the project's own proprietary licence is emitted");
        assert_eq!(cdx_licences(component(&d.cdx, "pkg:composer/waybill-fixture/f@1.0.0")), own);
    }

    #[test]
    fn us2_installed_json_packages_carry_their_licence() {
        let t = tempfile::tempdir().unwrap();
        // No requirement on `h`: without a lock, a `composer.json` constraint
        // that is an exact version names the same package and is read first,
        // so it would stand in for the installed package (found, not changed
        // here; `measurements/merge_sites.md`).
        write(t.path(), "composer.json", r#"{"name":"waybill-fixture/app"}"#);
        write(t.path(), "vendor/composer/installed.json", &format!(r#"{{"packages":[{}],"dev":false}}"#, lock_package("waybill-fixture/h", r#"["ISC"]"#)));
        let d = scan(t.path());
        assert_eq!(declared_all(&d, "pkg:composer/waybill-fixture/h@1.0.0"), ["ISC"; 3].map(String::from));
    }
}

mod us3 {
    //! #2056: a Go module's own licence file gives it a licence, classified
    //! as installed trees classify one.
    use super::*;

    fn apache() -> String {
        std::fs::read_to_string(fixture("apache-2.0.txt")).unwrap()
    }

    /// A module `example.com/waybill-fixture-<name>` in `dir`.
    fn module(root: &Path, dir: &str, name: &str) {
        let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        write(root, &format!("{prefix}go.mod"), &format!("module example.com/waybill-fixture-{name}\n\ngo 1.22\n"));
        write(root, &format!("{prefix}{name}.go"), &format!("package {}\n", name.replace('-', "")));
    }

    fn purl(name: &str) -> String {
        format!("pkg:golang/example.com/waybill-fixture-{name}@")
    }

    #[test]
    fn us3_exact_text_is_the_licence_with_its_file() {
        let t = tempfile::tempdir().unwrap();
        module(t.path(), "", "plain");
        write(t.path(), "LICENSE", &apache());
        module(t.path(), "sub", "sub");
        write(t.path(), "sub/LICENSE", &apache());
        let d = scan(t.path());
        assert_eq!(declared_all(&d, &purl("plain")), ["Apache-2.0"; 3].map(String::from));
        assert_eq!(declared_all(&d, &purl("sub")), ["Apache-2.0"; 3].map(String::from));
        // C263: CycloneDX carries the file natively as the licence's `url`,
        // the SPDX formats as the row.
        for (name, file) in [("plain", "LICENSE"), ("sub", "sub/LICENSE")] {
            let c = component(&d.cdx, &purl(name));
            assert_eq!(c["licenses"][0]["license"]["url"], file, "{c}");
            let row = Some(serde_json::json!([file]));
            assert_eq!(row_all(&d, &purl(name), C263)[1..], [row.clone(), row], "{name}");
        }
    }

    #[test]
    fn us3_unrecognised_text_is_a_licence_ref_with_its_text() {
        let t = tempfile::tempdir().unwrap();
        module(t.path(), "", "own");
        let text = "Waybill fixture licence.\n\nPermission is granted to read this fixture.\n";
        write(t.path(), "LICENSE.txt", text);
        let d = scan(t.path());
        let [cdx, spdx23, spdx3] = declared_all(&d, &purl("own"));
        assert!(cdx.starts_with("LicenseRef-"), "{cdx}");
        assert_eq!(spdx23, cdx);
        assert_eq!(spdx3, cdx);
        let extracted = d.spdx23["hasExtractedLicensingInfos"].as_array().unwrap();
        let info = extracted.iter().find(|e| e["licenseId"] == cdx.as_str()).expect("the LicenseRef's text");
        assert_eq!(info["extractedText"].as_str().unwrap().trim(), text.trim());
    }

    #[test]
    fn us3_an_spdx_header_is_unchanged() {
        let t = tempfile::tempdir().unwrap();
        module(t.path(), "", "header");
        write(t.path(), "LICENSE", "SPDX-License-Identifier: MIT\n\nCopyright waybill fixture.\n");
        let d = scan(t.path());
        assert_eq!(declared_all(&d, &purl("header")), ["MIT"; 3].map(String::from));
    }

    #[test]
    fn us3_which_files_count() {
        // A suffixed file beside the plain one changes nothing.
        let t = tempfile::tempdir().unwrap();
        module(t.path(), "", "third-party");
        write(t.path(), "LICENSE", &apache());
        write(t.path(), "LICENSE-3rdparty.csv", "Component,Origin,License\n");
        assert_eq!(declared_all(&scan(t.path()), &purl("third-party"))[0], "Apache-2.0");

        // Only suffixed files: none.
        let t = tempfile::tempdir().unwrap();
        module(t.path(), "", "dual");
        write(t.path(), "LICENSE-APACHE", &apache());
        write(t.path(), "LICENSE-MIT", "MIT License\n");
        assert!(cdx_licences(component(&scan(t.path()).cdx, &purl("dual"))).is_empty());

        // Two plain-named files: none.
        let t = tempfile::tempdir().unwrap();
        module(t.path(), "", "two");
        write(t.path(), "LICENSE", &apache());
        write(t.path(), "LICENSE.md", "# Licence\n");
        assert!(cdx_licences(component(&scan(t.path()).cdx, &purl("two"))).is_empty());

        // A nested module with no file of its own takes nothing from above.
        let t = tempfile::tempdir().unwrap();
        module(t.path(), "", "top");
        write(t.path(), "LICENSE", &apache());
        module(t.path(), "inner", "inner");
        let d = scan(t.path());
        assert_eq!(declared_all(&d, &purl("top"))[0], "Apache-2.0");
        assert!(cdx_licences(component(&d.cdx, &purl("inner"))).is_empty());
    }
}

mod us4 {
    //! #2046: an overlay port's version and licence reach the dependency it
    //! provides, and its own dependencies are its own.
    use super::*;

    fn port(root: &Path, dir: &str, body: &str) {
        write(root, &format!("{dir}/vcpkg.json"), body);
    }

    const CODEC: &str = r#"{"name":"waybill-fixture-codec","version-semver":"1.2.3","port-version":2,"license":"MIT","dependencies":[{"name":"vcpkg-cmake","host":true},"waybill-fixture-zlib"]}"#;

    #[test]
    fn us4_an_inline_overlay_port_gives_version_licence_and_port_version() {
        let t = tempfile::tempdir().unwrap();
        write(
            t.path(),
            "vcpkg.json",
            r#"{"dependencies":["waybill-fixture-codec","waybill-fixture-plain"],"vcpkg-configuration":{"overlay-ports":["./res/vcpkg"]}}"#,
        );
        port(t.path(), "res/vcpkg/waybill-fixture-codec", CODEC);
        let d = scan(t.path());
        let codec = "pkg:vcpkg/waybill-fixture-codec@1.2.3";
        assert_eq!(declared_all(&d, codec), ["MIT"; 3].map(String::from));
        let pv = Some(Value::String("2".into()));
        assert_eq!(row_all(&d, codec, C344), [pv.clone(), pv.clone(), pv]);
        let c = component(&d.cdx, codec);
        assert!(!c["purl"].as_str().unwrap().contains('#') && !c["cpe"].as_str().unwrap_or_default().contains('#'), "{c}");
        // The port's host dependency is the port's, at build scope.
        let cmake = component(&d.cdx, "pkg:vcpkg/vcpkg-cmake");
        assert_eq!(cmake["scope"], "excluded", "{cmake}");
        let codec_ref = c["bom-ref"].as_str().unwrap();
        let deps = d.cdx["dependencies"].as_array().unwrap();
        let from_codec = deps.iter().find(|e| e["ref"] == codec_ref).unwrap();
        let cmake_ref = cmake["bom-ref"].as_str().unwrap();
        assert!(from_codec["dependsOn"].as_array().unwrap().iter().any(|x| x == cmake_ref), "{from_codec}");
        // A dependency no port provides is unchanged.
        assert!(cdx_licences(component(&d.cdx, "pkg:vcpkg/waybill-fixture-plain")).is_empty());
    }

    #[test]
    fn us4_configuration_file_and_a_directory_named_ports() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "vcpkg.json", r#"{"dependencies":["waybill-fixture-codec"]}"#);
        write(t.path(), "vcpkg-configuration.json", r#"{"overlay-ports":["./ports"]}"#);
        port(t.path(), "ports/waybill-fixture-codec", CODEC);
        let d = scan(t.path());
        assert_eq!(declared_all(&d, "pkg:vcpkg/waybill-fixture-codec@1.2.3")[0], "MIT");
    }

    #[test]
    fn us4_an_entry_that_is_one_port_and_each_version_field() {
        for (field, value) in [("version", "2.0.0"), ("version-date", "2026-01-02"), ("version-string", "vfixture")] {
            let t = tempfile::tempdir().unwrap();
            write(
                t.path(),
                "vcpkg.json",
                r#"{"dependencies":["waybill-fixture-one"],"vcpkg-configuration":{"overlay-ports":["./one-port"]}}"#,
            );
            port(t.path(), "one-port", &format!(r#"{{"name":"waybill-fixture-one","{field}":"{value}","port-version":0}}"#));
            let d = scan(t.path());
            let c = component(&d.cdx, "pkg:vcpkg/waybill-fixture-one");
            assert_eq!(c["version"], value, "{field}");
            assert_eq!(property(c, C344), None, "{field}: port-version 0 records nothing");
        }
    }

    /// FR-014: a port's manifest is read as the port, never also as a
    /// project. Read as a project, its dependency's `version>=` floor would
    /// add a second component for it, at the floor. (The overlay directory is
    /// not named `ports`, which the registry rule would skip regardless.)
    #[test]
    fn us4_a_port_manifest_is_not_a_project() {
        let t = tempfile::tempdir().unwrap();
        write(
            t.path(),
            "vcpkg.json",
            r#"{"dependencies":["waybill-fixture-codec"],"vcpkg-configuration":{"overlay-ports":["./res/vcpkg"]}}"#,
        );
        port(
            t.path(),
            "res/vcpkg/waybill-fixture-codec",
            r#"{"name":"waybill-fixture-codec","version":"1.0.0","dependencies":[{"name":"waybill-fixture-zlib","version>=":"1.3"}]}"#,
        );
        let d = scan(t.path());
        let zlib = component(&d.cdx, "pkg:vcpkg/waybill-fixture-zlib");
        let codec = component(&d.cdx, "pkg:vcpkg/waybill-fixture-codec@1.0.0");
        let deps = d.cdx["dependencies"].as_array().unwrap();
        let from_codec = deps.iter().find(|e| e["ref"] == codec["bom-ref"]).unwrap();
        assert!(from_codec["dependsOn"].as_array().unwrap().iter().any(|x| *x == zlib["bom-ref"]), "{from_codec}");
    }

    #[test]
    fn us4_ports_that_cannot_be_read() {
        let outer = tempfile::tempdir().unwrap();
        port(outer.path(), "elsewhere/waybill-fixture-codec", CODEC);
        let root = outer.path().join("project");
        write(
            &root,
            "vcpkg.json",
            r#"{"dependencies":["waybill-fixture-codec","waybill-fixture-missing"],"vcpkg-configuration":{"overlay-ports":["../elsewhere","./absent"]}}"#,
        );
        let d = scan(&root);
        let c = component(&d.cdx, "pkg:vcpkg/waybill-fixture-codec");
        assert!(c["version"].is_null() && cdx_licences(c).is_empty(), "outside the scan root, not read: {c}");
        assert!(component(&d.cdx, "pkg:vcpkg/waybill-fixture-missing")["version"].is_null());
    }
}

/// Every CycloneDX document under `dir`.
fn cdx_documents(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(cdx_documents(&p));
        } else if p.extension().is_some_and(|x| x == "json") {
            let Ok(bytes) = std::fs::read(&p) else { continue };
            if serde_json::from_slice::<Value>(&bytes).is_ok_and(|d| d["bomFormat"] == "CycloneDX") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// Every pair of distinct licences on one component, in `docs`, with
/// whether `same_meaning` calls them equal: `(document, purl, a, b, equal)`.
fn licence_pairs(docs: &[PathBuf]) -> Vec<(String, String, String, String, bool)> {
    use waybill_common::types::license::same_meaning;
    let mut out = Vec::new();
    for path in docs {
        let d: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        for c in cdx_components(&d) {
            let mut ls = cdx_licences(c);
            ls.sort();
            ls.dedup();
            for (i, a) in ls.iter().enumerate() {
                for b in &ls[i + 1..] {
                    let purl = c["purl"].as_str().unwrap_or_default().to_string();
                    out.push((path.display().to_string(), purl, a.clone(), b.clone(), same_meaning(a, b)));
                }
            }
        }
    }
    out
}

/// SC-003 (T018): `same_meaning` over every pair of distinct licences on one
/// component, in the committed documents and, when `WAYBILL_S1979_BEFORE`
/// names a directory, main's online documents of the measured trees
/// (`*.on.cdx.json`). Prints the pairs examined and every pair called equal,
/// for `measurements/sc003.md`.
#[test]
#[ignore = "a measurement: run with --run-ignored only and WAYBILL_S1979_BEFORE"]
fn s1979_sc003() {
    let goldens = cdx_documents(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"));
    let mut populations = vec![("committed documents", goldens)];
    if let Some(dir) = std::env::var_os("WAYBILL_S1979_BEFORE") {
        let mut online: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.to_string_lossy().ends_with(".on.cdx.json"))
            .collect();
        online.sort();
        populations.push(("main's online documents", online));
    }
    for (name, docs) in &populations {
        let pairs = licence_pairs(docs);
        let equal: Vec<_> = pairs.iter().filter(|p| p.4).collect();
        println!("## {name}: {} documents, {} pairs examined, {} called equal", docs.len(), pairs.len(), equal.len());
        for (doc, purl, a, b, _) in &equal {
            let file = Path::new(doc).file_name().unwrap().to_string_lossy();
            println!("- {file} {purl}: `{a}` = `{b}`");
        }
        if *name == "main's online documents" {
            // Positive control: express's doubled `type-fest` licences.
            assert!(equal.iter().any(|p| p.1.contains("type-fest")), "positive control: type-fest's pair is equal");
            // Negative control: Guice's own text against the lookup's id is
            // examined and is not equal (analyze A1).
            let guice: Vec<_> = pairs
                .iter()
                .filter(|p| [&p.2, &p.3].iter().any(|s| s.as_str() == "The Apache Software License, Version 2.0"))
                .collect();
            assert!(!guice.is_empty(), "negative control: Guice's pair is examined");
            assert!(guice.iter().all(|p| !p.4), "negative control: {guice:?}");
        }
    }
}

/// SC-005 (T021): a document carrying C343, C344 and a Go module's
/// `LicenseRef` with its text validates (CycloneDX 1.6 schema,
/// `spdx3-validate`).
#[test]
fn s1979_documents_with_the_new_records_validate() {
    let t = tempfile::tempdir().unwrap();
    let r = t.path();
    write(
        r,
        "java/pom.xml",
        r#"<project xmlns="http://maven.apache.org/POM/4.0.0"><modelVersion>4.0.0</modelVersion><groupId>dev.waybill.fixture</groupId><artifactId>waybill-fixture-parent</artifactId><version>7.0.0</version><packaging>pom</packaging><licenses><license><name>The Apache Software License, Version 2.0</name></license></licenses></project>"#,
    );
    write(r, "cpp/vcpkg.json", r#"{"dependencies":["waybill-fixture-codec"],"vcpkg-configuration":{"overlay-ports":["./ports"]}}"#);
    write(r, "cpp/ports/waybill-fixture-codec/vcpkg.json", r#"{"name":"waybill-fixture-codec","version":"1.0.0","port-version":3,"license":"MIT"}"#);
    write(r, "go/go.mod", "module example.com/waybill-fixture-go\n\ngo 1.22\n");
    write(r, "go/main.go", "package main\n\nfunc main() {}\n");
    write(r, "go/LICENSE", "Waybill fixture licence.\n");
    let cache = tempfile::tempdir().unwrap();
    seed_deps_dev(cache.path(), "maven", "dev.waybill.fixture:waybill-fixture-parent", "7.0.0", &["Apache-2.0"]);
    let d = scan_with(r, Some(cache.path()));
    assert!(row_all(&d, "pkg:maven/dev.waybill.fixture/waybill-fixture-parent@7.0.0", C343)[0].is_some(), "C343 present");
    assert!(row_all(&d, "pkg:vcpkg/waybill-fixture-codec@1.0.0", C344)[0].is_some(), "C344 present");
    assert!(declared_all(&d, "pkg:golang/example.com/waybill-fixture-go@")[0].starts_with("LicenseRef-"));
    let errors = common::cdx_schema::cdx_validation_errors(&d.cdx);
    assert!(errors.is_empty(), "CycloneDX 1.6: {errors:?}");
    let validator = common::workspace_root().join(".venv/spdx3-validate/bin/spdx3-validate");
    if !validator.exists() {
        assert!(std::env::var("WAYBILL_REQUIRE_SPDX3_VALIDATOR").ok().as_deref() != Some("1"));
        eprintln!("[truthful_licences] S1979-SPDX3-VALIDATOR-SKIPPED");
        return;
    }
    let out = tempfile::tempdir().unwrap();
    let doc = out.path().join("d.spdx3.json");
    std::fs::write(&doc, serde_json::to_vec(&d.spdx3).unwrap()).unwrap();
    let o = common::spdx3_validate::command(&validator).arg("--quiet").arg("-j").arg(&doc).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert!(o.status.success() && !text.contains("Violation of type"), "spdx3-validate:\n{text}");
}
