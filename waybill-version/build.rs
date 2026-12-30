// The version a waybill build reports (feature 229 US3, spec 1691). Moved
// from `waybill-cli/build.rs` (spec 2025), so every crate that states the
// version reads one constant. `src/lib.rs` includes the file it writes.

use std::path::PathBuf;

#[path = "build_version.rs"]
mod build_version;
use build_version::is_valid_semver;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    emit_waybill_version_override();
}

/// Feature 229 (release-flow implementation) US3 — `WAYBILL_VERSION`
/// build-time env override — validation pass.
///
/// This build.rs step VALIDATES that any WAYBILL_VERSION set at the
/// shell env level is a well-formed SemVer string; panics if not (per
/// FR-004 fail-closed contract). It does NOT emit the override via
/// `cargo:rustc-env=` — that path was tried and rejected because
/// `cargo:rustc-env=` scopes emissions to the emitting crate only,
/// which broke propagation to `waybill-common` where the VERSION
/// const lives.
///
/// The actual override consumption happens at compile time inside
/// `waybill-common::VERSION` via `option_env!("WAYBILL_VERSION")` —
/// which reads the shell env directly. Cargo's built-in
/// `option_env!()` fingerprinting handles rebuild-on-env-change for
/// waybill-common; we only need `cargo:rerun-if-env-changed` here so
/// build.rs itself re-runs (to re-validate) on WAYBILL_VERSION change.
///
/// Validation:
///   - empty / whitespace-only → panic (fail-closed per FR-004)
///   - not-valid-SemVer → panic (fail-closed)
///   - valid SemVer → allow build to proceed
///
/// SemVer check is inline (no `semver` dep added) — the format we
/// accept is `X.Y.Z` OR `X.Y.Z-<pre-release>` OR `X.Y.Z+<build>` OR
/// `X.Y.Z-<pre>+<build>`, where X/Y/Z are non-negative integers and
/// pre-release / build segments are dot-separated ASCII alphanumerics.
///
/// Reference: contracts/build-rs-version-override.md; T015 verification.
fn emit_waybill_version_override() {
    println!("cargo:rerun-if-env-changed=WAYBILL_VERSION");
    let Ok(raw) = std::env::var("WAYBILL_VERSION") else {
        // Unset: the version rule of spec 1691 decides.
        write_version_file(&decided_version());
        return;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        panic!(
            "\nWAYBILL_VERSION is set but empty/whitespace — refuse to build.\n\
             Either unset it entirely OR provide a valid SemVer string\n\
             (e.g., `0.2.0-nightly.20260806`).\n"
        );
    }
    if !is_valid_semver(trimmed) {
        panic!(
            "\nWAYBILL_VERSION={trimmed:?} is not a valid SemVer.\n\
             Expected shape: `X.Y.Z` OR `X.Y.Z-<pre>` OR `X.Y.Z+<build>`\n\
             (e.g., `0.2.0`, `0.2.0-nightly.20260806`, `0.2.0-rc.1`).\n\
             See build.rs::is_valid_semver for the exact accepted grammar.\n"
        );
    }
    // Validation passed. Now write the effective value to OUT_DIR for
    // inclusion by `src/lib.rs`. This is the correct cache-invalidation
    // path — `rerun-if-env-changed` re-runs build.rs on env change → new
    // OUT_DIR file → source-file recompile picks up new value.
    write_version_file(trimmed);
}

/// Spec 1691: the version of a build nobody named a version for.
///
/// `build_version::decide` holds the rule. Its one input is whether the
/// workspace is a git checkout of its own, which is whether `<workspace>/.git`
/// exists (a directory, or a file in a linked worktree). Git is not run and
/// no git path is watched: the answer does not depend on the commit, on
/// tags or on the tree's state, so it cannot go stale between builds.
///
/// `.git` itself is deliberately not watched either. Its modification time
/// changes on ordinary git operations, and cargo recompiles the crate
/// whenever this script re-runs (measured: 12 s per commit; see
/// specs/1691-release-without-churn/measurements/experiment.md). The one
/// case that leaves a stale answer is running `git init` in an unpacked
/// source archive after building it.
fn decided_version() -> String {
    println!("cargo:rerun-if-changed=build_version.rs");
    let manifest = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    match build_version::decide(&manifest, is_own_git_checkout()) {
        Ok(v) if is_valid_semver(&v) => v,
        Ok(v) => panic!("\nthe version rule produced {v:?}, which is not SemVer\n"),
        Err(e) => panic!("\n{e}\nSet WAYBILL_VERSION to build anyway.\n"),
    }
}

/// Only the workspace's own repository counts: a source tree unpacked
/// inside some other repository has no `.git` at its own root.
fn is_own_git_checkout() -> bool {
    std::env::var("CARGO_MANIFEST_DIR")
        .ok()
        .map(PathBuf::from)
        .and_then(|dir| dir.parent().map(|workspace| workspace.join(".git").exists()))
        .unwrap_or(false)
}

/// Writes `$OUT_DIR/waybill_version.rs`, which `src/lib.rs` includes.
/// Written only when its content changes.
fn write_version_file(value: &str) {
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR must be set by cargo");
    let dest = PathBuf::from(&out_dir).join("waybill_version.rs");
    let content = format!(
        "// Auto-generated by waybill-version/build.rs. Do not edit.\n\
         // WAYBILL_VERSION when set; otherwise the rule in build_version.rs.\n\
         pub const VERSION: &str = \"{value}\";\n"
    );
    if std::fs::read_to_string(&dest).ok().as_deref() == Some(content.as_str()) {
        return;
    }
    std::fs::write(&dest, content).unwrap_or_else(|e| {
        panic!("failed to write $OUT_DIR/waybill_version.rs at {}: {}", dest.display(), e)
    });
}
