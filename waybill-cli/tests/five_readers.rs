//! Spec 1694 (#1483 slice 3a): yocto, pants_go, golang, rpm_file and
//! ipk_file run through the `Cataloger` trait.
//!
//! Every expected file under `tests/fixtures/five_readers/` was written by
//! this test at the base commit, before any production change
//! (`WAYBILL_UPDATE_FIVE_READERS_BASELINE=1`).
//!
//! Every file of every tree is written here with `waybill-fixture-*` names.
//! Scans run offline with an empty `PATH`, so a host `go` cannot change a
//! document.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;
#[allow(unused_imports)]
use crate::corpus_harness_195;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, tar};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

const GO_SUM: &str = "example.invalid/waybill-fixture/lib v1.2.0 h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\nexample.invalid/waybill-fixture/lib v1.2.0/go.mod h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAB=\nexample.invalid/waybill-fixture/testlib v0.5.0 h1:BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB=\nexample.invalid/waybill-fixture/testlib v0.5.0/go.mod h1:BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBC=\n";

/// Tree (a): two Go modules; the first imports one dependency from
/// production code and one from a test only.
fn go_tree(root: &Path) {
    write(
        root,
        "app/go.mod",
        "module example.invalid/waybill-fixture/app\n\ngo 1.21\n\nrequire (\n\texample.invalid/waybill-fixture/lib v1.2.0\n\texample.invalid/waybill-fixture/testlib v0.5.0\n)\n",
    );
    write(root, "app/go.sum", GO_SUM);
    write(root, "app/main.go", "package main\n\nimport _ \"example.invalid/waybill-fixture/lib\"\n\nfunc main() {}\n");
    write(
        root,
        "app/main_test.go",
        "package main\n\nimport (\n\t\"testing\"\n\n\t_ \"example.invalid/waybill-fixture/testlib\"\n)\n\nfunc TestNothing(t *testing.T) {}\n",
    );
    write(root, "second/go.mod", "module example.invalid/waybill-fixture/second\n\ngo 1.21\n");
    write(root, "second/main.go", "package main\n\nfunc main() {}\n");
}

/// Tree (b): a Yocto layer with a recipe and an append for it.
fn yocto_tree(root: &Path) {
    let layer = "meta-waybill-fixture";
    write(
        root,
        &format!("{layer}/conf/layer.conf"),
        "BBPATH .= \":${LAYERDIR}\"\nBBFILE_COLLECTIONS += \"waybill-fixture\"\nBBFILE_PATTERN_waybill-fixture = \"^${LAYERDIR}/\"\n",
    );
    write(
        root,
        &format!("{layer}/recipes-x/waybill-fixture-recipe/waybill-fixture-recipe_1.2.3.bb"),
        "SUMMARY = \"waybill fixture recipe\"\nLICENSE = \"MIT\"\nHOMEPAGE = \"https://example.invalid/waybill-fixture-recipe\"\nSRC_URI = \"https://example.invalid/waybill-fixture-recipe-${PV}.tar.gz\"\nDEPENDS = \"waybill-fixture-dep\"\n",
    );
    write(
        root,
        &format!("{layer}/recipes-x/waybill-fixture-dep/waybill-fixture-dep_0.4.bb"),
        "SUMMARY = \"waybill fixture dependency\"\nLICENSE = \"Apache-2.0\"\n",
    );
    write(
        root,
        &format!("{layer}/recipes-x/waybill-fixture-recipe/waybill-fixture-recipe_%.bbappend"),
        "SRC_URI += \"file://waybill-fixture.patch\"\n",
    );
}

