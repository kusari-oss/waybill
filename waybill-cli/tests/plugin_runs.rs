//! Spec 1959 (#453): `sbom scan --plugin <PATH>[@sha256:<HEX>]`.
//!
//! Test plugins are `#!/bin/sh` scripts written here, printing v1 cataloger
//! documents with `waybill-fixture-*` names. Scans run offline; test roots
//! are canonicalized (#1977). Plugins are trusted: these tests check that a
//! plugin's document joins the scan, and that every failure ends it.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::archives::{file, gzip, tar};
use common::installed_lib::{component, prop, row_all_formats, source_files};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const ID: &str = "waybill-fixture-deps";
const MANIFEST: &str = "deps/waybill-fixture.deps";

// ---------------------------------------------------------------------
// Trees, documents and plugins
// ---------------------------------------------------------------------

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

/// A canonicalized root holding the tree `build` writes, and a directory
/// beside it for plugins and their records.
fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let root = base.join("waybill-fixture-root");
    let side = base.join("side");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&side).unwrap();
    build(&root);
    (dir, root, side)
}

fn manifest(root: &Path) {
    put(root, MANIFEST, b"project waybill-fixture-app 1.0.0\n");
}

fn entry(name: &str, extra: Value) -> Value {
    let mut e = json!({
        "purl": format!("pkg:generic/{name}@1.0.0"), "name": name, "version": "1.0.0",
        "source_path": MANIFEST, "sbom_tier": "source",
    });
    for (k, v) in extra.as_object().unwrap() {
        e[k] = v.clone();
    }
    e
}

fn document(id: &str) -> Value {
    json!({"schema": "waybill-cataloger-document/v1", "waybill_version": "0.0.0", "cataloger": id, "status": "ran", "entries": [
        entry("waybill-fixture-app", json!({"role": "main-module", "depends": ["waybill-fixture-one", "waybill-fixture-two"], "depends_ecosystem": "generic"})),
        entry("waybill-fixture-one", json!({"annotations": {"owner": "Ann"}})),
        entry("waybill-fixture-two", json!({})),
    ]})
}

/// What a plugin script prints for `doc`: the JSON and a newline.
fn printed(doc: &Value) -> String {
    format!("{}\n", serde_json::to_string(doc).unwrap())
}

/// An executable `#!/bin/sh` plugin in `dir`: `before` runs first, then it
/// prints `out` exactly. When `WAYBILL_FIXTURE_RECORD` is set it records its
/// argument and stdin there, and appends a line to `<record>.runs`.
fn plugin(dir: &Path, name: &str, before: &str, out: &str) -> PathBuf {
    let p = dir.join(name);
    let body = format!(
        "#!/bin/sh\n\
         if [ -n \"$WAYBILL_FIXTURE_RECORD\" ]; then\n\
           printf '%s' \"$1\" > \"$WAYBILL_FIXTURE_RECORD.root\"\n\
           cat > \"$WAYBILL_FIXTURE_RECORD.context\"\n\
           echo run >> \"$WAYBILL_FIXTURE_RECORD.runs\"\n\
         fi\n\
         {before}\n\
         cat <<'WAYBILL_FIXTURE_EOF'\n{}WAYBILL_FIXTURE_EOF\n",
        out
    );
    std::fs::write(&p, body).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

fn sha256(bytes: &[u8]) -> String {
    data_encoding::HEXLOWER.encode(&Sha256::digest(bytes))
}

struct Scan {
    out: Output,
    dir: tempfile::TempDir,
}

impl Scan {
    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.out.stderr).into_owned()
    }

    fn docs(&self) -> common::installed_lib::Docs {
        let read = |n: &str| -> Value { serde_json::from_slice(&std::fs::read(self.dir.path().join(n)).unwrap()).unwrap() };
        common::installed_lib::Docs { cdx: read("o.cdx.json"), spdx23: read("o.spdx.json"), spdx3: read("o.spdx3.json"), stderr: self.stderr() }
    }

    fn sbom_written(&self) -> bool {
        self.dir.path().join("o.cdx.json").exists()
    }
}

