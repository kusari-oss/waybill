#![allow(dead_code)] // lifted by scan_cmd wiring at the bottom of this PR.

//! Milestone 133 US1 — content-shape allowlist per FR-005.
//!
//! Files surviving [`classify`] qualify for file-tier emission;
//! every other file is silently skipped (the SBOM doesn't grow). The
//! exclusion list is tighter than a naïve "every binary file": source
//! code / docs / configs are explicitly excluded by extension, AND
//! known package-install path prefixes (`**/node_modules/**`,
//! `**/.cargo/registry/**`, etc.) are stripped via [`build_orphan_exclusion_globs`]
//! because those directories ARE the package-tier reader's domain —
//! we don't double-emit content the package-DB reader already
//! claims.
//!
//! **Allowlist** (FR-005, tightened per FR-022 projection): ELF /
//! PE / Mach-O binary magic; shared libs by extension; archives by
//! extension; lone manifests WITH no adjacent lockfile; exec
//! scripts.
//!
//! **Hard exclusion** (FR-005): source-code / plain-text /
//! structured-config extensions, plus the path-prefix list captured
//! in [`ORPHAN_PATH_EXCLUSIONS`].
//!
//! **Milestone 671** — the hard exclusion for source-code extensions
//! is conditionally bypassed when [`FileInventoryMode::SourceTree`]
//! is active (opt-in). Under that mode, files matching the FR-002
//! 21-extension allowlist ([`super::source_shape::SourceShape`])
//! qualify for a new [`ContentShape::SourceFile`] variant. Docs +
//! structured-config extensions stay excluded under all modes. See
//! `specs/671-file-tier-cpython/` for the full flow.

use std::path::Path;

use globset::{Glob, GlobSetBuilder};

use super::source_shape::{SourceShape, SourceShapeSet};

/// FR-005 content-shape classification for a single file. Variants
/// are mutually exclusive — the classifier picks the first matching
/// shape and returns; downstream emission keys off the variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentShape {
    /// ELF executable / shared object — magic bytes `\x7FELF`.
    ElfBinary,
    /// Windows Portable Executable — `MZ\x90\x00` (DOS stub at file head).
    PeBinary,
    /// Mach-O — 32-bit `\xFE\xED\xFA\xCE` or 64-bit `\xFE\xED\xFA\xCF`
    /// (also handles the reverse-endian variants `\xCE\xFA\xED\xFE`
    /// and `\xCF\xFA\xED\xFE`).
    MachoBinary,
    /// `.so` / `.dylib` / `.dll` by extension when magic didn't classify
    /// as one of the binary variants above (e.g. an empty/stub `.so`).
    SharedLib,
    /// `.jar` / `.war` / `.ear` / generic `.zip` not already opened by
    /// waybill's archive walkers.
    JavaOrArchive,
    /// `.deb` / `.rpm` / `.apk` not already opened by the OS-package
    /// readers.
    OsPackage,
    /// `.tar.gz` / `.tgz` / `.tar.xz` / `.tar.bz2` / `.tar` not already
    /// opened by waybill's archive walkers.
    CompressedArchive,
    /// Lone package manifest with no adjacent lockfile — `package.json`
    /// without sibling `package-lock.json` etc. The adjacent-lockfile
    /// check is performed inside [`classify`] before this variant
    /// returns.
    LoneManifest,
    /// Any file with `#!` magic in its first two bytes (executable bit
    /// not enforced — image rootfs scans frequently lose POSIX perms in
    /// transit, and a shebang is signal enough).
    ExecScript,
    /// **Milestone 671** — a file matching the FR-002 21-extension
    /// source-code allowlist ([`super::source_shape::SourceShape`]).
    /// This variant is emitted ONLY when the caller passes a
    /// [`super::FileInventoryMode::SourceTree`] mode value to
    /// [`classify`] AND the file's extension is (a) in the FR-002
    /// allowlist AND (b) not filtered out by the mode's optional
    /// restriction subset. Under the DEFAULT ([`Orphan`]/[`Off`]/[`Full`])
    /// modes this variant is never produced — the `EXCLUDED_EXTENSIONS`
    /// check at [`classify`] short-circuits to `None` for source-code
    /// extensions, preserving pre-m671 byte-identity (FR-007).
    ///
    /// Wired into [`classify`] by T007. Downstream emission
    /// (walker + reconciler + emitters) treats this variant the same
    /// as other file-tier variants — SHA-256 + path-evidence, no PURL.
    ///
    /// [`Orphan`]: super::FileInventoryMode::Orphan
    /// [`Off`]: super::FileInventoryMode::Off
    /// [`Full`]: super::FileInventoryMode::Full
    SourceFile,
}