/// Tree (c): a Pants Go project with a toolchain pin and a third-party
/// module root the enrichment step annotates.
fn pants_go_tree(root: &Path) {
    write(root, "pants.toml", "[GLOBAL]\npants_version = \"2.20.0\"\n\n[golang]\nexpected_version = \"1.21\"\n");
    write(
        root,
        "3rdparty/go/go.mod",
        "module example.invalid/waybill-fixture/root\n\ngo 1.21\n\nrequire (\n\texample.invalid/waybill-fixture/lib v1.2.0\n\texample.invalid/waybill-fixture/testlib v0.5.0\n)\n",
    );
    write(root, "3rdparty/go/go.sum", GO_SUM);
    write(root, "3rdparty/go/BUILD", "go_mod(name=\"mod\")\n");
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

fn ar(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    for (name, data) in members {
        let mut h = [b' '; 60];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[16..28].copy_from_slice(b"0           ");
        h[28..48].copy_from_slice(b"0     0     0       ");
        h[48..58].copy_from_slice(format!("{:<10}", data.len()).as_bytes());
        h[58..60].copy_from_slice(b"`\n");
        out.extend_from_slice(&h);
        out.extend_from_slice(data);
        if data.len() % 2 == 1 {
            out.push(b'\n');
        }
    }
    out
}

/// A minimal `.ipk`: an `ar` of `debian-binary`, a control tar and an
/// empty data tar.
fn ipk_bytes() -> Vec<u8> {
    let control = "Package: waybill-fixture-ipk\nVersion: 1.0-r0\nDescription: waybill fixture\nSection: base\nPriority: optional\nMaintainer: nobody\nLicense: MIT\nArchitecture: all\n";
    let mut control_tar = Vec::new();
    {
        let mut builder = ::tar::Builder::new(&mut control_tar);
        let mut header = ::tar::Header::new_gnu();
        header.set_path("./control").unwrap();
        header.set_size(control.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(0);
        header.set_cksum();
        builder.append(&header, control.as_bytes()).unwrap();
        builder.finish().unwrap();
    }
    ar(&[
        ("debian-binary", b"2.0\n"),
        ("control.tar.gz", &gzip(&control_tar)),
        ("data.tar.gz", &gzip(&[0u8; 1024])),
    ])
}

/// A minimal `.rpm` with a fixed build date and host, so its bytes are
/// the same on every run.
fn rpm_bytes() -> Vec<u8> {
    let mut b = rpm::PackageBuilder::new("waybill-fixture-rpm", "2.3.4", "MIT", "noarch", "waybill fixture rpm");
    b.using_config(rpm::BuildConfig::default().source_date(1_600_000_000_u32))
        .release("1")
        .vendor("waybill-fixture")
        .packager("waybill-fixture")
        .build_host("waybill-fixture-host")
        .description("waybill fixture rpm")
        .requires(rpm::Dependency::any("waybill-fixture-needed"));
    let pkg = b.build().unwrap();
    let mut out = Vec::new();
    pkg.write(&mut out).unwrap();
    out
}

const OS_RELEASE: &str = "ID=fedora\nVERSION_ID=40\nNAME=\"Fedora Linux\"\n";

/// Tree (d): one `.rpm`, one `.ipk`, and distribution information.
fn package_files_tree(root: &Path) {
    write(root, "etc/os-release", OS_RELEASE);
    std::fs::create_dir_all(root.join("pkgs")).unwrap();
    std::fs::write(root.join("pkgs/waybill-fixture-rpm-2.3.4-1.noarch.rpm"), rpm_bytes()).unwrap();
    std::fs::write(root.join("pkgs/waybill-fixture-ipk_1.0-r0_all.ipk"), ipk_bytes()).unwrap();
}

/// Tree (e): tree (d) inside a tar, so the two readers run for the inner
/// scan (spec 1683).
fn package_files_in_a_tar_tree(root: &Path) {
    let members = vec![
        file("etc/os-release", OS_RELEASE.as_bytes()),
        file("pkgs/waybill-fixture-rpm-2.3.4-1.noarch.rpm", &rpm_bytes()),
        file("pkgs/waybill-fixture-ipk_1.0-r0_all.ipk", &ipk_bytes()),
    ];
    std::fs::write(root.join("waybill-fixture-inner.tar"), tar(&members)).unwrap();
}

/// Tree (f): none of the five ecosystems.
fn other_tree(root: &Path) {
    write(root, "requirements.txt", "waybill-fixture-pylib==1.2.3\n");
}

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    warnings: Vec<String>,
    /// The scan root as given and canonicalised, for masking.
    roots: [String; 2],
}

fn scan(root: &Path, extra: &[&str]) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    let o = cmd
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env_remove("GOFLAGS")
        .env_remove("GOPROXY")
        .env_remove("GOPATH")
        .env_remove("GOMODCACHE")
        .env_remove("GOWORK")
        // No `go` or any other host tool: what one would add must not
        // differ between machines.
        .env("PATH", out.path())
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--root-name", "waybill-fixture-root", "--root-version", "1"])
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .args(extra)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).to_string();
    assert!(o.status.success(), "scan failed: {stderr}");
    let read = |p: &PathBuf| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    let real = std::fs::canonicalize(root).unwrap();
    let rooted = |l: &str| {
        mask_archive_scratch(&l.replace(real.to_str().unwrap(), "<root>").replace(root.to_str().unwrap(), "<root>"))
    };
    let mut warnings: Vec<String> =
        stderr.lines().filter_map(|l| l.split_once(" WARN ").map(|(_, rest)| rooted(rest))).collect();
    warnings.sort();
    let roots = [real.to_str().unwrap().to_string(), root.to_str().unwrap().to_string()];
    Run { cdx: read(&files[0]), spdx: read(&files[1]), spdx3: read(&files[2]), warnings, roots }
}