/// `sbom scan <how> <target>` in all three formats, offline, with `envs`
/// set, run from `cwd` when given.
fn scan(how: &str, target: &Path, extra: &[&str], envs: &[(&str, &str)], cwd: Option<&Path>) -> Scan {
    let dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let o = dir.path();
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", home.path())
        .env("NO_COLOR", "1")
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .args(["--offline", "sbom", "scan", how])
        .arg(target)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", o.join("o.cdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", o.join("o.spdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", o.join("o.spdx3.json").display()))
        .args(extra);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    if let Some(cwd) = cwd {
        cmd.current_dir(cwd);
    }
    Scan { out: cmd.output().unwrap(), dir }
}

fn ok(s: &Scan) -> common::installed_lib::Docs {
    assert!(s.out.status.success(), "{}", s.stderr());
    s.docs()
}

fn c326(docs: &common::installed_lib::Docs) -> Value {
    let props = docs.cdx["metadata"]["properties"].as_array().unwrap();
    let v = props.iter().find(|p| p["name"] == "waybill:imported-documents").expect("no C326");
    serde_json::from_str(v["value"].as_str().unwrap()).unwrap()
}

// ---------------------------------------------------------------------
// US1: run a plugin as part of a scan
// ---------------------------------------------------------------------

#[test]
fn s1959_us1_a_plugin_joins_the_scan() {
    let (_d, root, side) = tree(manifest);
    let out = printed(&document(ID));
    let p = plugin(&side, "waybill-fixture-plugin.sh", "echo waybill-fixture-plugin-says >&2", &out);
    let record = side.join("record");
    let s = scan("--path", &root, &["--plugin", p.to_str().unwrap()], &[("WAYBILL_FIXTURE_RECORD", record.to_str().unwrap())], None);
    let docs = ok(&s);

    let one = component(&docs.cdx, "pkg:generic/waybill-fixture-one@1.0.0").unwrap();
    assert_eq!(prop(one, "waybill-fixture-deps:owner"), Some("Ann"));
    assert!(prop(one, "waybill:imported-by").is_some());
    assert_eq!(docs.cdx["metadata"]["component"]["purl"], "pkg:generic/waybill-fixture-app@1.0.0");
    assert!(!row_all_formats(&docs, "C325").is_empty() && !row_all_formats(&docs, "C326").is_empty(), "three formats agree");

    let script_digest = sha256(&std::fs::read(&p).unwrap());
    assert_eq!(c326(&docs), json!([{"cataloger": ID, "plugin": {"sha256": script_digest}, "sha256": sha256(out.as_bytes())}]));

    // FR-009: one line, before the scan's own output.
    let err = s.stderr();
    let warn = err.find("running plugin").unwrap_or_else(|| panic!("no plugin line: {err}"));
    let line = err[warn..].lines().next().unwrap();
    for part in [p.to_str().unwrap(), &format!("(sha256 {script_digest})"), "with your permissions, unsandboxed"] {
        assert!(line.contains(part), "{part:?} not in {line}");
    }
    assert!(err.find("scan starting").is_some_and(|start| warn < start), "{err}");
    // The plugin's own stderr reaches waybill's (research R2).
    assert!(err.contains("waybill-fixture-plugin-says"), "{err}");

    // C256 names the plugin's cataloger as added (research R1).
    let props = docs.cdx["metadata"]["properties"].as_array().unwrap();
    let c256: Value = serde_json::from_str(props.iter().find(|p| p["name"] == "waybill:catalogers-selected").unwrap()["value"].as_str().unwrap()).unwrap();
    assert_eq!(c256["added"], json!([ID]));

    // FR-005: the root as its argument, the context on stdin, waybill's
    // environment (the record variable reached it).
    assert_eq!(std::fs::read_to_string(record.with_extension("root")).unwrap(), root.to_str().unwrap());
    let context = std::fs::read_to_string(record.with_extension("context")).unwrap();
    assert_eq!(
        context,
        format!("{{\"schema\":\"waybill-plugin-context/v1\",\"root\":{},\"scan_mode\":\"path\",\"offline\":true}}\n", json!(root.to_str().unwrap()))
    );
}

