//! Milestone 205 (#593) — cargo optional-dep classifier fix.
//!
//! Verifies that the classifier at `cargo.rs::parse_lockfile` respects
//! Cargo's actual feature-activation semantics rather than treating any
//! `optional = true` declaration as `scope: excluded`. Regression tests
//! for the reporter's `test-vaultwarden` case (external gist at
//! https://gist.github.com/nchelluri/8e74c2d7d3761c74be57dcecf5bc92df).
//!
//! Tests build synthetic Cargo workspaces via `tempfile::tempdir()` +
//! shell out to `cargo fetch` to produce Cargo.lock, then
//! invoke the waybill binary via `env!("CARGO_BIN_EXE_waybill")`.
//! `cargo` binary is a hard dev prereq (matches m087 / m173 / m203
//! precedent).
//!
//! Every dependency resolves from a local directory source standing in
//! for crates.io (see [`vendor_registry`]), so neither `cargo fetch` nor
//! waybill's `cargo metadata --offline` needs the network (#1417).

use std::path::Path;
use std::process::Command;

fn mikebom_bin() -> &'static str {
    env!("CARGO_BIN_EXE_waybill")
}

/// Skip cleanly if `cargo` is not on PATH.
fn require_cargo() -> bool {
    Command::new("cargo").arg("--version").output().is_ok()
}

/// Replace crates.io with a local directory source holding an empty
/// `1.0.0` library for every `[dependencies]` key in `manifests`.
///
/// The tests used real crates (`serde`, `regex`, `once_cell`) until
/// #1417, so `cargo fetch` needed the crates.io index and every test
/// here failed without network. What they test is how waybill combines
/// manifest `optional = true` declarations with the activation set
/// `cargo metadata` resolves, which depends on the dependency graph and
/// not on what the crates contain. A directory source keeps that graph
/// identical: Cargo.lock still records
/// `source = "registry+https://github.com/rust-lang/crates.io-index"`,
/// so waybill reads these entries exactly as it reads real ones. The
/// stand-ins are `waybill_fixture_default_on` for `serde`,
/// `waybill_fixture_opt_in` for `regex` and `waybill_fixture_shared`
/// for `once_cell`; comments and messages below keep the old names.
///
/// The vendor directory and `.cargo/config.toml` live in `parent`, the
/// directory *above* the scanned workspace. Cargo finds the config by
/// walking up from its working directory, for `cargo fetch` here and
/// for waybill's own `cargo metadata` subprocess, while the scan sees
/// only the workspace itself, as before. Names use underscores: cargo
/// reports `resolve.nodes[].deps[].name` as the library name, which is
/// the hyphenated package name with `-` replaced by `_`.
fn vendor_registry(parent: &Path, manifests: &[&str]) {
    let vendor = parent.join("waybill-fixture-vendor");
    for manifest in manifests {
        let parsed: toml::Table = manifest.parse().unwrap();
        let Some(deps) = parsed.get("dependencies").and_then(|d| d.as_table()) else {
            continue;
        };
        for name in deps.keys() {
            let dir = vendor.join(name);
            std::fs::create_dir_all(dir.join("src")).unwrap();
            std::fs::write(
                dir.join("Cargo.toml"),
                format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\nedition = \"2021\"\n"),
            )
            .unwrap();
            std::fs::write(dir.join("src/lib.rs"), "").unwrap();
            // Cargo requires this file in a directory source. An empty
            // `files` map and a null `package` checksum verify nothing,
            // which is all a synthetic crate needs.
            std::fs::write(dir.join(".cargo-checksum.json"), r#"{"files":{},"package":null}"#)
                .unwrap();
        }
    }
    std::fs::create_dir_all(parent.join(".cargo")).unwrap();
    std::fs::write(
        parent.join(".cargo/config.toml"),
        format!(
            "[source.crates-io]\nreplace-with = \"waybill-fixture-vendor\"\n\n\
             [source.waybill-fixture-vendor]\ndirectory = '{}'\n",
            vendor.display()
        ),
    )
    .unwrap();
}

