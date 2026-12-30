// build.rs combines:
//   - eBPF bytecode-build coordination (existing)
//   - Milestone 090 — fixture-repo fetch (existing)
//   - Milestone 108 — fingerprint-corpus SHA pin (new)
//
// The eBPF side is mostly a no-op: bytecode is compiled via
// `cargo xtask ebpf` and included via include_bytes_aligned! in
// loader.rs.
//
// The fixture-fetch side reads the pinned `waybill-test-fixtures`
// Git SHA from `<workspace>/tests/fixtures.rev`, ensures the fixture
// repo is cloned at that SHA into a per-host cache, and exposes the
// cache path to test code via the `WAYBILL_FIXTURES_DIR` compile-time
// env var. Cache-warm builds skip the network entirely. See
// specs/090-split-test-fixtures-repo/contracts/fixture-path-helper.md.

use std::path::PathBuf;
use std::process::Command;

const FIXTURE_REPO_URL: &str = "https://github.com/kusari-sandbox/waybill-test-fixtures.git";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    reserve_windows_stack();
    fetch_fixtures();
    emit_identity_snapshot();
}

/// Milestone 850 (#852) — raise the Windows main-thread stack reserve
/// from the PE default of 1 MiB to 8 MiB, matching the Linux default.
///
/// `ScanArgs` carries 85 clap-derived fields. clap's derive expands
/// those into a single `augment_args` function, and a debug build does
/// not reuse stack slots across the per-`Arg` builder temporaries, so
/// the frame grows with every flag the CLI gains. Measured by lowering
/// `ulimit -s` against the binary at the m850 commit:
///
///   debug:    needs > 1000 KiB, fits at 1024 KiB
///   release:  needs > 128 KiB,  fits at 256 KiB
///
/// Both fit under the Linux and macOS 8 MiB defaults. Only the debug
/// figure collides with Windows' 1 MiB PE default, which is why this
/// surfaced in the `scan_windows_smoke` lane (a dev-profile build) and
/// never in a release artifact: `waybill.exe` died with
/// STATUS_STACK_OVERFLOW (0xC00000FD) inside argument parsing, ~15 ms
/// in, before any scan work began.
///
/// Reserve is address space, not committed memory — pages are committed
/// on touch, so the runtime cost of the larger number is zero. Setting
/// it here rather than in `.cargo/config.toml` means it travels with
/// the package: a `cargo install` from outside this checkout reads its
/// own config, but always runs this build script.
fn reserve_windows_stack() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // 8 MiB, matching the Linux `ulimit -s` default.
    match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("msvc") => println!("cargo:rustc-link-arg=/STACK:8388608"),
        // The mingw toolchain takes the reserve through the GNU linker.
        _ => println!("cargo:rustc-link-arg=-Wl,--stack,8388608"),
    }
}