/// FR-005 path-prefix exclusion list. Known package install roots
/// where the package-tier reader knows the package identity via
/// PURL but hasn't yet been extended to emit per-file path coverage.
/// These directories' contents are silently skipped by [`classify`]
/// regardless of content shape — pragmatic stop-gap until US2
/// reader expansion (milestone 134+) fills in `evidence.occurrences[]`
/// for those readers.
///
/// Glob-matched via `globset::GlobSet`. The leading `**/` makes
/// each pattern rootfs-anchored — accepts e.g. `usr/share/dotnet/...`
/// AND `opt/some-app/usr/share/dotnet/...`.
pub const ORPHAN_PATH_EXCLUSIONS: &[&str] = &[
    "**/dotnet/packs/**",
    "**/dotnet/shared/**",
    "**/dotnet/sdk/**",
    "**/dotnet/store/**",
    "**/usr/share/dotnet/**",
    "**/node_modules/**",
    "**/lib/python*/site-packages/**",
    "**/.cargo/registry/**",
    "**/ruby/gems/**",
    "**/jvm/openjdk*/lib/**",
];

/// FR-005 content-shape EXCLUSION list — extensions of files that
/// MUST NOT be emitted as file-tier components regardless of any
/// other classification. Matches case-insensitively against the final
/// component of the file's name.
const EXCLUDED_EXTENSIONS: &[&str] = &[
    // Source code
    "rs", "py", "go", "c", "cpp", "cc", "cxx", "h", "hpp", "cs", "java", "js", "ts", "jsx", "tsx",
    "rb", "php", "swift", "kt", "kts", "scala", "clj", "ex", "exs", "erl", "lua", "pl", "pm",
    // Plain text / docs
    "md", "txt", "rst", "adoc", "asciidoc", "tex",
    // Structured config
    "json", "yaml", "yml", "toml", "ini", "conf", "cfg",
    // XML — *only* when it's not one of the known archive shapes (jar/war/ear are
    // ZIP-archives and their classification is by-extension above, NOT here, so
    // raw `.xml` falls through to this exclusion).
    "xml",
    // Build configs (separate set to make intent clear in code)
    "Dockerfile", "Makefile", "Rakefile", "Gemfile",
    // CI/scaffolding
    "lock", "sum", "list",
];

/// Lone-manifest filenames that qualify for FR-005's lone-manifest
/// classification IF and only if the FR-005 adjacent-lockfile check
/// at the call site fails to find a sibling lockfile.
const LONE_MANIFEST_FILENAMES: &[&str] = &[
    "package.json",
    "Cargo.toml",
    "pom.xml",
    "requirements.txt",
    "Gemfile",
    "go.mod",
];

/// Lockfile filenames whose presence in the same directory (or for
/// `Cargo.lock`, any parent up to the workspace root) disqualifies
/// the manifest from `LoneManifest` classification.
const SIBLING_LOCKFILES_BY_MANIFEST: &[(&str, &[&str])] = &[
    (
        "package.json",
        &["package-lock.json", "yarn.lock", "pnpm-lock.yaml"],
    ),
    ("Cargo.toml", &["Cargo.lock"]),
    ("requirements.txt", &["requirements-freeze.txt", "pyproject.toml"]),
    ("Gemfile", &["Gemfile.lock"]),
    ("go.mod", &["go.sum"]),
];