/// Create a minimal Cargo workspace at `ws_root` with the given
/// Cargo.toml text, its dependencies vendored into `ws_root`'s parent
/// by [`vendor_registry`]. Runs `cargo fetch` to produce Cargo.lock.
///
/// `cargo fetch` rather than `cargo generate-lockfile` dates from when
/// these were real crates.io dependencies: `cargo metadata --offline`
/// (invoked by waybill's classifier) reads dep manifests from unpacked
/// crates, and only `fetch` unpacks them. That mismatch made m205's
/// initial US1 test pass locally on a warm `~/.cargo/registry` and fail
/// on a cold CI cache. With a directory source nothing is downloaded or
/// unpacked, but `fetch` is kept as the step that is correct either way.
fn build_synthetic_workspace(ws_root: &Path, cargo_toml: &str) {
    vendor_registry(ws_root.parent().unwrap(), &[cargo_toml]);
    std::fs::create_dir_all(ws_root.join("src")).unwrap();
    std::fs::write(ws_root.join("Cargo.toml"), cargo_toml).unwrap();
    std::fs::write(ws_root.join("src/main.rs"), "fn main() {}\n").unwrap();
    let out = Command::new("cargo")
        .args(["fetch"])
        .current_dir(ws_root)
        .output()
        .expect("spawn cargo fetch");
    assert!(
        out.status.success(),
        "cargo fetch failed: stderr:\n{}",
        String::from_utf8_lossy(&out.stderr),
    );
}

fn scan_workspace_with_env(
    ws_root: &Path,
    path_env: Option<&str>,
) -> (serde_json::Value, String, bool) {
    // Default to offline=false so pre-#771 m205 tests continue to
    // exercise the cargo-metadata subprocess. Individual tests that
    // need to exercise the #771 offline-skip branch call the
    // `_offline` variant explicitly.
    scan_workspace_with_offline(ws_root, path_env, false)
}

fn scan_workspace_with_offline(
    ws_root: &Path,
    path_env: Option<&str>,
    offline: bool,
) -> (serde_json::Value, String, bool) {
    let tempdir = tempfile::tempdir().unwrap();
    let out = tempdir.path().join("out.cdx.json");
    let mut cmd = Command::new(mikebom_bin());
    cmd.args([
        "sbom",
        "scan",
        "--path",
        ws_root.to_str().unwrap(),
        "--format",
        "cyclonedx-json",
        "--output",
        out.to_str().unwrap(),
        "--no-deep-hash",
        // Spec 1979 (#2019): an online scan here is for `cargo metadata`;
        // deps.dev's answers are not what it tests.
        "--no-deps-dev",
        // Spec 1990 (#2134): `cargo metadata` runs only with this.
        "--cargo-host-cache",
    ]);
    if offline {
        cmd.arg("--offline");
    }
    if let Some(p) = path_env {
        cmd.env("PATH", p);
    }
    let cmd_out = cmd.output().expect("spawn waybill binary");
    let stderr = String::from_utf8_lossy(&cmd_out.stderr).to_string();
    let success = cmd_out.status.success();
    let json = if success && out.exists() {
        serde_json::from_slice(&std::fs::read(&out).unwrap())
            .expect("output is valid JSON")
    } else {
        serde_json::Value::Null
    };
    (json, stderr, success)
}

fn find_component_by_name<'a>(
    cdx: &'a serde_json::Value,
    name: &str,
) -> Option<&'a serde_json::Value> {
    cdx.get("components")?
        .as_array()?
        .iter()
        .find(|c| c.get("name").and_then(|n| n.as_str()) == Some(name))
}

fn component_property<'a>(comp: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    comp.get("properties")?
        .as_array()?
        .iter()
        .find(|p| p.get("name").and_then(|n| n.as_str()) == Some(key))?
        .get("value")?
        .as_str()
}

fn component_scope(comp: &serde_json::Value) -> Option<&str> {
    comp.get("scope").and_then(|s| s.as_str())
}

// ─────────────────────────────────────────────────────────────────
// US1 — feature-activated optional dep is Runtime (SC-002)
// ─────────────────────────────────────────────────────────────────