/// The plugin runs on the image's extracted root.
#[test]
fn s1959_us1_an_image_scan() {
    let (_img, image) = common::synthetic_image::build_synthetic_image(&[common::synthetic_image::ImageFile {
        path: MANIFEST,
        content: b"project waybill-fixture-app 1.0.0\n".to_vec(),
    }]);
    let side = tempfile::tempdir().unwrap();
    let p = plugin(side.path(), "p.sh", "", &printed(&document(ID)));
    let record = side.path().join("record");
    let s = scan("--image", &image, &["--plugin", p.to_str().unwrap()], &[("WAYBILL_FIXTURE_RECORD", record.to_str().unwrap())], None);
    let docs = ok(&s);
    let root = std::fs::read_to_string(record.with_extension("root")).unwrap();
    assert_ne!(Path::new(&root), image.as_path(), "the plugin got the image, not its root");
    assert!(std::fs::read_to_string(record.with_extension("context")).unwrap().contains("\"scan_mode\":\"image\""));
    let one = component(&docs.cdx, "pkg:generic/waybill-fixture-one@1.0.0").unwrap();
    assert_eq!(source_files(one), [MANIFEST]);
}

/// FR-004: once per scan; an opened archive's member scan runs no plugin.
#[test]
fn s1959_us1_archive_members_run_no_plugin() {
    let (_d, root, side) = tree(|root| {
        manifest(root);
        put(root, "waybill-fixture-bundle.tar.gz", &gzip(&tar(&[file("inner/README", b"waybill-fixture\n")])));
    });
    let p = plugin(&side, "p.sh", "", &printed(&document(ID)));
    let record = side.join("record");
    let docs = ok(&scan("--path", &root, &["--plugin", p.to_str().unwrap()], &[("WAYBILL_FIXTURE_RECORD", record.to_str().unwrap())], None));
    assert_eq!(std::fs::read_to_string(record.with_extension("runs")).unwrap(), "run\n");
    assert!(docs.cdx.to_string().contains("waybill-fixture-bundle.tar.gz"), "control: the archive was seen");
}

#[test]
fn s1959_us1_the_dump_holds_the_plugin() {
    let (_d, root, side) = tree(manifest);
    let p = plugin(&side, "p.sh", "", &printed(&document(ID)));
    let dump = side.join("dump");
    ok(&scan("--path", &root, &["--plugin", p.to_str().unwrap(), "--dump-catalogers", dump.to_str().unwrap()], &[], None));
    let dumped: Value = serde_json::from_slice(&std::fs::read(dump.join(format!("{ID}.json"))).unwrap()).unwrap();
    assert_eq!(dumped["status"], "ran");
    assert_eq!(dumped["entries"].as_array().unwrap().len(), 3);
}

/// FR-002: a bare name is resolved against the working directory, never
/// looked up on PATH.
#[test]
fn s1959_us1_a_bare_name_is_not_looked_up_on_path() {
    let (_d, root, side) = tree(manifest);
    let cwd = side.join("cwd");
    let on_path = side.join("bin");
    std::fs::create_dir_all(&cwd).unwrap();
    std::fs::create_dir_all(&on_path).unwrap();
    plugin(&cwd, "waybill-fixture-plugin.sh", "", &printed(&document(ID)));
    let marker = side.join("path-plugin-ran");
    plugin(&on_path, "waybill-fixture-plugin.sh", &format!("touch {}", marker.display()), &printed(&document("waybill-fixture-other")));
    let path = format!("{}:{}", on_path.display(), std::env::var("PATH").unwrap_or_default());
    let docs = ok(&scan("--path", &root, &["--plugin", "waybill-fixture-plugin.sh"], &[("PATH", &path)], Some(&cwd)));
    assert!(!marker.exists(), "the plugin on PATH ran");
    assert_eq!(c326(&docs)[0]["cataloger"], ID);
}

