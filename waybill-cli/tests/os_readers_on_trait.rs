//! Spec 1696 (#1483 slice 3b): the OS-package readers, maven and go_binary
//! run through the `Cataloger` trait, and path claims travel between
//! catalogers.
//!
//! Every expected file under `tests/fixtures/os_readers_on_trait/` was
//! written by this test at the base commit, before any production change
//! (`WAYBILL_UPDATE_OS_READERS_BASELINE=1`), except the `*-after` files of
//! the unreadable-database trees, which hold the documents this change
//! predicted (`specs/1696-os-readers-claimed-paths/measurements/predictions.md`).
//!
//! Trees are written here with `waybill-fixture-*` names. Two inputs cannot
//! be written as text and come from the fixture cache: a sqlite rpm
//! database and a compiled Go binary. Their documents hold real package
//! names, so those baselines are saved as digests, not documents.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, gzip, tar, zip};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;
use sha2::{Digest, Sha256};

const C255: &str = "waybill:cataloger-failures";

fn write(root: &Path, rel: &str, body: &str) {
    put(root, rel, body.as_bytes());
}

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn executable(root: &Path, rel: &str, bytes: &[u8]) {
    use std::os::unix::fs::PermissionsExt;
    put(root, rel, bytes);
    let p = root.join(rel);
    let mut perms = std::fs::metadata(&p).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&p, perms).unwrap();
}

/// An ELF whose bytes depend on `tag`, so two fixture binaries are never
/// one file by content.
fn elf(tag: &str) -> Vec<u8> {
    common::installed_lib::elf_shared_lib(tag.as_bytes())
}

/// A Go binary whose build information is in the pre-1.18 format the
/// reader does not read: it reports a diagnostic entry for it, unless a
/// package owns the file.
fn legacy_go_binary(tag: &str) -> Vec<u8> {
    let mut v = vec![0u8; 4096];
    v[..4].copy_from_slice(b"\x7fELF");
    v[16..16 + tag.len()].copy_from_slice(tag.as_bytes());
    v.extend_from_slice(b"\xff Go buildinf:");
    v.push(8);
    v.push(0);
    v.extend_from_slice(&[0u8; 30]);
    v
}

/// A jar the maven reader identifies from its embedded `pom.properties`.
fn jar(artifact: &str) -> Vec<u8> {
    let props = format!("groupId=invalid.example.waybill\nartifactId={artifact}\nversion=1.0.0\n");
    zip(&[(&format!("META-INF/maven/invalid.example.waybill/{artifact}/pom.properties"), props.as_bytes())])
}

fn fixture(rel: &str) -> PathBuf {
    PathBuf::from(env!("WAYBILL_FIXTURES_DIR")).join(rel)
}

/// A compiled Go binary with readable build information (fixture cache).
fn real_go_binary() -> Vec<u8> {
    std::fs::read(fixture("go/binaries/hello-linux-amd64")).unwrap()
}

const DEBIAN: &str = "ID=debian\nVERSION_ID=12\nNAME=\"Debian GNU/Linux\"\n";
const ALPINE: &str = "ID=alpine\nVERSION_ID=3.20.0\nNAME=\"Alpine Linux\"\n";
const ARCH: &str = "ID=arch\nNAME=\"Arch Linux\"\n";
const FEDORA: &str = "ID=rocky\nVERSION_ID=9.3\nNAME=\"Rocky Linux\"\n";

const DPKG_STATUS: &str = "Package: waybill-fixture-deb\nStatus: install ok installed\nVersion: 1.2.3-1\nArchitecture: amd64\nMaintainer: Waybill Fixture <fixture@example.invalid>\nDepends: waybill-fixture-deb-dep (>= 0.5)\nDescription: waybill fixture\n\nPackage: waybill-fixture-deb-dep\nStatus: install ok installed\nVersion: 0.5-2\nArchitecture: amd64\nMaintainer: Waybill Fixture <fixture@example.invalid>\nDescription: waybill fixture dependency\n";

/// A dpkg database whose first package owns `owned` (paths relative to
/// the root).
fn dpkg_db(root: &Path, owned: &[&str]) {
    write(root, "etc/os-release", DEBIAN);
    write(root, "var/lib/dpkg/status", DPKG_STATUS);
    let list: String = owned.iter().map(|p| format!("/{p}\n")).collect();
    write(root, "var/lib/dpkg/info/waybill-fixture-deb.list", &list);
}