#[test]
fn us1_default_feature_activated_optional_dep_is_runtime() {
    if !require_cargo() {
        eprintln!("skipping: cargo binary not on PATH");
        return;
    }
    let tempdir = tempfile::tempdir().unwrap();
    let ws = &tempdir.path().join("ws");
    build_synthetic_workspace(
        ws,
        r#"[package]
name = "m205-us1"
version = "0.1.0"
edition = "2021"

[dependencies]
waybill_fixture_default_on = { version = "1", optional = true }

[features]
default = ["waybill_fixture_default_on"]
"#,
    );

    let (cdx, stderr, ok) = scan_workspace_with_env(ws, None);
    assert!(ok, "scan should succeed. stderr:\n{stderr}");
    // Runtime is also what the no-evidence fallback yields (#1272), so
    // without this the assertions below pass when `cargo metadata`
    // failed, e.g. because the vendored source stopped resolving.
    assert!(
        !stderr.contains("cargo metadata failed"),
        "US1 is about the resolved-activation path; a fallback makes it vacuous. \
         stderr:\n{stderr}"
    );

    let serde_comp = find_component_by_name(&cdx, "waybill_fixture_default_on")
        .unwrap_or_else(|| panic!("serde component present. cdx: {cdx:#}"));
    // CDX 1.6 default scope is `runtime` when omitted. Post-m205,
    // feature-activated optional dep gets Runtime (either explicit
    // "runtime" or absent field which defaults to runtime).
    let scope = component_scope(serde_comp);
    assert!(
        scope.is_none() || scope == Some("runtime"),
        "serde should be scope=runtime (or absent → runtime), got {scope:?}. cdx: {cdx:#}"
    );
    assert!(
        component_property(serde_comp, "waybill:optional-derivation").is_none(),
        "serde MUST NOT carry waybill:optional-derivation (default-feature-activated). cdx: {cdx:#}"
    );
}

// ─────────────────────────────────────────────────────────────────
// US2 — truly-optional dep stays Optional (SC-003)
// ─────────────────────────────────────────────────────────────────

#[test]
fn us2_truly_optional_dep_stays_optional() {
    if !require_cargo() {
        eprintln!("skipping: cargo binary not on PATH");
        return;
    }
    let tempdir = tempfile::tempdir().unwrap();
    let ws = &tempdir.path().join("ws");
    build_synthetic_workspace(
        ws,
        r#"[package]
name = "m205-us2"
version = "0.1.0"
edition = "2021"

[dependencies]
waybill_fixture_opt_in = { version = "1", optional = true }

[features]
enable-opt-in = ["waybill_fixture_opt_in"]
"#,
    );

    let (cdx, stderr, ok) = scan_workspace_with_env(ws, None);
    assert!(ok, "scan should succeed. stderr:\n{stderr}");

    let regex_comp = find_component_by_name(&cdx, "waybill_fixture_opt_in")
        .unwrap_or_else(|| panic!("regex component present. cdx: {cdx:#}"));
    assert_eq!(
        component_scope(regex_comp),
        Some("excluded"),
        "regex (non-default-activated optional) MUST be scope=excluded. cdx: {cdx:#}"
    );
    assert_eq!(
        component_property(regex_comp, "waybill:optional-derivation"),
        Some("cargo-optional-true"),
        "regex MUST carry waybill:optional-derivation = cargo-optional-true. cdx: {cdx:#}"
    );
}

// ─────────────────────────────────────────────────────────────────
// US3 — non-Cargo scan in-process regression guard (SC-004)
// ─────────────────────────────────────────────────────────────────

#[test]
fn us3_non_cargo_scan_does_not_invoke_cargo_metadata() {
    let tempdir = tempfile::tempdir().unwrap();
    let scan_root = tempdir.path().join("random-dir");
    std::fs::create_dir_all(&scan_root).unwrap();
    std::fs::write(scan_root.join("readme.txt"), b"hello world").unwrap();

    let (cdx, stderr, ok) = scan_workspace_with_env(&scan_root, None);
    assert!(ok, "non-Cargo scan MUST succeed. stderr:\n{stderr}");

    // The cargo reader must not fire on a non-Cargo scan → no cargo
    // metadata invocation → no WARN log about it.
    assert!(
        !stderr.contains("cargo metadata"),
        "non-Cargo scan MUST NOT invoke cargo metadata. stderr:\n{stderr}"
    );
    // No optional-derivation annotation should be emitted (no cargo
    // component in the SBOM to attach it to, either way).
    if let Some(comps) = cdx.get("components").and_then(|c| c.as_array()) {
        for c in comps {
            assert!(
                component_property(c, "waybill:optional-derivation").is_none(),
                "non-Cargo scan MUST NOT emit waybill:optional-derivation. comp: {c:#}"
            );
        }
    }
}

