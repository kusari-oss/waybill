//! Spec 1720 (#1483 item 5, part 3b-1): the scan command's passes before
//! the closure join, as declared passes.
//!
//! Every expected file under `tests/fixtures/pre_join_passes/` was written
//! by this test at the base commit, before any production change
//! (`WAYBILL_UPDATE_PRE_JOIN_PASSES=1`). Its cases are what no committed
//! suite pins byte for byte (research R10):
//!
//! - the eight sites that end the scan: the exact error, its `Caused by:`
//!   chain where it has one, the status, and that nothing is written;
//! - every operator input valid at once, as their control;
//! - an image scan bound to its source SBOM, which pins the layer digests
//!   and the image branch of binding and identifiers;
//! - `--nix-closure --catalogers=-nix_closure` and `--nix-eval`, against the
//!   stub `nix`, with its call log in order;
//! - spec 1721: the closure join with Hackage asked (a mock) and opted out,
//!   run as `tests/closure_haskell_overlay.rs` runs it, with the requests.
//!
//! Each case scans once. Trees use `waybill-fixture-*` names. Every scan
//! runs with `HOME` in a temp directory, because an offline deps.dev pass
//! still reads its disk cache under `$HOME`.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::synthetic_image::{build_synthetic_image, ImageFile};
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

/// One crate at the root.
fn crate_tree(root: &Path) {
    put(root, "Cargo.toml", b"[package]\nname = \"waybill-fixture-app\"\nversion = \"1.0.0\"\nedition = \"2021\"\n");
    put(root, "Cargo.lock", b"version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"1.0.0\"\n");
    put(root, "src/lib.rs", b"");
}