fn fetch_fixtures() {
    let manifest_dir = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR must be set by cargo"),
    );
    let workspace_root = manifest_dir
        .parent()
        .expect("CARGO_MANIFEST_DIR must have a parent (the workspace root)")
        .to_path_buf();
    let pin_path = workspace_root.join("tests").join("fixtures.rev");

    println!("cargo:rerun-if-changed={}", pin_path.display());
    println!("cargo:rerun-if-env-changed=WAYBILL_FIXTURE_CACHE");

    let sha_raw = std::fs::read_to_string(&pin_path).unwrap_or_else(|e| {
        panic!(
            "\nfailed to read fixture-repo pin at {}: {}\n\nThis commit predates the milestone-090 fixture split, OR the pin\nfile is missing. Either:\n  1. Check out a post-090 waybill revision that has tests/fixtures.rev, OR\n  2. Manually create the file with a 40-char hex SHA from\n     {url}\n",
            pin_path.display(),
            e,
            url = FIXTURE_REPO_URL,
        )
    });
    let sha = sha_raw.trim().to_string();
    let valid = sha.len() == 40
        && sha
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
    if !valid {
        panic!("\ntests/fixtures.rev MUST be a 40-char lowercase hex SHA; got {sha:?}\n");
    }

    let cache_parent = resolve_cache_parent();
    let cache_target = cache_parent.join(&sha);

    if cache_target.exists()
        && std::fs::read_dir(&cache_target)
            .map(|d| d.count())
            .unwrap_or(0)
            > 0
    {
        // Cache hit — skip fetch.
        println!(
            "cargo:rustc-env=WAYBILL_FIXTURES_DIR={}",
            cache_target.display()
        );
        return;
    }

    // Cache miss — clone + pin to exact SHA. `resolve_cache_parent`
    // already guarantees the parent directory exists.

    println!("cargo:warning=fetching waybill-test-fixtures @ {sha} (one-time per pin)");

    let cache_target_str = cache_target
        .to_str()
        .expect("cache target path must be UTF-8");

    let clone_status = Command::new("git")
        .args(["clone", FIXTURE_REPO_URL, cache_target_str])
        .status();
    if !matches!(clone_status, Ok(s) if s.success()) {
        let _ = std::fs::remove_dir_all(&cache_target);
        panic!(
            "\nFailed to fetch waybill-test-fixtures revision {sha}:\n    URL:   {url}\n    Cache: {cache}\n    Cause: git clone failed (status {clone_status:?})\n\nWorkaround:\n    1. Verify network access to github.com.\n    2. Manually clone:\n         git clone {url} {cache}\n         git -C {cache} reset --hard {sha}\n    3. Re-run cargo build.\n",
            url = FIXTURE_REPO_URL,
            cache = cache_target.display(),
        );
    }

    // Pin to exact SHA — clone defaults to default-branch HEAD; we
    // want the specific SHA from tests/fixtures.rev for reproducibility
    // across waybill commits.
    let reset_status = Command::new("git")
        .args(["-C", cache_target_str, "reset", "--hard", &sha])
        .status();
    if !matches!(reset_status, Ok(s) if s.success()) {
        let _ = std::fs::remove_dir_all(&cache_target);
        panic!(
            "\nFailed to pin {cache} to revision {sha}:\n    Cause: git reset --hard failed (status {reset_status:?})\n\nThis usually means the SHA isn't reachable from the default branch.\nFix: verify the SHA exists in {url} and is on the\ndefault branch's history.\n",
            cache = cache_target.display(),
            url = FIXTURE_REPO_URL,
        );
    }

    println!(
        "cargo:rustc-env=WAYBILL_FIXTURES_DIR={}",
        cache_target.display()
    );
}

/// Resolve a writable directory to host the fixture-repo cache.
///
/// Resolution order:
/// 1. `WAYBILL_FIXTURE_CACHE` env var (explicit operator override).
/// 2. `$HOME/.cache/waybill/fixtures/` on Unix /
///    `$USERPROFILE/.cache/waybill/fixtures/` on Windows.
/// 3. `$OUT_DIR/waybill-fixtures/` as a defensive fallback when (2)
///    isn't writable — cargo always sets `OUT_DIR` and guarantees it
///    is writable. Triggered in `cross` Docker containers where
///    `HOME=""` produces an unusable path like `/.cache/waybill/...`
///    that the container's root filesystem rejects.
///
/// Returns a path whose parent directory already exists and is
/// writable, so callers can `clone`/`reset` into a subdirectory of it
/// without panicking on permission errors.
fn resolve_cache_parent() -> PathBuf {
    let preferred = std::env::var("WAYBILL_FIXTURE_CACHE")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let home = std::env::var("HOME")
                .ok()
                .or_else(|| std::env::var("USERPROFILE").ok())
                .filter(|s| !s.is_empty())?;
            Some(
                PathBuf::from(home)
                    .join(".cache")
                    .join("waybill")
                    .join("fixtures"),
            )
        });

    if let Some(path) = preferred {
        if std::fs::create_dir_all(&path).is_ok() {
            return path;
        }
        println!(
            "cargo:warning=fixture cache parent {} not writable; falling back to $OUT_DIR/waybill-fixtures/",
            path.display()
        );
    }

    // Fallback: $OUT_DIR is always set by cargo and is writable.
    let out_dir = std::env::var("OUT_DIR")
        .expect("cargo must set OUT_DIR in build.rs");
    let fallback = PathBuf::from(out_dir).join("waybill-fixtures");
    std::fs::create_dir_all(&fallback)
        .expect("OUT_DIR-based fixture cache fallback must be writable");
    fallback
}