// ---------------------------------------------------------------------
// US2: a failing plugin ends the scan
// ---------------------------------------------------------------------

/// An executable script with exactly `body` after its `#!` line.
fn raw(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

/// One failure: exit 1, every `says` in stderr, and neither the SBOM nor
/// the dump directory written (FR-010, SC-002).
fn assert_fails(case: &str, root: &Path, side: &Path, extra: &[&str], says: &[&str]) {
    let dump = side.join(format!("dump-{}", case.replace(|c: char| !c.is_ascii_alphanumeric(), "-")));
    let mut args: Vec<&str> = extra.to_vec();
    let dump_s = dump.to_str().unwrap().to_string();
    args.extend(["--dump-catalogers", &dump_s]);
    let s = scan("--path", root, &args, &[], None);
    let err = s.stderr();
    assert_eq!(s.out.status.code(), Some(1), "{case}: {err}");
    for x in says {
        assert!(err.contains(x), "{case}: {x:?} not in {err}");
    }
    assert!(!s.sbom_written(), "{case}: an SBOM was written");
    assert!(!dump.exists(), "{case}: the dump directory was created");
}

#[test]
fn s1959_us2_every_failure_ends_the_scan() {
    let (_d, root, side) = tree(manifest);
    let good = plugin(&side, "good.sh", "", &printed(&document(ID)));
    let g = good.to_str().unwrap();

    assert_fails("no-package-db", &root, &side, &["--no-package-db", "--plugin", g], &["--plugin cannot be used with --no-package-db"]);
    let bad_pin = format!("{g}@sha256:{}", "a".repeat(63));
    assert_fails("malformed pin", &root, &side, &["--plugin", &bad_pin], &["the pin must be @sha256: and 64 hex digits"]);

    let missing = side.join("waybill-fixture-absent.sh");
    assert_fails("missing", &root, &side, &["--plugin", missing.to_str().unwrap()], &["waybill-fixture-absent.sh: no such file"]);
    assert_fails("directory", &root, &side, &["--plugin", side.to_str().unwrap()], &["is a directory, not a program"]);
    let plain = side.join("plain.sh");
    std::fs::write(&plain, "#!/bin/sh\necho x\n").unwrap();
    assert_fails("not executable", &root, &side, &["--plugin", plain.to_str().unwrap()], &["plain.sh: is not executable"]);

    let exit3 = raw(&side, "exit3.sh", "exit 3");
    assert_fails("exit 3", &root, &side, &["--plugin", exit3.to_str().unwrap()], &["exit3.sh: exited with exit status: 3"]);
    let slow = raw(&side, "slow.sh", "exec sleep 5");
    assert_fails(
        "timeout",
        &root,
        &side,
        &["--plugin", slow.to_str().unwrap(), "--plugin-timeout-secs", "1"],
        &["slow.sh: ran past its 1-second budget (--plugin-timeout-secs) and was stopped"],
    );
    let loud = raw(&side, "loud.sh", "exec head -c 67108865 /dev/zero");
    assert_fails("over the limit", &root, &side, &["--plugin", loud.to_str().unwrap()], &["loud.sh: wrote more than 67108864 bytes"]);
    let nothing = raw(&side, "nothing.sh", "exec true");
    assert_fails("writes nothing", &root, &side, &["--plugin", nothing.to_str().unwrap()], &["nothing.sh: not a cataloger document"]);

    let mut v0 = document(ID);
    v0["schema"] = json!("waybill-cataloger-document/v0");
    let old = plugin(&side, "v0.sh", "", &printed(&v0));
    assert_fails("v0", &root, &side, &["--plugin", old.to_str().unwrap()], &["v0.sh: schema waybill-cataloger-document/v0", "moved to"]);
    let mut keyed = document(ID);
    keyed["entries"][1]["annotations"] = json!({"waybill:source-mechanism": "x"});
    let k = plugin(&side, "key.sh", "", &printed(&keyed));
    assert_fails("waybill key", &root, &side, &["--plugin", k.to_str().unwrap()], &["key.sh: entries[1]", "waybill's own"]);

    let file = side.join("waybill-fixture-doc.json");
    std::fs::write(&file, serde_json::to_vec(&document(ID)).unwrap()).unwrap();
    assert_fails(
        "repeated id",
        &root,
        &side,
        &["--import-catalogers", file.to_str().unwrap(), "--plugin", g],
        &["waybill-fixture-doc.json", "good.sh", "\"waybill-fixture-deps\""],
    );
}

// ---------------------------------------------------------------------
// US3: pin a plugin to the file that was reviewed
// ---------------------------------------------------------------------

#[test]
fn s1959_us3_a_pin_ties_the_run_to_one_file() {
    let (_d, root, side) = tree(manifest);
    let marker = side.join("ran");
    let p = plugin(&side, "p.sh", &format!("touch {}", marker.display()), &printed(&document(ID)));
    let digest = sha256(&std::fs::read(&p).unwrap());

    let unpinned = ok(&scan("--path", &root, &["--plugin", p.to_str().unwrap()], &[], None));
    assert!(unpinned.stderr.contains(&format!("(sha256 {digest})")));
    assert_eq!(c326(&unpinned)[0]["plugin"]["sha256"], json!(digest));

    for pin in [digest.clone(), digest.to_ascii_uppercase()] {
        let pinned = ok(&scan("--path", &root, &["--plugin", &format!("{}@sha256:{pin}", p.display())], &[], None));
        assert_eq!(pinned.cdx["components"], unpinned.cdx["components"]);
        assert_eq!(c326(&pinned), c326(&unpinned));
    }

    // One byte changed: refused before the plugin runs.
    std::fs::remove_file(&marker).unwrap();
    let mut bytes = std::fs::read(&p).unwrap();
    bytes.push(b'\n');
    std::fs::write(&p, &bytes).unwrap();
    let s = scan("--path", &root, &["--plugin", &format!("{}@sha256:{digest}", p.display())], &[], None);
    let err = s.stderr();
    assert_eq!(s.out.status.code(), Some(1), "{err}");
    assert!(err.contains(&format!("not the pinned {digest}")) && err.contains(&sha256(&bytes)), "{err}");
    assert!(!marker.exists(), "the plugin ran");
    assert!(!s.sbom_written());
}

/// Analyze C3: a plugin named through a symlink is digested, and pinned, as
/// the file it points to.
#[test]
fn s1959_us3_a_link_is_its_target() {
    let (_d, root, side) = tree(manifest);
    let target = plugin(&side, "target.sh", "", &printed(&document(ID)));
    let link = side.join("waybill-fixture-link.sh");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let digest = sha256(&std::fs::read(&target).unwrap());
    let docs = ok(&scan("--path", &root, &["--plugin", &format!("{}@sha256:{digest}", link.display())], &[], None));
    assert_eq!(c326(&docs)[0]["plugin"]["sha256"], json!(digest));
    assert!(docs.stderr.contains("waybill-fixture-link.sh") && docs.stderr.contains(&digest));
}

// ---------------------------------------------------------------------
// US4: the example runs as a plugin
// ---------------------------------------------------------------------

fn python3() -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join("python3")).find(|p| p.is_file())
}