/// Build the path-prefix exclusion `GlobSet` once per scan. Failure
/// to compile any pattern returns an empty `GlobSet` — fail-open
/// here because the patterns are checked-in constants and a build
/// failure at runtime would silently disable the exclusion list.
/// We log via `tracing::warn!` instead, then return the empty set.
pub fn build_orphan_exclusion_globs() -> globset::GlobSet {
    let mut builder = GlobSetBuilder::new();
    for pat in ORPHAN_PATH_EXCLUSIONS {
        match Glob::new(pat) {
            Ok(glob) => {
                builder.add(glob);
            }
            Err(err) => {
                tracing::warn!(
                    target: "waybill::scan_fs::file_tier::content_shape",
                    pattern = pat,
                    error = %err,
                    "orphan-exclusion glob failed to compile; entry skipped"
                );
            }
        }
    }
    builder.build().unwrap_or_else(|err| {
        tracing::warn!(
            target: "waybill::scan_fs::file_tier::content_shape",
            error = %err,
            "orphan-exclusion GlobSet failed to build; falling back to empty set"
        );
        globset::GlobSet::empty()
    })
}

/// FR-005 classifier. Returns `Some(ContentShape)` when the file
/// qualifies for file-tier emission; `None` when it should be
/// skipped (excluded by extension, by path prefix, or by absence of
/// any matching shape).
///
/// The classifier is a PURE FUNCTION (no I/O on `rel_path`,
/// `rootfs_root`, or `exclusion_globs`); the SHA-256 hashing and
/// adjacent-lockfile filesystem probes happen in the caller
/// (`walker.rs`). This keeps the function unit-testable without
/// touching the filesystem and lets the walker batch I/O.
///
/// **Milestone 671**: this is a thin wrapper around
/// [`classify_with_source_tree`] with `source_tree_restriction = None`,
/// preserving pre-m671 byte-identity for every existing call site.
/// The walker (T008) invokes the extended function directly when
/// `--file-inventory=source-tree` is active.
pub fn classify(
    rel_path: &Path,
    head_bytes: &[u8],
    exclusion_globs: &globset::GlobSet,
    lockfile_check: impl FnOnce() -> bool,
) -> Option<ContentShape> {
    classify_with_source_tree(rel_path, head_bytes, exclusion_globs, lockfile_check, None)
}