// ─────────────────────────────────────────────────────────────────
// FR-004 — Cargo absent → WARN + safe over-inclusion (user's ask)
// ─────────────────────────────────────────────────────────────────

#[test]
#[cfg(unix)]
fn fr004_cargo_absent_warns_and_falls_back() {
    if !require_cargo() {
        eprintln!("skipping: cargo needed for initial lockfile generation");
        return;
    }
    let tempdir = tempfile::tempdir().unwrap();
    let ws = &tempdir.path().join("ws");
    // Reuse US1's default-feature-activated shape so we can assert
    // safe over-inclusion (serde flips to Runtime under fallback).
    build_synthetic_workspace(
        ws,
        r#"[package]
name = "m205-fr004"
version = "0.1.0"
edition = "2021"

[dependencies]
waybill_fixture_default_on = { version = "1", optional = true }

[features]
default = ["waybill_fixture_default_on"]
"#,
    );

    // Scrub PATH so waybill's own cargo-metadata subprocess cannot
    // resolve `cargo` → BinaryNotFound fallback fires.
    let (cdx, stderr, ok) = scan_workspace_with_env(ws, Some(""));
    assert!(ok, "scan MUST succeed via FR-004 fallback. stderr:\n{stderr}");

    // (b) WARN log contains BOTH substrings from the data-model E5
    // fixture wording — matches the exact log emitted by the caller
    // wiring at cargo.rs::read.
    assert!(
        stderr.contains("cargo metadata"),
        "WARN log MUST mention 'cargo metadata'. stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("falling back"),
        "WARN log MUST mention 'falling back'. stderr:\n{stderr}"
    );

    // (c) WARN log carries the CargoMetadataResolveFailure::BinaryNotFound
    // Display value verbatim (per T007's display test). The variant
    // name "BinaryNotFound" itself does NOT appear on the wire —
    // tracing::warn!(reason = %e) uses Display.
    assert!(
        stderr.contains("binary not found on $PATH"),
        "WARN log MUST contain BinaryNotFound Display substring 'binary not \
         found on $PATH'. stderr:\n{stderr}"
    );

    // (d) FR-004's fallback is safe over-inclusion: with no activation
    // evidence, serde classifies Runtime.
    //
    // This assertion was inverted until #1272, and the inversion is
    // visible in this test's own setup comment above, which says serde
    // "flips to Runtime under fallback" — the intent FR-004 documented
    // and this block then contradicted forty lines later. What
    // displaced it was a different goal, stated here as "zero
    // regression from pre-m205": matching alpha.63's output byte for
    // byte, including where alpha.63 was wrong.
    //
    // The two goals conflict and only one of them is about
    // correctness. Asserting `scope: "excluded"` for a dependency
    // whose shipping status is unknown is a false negative for every
    // downstream scanner, and on the `rust-ripgrep` corpus target it
    // produced exactly that for three dependencies the binary ships.
    // Over-inclusion costs a false positive instead, which is the
    // direction FR-004 chose in prose and now also in code.
    let serde_comp = find_component_by_name(&cdx, "waybill_fixture_default_on")
        .unwrap_or_else(|| panic!("serde component present. cdx: {cdx:#}"));
    let scope = component_scope(serde_comp);
    assert!(
        scope.is_none() || scope == Some("runtime"),
        "FR-004 safe over-inclusion: with no activation evidence serde MUST be \
         runtime (CDX omits the field for runtime), got {scope:?}. cdx: {cdx:#}"
    );

    // (e) The derivation annotation is set by the classifier's Optional
    // branch, which must not fire without evidence. Its absence is how
    // a reader of the document can tell that waybill did not classify
    // this dependency as optional, rather than having classified it and
    // not said so.
    assert_eq!(
        component_property(serde_comp, "waybill:optional-derivation"),
        None,
        "FR-004 fallback: serde MUST NOT carry waybill:optional-derivation — \
         the Optional branch requires activation evidence (#1272). cdx: {cdx:#}"
    );
}

// ─────────────────────────────────────────────────────────────────
// Feature #771 — --offline gates m205 cargo-metadata subprocess entirely
// ─────────────────────────────────────────────────────────────────