/// SC-003: running the example as a plugin gives what importing its
/// committed output gives, apart from C326's `plugin`.
#[test]
fn s1959_us4_the_example_runs_as_a_plugin() {
    if python3().is_none() {
        let ci = std::env::var_os("CI").is_some();
        assert!(!(ci && cfg!(any(target_os = "linux", target_os = "macos"))), "python3 is not on PATH on a CI runner that has it");
        println!("S1959-PYTHON-ABSENT: the example plugin test did not run");
        return;
    }
    let example = common::workspace_root().join("examples/plugins/waybill-fixture-deps");
    let project = std::fs::canonicalize(example.join("project")).unwrap();
    let script = example.join("waybill_fixture_deps.py");
    let committed = example.join("expected/waybill-fixture-deps.json");

    let run = ok(&scan("--path", &project, &["--plugin", script.to_str().unwrap()], &[], None));
    let imported = ok(&scan("--path", &project, &["--import-catalogers", committed.to_str().unwrap()], &[], None));

    for field in ["components", "dependencies"] {
        assert_eq!(run.cdx[field], imported.cdx[field], "{field}");
    }
    assert_eq!(run.cdx["metadata"]["component"], imported.cdx["metadata"]["component"]);
    let (mut a, b) = (c326(&run), c326(&imported));
    assert_eq!(a[0]["plugin"]["sha256"], json!(sha256(&std::fs::read(&script).unwrap())));
    a[0].as_object_mut().unwrap().remove("plugin");
    assert_eq!(a, b, "the document digest agrees: the script printed the committed file");
}