/// Milestone 671 extension of [`classify`] with an optional
/// source-tree bypass. Existing byte-identity is preserved when
/// `source_tree_restriction = None`.
///
/// Parameter semantics:
/// - `source_tree_restriction = None` — `--file-inventory=source-tree`
///   is NOT active; classifier behaves byte-identically to pre-m671.
///   Source-code extensions (`.py`, `.c`, etc.) get shape-skipped by
///   the m133 [`EXCLUDED_EXTENSIONS`] check.
/// - `source_tree_restriction = Some(None)` — mode is active with
///   no restriction; every FR-002 21-extension source-code file
///   classifies as [`ContentShape::SourceFile`] instead of being
///   shape-skipped.
/// - `source_tree_restriction = Some(Some(&set))` — mode is active
///   with a restriction subset; only extensions in `set` classify
///   as `SourceFile`; the remainder (still FR-002 allowlist members
///   but not in the operator's subset) get shape-skipped like the
///   default mode.
///
/// **Non-source extensions stay hard-excluded under all modes** —
/// docs (`.md`, `.rst`), configs (`.toml`, `.yaml`, `.json`),
/// build-glue (`Dockerfile`, `Makefile`) always shape-skip. The mode
/// carve-out is limited to the FR-002 21-extension source-code set.
pub fn classify_with_source_tree(
    rel_path: &Path,
    head_bytes: &[u8],
    exclusion_globs: &globset::GlobSet,
    lockfile_check: impl FnOnce() -> bool,
    source_tree_restriction: Option<Option<&SourceShapeSet>>,
) -> Option<ContentShape> {
    // 1. Path-prefix exclusion list. Anything under `**/node_modules/**`
    //    or `**/.cargo/registry/**` etc. is package-tier territory —
    //    silently skip regardless of shape (INCLUDING SourceTree mode
    //    — package-DB readers own that content; m133 FR-011 dedupe
    //    otherwise handles the overlap, but path-prefix stripping
    //    stays authoritative for the well-known package roots).
    if exclusion_globs.is_match(rel_path) {
        return None;
    }

    // 2. Extension-based hard exclusion (source code / docs / configs).
    //    Compare case-insensitively against the file's extension.
    let lower_filename = rel_path
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase());
    if let Some(name) = lower_filename.as_deref() {
        if EXCLUDED_EXTENSIONS.iter().any(|ext| {
            // Match full filename for extensionless build configs
            // (Dockerfile, Makefile, Rakefile, Gemfile).
            ext.eq_ignore_ascii_case(name) ||
            // Match dot-extension for source / docs / configs.
            (name.ends_with(&format!(".{}", ext.to_ascii_lowercase())))
        }) {
            // Special case: lone manifests are excluded from the
            // hard exclusion (we WANT to classify them as
            // `LoneManifest` when there's no adjacent lockfile).
            // Check separately below.
            let is_lone_candidate = rel_path
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| LONE_MANIFEST_FILENAMES.contains(&s))
                .unwrap_or(false);
            if !is_lone_candidate {
                // Milestone 671: check the source-tree mode-gated
                // bypass BEFORE returning None. Only source-code
                // extensions in the FR-002 allowlist qualify — docs
                // / configs / build-glue stay shape-skipped even
                // under SourceTree mode.
                if let Some(restriction) = source_tree_restriction {
                    if let Some(shape) = source_shape_for_filename(name) {
                        // Restriction check: None → all shapes eligible;
                        // Some(set) → shape must be in the set.
                        let allowed = match restriction {
                            None => true,
                            Some(set) => set.contains(&shape),
                        };
                        if allowed {
                            return Some(ContentShape::SourceFile);
                        }
                    }
                }
                return None;
            }
        }
    }

    // 3. Magic-number probe (highest signal): ELF / PE / Mach-O.
    if let Some(shape) = magic_classify(head_bytes) {
        return Some(shape);
    }

    // 4. Extension-based positive classification when magic didn't fire.
    if let Some(name) = lower_filename.as_deref() {
        if name.ends_with(".so")
            || name.contains(".so.") // versioned (libfoo.so.1, .so.1.2.3)
            || name.ends_with(".dylib")
            || name.ends_with(".dll")
        {
            return Some(ContentShape::SharedLib);
        }
        if name.ends_with(".jar")
            || name.ends_with(".war")
            || name.ends_with(".ear")
            || name.ends_with(".zip")
        {
            return Some(ContentShape::JavaOrArchive);
        }
        if name.ends_with(".deb")
            || name.ends_with(".rpm")
            || name.ends_with(".apk")
            || name.ends_with(".ipk")
        {
            // Milestone 169 (T004, closes #500): `.ipk` = Yocto/OpenWrt
            // opkg-produced package archive. Modern format is
            // gzip(tar{debian-binary, control.tar.gz, data.tar.gz})
            // per research §R2. Reader lives at
            // `scan_fs/package_db/ipk_file.rs`.
            return Some(ContentShape::OsPackage);
        }
        if name.ends_with(".tar.gz")
            || name.ends_with(".tgz")
            || name.ends_with(".tar.xz")
            || name.ends_with(".tar.bz2")
            || name.ends_with(".tar")
        {
            return Some(ContentShape::CompressedArchive);
        }
    }

    // 5. Lone manifest with FR-005 adjacent-lockfile check.
    let is_lone_candidate = rel_path
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| LONE_MANIFEST_FILENAMES.contains(&s))
        .unwrap_or(false);
    if is_lone_candidate {
        // Caller's closure performs the I/O-bound sibling check;
        // returns `true` when a lockfile is found (NOT lone).
        if !lockfile_check() {
            return Some(ContentShape::LoneManifest);
        }
        return None;
    }

    // 6. Executable script: first two bytes `#!`.
    if head_bytes.len() >= 2 && head_bytes[0] == b'#' && head_bytes[1] == b'!' {
        return Some(ContentShape::ExecScript);
    }

    // 7. No match — silently skip.
    None
}