/// Under `waybill --offline`, the m205 cargo-metadata subprocess is
/// skipped entirely (not "runs and fails" like the FR-004 BinaryNotFound
/// path). Real-world impact: rust projects with `rust-toolchain.toml`
/// were spending 3-36s in rustup channel-sync + cargo-metadata network
/// dance even under `--offline`. Post-#771 the whole subprocess is
/// bypassed and classification falls back to pre-m205 name-only.
///
/// This test asserts (a) the new INFO log fires, (b) the WARN log used
/// by the FR-004 BinaryNotFound path does NOT fire, (c) classification
/// still delivers the safe-over-inclusion semantic (serde → Optional
/// with waybill:optional-derivation).
#[test]
fn issue_771_offline_skips_cargo_metadata_subprocess() {
    let tempdir = tempfile::tempdir().unwrap();
    let ws = &tempdir.path().join("ws");
    // Reuse US1's default-feature-activated shape.
    build_synthetic_workspace(
        ws,
        r#"[package]
name = "issue-771"
version = "0.1.0"
edition = "2021"

[dependencies]
waybill_fixture_default_on = { version = "1", optional = true }

[features]
default = ["waybill_fixture_default_on"]
"#,
    );

    let (cdx, stderr, ok) = scan_workspace_with_offline(ws, None, true);
    assert!(ok, "offline scan MUST succeed. stderr:\n{stderr}");

    // (a) New INFO log fires — the skip-under-offline signal.
    assert!(
        stderr.contains("cargo metadata skipped under --offline"),
        "INFO log MUST mention 'cargo metadata skipped under --offline'. \
         stderr:\n{stderr}"
    );

    // (b) FR-004 WARN path does NOT fire — we skipped the subprocess
    // before it could reach BinaryNotFound / NonZeroExit / Timeout.
    assert!(
        !stderr.contains("cargo metadata failed"),
        "issue #771: WARN log 'cargo metadata failed' MUST NOT fire \
         under --offline (subprocess is skipped, not failed). stderr:\n{stderr}"
    );

    // (c) Skipping the subprocess leaves no activation evidence, so
    // serde classifies Runtime — the same safe over-inclusion as the
    // FR-004 failure path.
    //
    // Until #1272 this block asserted `scope: "excluded"` under the
    // heading "safe over-inclusion semantic preserved". Excluded is
    // under-inclusion; the label and the assertion described opposite
    // behaviours, and the assertion was copied forward from the
    // FR-004 path where the same inversion already sat. #771's actual
    // subject — that the subprocess is skipped rather than run and
    // failed — is asserted by (a) and (b) above and is unaffected.
    let serde_comp = find_component_by_name(&cdx, "waybill_fixture_default_on")
        .unwrap_or_else(|| panic!("serde component present. cdx: {cdx:#}"));
    let scope = component_scope(serde_comp);
    assert!(
        scope.is_none() || scope == Some("runtime"),
        "issue #771 + #1272: under --offline there is no activation evidence, so \
         serde MUST be runtime (CDX omits the field for runtime), got {scope:?}. \
         cdx: {cdx:#}"
    );
    assert_eq!(
        component_property(serde_comp, "waybill:optional-derivation"),
        None,
        "issue #1272: serde MUST NOT carry waybill:optional-derivation under \
         --offline — the Optional branch requires evidence. cdx: {cdx:#}"
    );
}

// ─────────────────────────────────────────────────────────────────
// #1284 — the name-only optional match is masked, and the masking
// is now asserted rather than accidental
// ─────────────────────────────────────────────────────────────────

/// Build a two-member workspace: member `a` declares `dep_line_a` and
/// member `b` declares `dep_line_b`, then `cargo fetch` so waybill's
/// `cargo metadata --offline` subprocess has something to resolve.
///
/// `cargo fetch` rather than `generate-lockfile`, for the reason given
/// on [`build_synthetic_workspace`]: metadata reads dep manifests from
/// unpacked crates under `registry/src/`.
fn build_two_member_workspace(ws_root: &Path, member_a: &str, member_b: &str) {
    vendor_registry(ws_root.parent().unwrap(), &[member_a, member_b]);
    std::fs::create_dir_all(ws_root).unwrap();
    std::fs::write(
        ws_root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"a\", \"b\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    for (dir, manifest) in [("a", member_a), ("b", member_b)] {
        std::fs::create_dir_all(ws_root.join(dir).join("src")).unwrap();
        std::fs::write(ws_root.join(dir).join("Cargo.toml"), manifest).unwrap();
        std::fs::write(ws_root.join(dir).join("src/main.rs"), "fn main() {}\n").unwrap();
    }
    let out = Command::new("cargo")
        .args(["fetch"])
        .current_dir(ws_root)
        .output()
        .expect("spawn cargo fetch");
    assert!(
        out.status.success(),
        "cargo fetch failed: stderr:\n{}",
        String::from_utf8_lossy(&out.stderr),
    );
}