const OWNED_TOOL: &str = "usr/bin/waybill-fixture-tool";
const FREE_TOOL: &str = "opt/waybill-fixture-free/waybill-fixture-free-tool";

/// Tree: a dpkg database, one binary it owns and one it does not.
fn dpkg_tree(root: &Path) {
    dpkg_db(root, &[OWNED_TOOL]);
    executable(root, OWNED_TOOL, &elf(OWNED_TOOL));
    executable(root, FREE_TOOL, &elf(FREE_TOOL));
}

fn apk_db(root: &Path) {
    write(
        root,
        "lib/apk/db/installed",
        "C:Q1waybillfixtureAAAAAAAAAAAAAAAA=\nP:waybill-fixture-apk\nV:1.2.3-r0\nA:x86_64\nT:waybill fixture\nL:MIT\nD:waybill-fixture-apk-dep\nF:usr/bin\nR:waybill-fixture-apk-tool\n\nC:Q1waybillfixtureBBBBBBBBBBBBBBBB=\nP:waybill-fixture-apk-dep\nV:0.5-r1\nA:x86_64\nT:waybill fixture dependency\nL:MIT\n\n",
    );
}

fn apk_tree(root: &Path) {
    write(root, "etc/os-release", ALPINE);
    apk_db(root);
    executable(root, "usr/bin/waybill-fixture-apk-tool", &elf("usr/bin/waybill-fixture-apk-tool"));
    executable(root, FREE_TOOL, &elf(FREE_TOOL));
}

fn alpm_tree(root: &Path) {
    write(root, "etc/os-release", ARCH);
    write(
        root,
        "var/lib/pacman/local/waybill-fixture-alpm-1.2.3-1/desc",
        "%NAME%\nwaybill-fixture-alpm\n\n%VERSION%\n1.2.3-1\n\n%ARCH%\nx86_64\n\n%DEPENDS%\nwaybill-fixture-alpm-dep\n",
    );
    write(
        root,
        "var/lib/pacman/local/waybill-fixture-alpm-1.2.3-1/files",
        "%FILES%\nusr/\nusr/bin/\nusr/bin/waybill-fixture-alpm-tool\n",
    );
    write(
        root,
        "var/lib/pacman/local/waybill-fixture-alpm-dep-0.5-2/desc",
        "%NAME%\nwaybill-fixture-alpm-dep\n\n%VERSION%\n0.5-2\n\n%ARCH%\nx86_64\n",
    );
    executable(root, "usr/bin/waybill-fixture-alpm-tool", &elf("usr/bin/waybill-fixture-alpm-tool"));
    executable(root, FREE_TOOL, &elf(FREE_TOOL));
}

fn brew_tree(root: &Path) {
    write(
        root,
        "opt/homebrew/Cellar/waybill-fixture-formula/1.2.3/INSTALL_RECEIPT.json",
        r#"{"source": {"tap": "homebrew/core"}, "runtime_dependencies": [{"full_name": "waybill-fixture-formula-dep", "version": "0.5.0"}]}"#,
    );
    write(
        root,
        "opt/homebrew/Cellar/waybill-fixture-formula-dep/0.5.0/INSTALL_RECEIPT.json",
        r#"{"source": {"tap": "homebrew/core"}, "runtime_dependencies": []}"#,
    );
    executable(root, "opt/homebrew/Cellar/waybill-fixture-formula/1.2.3/bin/waybill-fixture-brew-tool", &elf("opt/homebrew/Cellar/waybill-fixture-formula/1.2.3/bin/waybill-fixture-brew-tool"));
}

fn opkg_tree(root: &Path) {
    write(
        root,
        "var/lib/opkg/status",
        "Package: waybill-fixture-opkg\nVersion: 1.2.3\nArchitecture: waybill-fixture-arch\nMaintainer: Waybill Fixture <fixture@example.invalid>\nLicense: MIT\nDepends: waybill-fixture-opkg-dep (>= 0.5)\nDescription: waybill fixture\nStatus: install user installed\nInstalled-Time: 1700000000\n\nPackage: waybill-fixture-opkg-dep\nVersion: 0.5\nArchitecture: waybill-fixture-arch\nLicense: MIT\nDescription: waybill fixture dependency\nStatus: install user installed\nInstalled-Time: 1700000000\n",
    );
    write(root, "usr/lib/opkg/info/waybill-fixture-opkg.list", "/usr/bin/waybill-fixture-opkg-tool\n");
    executable(root, "usr/bin/waybill-fixture-opkg-tool", &elf("usr/bin/waybill-fixture-opkg-tool"));
    executable(root, FREE_TOOL, &elf(FREE_TOOL));
}