/// Replaces the per-scan archive scratch directory (a random name under
/// the host's temp directory) with `<archives>`.
fn mask_archive_scratch(line: &str) -> String {
    const MARK: &str = "waybill-archives-";
    let Some(at) = line.find(MARK) else { return line.to_string() };
    let start = line[..at].rfind(char::is_whitespace).map_or(0, |i| i + 1);
    let end = line[at..].find('/').map_or(line.len(), |i| at + i);
    format!("{}<archives>{}", &line[..start], &line[end..])
}

/// A document without what differs between runs: serial, timestamps, the
/// tool block, and the scan root. The root is masked because one row
/// records an absolute path at the base commit (`waybill:bbappend-applied`,
/// `specs/1694-five-readers-on-trait/measurements/baseline.md`); a baseline
/// holding a temporary directory's name could never match.
fn stable(run: &Run, doc: &Value) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    text.replace(&run.roots[0], "<root>").replace(&run.roots[1], "<root>")
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/five_readers")
}

fn check(name: &str, actual: &str) {
    let path = fixtures().join(name);
    if std::env::var_os("WAYBILL_UPDATE_FIVE_READERS_BASELINE").is_some() {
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

fn case(name: &str, build: impl Fn(&Path), extra: &[&str]) -> Run {
    let (_dir, root) = tree(build);
    let run = scan(&root, extra);
    check(&format!("{name}.cdx.json"), &stable(&run, &run.cdx));
    check(&format!("{name}.spdx.json"), &stable(&run, &run.spdx));
    check(&format!("{name}.spdx3.json"), &stable(&run, &run.spdx3));
    check(&format!("{name}.warnings.txt"), &(run.warnings.join("\n") + "\n"));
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
    let mut v: Vec<String> =
        components(doc).iter().filter_map(|c| c["purl"].as_str()).map(str::to_string).collect();
    v.sort();
    v
}

fn the<'a>(doc: &'a Value, purl_prefix: &str) -> &'a Value {
    components(doc)
        .into_iter()
        .find(|c| c["purl"].as_str().is_some_and(|p| p.starts_with(purl_prefix)))
        .unwrap_or_else(|| panic!("no component {purl_prefix}: {:?}", purls(doc)))
}

/// The fixture `.rpm` is the same bytes on every build, so a document that
/// hashes it (the archive of tree (e)) is stable.
#[test]
fn the_fixture_packages_are_reproducible() {
    assert_eq!(rpm_bytes(), rpm_bytes());
    assert_eq!(ipk_bytes(), ipk_bytes());
}

#[test]
fn a_go_tree_is_unchanged() {
    let run = case("go", go_tree, &[]);
    let cdx = &run.cdx;
    // Control (FR-003): the Go reader contributed, and the rows and scopes
    // its signals feed are present.
    the(cdx, "pkg:golang/example.invalid/waybill-fixture/lib@v1.2.0");
    let test_only = the(cdx, "pkg:golang/example.invalid/waybill-fixture/testlib@v0.5.0");
    assert_eq!(test_only["scope"], "excluded", "a test-only import is not in the artifact: {test_only}");
    assert!(prop(&cdx["metadata"], "waybill:graph-completeness").is_some());
    assert!(
        purls(cdx).iter().any(|p| p.starts_with("pkg:golang/example.invalid/waybill-fixture/second")),
        "the second module is absent: {:?}",
        purls(cdx)
    );
}

#[test]
fn a_yocto_layer_is_unchanged() {
    let run = case("yocto", yocto_tree, &[]);
    let recipe = the(&run.cdx, "pkg:generic/waybill-fixture-recipe@1.2.3");
    assert!(recipe["purl"].as_str().unwrap().contains("openembedded=true"), "{recipe}");
    // The append the walk collected reached the reader.
    assert!(prop(recipe, "waybill:bbappend-applied").is_some_and(|v| v.contains("waybill-fixture-recipe_%.bbappend")), "{recipe}");
    the(&run.cdx, "pkg:generic/waybill-fixture-dep@0.4");
}

#[test]
fn a_pants_go_project_is_unchanged() {
    let run = case("pants-go", pants_go_tree, &[]);
    // The toolchain pin is the reader's own entry.
    the(&run.cdx, "pkg:generic/go@1.21");
    // The enrichment step, a later phase, annotates the Go components
    // from the BUILD paths the walk collected.
    let lib = the(&run.cdx, "pkg:golang/example.invalid/waybill-fixture/lib@v1.2.0");
    assert!(
        lib["properties"].as_array().unwrap().iter().any(|p| p["name"].as_str().is_some_and(|n| n.starts_with("waybill:pants-"))),
        "the enrichment step left no annotation: {lib}"
    );
}