/// Return the lockfile names that disqualify a given manifest name
/// from `LoneManifest` classification. Used by the walker to drive
/// the adjacent-lockfile probe. Empty slice for manifests with no
/// FR-005 sibling-lockfile rule.
pub fn sibling_lockfiles_for(manifest_filename: &str) -> &'static [&'static str] {
    for (mname, locks) in SIBLING_LOCKFILES_BY_MANIFEST {
        if *mname == manifest_filename {
            return locks;
        }
    }
    &[]
}

/// `pom.xml` is special: there's no Maven lockfile, but the
/// presence of a `target/` build-output sibling means "real build,
/// not vendored source-tree signal". Caller probes for the
/// directory; this helper just exposes the name string.
pub const POM_BUILD_OUTPUT_DIR: &str = "target";

/// Milestone 671 T007 helper — resolve a lowercase filename to its
/// [`SourceShape`] if the extension is in the FR-002 allowlist.
/// Filename must already be lowercase (the caller does this once in
/// [`classify_with_source_tree`] to avoid repeated allocation).
///
/// Uses `Path::extension`-equivalent logic: takes the substring after
/// the LAST `.`. Files with no extension return `None`. Multi-dot
/// filenames (e.g., `foo.tar.gz`) resolve on the final extension only
/// (`gz` → not in FR-002 → `None`).
fn source_shape_for_filename(lower_filename: &str) -> Option<SourceShape> {
    let ext = lower_filename.rsplit_once('.')?.1;
    SourceShape::from_extension(ext)
}

