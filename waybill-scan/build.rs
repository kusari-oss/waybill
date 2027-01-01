// Spec 2025: moved from `waybill-cli/build.rs` with the binary tier.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    emit_identity_snapshot();
}

/// Spec 1962 (research R8): the embedded identity snapshot's file list,
/// generated from the snapshot directory, so refreshing the snapshot is a
/// data change: no list of files is kept by hand. Writes
/// `$OUT_DIR/identity_snapshot.rs`, included by
/// `binary/identity/decode.rs`.
///
/// Each file is embedded with every byte inverted, and inverted back when
/// read. The entries' samples are real banners (zlib's
/// `" deflate 1.3.1 Copyright …"`), and stored as written they would make
/// the waybill binary identify those libraries in itself
/// (`waybill-cli/tests/self_scan_guards.rs`, SC-007). An inverted byte is never ASCII,
/// so no banner survives.
fn emit_identity_snapshot() {
    let manifest_dir = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR must be set by cargo"),
    );
    let snapshot = manifest_dir.join("src/binary/identity/snapshot");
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