/// A real sqlite rpm database (fixture cache). Its packages are not
/// fixture names, so this tree's baseline is a digest.
fn rpm_tree(root: &Path) {
    write(root, "etc/os-release", FEDORA);
    put(root, "var/lib/rpm/rpmdb.sqlite", &std::fs::read(fixture("rpm/rocky-image/var/lib/rpm/rpmdb.sqlite")).unwrap());
    executable(root, FREE_TOOL, &elf(FREE_TOOL));
}

/// Two OS package databases in one tree.
fn two_databases_tree(root: &Path) {
    dpkg_tree(root);
    apk_db(root);
    executable(root, "usr/bin/waybill-fixture-apk-tool", &elf("usr/bin/waybill-fixture-apk-tool"));
}

const OWNED_JAR: &str = "usr/share/java/waybill-fixture-owned.jar";
const FREE_JAR: &str = "opt/waybill-fixture-app/waybill-fixture-free.jar";

fn jars(root: &Path) {
    put(root, OWNED_JAR, &jar("waybill-fixture-owned"));
    put(root, FREE_JAR, &jar("waybill-fixture-free"));
}

/// Two jars, one owned by a dpkg package.
fn maven_owned_tree(root: &Path) {
    dpkg_db(root, &[OWNED_JAR]);
    jars(root);
}

/// The same two jars with no package database.
fn maven_unowned_tree(root: &Path) {
    jars(root);
}

const OWNED_GO: &str = "usr/bin/waybill-fixture-go";
const FREE_GO: &str = "opt/waybill-fixture-app/waybill-fixture-free-go";

fn go_binaries(root: &Path) {
    executable(root, OWNED_GO, &legacy_go_binary(OWNED_GO));
    executable(root, FREE_GO, &legacy_go_binary(FREE_GO));
}

/// A real Go binary, owned by a dpkg package: its modules are reported
/// whoever owns the file.
fn real_go_binary_tree(root: &Path) {
    dpkg_db(root, &[OWNED_GO]);
    executable(root, OWNED_GO, &real_go_binary());
}

fn go_owned_tree(root: &Path) {
    dpkg_db(root, &[OWNED_GO]);
    go_binaries(root);
}

fn go_unowned_tree(root: &Path) {
    go_binaries(root);
}

/// A hard link to an owned binary and to an owned jar.
fn hard_link_tree(root: &Path) {
    dpkg_db(root, &[OWNED_TOOL, OWNED_JAR]);
    executable(root, OWNED_TOOL, &elf(OWNED_TOOL));
    put(root, OWNED_JAR, &jar("waybill-fixture-owned"));
    std::fs::create_dir_all(root.join("opt/waybill-fixture-links")).unwrap();
    std::fs::hard_link(root.join(OWNED_TOOL), root.join("opt/waybill-fixture-links/waybill-fixture-tool-link")).unwrap();
    std::fs::hard_link(root.join(OWNED_JAR), root.join("opt/waybill-fixture-links/waybill-fixture-link.jar")).unwrap();
}

/// A gzip tar that holds a dpkg database, the binary it owns and one it
/// does not (spec 1683: the inner scan's claims are merged).
fn database_in_a_tar_tree(root: &Path) {
    let members = vec![
        file("etc/os-release", DEBIAN.as_bytes()),
        file("var/lib/dpkg/status", DPKG_STATUS.as_bytes()),
        file("var/lib/dpkg/info/waybill-fixture-deb.list", format!("/{OWNED_TOOL}\n/{OWNED_JAR}\n").as_bytes()),
        file(OWNED_TOOL, &elf(OWNED_TOOL)),
        file(OWNED_JAR, &jar("waybill-fixture-owned")),
        file(FREE_JAR, &jar("waybill-fixture-free")),
    ];
    put(root, "waybill-fixture-inner.tar.gz", &gzip(&tar(&members)));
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

fn gnu_tar(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut builder = ::tar::Builder::new(&mut out);
        for (path, bytes) in entries {
            let mut header = ::tar::Header::new_gnu();
            header.set_path(path).unwrap();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o644);
            header.set_mtime(0);
            header.set_cksum();
            builder.append(&header, *bytes).unwrap();
        }
        builder.finish().unwrap();
    }
    out
}