fn magic_classify(head: &[u8]) -> Option<ContentShape> {
    if head.len() >= 4 && &head[0..4] == b"\x7FELF" {
        return Some(ContentShape::ElfBinary);
    }
    if head.len() >= 2 && &head[0..2] == b"MZ" {
        return Some(ContentShape::PeBinary);
    }
    if head.len() >= 4 {
        let m = &head[0..4];
        if m == b"\xFE\xED\xFA\xCE"
            || m == b"\xFE\xED\xFA\xCF"
            || m == b"\xCE\xFA\xED\xFE"
            || m == b"\xCF\xFA\xED\xFE"
        {
            return Some(ContentShape::MachoBinary);
        }
    }
    None
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn empty_globs() -> globset::GlobSet {
        globset::GlobSet::empty()
    }

    #[test]
    fn elf_binary_magic_classifies() {
        let g = empty_globs();
        let shape = classify(
            &PathBuf::from("opt/custom/tool"),
            b"\x7FELF\x02\x01\x01\x00",
            &g,
            || false,
        );
        assert_eq!(shape, Some(ContentShape::ElfBinary));
    }

    #[test]
    fn pe_binary_magic_classifies() {
        let g = empty_globs();
        let shape = classify(
            &PathBuf::from("opt/tools/foo.exe"),
            b"MZ\x90\x00\x03\x00\x00\x00",
            &g,
            || false,
        );
        assert_eq!(shape, Some(ContentShape::PeBinary));
    }

    #[test]
    fn macho_binary_magic_classifies() {
        let g = empty_globs();
        let shape = classify(
            &PathBuf::from("usr/local/bin/foo"),
            b"\xFE\xED\xFA\xCF\x07\x00\x00\x01",
            &g,
            || false,
        );
        assert_eq!(shape, Some(ContentShape::MachoBinary));
    }

    #[test]
    fn versioned_shared_lib_classifies() {
        let g = empty_globs();
        let shape = classify(&PathBuf::from("usr/lib/libfoo.so.1.2"), &[], &g, || false);
        assert_eq!(shape, Some(ContentShape::SharedLib));
    }

    #[test]
    fn rust_source_file_skipped() {
        let g = empty_globs();
        let shape = classify(&PathBuf::from("app/src/main.rs"), b"fn main()", &g, || false);
        assert_eq!(shape, None);
    }

    #[test]
    fn yaml_config_skipped() {
        let g = empty_globs();
        let shape = classify(&PathBuf::from("etc/foo.yaml"), b"a:", &g, || false);
        assert_eq!(shape, None);
    }

    #[test]
    fn lone_manifest_no_adjacent_lockfile_classifies() {
        let g = empty_globs();
        let shape = classify(
            &PathBuf::from("app/Cargo.toml"),
            b"[package]",
            &g,
            || false, // no lockfile
        );
        assert_eq!(shape, Some(ContentShape::LoneManifest));
    }

    #[test]
    fn manifest_with_adjacent_lockfile_skipped() {
        let g = empty_globs();
        let shape = classify(
            &PathBuf::from("app/Cargo.toml"),
            b"[package]",
            &g,
            || true, // lockfile present
        );
        assert_eq!(shape, None);
    }

    #[test]
    fn shebang_script_classifies() {
        let g = empty_globs();
        let shape = classify(&PathBuf::from("usr/local/bin/run"), b"#!/bin/sh\n", &g, || {
            false
        });
        assert_eq!(shape, Some(ContentShape::ExecScript));
    }

    #[test]
    fn jar_classifies_as_archive() {
        let g = empty_globs();
        let shape = classify(&PathBuf::from("opt/app.jar"), &[], &g, || false);
        assert_eq!(shape, Some(ContentShape::JavaOrArchive));
    }

    #[test]
    fn deb_classifies_as_os_package() {
        let g = empty_globs();
        let shape = classify(
            &PathBuf::from("tmp/foo_1.0_amd64.deb"),
            &[],
            &g,
            || false,
        );
        assert_eq!(shape, Some(ContentShape::OsPackage));
    }

    #[test]
    fn tarball_classifies_as_compressed_archive() {
        let g = empty_globs();
        let shape = classify(
            &PathBuf::from("opt/foo-1.0.tar.gz"),
            &[],
            &g,
            || false,
        );
        assert_eq!(shape, Some(ContentShape::CompressedArchive));
    }

    #[test]
    fn path_prefix_exclusion_skips_dotnet_packs() {
        let globs = build_orphan_exclusion_globs();
        // ELF magic + path under dotnet/packs/ → skip.
        let shape = classify(
            &PathBuf::from("usr/share/dotnet/packs/Microsoft.NETCore.App.Runtime.linux-musl-x64/8.0.27/runtimes/linux-musl-x64/lib/net8.0/System.Diagnostics.Tools.dll"),
            b"MZ\x90\x00",
            &globs,
            || false,
        );
        assert_eq!(shape, None);
    }

    #[test]
    fn path_prefix_exclusion_skips_node_modules() {
        let globs = build_orphan_exclusion_globs();
        let shape = classify(
            &PathBuf::from("app/node_modules/.bin/express"),
            b"\x7FELF",
            &globs,
            || false,
        );
        assert_eq!(shape, None);
    }

    #[test]
    fn path_prefix_exclusion_skips_cargo_registry() {
        let globs = build_orphan_exclusion_globs();
        let shape = classify(
            &PathBuf::from("root/.cargo/registry/src/index.crates.io/serde-1.0.0/Cargo.toml"),
            b"[package]",
            &globs,
            || false,
        );
        assert_eq!(shape, None);
    }

    #[test]
    fn sibling_lockfile_lookup_for_known_manifest_returns_nonempty_slice() {
        assert_eq!(
            sibling_lockfiles_for("package.json"),
            &["package-lock.json", "yarn.lock", "pnpm-lock.yaml"]
        );
        assert_eq!(sibling_lockfiles_for("Cargo.toml"), &["Cargo.lock"]);
        assert_eq!(sibling_lockfiles_for("Gemfile"), &["Gemfile.lock"]);
    }

    #[test]
    fn sibling_lockfile_lookup_for_unknown_manifest_returns_empty_slice() {
        assert!(sibling_lockfiles_for("notarealmanifest.toml").is_empty());
    }

    #[test]
    fn build_orphan_exclusion_globs_compiles_all_patterns() {
        let g = build_orphan_exclusion_globs();
        assert!(g.is_match("foo/dotnet/packs/bar"));
        assert!(g.is_match("foo/node_modules/baz"));
        assert!(g.is_match("foo/lib/python3.11/site-packages/qux"));
    }

    // -----------------------------------------------------------------
    // Milestone 671 T007: source-tree classifier bypass
    // -----------------------------------------------------------------

    /// FR-007 byte-identity: default-mode (source_tree_restriction=None)
    /// preserves pre-m671 behavior. `.py` returns None (hard-excluded).
    #[test]
    fn m671_default_mode_shape_skips_py() {
        let g = build_orphan_exclusion_globs();
        let shape = classify_with_source_tree(
            &PathBuf::from("app/src/main.py"),
            b"import os",
            &g,
            || false,
            None,
        );
        assert_eq!(shape, None, "default mode must shape-skip .py source");
    }

    /// SC-001 / FR-002: SourceTree mode without restriction surfaces
    /// every FR-002 allowlist extension as `SourceFile`.
    #[test]
    fn m671_source_tree_no_restriction_emits_py_c_h_as_sourcefile() {
        let g = build_orphan_exclusion_globs();
        for path in [
            "app/main.py",
            "src/foo.c",
            "include/bar.h",
            "lib/baz.cpp",
            "app/quux.rs",
        ] {
            let shape = classify_with_source_tree(
                &PathBuf::from(path),
                b"whatever",
                &g,
                || false,
                Some(None),
            );
            assert_eq!(
                shape,
                Some(ContentShape::SourceFile),
                "SourceTree mode (no restriction) must surface {path} as SourceFile"
            );
        }
    }

    /// FR-009 / SC-006: restriction subset filters out non-listed
    /// extensions. `.py` allowed; `.c` filtered.
    #[test]
    fn m671_source_tree_restriction_filters_out_non_listed_extensions() {
        let g = build_orphan_exclusion_globs();
        let mut restriction = SourceShapeSet::new();
        restriction.insert(SourceShape::Py);
        // .py allowed → SourceFile.
        let py_shape = classify_with_source_tree(
            &PathBuf::from("app/main.py"),
            b"",
            &g,
            || false,
            Some(Some(&restriction)),
        );
        assert_eq!(py_shape, Some(ContentShape::SourceFile));
        // .c not in restriction → shape-skipped.
        let c_shape = classify_with_source_tree(
            &PathBuf::from("src/foo.c"),
            b"",
            &g,
            || false,
            Some(Some(&restriction)),
        );
        assert_eq!(c_shape, None,
            ".c must be shape-skipped when restriction is Py-only");
    }

    /// FR-002 scope-limitation: docs / configs / build-glue stay
    /// shape-skipped even under SourceTree mode. Only source-code
    /// extensions in the FR-002 allowlist qualify.
    #[test]
    fn m671_source_tree_still_excludes_docs_and_configs() {
        let g = build_orphan_exclusion_globs();
        // .md is a doc; not in FR-002. Under any mode → None.
        for restriction in [None, Some(None), Some(None)] {
            let shape = classify_with_source_tree(
                &PathBuf::from("README.md"),
                b"# Hello",
                &g,
                || false,
                restriction,
            );
            assert_eq!(shape, None,
                "docs must never surface under SourceTree mode (restriction={restriction:?})");
        }
        // Config extensions: .yaml, .toml, .json — all excluded.
        for path in ["config.yaml", "Cargo.toml", "package-lock.json"] {
            let shape = classify_with_source_tree(
                &PathBuf::from(path),
                b"",
                &g,
                || false,
                Some(None),
            );
            assert!(
                shape != Some(ContentShape::SourceFile),
                "{path} must not classify as SourceFile"
            );
        }
    }

    /// T007 helper: `source_shape_for_filename` handles multi-dot
    /// paths + case-insensitivity + no-extension files.
    #[test]
    fn source_shape_for_filename_edge_cases() {
        assert_eq!(source_shape_for_filename("main.py"), Some(SourceShape::Py));
        // Multi-dot: only the last extension matters. `foo.tar.gz` →
        // `gz` → not in FR-002 → None.
        assert_eq!(source_shape_for_filename("foo.tar.gz"), None);
        // No extension → None.
        assert_eq!(source_shape_for_filename("makefile"), None);
        // Empty → None.
        assert_eq!(source_shape_for_filename(""), None);
        // Note: caller lowercase-normalizes before calling.
    }
}
