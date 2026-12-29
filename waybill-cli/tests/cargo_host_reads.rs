//! Spec 1988: a cargo project's document depends only on its tree unless the
//! operator opts in to the host's cargo caches (`--cargo-host-cache`); what a
//! cache contributes is recorded as the host's (C340), and a crate's manifest
//! `authors` are its authors, not its supplier; an image's crates are never
//! described from the scanning host (#2130, #2023).
//!
//! The tree and the registry half of the cargo home are under
//! `tests/fixtures/cargo_host_reads/`, with synthetic `waybill-fixture-*`
//! names. The git checkout is written at run time (git cannot track a nested
//! `.git`), as is the `docker save` image. Every scan is offline, with `HOME`
//! a fresh directory and `CARGO_HOME` and `XDG_CACHE_HOME` removed or set.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const DEP: &str = "waybill-fixture-dep";
const GIT: &str = "waybill-fixture-git";
const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const C340: &str = "waybill:host-cache-facts";
const FLAG: &str = "--cargo-host-cache";

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
    /// The three documents normalized for comparison.
    normalized: [String; 3],
    _dir: tempfile::TempDir,
}

/// Where the warm cargo home is, if anywhere.
#[derive(Clone, Copy, Debug)]
enum Cache {
    /// `HOME` empty, `CARGO_HOME` unset.
    Cold,
    /// The cargo home at `HOME/.cargo`, `CARGO_HOME` unset.
    InHome,
    /// The cargo home at `CARGO_HOME`, `HOME` empty.
    InCargoHome,
}

/// What is scanned.
#[derive(Clone, Copy, Debug)]
enum Source {
    Tree,
    /// The tree at `/app` of a `docker save` image, which also holds a cargo
    /// home of its own at `/root/.cargo` (spec Edge Cases: never read).
    Image,
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cargo_host_reads").join(name)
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
        }
    }
}

/// A cargo home holding both caches: the committed registry sources, and a
/// git checkout of `waybill-fixture-git` at the pinned commit.
fn warm_cargo_home(at: &Path) {
    copy_tree(&fixture("cargo-home"), at);
    let checkout = at.join("git/checkouts/waybill-fixture-git-0000000000000000").join(&COMMIT[..7]);
    std::fs::create_dir_all(checkout.join(".git")).unwrap();
    std::fs::write(checkout.join(".cargo-ok"), "").unwrap();
    std::fs::write(checkout.join(".git/HEAD"), format!("{COMMIT}\n")).unwrap();
    std::fs::write(
        checkout.join("Cargo.toml"),
        "[package]\nname = \"waybill-fixture-git\"\nversion = \"1.0.0\"\nlicense = \"MIT\"\n",
    )
    .unwrap();
}

