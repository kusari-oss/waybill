//! Internal testing utilities shared across the waybill workspace.
//!
//! Only meaningful when consumed from `#[cfg(test)]` code — either
//! src-side `mod tests { ... }` blocks OR integration test binaries
//! under `waybill-cli/tests/`. The module is `pub` (not
//! `#[cfg(test)]`-gated) because integration test binaries import
//! from `waybill` as a normal library dependency and cannot see
//! `#[cfg(test)]`-only items in the parent crate.
//!
//! Non-test callers importing anything from this module get exactly
//! the semantics documented — no side effects beyond what the docs
//! state. There is no reason for production code to reach into these
//! helpers.

pub use waybill_catalog::env_guard;

pub use env_guard::EnvGuard;

/// The `src` directories of the crates that make up the waybill program
/// (spec 2025): this crate's, and every `waybill-*` crate beside it but
/// `waybill-common` (shared with the kernel) and `waybill-ebpf`. A test that
/// guards the program's source walks these, so code that moves between crates
/// stays under it.
pub fn program_src_dirs() -> Vec<std::path::PathBuf> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace root");
    let mut dirs: Vec<std::path::PathBuf> = std::fs::read_dir(root)
        .expect("workspace root")
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.starts_with("waybill-")
                && !matches!(name, "waybill-common" | "waybill-ebpf")
                && p.join("Cargo.toml").is_file()
                && p.join("src").is_dir()
        })
        .map(|p| p.join("src"))
        .collect();
    dirs.sort();
    assert!(dirs.iter().any(|d| d.ends_with("waybill-cli/src")), "no waybill-cli in {dirs:?}");
    dirs
}