// ---------------------------------------------------------------------
// Spec 1960 US4: the CBOM-shaped document, printed by a plugin
// ---------------------------------------------------------------------

/// FR-014: the committed CBOM-shaped document (`imported_graph.rs` imports
/// it as a file) reaches all three formats when a plugin prints it.
#[test]
fn s1960_us4_a_cbom_shaped_plugin() {
    let fixture = |rel: &str| Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/imported_graph").join(rel);
    let so = "lib/libwaybill-fixture-crypto.so.3";
    let (_d, root, side) = tree(|root| {
        put(root, so, &common::installed_lib::elf_shared_lib(b"waybill-fixture-crypto 3.1.0"));
        put(root, "certs/waybill-fixture-server.crt", &std::fs::read(fixture("certs/waybill-fixture-server.crt")).unwrap());
    });
    let doc: Value = serde_json::from_slice(&std::fs::read(fixture("cbom-document.json")).unwrap()).unwrap();
    let p = plugin(&side, "waybill-fixture-cbom.sh", "", &printed(&doc));
    let docs = ok(&scan("--path", &root, &["--plugin", p.to_str().unwrap()], &[], None));

    let lib = "pkg:generic/waybill-fixture-cryptolib@3.1.0";
    let api = "pkg:generic/waybill-fixture-crypto-api@1.0";
    assert_eq!(row_all_formats(&docs, "B5"), [format!("{lib}->{api}")].into());
    row_all_formats(&docs, "C327");
    let props = docs.cdx["metadata"]["properties"].as_array().unwrap();
    let c327 = props.iter().find(|p| p["name"] == "waybill:imported-relationships").expect("C327");
    assert_eq!(
        serde_json::from_str::<Value>(c327["value"].as_str().unwrap()).unwrap(),
        json!([{"cataloger": "waybill-fixture-cbom", "from": lib, "to": api, "type": "provides"}])
    );
    let coverage = props.iter().find(|p| p["name"] == "waybill-fixture-cbom:inventory-coverage").expect("the fact");
    assert_eq!(coverage["value"], r#"{"algorithms":"not-inventoried","assets":"libraries-and-certificates"}"#);
    for (format, text) in [("SPDX 2.3", docs.spdx23.to_string()), ("SPDX 3", docs.spdx3.to_string())] {
        assert!(text.contains("waybill-fixture-cbom:inventory-coverage"), "{format}");
    }
    let names: Vec<&str> = common::installed_lib::components(&docs.cdx).into_iter().filter_map(|c| c["name"].as_str()).collect();
    assert!(!names.contains(&"libwaybill-fixture-crypto.so.3"), "the claimed library: {names:?}");
    assert_eq!(names.iter().filter(|n| **n == "waybill-fixture-server.crt").count(), 1, "{names:?}");
    assert_eq!(component(&docs.cdx, api).and_then(|c| prop(c, "waybill:orphan-reason")), None);
    assert!(c326(&docs)[0]["plugin"]["sha256"].is_string());
}