/// Spec 1962 (research R8): the embedded identity snapshot's file list,
/// generated from the snapshot directory, so refreshing the snapshot is a
/// data change: no list of files is kept by hand. Writes
/// `$OUT_DIR/identity_snapshot.rs`, included by
/// `scan_fs/binary/identity/decode.rs`.
///
/// Each file is embedded with every byte inverted, and inverted back when
/// read. The entries' samples are real banners (zlib's
/// `" deflate 1.3.1 Copyright …"`), and stored as written they would make
/// the waybill binary identify those libraries in itself
/// (`tests/self_scan_guards.rs`, SC-007). An inverted byte is never ASCII,
/// so no banner survives.
fn emit_identity_snapshot() {
    let manifest_dir = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR must be set by cargo"),
    );
    let snapshot = manifest_dir.join("src/scan_fs/binary/identity/snapshot");
    let libraries = snapshot.join("libraries");
    // A directory: cargo re-runs this when anything under it changes.
    println!("cargo:rerun-if-changed={}", snapshot.display());
    let mut names: Vec<String> = std::fs::read_dir(&libraries)
        .unwrap_or_else(|e| panic!("
failed to read the identity snapshot at {}: {e}
", libraries.display()))
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".json"))
        .collect();
    names.sort();
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR must be set by cargo"));
    let stored = out_dir.join("identity_snapshot");
    std::fs::create_dir_all(&stored).expect("create the identity snapshot's output directory");
    let invert = |from: &std::path::Path, name: &str| -> String {
        let bytes = std::fs::read(from).unwrap_or_else(|e| panic!("\nfailed to read {}: {e}\n", from.display()));
        let to = stored.join(name);
        std::fs::write(&to, bytes.iter().map(|b| !b).collect::<Vec<u8>>()).expect("write an inverted snapshot file");
        to.display().to_string()
    };
    let mut out = String::from("pub(crate) static SNAPSHOT_FILES: &[(&str, &[u8])] = &[\n");
    for name in &names {
        let to = invert(&libraries.join(name), name);
        out.push_str(&format!("    ({name:?}, include_bytes!({to:?})),\n"));
    }
    out.push_str("];\n");
    // Spec 1965: `symbols/`, under names of their own (both directories
    // hold an `index.json`). Absent at commits before the symbol sets.
    let symbols = snapshot.join("symbols");
    let mut symbol_names: Vec<String> = match std::fs::read_dir(&symbols) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".json"))
            .collect(),
        Err(_) => Vec::new(),
    };
    symbol_names.sort();
    out.push_str(&format!("pub(crate) static SNAPSHOT_HAS_SYMBOLS: bool = {};\n", symbols.is_dir()));
    out.push_str("pub(crate) static SNAPSHOT_SYMBOL_FILES: &[(&str, &[u8])] = &[\n");
    for name in &symbol_names {
        let to = invert(&symbols.join(name), &format!("symbols-{name}"));
        out.push_str(&format!("    ({name:?}, include_bytes!({to:?})),\n"));
    }
    out.push_str("];\n");
    // Spec 1967: `cpe/`, the curated CPE pairs, likewise.
    let cpe = snapshot.join("cpe");
    let mut cpe_names: Vec<String> = match std::fs::read_dir(&cpe) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".json"))
            .collect(),
        Err(_) => Vec::new(),
    };
    cpe_names.sort();
    out.push_str(&format!("pub(crate) static SNAPSHOT_HAS_CPE: bool = {};\n", cpe.is_dir()));
    out.push_str("pub(crate) static SNAPSHOT_CPE_FILES: &[(&str, &[u8])] = &[\n");
    for name in &cpe_names {
        let to = invert(&cpe.join(name), &format!("cpe-{name}"));
        out.push_str(&format!("    ({name:?}, include_bytes!({to:?})),\n"));
    }
    out.push_str("];\n");
    let meta = invert(&snapshot.join("snapshot.json"), "snapshot.json.meta");
    out.push_str(&format!("pub(crate) static SNAPSHOT_META: &[u8] = include_bytes!({meta:?});\n"));
    std::fs::write(out_dir.join("identity_snapshot.rs"), out).expect("write identity_snapshot.rs");
}