/// A one-layer `docker save` tarball: the tree at `app/`, and a cargo home
/// of the image's own at `root/.cargo` whose manifest names other authors.
fn image(at: &Path) {
    use sha2::{Digest, Sha256};
    let staging = at.with_extension("rootfs");
    copy_tree(&fixture("tree"), &staging.join("app"));
    let own = staging.join("root/.cargo/registry/src/index.crates.io-0000000000000000/waybill-fixture-dep-1.0.0");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(
        own.join("Cargo.toml"),
        "[package]\nname = \"waybill-fixture-dep\"\nversion = \"1.0.0\"\nauthors = [\"The Image's Own Author\"]\n",
    )
    .unwrap();
    // Deterministic headers (no mtimes), so every scan's layer digest agrees.
    let mut layer = tar::Builder::new(Vec::new());
    layer.mode(tar::HeaderMode::Deterministic);
    layer.append_dir_all(".", &staging).unwrap();
    let layer = layer.into_inner().unwrap();
    let digest = format!("{:x}", Sha256::digest(&layer));
    let config = serde_json::json!({
        "architecture": "amd64", "os": "linux",
        "rootfs": {"type": "layers", "diff_ids": [format!("sha256:{digest}")]},
    })
    .to_string();
    let config_digest = format!("{:x}", Sha256::digest(config.as_bytes()));
    let manifest = serde_json::json!([{
        "Config": format!("{config_digest}.json"),
        "RepoTags": ["waybill-fixture-app:1"],
        "Layers": [format!("{digest}/layer.tar")],
    }])
    .to_string();
    let mut out = tar::Builder::new(std::fs::File::create(at).unwrap());
    for (name, body) in [
        (format!("{digest}/layer.tar"), layer),
        (format!("{config_digest}.json"), config.into_bytes()),
        ("manifest.json".to_string(), manifest.into_bytes()),
    ] {
        let mut h = tar::Header::new_gnu();
        h.set_size(body.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        out.append_data(&mut h, name, body.as_slice()).unwrap();
    }
    out.finish().unwrap();
}

fn scan(source: Source, home: Cache, args: &[&str]) -> Scan {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("t");
    let empty = dir.path().join("home");
    std::fs::create_dir_all(&empty).unwrap();
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let paths = ["o.cdx.json", "o.spdx.json", "o.spdx3.json"].map(|f| out.join(f));
    let mut cmd = Command::new(common::bin());
    cmd.env_remove("CARGO_HOME")
        .env_remove("XDG_CACHE_HOME")
        .env("HOME", &empty)
        .env("WAYBILL_DEPS_DEV_NO_CACHE", "1")
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1");
    match home {
        Cache::Cold => {}
        Cache::InHome => {
            let h = dir.path().join("host");
            warm_cargo_home(&h.join(".cargo"));
            cmd.env("HOME", &h);
        }
        Cache::InCargoHome => {
            let c = dir.path().join("cargo");
            warm_cargo_home(&c);
            cmd.env("CARGO_HOME", &c);
        }
    }
    cmd.args(["--offline", "sbom", "scan"]);
    match source {
        Source::Tree => {
            copy_tree(&fixture("tree"), &root);
            cmd.arg("--path").arg(&root);
        }
        Source::Image => {
            std::fs::create_dir_all(&root).unwrap();
            let tar = root.join("image.tar");
            image(&tar);
            cmd.arg("--image").arg(&tar);
        }
    }
    cmd.args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", paths[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", paths[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", paths[2].display()))
        .args(args);
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "scan of {source:?} with {home:?} failed: {}", String::from_utf8_lossy(&o.stderr));
    let raw = paths.clone().map(|p| std::fs::read_to_string(p).unwrap());
    let normalized = [
        common::normalize::normalize_cdx_for_golden(&raw[0], &root),
        common::normalize::normalize_spdx23_for_golden(&raw[1], &root),
        common::normalize::normalize_spdx3_for_golden(&raw[2], &root),
    ];
    let parse = |s: &str| -> Value { serde_json::from_str(s).unwrap() };
    Scan { cdx: parse(&raw[0]), spdx2: parse(&raw[1]), spdx3: parse(&raw[2]), normalized, _dir: dir }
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

fn by_name<'a>(cdx: &'a Value, name: &str) -> &'a Value {
    components(cdx)
        .into_iter()
        .find(|c| c["name"] == name && c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:cargo/")))
        .unwrap_or_else(|| panic!("no cargo component {name}"))
}

fn supplier(cdx: &Value, name: &str) -> Option<String> {
    by_name(cdx, name)["supplier"]["name"].as_str().map(str::to_string)
}

fn authors(cdx: &Value, name: &str) -> Value {
    by_name(cdx, name)["authors"].clone()
}

fn licences(cdx: &Value, name: &str) -> Vec<String> {
    by_name(cdx, name)["licenses"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| l["license"]["id"].as_str().or(l["expression"].as_str()).map(str::to_string))
        .collect()
}

fn c340(cdx: &Value, name: &str) -> Option<Value> {
    by_name(cdx, name)["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == C340)
        .map(|p| serde_json::from_str(p["value"].as_str().unwrap()).unwrap())
}

fn spdx2_package<'a>(doc: &'a Value, name: &str) -> &'a Value {
    doc["packages"].as_array().unwrap().iter().find(|p| p["name"] == name).unwrap_or_else(|| panic!("no package {name}"))
}