#[test]
fn a_tree_of_package_files_is_unchanged() {
    let run = case("package-files", package_files_tree, &[]);
    let rpm = the(&run.cdx, "pkg:rpm/");
    let purl = rpm["purl"].as_str().unwrap();
    assert!(purl.contains("waybill-fixture-rpm@2.3.4-1"), "{purl}");
    // The distribution version comes from the scanned tree's os-release.
    assert!(purl.contains("distro=fedora-40"), "{purl}");
    the(&run.cdx, "pkg:opkg/waybill-fixture-ipk@1.0-r0");
}

/// FR-004: the size cap and the distribution override reach the reader.
#[test]
fn the_rpm_settings_are_unchanged() {
    let capped = case("package-files-capped", package_files_tree, &["--max-rpm-bytes", "64"]);
    assert!(
        !purls(&capped.cdx).iter().any(|p| p.starts_with("pkg:rpm/")),
        "an .rpm over the cap was read: {:?}",
        purls(&capped.cdx)
    );
    the(&capped.cdx, "pkg:opkg/waybill-fixture-ipk@1.0-r0");

    let overridden = case("package-files-distro", package_files_tree, &["--rpm-distro", "waybillfixture"]);
    let purl = the(&overridden.cdx, "pkg:rpm/")["purl"].as_str().unwrap().to_string();
    assert!(purl.starts_with("pkg:rpm/waybillfixture/"), "{purl}");
}

/// The two readers run for a scan inside an archive, with the outer
/// scan's settings.
#[test]
fn package_files_inside_an_archive_are_unchanged() {
    let run = case("package-files-in-tar", package_files_in_a_tar_tree, &[]);
    // The inner scan reads the archive's own os-release.
    assert!(the(&run.cdx, "pkg:rpm/")["purl"].as_str().unwrap().contains("distro=fedora-40"));
    the(&run.cdx, "pkg:opkg/waybill-fixture-ipk@1.0-r0");
    let capped = case("package-files-in-tar-capped", package_files_in_a_tar_tree, &["--max-rpm-bytes", "64"]);
    assert!(!purls(&capped.cdx).iter().any(|p| p.starts_with("pkg:rpm/")), "{:?}", purls(&capped.cdx));
}

/// A tree with none of the five ecosystems carries nothing from them.
#[test]
fn a_tree_with_none_of_the_five_is_unchanged() {
    let run = case("other", other_tree, &[]);
    for p in purls(&run.cdx) {
        assert!(
            !["pkg:golang/", "pkg:rpm/", "pkg:opkg/"].iter().any(|t| p.starts_with(t)) && !p.contains("openembedded"),
            "{p}"
        );
    }
}

/// SC-005.
#[test]
fn three_scans_of_each_tree_are_identical() {
    type Builder = fn(&Path);
    let builders: [(&str, Builder); 4] =
        [("go", go_tree), ("yocto", yocto_tree), ("pants-go", pants_go_tree), ("package-files", package_files_tree)];
    for (name, build) in builders {
        let (_dir, root) = tree(build);
        let first = scan(&root, &[]);
        for _ in 0..2 {
            let next = scan(&root, &[]);
            assert_eq!(stable(&first, &first.cdx), stable(&next, &next.cdx), "{name}");
            assert_eq!(stable(&first, &first.spdx), stable(&next, &next.spdx), "{name}");
            assert_eq!(stable(&first, &first.spdx3), stable(&next, &next.spdx3), "{name}");
            assert_eq!(first.warnings, next.warnings, "{name}");
        }
    }
}

/// `repo report` counts the entries each reader emitted during the walk.
/// rpm_file and ipk_file produce theirs there, and the counts must survive
/// their move onto the interface (plan research R1).
#[test]
fn the_census_counts_walk_time_entries() {
    let (_dir, root) = tree(package_files_tree);
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let report = out.path().join("report.json");
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("PATH", out.path())
        .args(["repo", "report", "--offline", "--path"])
        .arg(&root)
        .arg("--output")
        .arg(&report)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let doc: Value = serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    let census = serde_json::json!({ "readers": doc["readers"], "directories": doc["directories"] });
    check("package-files.census.json", &(serde_json::to_string_pretty(&census).unwrap() + "\n"));
    // Control: both readers matched their file, and the directory holding
    // them counts the two components.
    let matched = |id: &str| doc["readers"].as_array().unwrap().iter().find(|r| r["reader_id"] == id).map(|r| r["files_matched"].clone());
    assert_eq!(matched("rpm_file"), Some(serde_json::json!(1)));
    assert_eq!(matched("ipk_file"), Some(serde_json::json!(1)));
    let pkgs = doc["directories"].as_array().unwrap().iter().find(|d| d["path"] == "pkgs").unwrap();
    assert_eq!(pkgs["components_emitted"], 2, "{pkgs}");
}