/// A dependency one workspace member declares `optional = true` and
/// another declares plainly must classify `Runtime`.
///
/// `optional_names` is a name-only union across every manifest in the
/// workspace, with no record of which manifest made which declaration,
/// so member `a`'s `optional = true` makes the *name* a candidate for
/// `Optional` even though member `b` depends on it unconditionally.
/// #1284 was filed as a defect on that basis. It is not one, and this
/// test pins the reason:
///
/// `resolve.nodes[].deps[]` — the activation set waybill reads — is
/// populated from every workspace member, so member `b`'s plain
/// declaration puts the name in it, and the classifier's second
/// condition (`NOT activated`) fails. The name-only match is masked by
/// the activation check in both of the classifier's states: with
/// evidence, as here; and without evidence, where #1272 means nothing
/// classifies `Optional` at all.
///
/// The masking was accidental until this test. It rests on two
/// properties that nothing else asserts, and either could be changed
/// in good faith by someone who did not know this depended on them:
///
///   * `cargo metadata` is invoked without `--filter-platform`, so the
///     activation set spans all target platforms. Adding that flag
///     would drop non-host `[target.'cfg(…)'.dependencies]` from the
///     activation set while waybill still unions their declarations.
///   * `discover_workspace_manifests` follows the root manifest's
///     `[workspace] members` rather than walking the tree, so every
///     manifest whose declarations are unioned is one cargo's resolve
///     covers. Tree-walking discovery would union manifests cargo
///     never saw. See
///     `discover_workspace_manifests_is_scoped_to_the_declared_workspace`
///     in `cargo.rs` for that half.
///
/// If either changes, this test is where it surfaces.
#[test]
fn issue_1284_a_plain_declaration_in_another_member_keeps_it_runtime() {
    if !require_cargo() {
        eprintln!("skipping: cargo needed to resolve the feature set");
        return;
    }
    let tempdir = tempfile::tempdir().unwrap();
    let ws = &tempdir.path().join("ws");
    build_two_member_workspace(
        ws,
        // `once_cell` is optional here and gated behind a NON-default
        // feature, so this member alone would not activate it.
        r#"[package]
name = "m1284-member-a"
version = "0.1.0"
edition = "2021"

[dependencies]
waybill_fixture_shared = { version = "1", optional = true }

[features]
cache = ["dep:waybill_fixture_shared"]
"#,
        // …and unconditional here.
        r#"[package]
name = "m1284-member-b"
version = "0.1.0"
edition = "2021"

[dependencies]
waybill_fixture_shared = "1"
"#,
    );

    let (cdx, stderr, ok) = scan_workspace_with_env(ws, None);
    assert!(ok, "scan MUST succeed. stderr:\n{stderr}");

    // The precondition. Without it the assertions below also pass
    // against a run that fell back to `FeatureActivation::Unknown`,
    // where nothing classifies Optional for an unrelated reason and
    // the test would prove nothing about the masking.
    assert!(
        !stderr.contains("cargo metadata failed")
            && !stderr.contains("cargo metadata skipped"),
        "this test is about the Known-activation path; a fallback here makes it \
         vacuous. stderr:\n{stderr}"
    );

    let once_cell = find_component_by_name(&cdx, "waybill_fixture_shared")
        .unwrap_or_else(|| panic!("once_cell component present. cdx: {cdx:#}"));
    let scope = component_scope(once_cell);
    assert!(
        scope.is_none() || scope == Some("runtime"),
        "once_cell is an unconditional dependency of member b, so it MUST be \
         runtime (CDX omits the field for runtime) however member a declares \
         it, got {scope:?}. cdx: {cdx:#}"
    );
    assert_eq!(
        component_property(once_cell, "waybill:optional-derivation"),
        None,
        "and it must carry no optional-derivation annotation. cdx: {cdx:#}"
    );
}