/// SPDX 3: the names of the agents a package's `field` points at.
fn spdx3_agents(doc: &Value, name: &str, field: &str) -> Vec<(String, String)> {
    let graph = doc["@graph"].as_array().unwrap();
    let pkg = graph
        .iter()
        .find(|e| e["type"] == "software_Package" && e["name"] == name)
        .unwrap_or_else(|| panic!("no SPDX 3 package {name}"));
    let ids: Vec<&str> = match &pkg[field] {
        Value::String(s) => vec![s.as_str()],
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    ids.iter()
        .map(|id| {
            let agent = graph.iter().find(|e| e["spdxId"] == *id).unwrap_or_else(|| panic!("no agent {id}"));
            (agent["type"].as_str().unwrap().to_string(), agent["name"].as_str().unwrap().to_string())
        })
        .collect()
}

fn assert_same_documents(a: &Scan, b: &Scan, what: &str) {
    for (i, format) in ["CycloneDX", "SPDX 2.3", "SPDX 3"].iter().enumerate() {
        assert_eq!(a.normalized[i], b.normalized[i], "{what}: the {format} documents differ");
    }
}

/// Nothing from a host cargo home: `dep`'s supplier is `crates.io` and it has
/// no authors, `git` has no licence, and nothing carries C340.
fn assert_nothing_from_the_host(s: &Scan, what: &str) {
    assert_eq!(supplier(&s.cdx, DEP).as_deref(), Some("crates.io"), "{what}");
    assert_eq!(authors(&s.cdx, DEP), Value::Null, "{what}");
    assert!(spdx2_package(&s.spdx2, DEP).get("originator").is_none(), "{what}");
    assert!(licences(&s.cdx, GIT).is_empty(), "{what}");
    assert_eq!(c340(&s.cdx, DEP), None, "{what}");
    assert_eq!(c340(&s.cdx, GIT), None, "{what}");
    for (i, doc) in [&s.cdx, &s.spdx2, &s.spdx3].iter().enumerate() {
        assert!(!doc.to_string().contains(C340), "{what}: format {i} names C340");
    }
}

// ---------------------------------------------------------------------------
// User Story 1: a default cargo scan gives one document per commit (FR-001,
// FR-002).
// ---------------------------------------------------------------------------

/// One default scan of the tree with an empty `HOME`, shared by the checks
/// that compare against it.
#[test]
fn the_cold_default_scan_passes_every_check() {
    let cold = scan(Source::Tree, Cache::Cold, &[]);
    common::checks::run(
        &cold,
        &[
            ("us1_default_cargo_scan_reads_no_host_cache", us1_default_cargo_scan_reads_no_host_cache),
            ("us2_the_opt_in_with_an_empty_cargo_home_adds_nothing", us2_the_opt_in_with_an_empty_cargo_home_adds_nothing),
        ],
    );
}

/// T006: without the flag, no location of a warm cargo home changes the
/// document, in any format.
fn us1_default_cargo_scan_reads_no_host_cache(empty: &Scan) {
    assert_nothing_from_the_host(empty, "empty HOME");
    for home in [Cache::InHome, Cache::InCargoHome] {
        let warm = scan(Source::Tree, home, &[]);
        assert_nothing_from_the_host(&warm, &format!("{home:?}"));
        assert_same_documents(empty, &warm, &format!("{home:?} against an empty HOME"));
    }
}

// ---------------------------------------------------------------------------
// User Story 2: what a cargo cache contributes is recorded, in the right field
// (FR-003, FR-004, FR-005).
// ---------------------------------------------------------------------------

/// T011: with the flag, from `HOME/.cargo` and from `CARGO_HOME` alike.
#[test]
fn us2_the_opt_in_records_authors_as_authors() {
    for home in [Cache::InHome, Cache::InCargoHome] {
        let s = scan(Source::Tree, home, &[FLAG]);
        let what = format!("{home:?}");
        // `dep`: supplier unchanged, authors as authors, recorded.
        assert_eq!(supplier(&s.cdx, DEP).as_deref(), Some("crates.io"), "{what}");
        assert_eq!(
            authors(&s.cdx, DEP),
            serde_json::json!([{"name": "Waybill Fixture Author", "email": "author@waybill-fixture.example"}, {"name": "Second Author"}]),
            "{what}: CycloneDX authors (not the other registry's)"
        );
        let pkg = spdx2_package(&s.spdx2, DEP);
        assert_eq!(pkg["supplier"], "Organization: crates.io", "{what}");
        assert_eq!(pkg["originator"], "Person: Waybill Fixture Author (author@waybill-fixture.example)", "{what}");
        assert_eq!(spdx3_agents(&s.spdx3, DEP, "suppliedBy"), [("Organization".to_string(), "crates.io".to_string())], "{what}");
        assert_eq!(
            spdx3_agents(&s.spdx3, DEP, "originatedBy"),
            [("Person".to_string(), "Waybill Fixture Author".to_string()), ("Person".to_string(), "Second Author".to_string())],
            "{what}: SPDX 3 originatedBy"
        );
        // Spec 1989 (research R5): the first author's email is in its
        // `Person`'s `externalIdentifier`, the second has none.
        let emails: Vec<Value> = s.spdx3["@graph"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["type"] == "Person" && (e["name"] == "Waybill Fixture Author" || e["name"] == "Second Author"))
            .map(|e| e["externalIdentifier"].clone())
            .collect();
        assert!(
            emails.contains(&serde_json::json!([{"type": "ExternalIdentifier", "externalIdentifierType": "email", "identifier": "author@waybill-fixture.example"}])),
            "{what}: the first author's SPDX 3 email: {emails:?}"
        );
        assert!(emails.contains(&Value::Null), "{what}: the second author has no SPDX 3 email: {emails:?}");
        assert_eq!(c340(&s.cdx, DEP), Some(serde_json::json!([{"cache": "cargo-registry-src", "fields": ["authors"]}])), "{what}");
        // A5's and C340's extractors agree across the three formats. A5 reads
        // the first author; the full lists are asserted above for CycloneDX
        // and SPDX 3 (analyze I2).
        for row in ["A5", "C340"] {
            let ex = waybill::parity::extractors::EXTRACTORS.iter().find(|e| e.row_id == row).unwrap();
            let cdx = (ex.cdx)(&s.cdx);
            assert!(!cdx.is_empty(), "{what}: {row} extracts nothing");
            assert_eq!(cdx, (ex.spdx23)(&s.spdx2), "{what}: {row}, CycloneDX against SPDX 2.3");
            assert_eq!(cdx, (ex.spdx3)(&s.spdx3), "{what}: {row}, CycloneDX against SPDX 3");
        }
        // `git`: as spec 1977 made it.
        assert_eq!(licences(&s.cdx, GIT), ["MIT"], "{what}");
        assert_eq!(c340(&s.cdx, GIT), Some(serde_json::json!([{"cache": "cargo-git-checkout", "fields": ["licenses"]}])), "{what}");
        // No internal key, and no host path, in any format.
        for (i, doc) in [&s.cdx, &s.spdx2, &s.spdx3].iter().enumerate() {
            let text = doc.to_string();
            assert!(!text.contains("waybill:manifest-authors"), "{what}: format {i} leaks the internal key");
            assert!(!text.contains(".cargo") && !text.contains("registry/src"), "{what}: format {i} names a host path");
        }
        // The validators.
        let errors = common::cdx_schema::cdx_validation_errors(&s.cdx);
        assert!(errors.is_empty(), "{what}: CycloneDX schema: {errors:?}");
        let errors = spdx23_validation_errors(&s.spdx2);
        assert!(errors.is_empty(), "{what}: SPDX 2.3 schema: {errors:?}");
    }
}

/// T011: the flag with nothing cached adds nothing (spec Edge Cases).
fn us2_the_opt_in_with_an_empty_cargo_home_adds_nothing(without: &Scan) {
    let with = scan(Source::Tree, Cache::Cold, &[FLAG]);
    assert_nothing_from_the_host(&with, "the flag, empty HOME");
    assert_same_documents(without, &with, "the flag against none, empty HOME");
}

fn spdx23_validation_errors(doc: &Value) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/schemas/spdx-2.3.json");
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    validator.iter_errors(doc).map(|e| format!("{}: {e}", e.instance_path())).collect()
}

// ---------------------------------------------------------------------------
// User Story 3: an image's crates are never described from the scanning host
// (FR-006).
// ---------------------------------------------------------------------------

/// T016: an image scanned with a warm `HOME` equals one scanned with an empty
/// `HOME`, with and without the flag; the image's own `/root/.cargo` is not
/// read either.
#[test]
fn us3_an_image_never_reads_the_host_cargo_home() {
    let empty = scan(Source::Image, Cache::Cold, &[]);
    assert_nothing_from_the_host(&empty, "image, empty HOME");
    for args in [&[][..], &[FLAG][..]] {
        for home in [Cache::InHome, Cache::InCargoHome] {
            let warm = scan(Source::Image, home, args);
            let what = format!("image, {home:?}, {args:?}");
            assert_nothing_from_the_host(&warm, &what);
            assert_same_documents(&empty, &warm, &what);
        }
    }
}