/// The crate, a nested npm project `--project-discovery=root-only` drops,
/// and a design-tier requirement `--tier source-only` removes.
fn inputs_tree(root: &Path) {
    crate_tree(root);
    put(
        root,
        "nested/package.json",
        br#"{"name":"waybill-fixture-nested","version":"1.0.0","dependencies":{"waybill-fixture-dep":"1.0.0"}}"#,
    );
    put(
        root,
        "nested/package-lock.json",
        br#"{"name":"waybill-fixture-nested","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-nested","version":"1.0.0","dependencies":{"waybill-fixture-dep":"1.0.0"}},"node_modules/waybill-fixture-dep":{"version":"1.0.0","resolved":"https://registry.npmjs.org/waybill-fixture-dep/-/waybill-fixture-dep-1.0.0.tgz","integrity":"sha512-AAAA"}}}"#,
    );
    put(root, "tools/requirements.txt", b"waybill-fixture-py>=1.0\n");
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

/// Minimal parseable ELF64 header, as `tests/pkg_alias_binding_us1.rs`
/// builds it, so the binary's `file-sha256` is the same on every host.
fn minimal_elf64_bytes() -> Vec<u8> {
    let mut b = vec![0u8; 2048];
    b[..4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
    b[4] = 2;
    b[5] = 1;
    b[6] = 1;
    b[16] = 2;
    b[18] = 0x3E;
    b[20] = 1;
    b[52] = 64;
    b
}

// ---------------------------------------------------------------------
// The stub `nix` (spec 1719's `tests/command_passes.rs`)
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
    std::fs::write(&log, "").unwrap();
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

enum Target<'a> {
    Path(&'a Path),
    Image(&'a Path),
}

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    /// Every INFO and WARN line, masked, without its timestamp, sorted.
    log: Vec<String>,
    /// Lines that are not log lines: the error a refused scan prints, its
    /// chain, and `warning:` lines.
    plain: Vec<String>,
    /// The stub's log, in call order, masked; `None` without the stub.
    calls: Option<Vec<String>>,
    /// The output directory's file names, sorted.
    files: Vec<String>,
    status: i32,
    written: bool,
    stderr: String,
    masks: Vec<(String, &'static str)>,
}

/// Scans `target` once. `closure` puts the stub `nix` first on `PATH` and
/// leaves the scan online (the Nix tiers do not run offline); every other
/// scan is `--offline`. deps.dev and ClearlyDefined are off throughout.
fn scan(target: Target<'_>, closure: bool, inputs: &Path, extra: &[&str]) -> Run {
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
        .env_remove("WAYBILL_PKG_ALIAS")
        .env_remove("NIX_STORE_DIR")
        // The stub first; nothing else on PATH is named `nix`.
        .env("PATH", format!("{}:/usr/bin:/bin", bin.path().display()));
    if !closure {
        cmd.arg("--offline");
    }
    cmd.args(["sbom", "scan", "--no-deep-hash", "--no-deps-dev", "--no-clearly-defined"]);
    match target {
        Target::Path(p) => cmd.arg("--path").arg(p),
        Target::Image(p) => cmd.arg("--image").arg(p),
    };
    cmd.args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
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
    let mut add = |p: &Path, name: &'static str| {
        masks.push((p.to_str().unwrap().to_string(), name));
        if let Ok(c) = std::fs::canonicalize(p) {
            masks.push((c.to_str().unwrap().to_string(), name));
        }
    };
    let (Target::Path(p) | Target::Image(p)) = target;
    add(p, "<target>");
    add(inputs, "<inputs>");
    add(cache.path(), "<cache>");
    add(bin.path(), "<bin>");
    add(out.path(), "<out>");
    add(home.path(), "<home>");
    add(&fixtures_dir(), "<fixtures>");
    // Last resort for anything else under the system temp directory (an
    // image's extraction directory), which differs per host. Without its
    // trailing separator, which macOS's has and Linux's `/tmp` does not.
    let tmp = std::env::temp_dir();
    add(Path::new(tmp.to_str().unwrap().trim_end_matches('/')), "<tmp>");
    // Longer first, so a path that is a suffix of another is not half masked.
    masks.sort_by_key(|m| std::cmp::Reverse(m.0.len()));
    let mask = |l: &str| mask_tmp(&masked(&masks, l));
    let after = |l: &str, level: &str| l.split_once(&format!(" {level} ")).map(|(_, rest)| format!("{level} {rest}"));
    let mut log_lines: Vec<String> = stderr
        .lines()
        .filter_map(|l| after(l, "INFO").or_else(|| after(l, "WARN")))
        .map(|l| mask_elapsed(&mask(&l)))
        .collect();
    log_lines.sort();
    let plain: Vec<String> = stderr
        .lines()
        .filter(|l| !l.trim().is_empty() && ![" INFO ", " WARN ", " DEBUG ", " ERROR "].iter().any(|m| l.contains(m)))
        .map(mask)
        .collect();
    let calls = log.map(|l| std::fs::read_to_string(l).unwrap_or_default().lines().map(mask).collect());
    let mut names: Vec<String> =
        std::fs::read_dir(out.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    Run {
        cdx: read(&files[0]),
        spdx: read(&files[1]),
        spdx3: read(&files[2]),
        log: log_lines,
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

/// `tempfile`'s random names: six characters after `.tmp`, or after the
/// `waybill-image-` prefix an image scan's extraction directory has.
fn mask_tmp(line: &str) -> String {
    let mut s = line.to_string();
    for prefix in [".tmp", "waybill-image-"] {
        let mut out = String::with_capacity(s.len());
        let mut rest = s.as_str();
        while let Some(i) = rest.find(prefix) {
            out.push_str(&rest[..i + prefix.len()]);
            let tail = &rest[i + prefix.len()..];
            let n = tail.chars().take_while(char::is_ascii_alphanumeric).count();
            if n == 6 {
                out.push_str("<rand>");
                rest = &tail[n..];
            } else {
                rest = tail;
            }
        }
        out.push_str(rest);
        s = out;
    }
    s
}

/// Removes ANSI escape sequences (`ESC [ ... letter`).
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for d in chars.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Elapsed times differ run to run; a written document's size differs per
/// host, because the document holds the host's (unmasked) temp paths.
fn mask_elapsed(line: &str) -> String {
    line.split(' ')
        .map(|w| match w.split_once('=') {
            Some((k, _)) if k.contains("elapsed") || k.ends_with("_ms") || k.ends_with("_secs") => {
                format!("{k}=<elapsed>")
            }
            Some(("bytes", _)) => "bytes=<n>".to_string(),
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
    mask_tmp(&masked(&run.masks, &(serde_json::to_string_pretty(&v).unwrap() + "\n")))
}

fn fixtures() -> PathBuf {
    fixtures_dir().join("pre_join_passes")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_PRE_JOIN_PASSES").is_some()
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

/// Saves everything a case observes: the documents when written, the log
/// lines, the non-log lines, the files written, the status and, for scans
/// with the stub, its calls in order (empty when it was never called).
fn save(name: &str, run: &Run) {
    if run.written {
        check(&format!("{name}.cdx.json"), &stable(run, &run.cdx));
        check(&format!("{name}.spdx.json"), &stable(run, &run.spdx));
        check(&format!("{name}.spdx3.json"), &stable(run, &run.spdx3));
    }
    check(&format!("{name}.log.txt"), &lines(&run.log));
    check(&format!("{name}.stderr.txt"), &lines(&run.plain));
    check(&format!("{name}.files.txt"), &lines(&run.files));
    check(&format!("{name}.status.txt"), &format!("{}\n", run.status));
    if let Some(calls) = &run.calls {
        check(&format!("{name}.nix-calls.txt"), &lines(calls));
    }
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

fn has_property(c: &Value, name: &str) -> bool {
    c["properties"].as_array().into_iter().flatten().any(|p| p["name"] == name)
}

const ALIAS_LHS: &str = "pkg:generic/waybill-fixture-a@1";

/// A supplement whose one dependency names a PURL neither it nor the scan
/// declares, which the merge refuses.
const DANGLING_SUPPLEMENT: &str = r#"{"bomFormat":"CycloneDX","specVersion":"1.6","components":[{"bom-ref":"a","type":"library","name":"waybill-fixture-x","version":"1","purl":"pkg:generic/waybill-fixture-x@1"}],"dependencies":[{"ref":"a","dependsOn":["pkg:generic/waybill-fixture-ghost@9"]}]}"#;

/// A supplement with one service, which the CycloneDX document carries.
const SERVICE_SUPPLEMENT: &str = r#"{"bomFormat":"CycloneDX","specVersion":"1.6","services":[{"bom-ref":"waybill-fixture-svc","name":"waybill-fixture-service","endpoints":["https://waybill-fixture.invalid"]}]}"#;

const METADATA_FILE: &str = r#"{"metadata_comment":"waybill-fixture metadata comment"}"#;

fn source_sbom() -> PathBuf {
    fixtures_dir().join("pkg_alias_binding/source-baz.cdx.json")
}

// ---------------------------------------------------------------------
// Cases
// ---------------------------------------------------------------------

/// FR-005, SC-003: each site that ends the scan prints its error (with its
/// `Caused by:` chain where it has one), exits 1 and writes nothing.
#[test]
fn s1720_the_eight_scan_ending_sites() {
    let (_d, root) = tree(crate_tree);
    let inputs = tempfile::tempdir().unwrap();
    let missing = inputs.path().join("none.cdx.json");
    let missing_meta = inputs.path().join("none.json");
    let dangling = inputs.path().join("dangling.cdx.json");
    std::fs::write(&dangling, DANGLING_SUPPLEMENT).unwrap();
    let b = format!("{ALIAS_LHS}=pkg:cargo/waybill-fixture-b@1");
    let c = format!("{ALIAS_LHS}=pkg:cargo/waybill-fixture-c@1");
    let (missing, missing_meta, dangling) =
        (missing.to_str().unwrap(), missing_meta.to_str().unwrap(), dangling.to_str().unwrap());
    // (name, arguments, the top line's text, whether it has a cause chain)
    let sites: [(&str, Vec<&str>, &str, bool); 8] = [
        ("pkg-alias-conflict", vec!["--pkg-alias", &b, "--pkg-alias", &c], "declared twice with conflicting RHS values", false),
        ("bind-to-source-missing", vec!["--bind-to-source", missing], "failed to load --bind-to-source SBOM", true),
        (
            "annotator-interleaving",
            vec!["--annotator", "Tool: A", "--annotation-comment", "x", "--annotator", "Tool: B"],
            "expected --annotation-comment to immediately follow --annotator",
            false,
        ),
        ("metadata-file-missing", vec!["--metadata-file", missing_meta], "failed to read --metadata-file", true),
        ("metadata-merge-error", vec!["--creator", "Bot: rogue"], "has invalid type prefix", false),
        ("supplement-missing", vec!["--supplement-cdx", missing], "loading supplement file", true),
        ("supplement-merge-error", vec!["--supplement-cdx", dangling], "merging supplement file", true),
        ("nix-eval-system-bad", vec!["--nix-eval", "--nix-eval-system", "bogus"], "--nix-eval-system: a nix system", false),
    ];
    for (name, args, top, chained) in &sites {
        let run = scan(Target::Path(&root), false, inputs.path(), args);
        assert_eq!(run.status, 1, "{name}: {}", run.stderr);
        assert!(run.files.is_empty(), "{name}: a refused scan wrote {:?}", run.files);
        assert!(run.plain.first().is_some_and(|l| l.starts_with("Error: ") && l.contains(top)), "{name}: {}", run.stderr);
        assert_eq!(run.plain.iter().any(|l| l == "Caused by:"), *chained, "{name}: {}", run.stderr);
        save(name, &run);
    }
}

/// The control: every operator input valid at once. Each is checked to
/// have taken effect, so the baseline pins what each pass does.
#[test]
fn s1720_every_operator_input_valid() {
    let (_d, root) = tree(inputs_tree);
    let inputs = tempfile::tempdir().unwrap();
    let supplement = inputs.path().join("supplement.cdx.json");
    std::fs::write(&supplement, SERVICE_SUPPLEMENT).unwrap();
    let metadata = inputs.path().join("metadata.json");
    std::fs::write(&metadata, METADATA_FILE).unwrap();
    let source = source_sbom();
    let alias = format!("{ALIAS_LHS}=pkg:cargo/waybill-fixture-b@1");
    let run = scan(
        Target::Path(&root),
        false,
        inputs.path(),
        &[
            "--supplement-cdx",
            supplement.to_str().unwrap(),
            "--bind-to-source",
            source.to_str().unwrap(),
            "--pkg-alias",
            &alias,
            "--creator",
            "Organization: waybill-fixture-org-a",
            "--creator",
            "Organization: waybill-fixture-org-b",
            "--metadata-file",
            metadata.to_str().unwrap(),
            "--scan-target-name",
            "waybill-fixture-target",
            "--root-name",
            "waybill-fixture-root",
            "--root-version",
            "1",
            "--conclude-licenses",
            "--project-discovery=root-only",
            "--tier",
            "source-only",
            "--annotator",
            "Tool: waybill-fixture-tool",
            "--annotation-comment",
            "waybill-fixture comment",
        ],
    );
    assert_eq!(run.status, 0, "{}", run.stderr);
    assert!(run.written, "{}", run.stderr);
    let services = run.cdx["services"].as_array().map(Vec::len).unwrap_or(0);
    assert_eq!(services, 1, "the supplement's service is missing");
    assert!(run.plain.iter().any(|l| l.contains("`--creator \"Organization: ...\"` entries supplied")), "{:?}", run.plain);
    assert!(run.plain.iter().any(|l| l.contains("--root-name overrides --scan-target-name")), "{:?}", run.plain);
    assert!(run.log.iter().any(|l| l.contains("--bind-to-source supplied with --path")), "{:?}", run.log);
    assert!(run.log.iter().any(|l| l.contains("operator-asserted license-concluded promotion")), "{:?}", run.log);
    assert!(run.log.iter().any(|l| l.contains("project-discovery")), "{:?}", run.log);
    save("operator-inputs-valid", &run);
}

/// An image scan bound to its source SBOM through an alias: the binding,
/// the image's identifier and the layer digests (passes 11, 12, 16).
#[test]
fn s1720_an_image_scan_bound_to_its_source() {
    let (_d, tarball) =
        build_synthetic_image(&[ImageFile { path: "usr/local/bin/baz", content: minimal_elf64_bytes() }]);
    let inputs = tempfile::tempdir().unwrap();
    let source = source_sbom();
    let sha = {
        use sha2::Digest;
        sha2::Sha256::digest(minimal_elf64_bytes())
    };
    let alias = format!("pkg:generic/baz?file-sha256={sha:x}=pkg:cargo/baz@1.0.0");
    let run = scan(
        Target::Image(&tarball),
        false,
        inputs.path(),
        &["--bind-to-source", source.to_str().unwrap(), "--pkg-alias", &alias],
    );
    assert_eq!(run.status, 0, "{}", run.stderr);
    let all = components(&run.cdx);
    assert!(all.iter().any(|c| has_property(c, "waybill:layer-digest")), "no layer digest");
    assert!(all.iter().any(|c| has_property(c, "waybill:source-document-binding")), "no binding");
    save("image-bound", &run);
}

/// Spec 1721 (T002): the closure join with Hackage asked and opted out.
/// Run exactly as `tests/closure_haskell_overlay.rs` runs it (`NixStub`,
/// its project, closure and package set), with every Hackage request
/// answered 200 and saved, sorted, beside the documents and log lines.
#[tokio::test]
async fn s1721_the_closure_join_with_hackage_asked_and_opted_out() {
    use common::nix_stub::NixStub;
    use wiremock::matchers::method;
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let fixture = fixtures_dir().join("closure_haskell_overlay");
    let closure = std::fs::read_to_string(fixture.join("closure.json")).unwrap();
    let packages = std::fs::read_to_string(fixture.join("hackage-packages.nix")).unwrap();
    for (name, extra, asked) in [
        ("closure-hackage-online", &[][..], true),
        ("closure-hackage-opted-out", &["--no-hackage-lookup"][..], false),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("GET")).respond_with(ResponseTemplate::new(200)).mount(&server).await;
        let mut args = vec!["--nix-closure", "--no-deps-dev", "--no-clearly-defined"];
        args.extend_from_slice(extra);
        let scan = NixStub {
            project: fixture.join("project"),
            closure: &closure,
            package_set: Some((&packages, "{ }\n")),
            hackage_url: Some(server.uri()),
            // Spec 1962: the baselines (and the log's element count) were
            // written without the identity-corpus record.
            placeholder_version: true,
            ..Default::default()
        }
        .scan(&args);
        let mut requests: Vec<String> = server
            .received_requests()
            .await
            .unwrap_or_default()
            .iter()
            .map(|r| format!("{} {}", r.method, r.url.path()))
            .collect();
        requests.sort();
        assert_eq!(!requests.is_empty(), asked, "{name}: {requests:?}");
        let mut masks: Vec<(String, &'static str)> = vec![(server.uri(), "<hackage>")];
        let mut add = |p: &Path, n: &'static str| {
            masks.push((p.to_str().unwrap().to_string(), n));
            if let Ok(c) = std::fs::canonicalize(p) {
                masks.push((c.to_str().unwrap().to_string(), n));
            }
        };
        add(&fixtures_dir(), "<fixtures>");
        let tmp = std::env::temp_dir();
        add(Path::new(tmp.to_str().unwrap().trim_end_matches('/')), "<tmp>");
        masks.sort_by_key(|m| std::cmp::Reverse(m.0.len()));
        let mask = |l: &str| mask_tmp(&masked(&masks, l));
        let doc = |d: &Value| {
            let mut v = mask_nondeterministic(d);
            if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
                meta.remove("tools");
            }
            mask_tmp(&masked(&masks, &(serde_json::to_string_pretty(&v).unwrap() + "\n")))
        };
        check(&format!("{name}.cdx.json"), &doc(&scan.cdx));
        check(&format!("{name}.spdx.json"), &doc(&scan.spdx23));
        check(&format!("{name}.spdx3.json"), &doc(&scan.spdx3));
        let after = |l: &str, level: &str| l.split_once(&format!(" {level} ")).map(|(_, rest)| format!("{level} {rest}"));
        // `NixStub` does not set `NO_COLOR`, so its log lines carry escape
        // codes; without stripping them no line would match.
        let plain = strip_ansi(&scan.stderr);
        let mut log: Vec<String> = plain
            .lines()
            .filter_map(|l| after(l, "INFO").or_else(|| after(l, "WARN")))
            .map(|l| mask_elapsed(&mask(&l)))
            .collect();
        log.sort();
        assert!(log.iter().any(|l| l.contains("nix-closure: identity pass")), "{name}: no join log line was read");
        check(&format!("{name}.log.txt"), &lines(&log));
        let calls: Vec<String> = scan.nix_log.lines().map(mask).collect();
        check(&format!("{name}.nix-calls.txt"), &lines(&calls));
        check(&format!("{name}.hackage-requests.txt"), &lines(&requests));
    }
}

/// Spec 1721: the root-heuristic warning deferred to the closure join
/// (`pass:closure-root-heuristic-warning`), on an online `--nix-closure`
/// scan whose root the heuristic chose between two projects. Exactly one
/// warning, from the deferred site: the first site does not run for an
/// online closure scan. The base binary gives the same count, and none with
/// a named root (`specs/1721-closure-join-passes/measurements/steps.md`).
#[test]
fn s1721_the_deferred_root_warning_fires_once() {
    let (_d, root) = tree(|r| {
        closure_tree(r);
        put(r, "sub/Cargo.toml", b"[package]\nname = \"waybill-fixture-sub\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
        put(r, "sub/src/main.rs", b"fn main() {}\n");
    });
    let inputs = tempfile::tempdir().unwrap();
    let run = scan(Target::Path(&root), true, inputs.path(), &["--nix-closure", "--catalogers=-nix_closure"]);
    assert_eq!(run.status, 0, "{}", run.stderr);
    let warnings: Vec<&String> = run.log.iter().filter(|l| l.contains("operator override recommended")).collect();
    assert_eq!(warnings.len(), 1, "{:?}", run.log);
}

/// Spec 1721's prediction point, unchanged here: with the closure read
/// deselected, nothing declares it (FR-002). And `--nix-eval` calls the
/// stub from the nixpkgs-haskell pass (pass 23).
#[test]
fn s1720_closure_deselected_and_nix_eval() {
    let (_d, root) = tree(closure_tree);
    let inputs = tempfile::tempdir().unwrap();
    let named = ["--root-name", "waybill-fixture-root", "--root-version", "1"];
    let deselected =
        scan(Target::Path(&root), true, inputs.path(), &[&named[..], &["--nix-closure", "--catalogers=-nix_closure"]].concat());
    assert_eq!(deselected.status, 0, "{}", deselected.stderr);
    save("closure-deselected", &deselected);

    let eval = scan(Target::Path(&root), true, inputs.path(), &[&named[..], &["--nix-eval"]].concat());
    assert_eq!(eval.status, 0, "{}", eval.stderr);
    let calls = eval.calls.as_ref().unwrap();
    assert!(calls.iter().any(|c| c.starts_with("eval")), "the stub was not asked to evaluate: {calls:?}");
    save("nix-eval", &eval);
}