const IPK_JAR: &str = "usr/share/java/waybill-fixture-ipk-owned.jar";

/// An `.ipk` whose payload installs a jar that is also on disk, beside a
/// jar nothing owns.
fn ipk_claims_tree(root: &Path) {
    let control = "Package: waybill-fixture-ipk\nVersion: 1.0-r0\nDescription: waybill fixture\nSection: base\nPriority: optional\nMaintainer: nobody\nLicense: MIT\nArchitecture: all\n";
    let owned = jar("waybill-fixture-ipk-owned");
    let ipk = ar(&[
        ("debian-binary", b"2.0\n"),
        ("control.tar.gz", &gzip(&gnu_tar(&[("./control", control.as_bytes())]))),
        ("data.tar.gz", &gzip(&gnu_tar(&[(&format!("./{IPK_JAR}"), &owned)]))),
    ]);
    put(root, "pkgs/waybill-fixture-ipk_1.0-r0_all.ipk", &ipk);
    put(root, IPK_JAR, &owned);
    put(root, FREE_JAR, &jar("waybill-fixture-free"));
}

/// An installed Python package whose `RECORD` lists a Go binary, beside a
/// Go binary nothing owns.
fn wheel_owner_tree(root: &Path) {
    let site = "usr/lib/python3.12/site-packages";
    write(
        root,
        &format!("{site}/waybill_fixture_whl-1.0.0.dist-info/METADATA"),
        "Metadata-Version: 2.1\nName: waybill-fixture-whl\nVersion: 1.0.0\n",
    );
    write(
        root,
        &format!("{site}/waybill_fixture_whl-1.0.0.dist-info/RECORD"),
        "waybill_fixture_whl-1.0.0.dist-info/METADATA,,\nwaybill_fixture_whl/bin/waybill-fixture-whl-go,,\n",
    );
    executable(root, &format!("{site}/waybill_fixture_whl/bin/waybill-fixture-whl-go"), &legacy_go_binary("whl"));
    executable(root, FREE_GO, &legacy_go_binary(FREE_GO));
}

/// A dpkg status file that is there and is not text.
fn unreadable_dpkg(root: &Path) {
    write(root, "etc/os-release", DEBIAN);
    put(root, "var/lib/dpkg/status", b"Package: waybill-fixture-deb\nVersion: \xff\xfe\xfd\n");
}

/// An unreadable dpkg database with a jar and a Go binary in the tree.
fn unreadable_dpkg_tree(root: &Path) {
    unreadable_dpkg(root);
    put(root, FREE_JAR, &jar("waybill-fixture-free"));
    executable(root, FREE_GO, &legacy_go_binary(FREE_GO));
}

/// An unreadable dpkg database and nothing else.
fn unreadable_dpkg_alone_tree(root: &Path) {
    unreadable_dpkg(root);
}

/// An unreadable apk database.
fn unreadable_apk_tree(root: &Path) {
    write(root, "etc/os-release", ALPINE);
    put(root, "lib/apk/db/installed", b"P:waybill-fixture-apk\nV:\xff\xfe\n");
}

/// One project in a subdirectory, and an unreadable dpkg database: the
/// root is inferred, so spec 1695 applies.
fn unreadable_dpkg_with_project_tree(root: &Path) {
    unreadable_dpkg(root);
    write(root, "app/go.mod", "module example.invalid/waybill-fixture/app\n\ngo 1.21\n");
    write(root, "app/main.go", "package main\n\nfunc main() {}\n");
}

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    warnings: Vec<String>,
    roots: [String; 2],
}

/// `named`: whether the scan is told its root. Without a name the root is
/// inferred.
fn scan(root: &Path, named: bool, extra: &[&str]) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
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
        .env_remove("GOFLAGS")
        .env_remove("GOPROXY")
        .env_remove("GOPATH")
        .env_remove("GOMODCACHE")
        .env_remove("GOWORK")
        // No host tool: what one would add must not differ between machines.
        .env("PATH", out.path())
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .arg("--no-deep-hash");
    if named {
        cmd.args(["--root-name", "waybill-fixture-root", "--root-version", "1"]);
    }
    let o = cmd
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
    // Spec 1696 FR-014: the same warnings; the order of different readers'
    // lines is not part of the baseline.
    warnings.sort();
    let roots = [real.to_str().unwrap().to_string(), root.to_str().unwrap().to_string()];
    Run { cdx: read(&files[0]), spdx: read(&files[1]), spdx3: read(&files[2]), warnings, roots }
}

fn mask_archive_scratch(line: &str) -> String {
    const MARK: &str = "waybill-archives-";
    let Some(at) = line.find(MARK) else { return line.to_string() };
    let start = line[..at].rfind(char::is_whitespace).map_or(0, |i| i + 1);
    let end = line[at..].find('/').map_or(line.len(), |i| at + i);
    format!("{}<archives>{}", &line[..start], &line[end..])
}

fn stable(run: &Run, doc: &Value) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    mask_archive_scratch_all(&text.replace(&run.roots[0], "<root>").replace(&run.roots[1], "<root>"))
}

fn mask_archive_scratch_all(text: &str) -> String {
    text.lines().map(mask_archive_scratch).collect::<Vec<_>>().join("\n") + "\n"
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/os_readers_on_trait")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_OS_READERS_BASELINE").is_some()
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

fn documents(run: &Run) -> [String; 4] {
    [stable(run, &run.cdx), stable(run, &run.spdx), stable(run, &run.spdx3), run.warnings.join("\n") + "\n"]
}

/// Scans the tree three times, requires the three results identical and
/// the three formats to hold the same packages, and compares with the
/// saved baseline: documents when `as_digest` is false, their SHA-256
/// otherwise (trees whose documents hold real package names).
fn case_with(name: &str, build: impl Fn(&Path), named: bool, extra: &[&str], as_digest: bool) -> Run {
    let (_dir, root) = tree(build);
    let run = scan(&root, named, extra);
    let docs = documents(&run);
    for _ in 0..2 {
        let again = scan(&root, named, extra);
        assert_eq!(docs, documents(&again), "{name}: two scans of one tree differ");
    }
    assert_same_packages(name, &run);
    let suffixes = ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt"];
    if as_digest {
        let lines: String = suffixes
            .iter()
            .zip(&docs)
            .map(|(s, d)| format!("{s} {}\n", hex(&Sha256::digest(d.as_bytes()))))
            .collect();
        check(&format!("{name}.sha256"), &lines);
    } else {
        for (s, d) in suffixes.iter().zip(&docs) {
            check(&format!("{name}.{s}"), d);
        }
    }
    run
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn case(name: &str, build: impl Fn(&Path)) -> Run {
    case_with(name, build, true, &[], false)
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

/// The three formats hold the same packages. The root is in
/// `metadata.component` in CycloneDX and among the packages in SPDX.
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

/// The component with this exact name that is a package-less file
/// (`pkg:generic/<name>?file-sha256=…`): what the binary tier reports for
/// a file no package owns.
fn unowned_file(doc: &Value, name: &str) -> bool {
    purls(doc).iter().any(|p| p.starts_with(&format!("pkg:generic/{name}?file-sha256=")))
}

/// The diagnostic entry the Go binary reader reports for a binary whose
/// build information it cannot read.
fn go_diagnostic(doc: &Value, name: &str) -> bool {
    components(doc).iter().any(|c| c["name"] == name && prop(c, "waybill:buildinfo-status").is_some())
}

/// `waybill:co-owned-by` of the maven component for `artifact`.
fn co_owner(doc: &Value, artifact: &str) -> Option<String> {
    let prefix = format!("pkg:maven/invalid.example.waybill/{artifact}@");
    let c = components(doc).into_iter().find(|c| c["purl"].as_str().is_some_and(|p| p.starts_with(&prefix)))?;
    prop(c, "waybill:co-owned-by").map(str::to_string)
}

fn has(doc: &Value, purl_prefix: &str) -> bool {
    purls(doc).iter().any(|p| p.starts_with(purl_prefix))
}

fn names(doc: &Value) -> Vec<String> {
    let mut v: Vec<String> = components(doc).iter().filter_map(|c| c["name"].as_str()).map(str::to_string).collect();
    v.sort();
    v
}

/// The C255 records of a CycloneDX document, parsed; empty when absent.
fn failures(cdx: &Value) -> Vec<Value> {
    prop(&cdx["metadata"], C255).map(|v| serde_json::from_str::<Vec<Value>>(v).unwrap()).unwrap_or_default()
}

// ---------------------------------------------------------------------
// User Story 1: an installed-system scan gives the document it gave.
// ---------------------------------------------------------------------

#[test]
fn a_dpkg_tree_is_unchanged() {
    let run = case("dpkg", dpkg_tree);
    assert!(has(&run.cdx, "pkg:deb/debian/waybill-fixture-deb@1.2.3-1"), "{:?}", purls(&run.cdx));
    assert!(has(&run.cdx, "pkg:deb/debian/waybill-fixture-deb-dep@0.5-2"));
    // Control: the claim did something. The binary tier reports the
    // unowned binary as a package-less file and not the owned one.
    assert!(!unowned_file(&run.cdx, "waybill-fixture-tool"), "{:?}", purls(&run.cdx));
    assert!(unowned_file(&run.cdx, "waybill-fixture-free-tool"), "{:?}", purls(&run.cdx));
    assert!(failures(&run.cdx).is_empty());
}

#[test]
fn an_apk_tree_is_unchanged() {
    let run = case("apk", apk_tree);
    assert!(has(&run.cdx, "pkg:apk/alpine/waybill-fixture-apk@1.2.3-r0"), "{:?}", purls(&run.cdx));
    assert!(!unowned_file(&run.cdx, "waybill-fixture-apk-tool"), "{:?}", purls(&run.cdx));
    assert!(unowned_file(&run.cdx, "waybill-fixture-free-tool"), "{:?}", purls(&run.cdx));
}

#[test]
fn a_pacman_tree_is_unchanged() {
    let run = case("alpm", alpm_tree);
    assert!(has(&run.cdx, "pkg:alpm/arch/waybill-fixture-alpm@1.2.3-1"), "{:?}", purls(&run.cdx));
    assert!(!unowned_file(&run.cdx, "waybill-fixture-alpm-tool"), "{:?}", purls(&run.cdx));
    assert!(unowned_file(&run.cdx, "waybill-fixture-free-tool"), "{:?}", purls(&run.cdx));
}

#[test]
fn a_homebrew_tree_is_unchanged() {
    let run = case("brew", brew_tree);
    assert!(has(&run.cdx, "pkg:brew/waybill-fixture-formula@1.2.3"), "{:?}", purls(&run.cdx));
    // Homebrew claims nothing: the binary in the Cellar is still reported.
    assert!(unowned_file(&run.cdx, "waybill-fixture-brew-tool"), "{:?}", purls(&run.cdx));
}

#[test]
fn an_opkg_tree_is_unchanged() {
    let run = case("opkg", opkg_tree);
    assert!(has(&run.cdx, "pkg:opkg/waybill-fixture-opkg@1.2.3"), "{:?}", purls(&run.cdx));
    assert!(!unowned_file(&run.cdx, "waybill-fixture-opkg-tool"), "{:?}", purls(&run.cdx));
    assert!(unowned_file(&run.cdx, "waybill-fixture-free-tool"), "{:?}", purls(&run.cdx));
}

#[test]
fn an_rpm_database_tree_is_unchanged() {
    let run = case_with("rpm", rpm_tree, true, &[], true);
    let rpms = purls(&run.cdx).iter().filter(|p| p.starts_with("pkg:rpm/rocky/")).count();
    assert!(rpms > 5, "the rpm database reader contributed {rpms} packages");
    assert!(failures(&run.cdx).is_empty());
}

#[test]
fn a_tree_with_two_databases_is_unchanged() {
    let run = case("two-databases", two_databases_tree);
    assert!(has(&run.cdx, "pkg:deb/debian/waybill-fixture-deb@"));
    // The apk namespace comes from the same os-release ID.
    assert!(has(&run.cdx, "pkg:apk/debian/waybill-fixture-apk@"), "{:?}", purls(&run.cdx));
    for owned in ["waybill-fixture-tool", "waybill-fixture-apk-tool"] {
        assert!(!unowned_file(&run.cdx, owned), "{owned}: {:?}", purls(&run.cdx));
    }
    assert!(unowned_file(&run.cdx, "waybill-fixture-free-tool"));
}

// ---------------------------------------------------------------------
// User Story 2: maven and go_binary read the claimed paths as before.
//
// Measured at the base commit (measurements/claim-sets.md): a claimed jar
// is still reported, tagged `waybill:co-owned-by`, and is exempt from the
// fat-jar and executable-jar rules; a claimed Go binary is still read, and
// only the diagnostic entry for unreadable build information is withheld.
// ---------------------------------------------------------------------

#[test]
fn an_owned_jar_is_tagged_and_an_unowned_one_is_not() {
    let owned = case("maven-owned", maven_owned_tree);
    assert!(co_owner(&owned.cdx, "waybill-fixture-owned").is_some(), "{:?}", purls(&owned.cdx));
    assert_eq!(co_owner(&owned.cdx, "waybill-fixture-free"), None);
    assert!(!unowned_file(&owned.cdx, "waybill-fixture-owned.jar"));
    assert!(unowned_file(&owned.cdx, "waybill-fixture-free.jar"));
    // Without the database the same jar carries no tag: the claim is what
    // put it there.
    let unowned = case("maven-unowned", maven_unowned_tree);
    assert!(has(&unowned.cdx, "pkg:maven/invalid.example.waybill/waybill-fixture-owned@1.0.0"));
    assert_eq!(co_owner(&unowned.cdx, "waybill-fixture-owned"), None);
}

#[test]
fn an_owned_go_binary_gets_no_diagnostic_and_an_unowned_one_does() {
    let owned = case("go-binary-owned", go_owned_tree);
    assert!(!go_diagnostic(&owned.cdx, "waybill-fixture-go"), "{:?}", names(&owned.cdx));
    assert!(go_diagnostic(&owned.cdx, "waybill-fixture-free-go"), "{:?}", names(&owned.cdx));
    let unowned = case("go-binary-unowned", go_unowned_tree);
    assert!(go_diagnostic(&unowned.cdx, "waybill-fixture-go"), "{:?}", names(&unowned.cdx));
    assert!(go_diagnostic(&unowned.cdx, "waybill-fixture-free-go"));
}

/// A Go binary with readable build information: its main module and
/// dependencies are reported. The document holds real module names, so
/// the baseline is a digest.
#[test]
fn a_real_go_binary_is_unchanged() {
    let run = case_with("go-binary-real", real_go_binary_tree, true, &[], true);
    assert!(has(&run.cdx, "pkg:golang/"), "{:?}", purls(&run.cdx));
}

#[test]
fn a_hard_link_to_an_owned_file_is_unchanged() {
    let run = case("hard-link", hard_link_tree);
    // The links are owned by file identity, not by path.
    assert!(!unowned_file(&run.cdx, "waybill-fixture-tool-link"), "{:?}", purls(&run.cdx));
    assert!(!unowned_file(&run.cdx, "waybill-fixture-link.jar"), "{:?}", purls(&run.cdx));
    assert!(co_owner(&run.cdx, "waybill-fixture-owned").is_some());
}

#[test]
fn a_database_inside_an_archive_is_unchanged() {
    let run = case("database-in-tar", database_in_a_tar_tree);
    assert!(has(&run.cdx, "pkg:deb/debian/waybill-fixture-deb@"), "{:?}", purls(&run.cdx));
    // The inner scan's readers saw the inner database's claims.
    assert!(co_owner(&run.cdx, "waybill-fixture-owned").is_some());
    assert_eq!(co_owner(&run.cdx, "waybill-fixture-free"), None);
}

#[test]
fn a_jar_an_ipk_installs_is_unchanged() {
    let run = case("ipk-claims", ipk_claims_tree);
    assert!(has(&run.cdx, "pkg:opkg/waybill-fixture-ipk@1.0-r0"), "{:?}", purls(&run.cdx));
    assert!(co_owner(&run.cdx, "waybill-fixture-ipk-owned").is_some(), "{:?}", purls(&run.cdx));
    assert_eq!(co_owner(&run.cdx, "waybill-fixture-free"), None);
}

#[test]
fn a_go_binary_a_wheel_owns_is_unchanged() {
    let run = case("wheel-owner", wheel_owner_tree);
    assert!(has(&run.cdx, "pkg:pypi/waybill-fixture-whl@1.0.0"), "{:?}", purls(&run.cdx));
    assert!(!go_diagnostic(&run.cdx, "waybill-fixture-whl-go"), "{:?}", names(&run.cdx));
    assert!(go_diagnostic(&run.cdx, "waybill-fixture-free-go"), "{:?}", names(&run.cdx));
}
