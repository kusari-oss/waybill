//! The options the scan hands each reader through `CatalogContext` (spec 2025:
//! moved from each reader's module, so a reader crate and the scanner share
//! them without depending on each other).

use std::collections::BTreeSet;
use std::time::Duration;

use serde::Serialize;

/// The reader's options (spec 1690). Filled where the `CatalogContext` is
/// built; this module names none of the variables they travel in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GradleOptions {
    /// `--gradle-resolve`: run the wrapper for transitive dependencies.
    pub resolve: bool,
    /// `--gradle-resolve-buildscript`.
    pub resolve_buildscript: bool,
    /// `--gradle-daemon`: do not pass `--no-daemon`.
    pub daemon: bool,
    /// `--gradle-timeout-secs`.
    pub timeout_secs: u64,
    /// `--gradle-extra-configurations`.
    pub extra_configurations: Vec<String>,
    /// `--gradle-host-cache` (spec 1987, #2120): read the host's Gradle cache.
    pub host_cache: bool,
}

impl GradleOptions {
    /// Everything off, the default timeout.
    pub const OFF: GradleOptions = GradleOptions {
        resolve: false,
        resolve_buildscript: false,
        daemon: false,
        timeout_secs: 300,
        extra_configurations: Vec::new(),
        host_cache: false,
    };
}

impl Default for GradleOptions {
    fn default() -> Self {
        Self::OFF
    }
}

/// [`GradleOptions::OFF`] with a `'static` address, for a context that
/// borrows its options: a test's, and the resolved phase's (spec 1700).
pub static OPTIONS_OFF: GradleOptions = GradleOptions::OFF;

/// Milestone 144: per-scan configuration bundle for the standalone-`.rpm`
/// reader. Constructed once per scan from `ScanArgs` and threaded into
/// every `read()` / `parse_rpm_file()` call.
#[derive(Clone, Debug)]
pub struct RpmReaderConfig {
    /// Per-file size cap, in bytes. Files larger than this are skipped
    /// with a `SkipReason::SizeCapExceeded` WARN. Default:
    /// `DEFAULT_RPM_FILE_BYTES` (512 MiB).
    pub cap_bytes: u64,

    /// Operator-supplied distro identifier (from `--rpm-distro <ID>`).
    /// When `Some(s)`, overrides ALL other distro sources for
    /// vendor-slug resolution. Value MUST be non-empty + lowercased by
    /// the caller (clap value_parser enforces this).
    pub distro_override: Option<String>,
}

impl Default for RpmReaderConfig {
    fn default() -> Self {
        Self {
            cap_bytes: DEFAULT_RPM_FILE_BYTES,
            distro_override: None,
        }
    }
}

/// The configuration of a scan that sets neither flag (spec 1694): a
/// context built in a test, and the resolved phase's (spec 1700).
pub static CONFIG_DEFAULT: RpmReaderConfig =
    RpmReaderConfig { cap_bytes: DEFAULT_RPM_FILE_BYTES, distro_override: None };

/// The Go reader's options that flags set (spec 1694). Read once where the
/// scan's context is built (`catalog/context.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoOptions {
    /// `WAYBILL_NO_GO_PROXY_FETCH`.
    pub no_proxy_fetch: bool,
    /// `WAYBILL_WARM_GO_CACHE_MODE` (`--warm-go-cache`).
    pub warm_cache_mode: CacheWarmingMode,
    /// `WAYBILL_WARM_GO_CACHE_CONCURRENCY`; 4 when unset or unreadable.
    pub warm_cache_concurrency: u32,
    /// Spec 1990 (#2129): `--go-host-cache` on a directory scan
    /// (`WAYBILL_GO_HOST_CACHE`).
    pub host_cache: bool,
}

/// No flag set: a context built in a test, and the resolved phase's
/// (spec 1700).
pub static GO_OPTIONS_OFF: GoOptions = GoOptions {
    no_proxy_fetch: false,
    warm_cache_mode: CacheWarmingMode::Off,
    warm_cache_concurrency: 4,
    host_cache: false,
};

/// Effective cache-warming mode after CLI + `--offline` reconciliation.
///
/// Set once at CLI parse time from the `--warm-go-cache` flag (`Off`
/// or `PerWorkspace`). If `--offline` is also set + user picked
/// `PerWorkspace`, the mode is upgraded to `OfflineInhibited` before
/// the warmer would have run.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CacheWarmingMode {
    /// Default. No warming performed. C117 (`waybill:go-transitive-
    /// fallback-count`) reflects whatever state the operator's env is
    /// in.
    Off,
    /// One `go mod download` invocation per discovered `go.mod`
    /// workspace before the transitive resolver runs.
    PerWorkspace,
    /// Internal-only variant. Set when the operator requested
    /// `--warm-go-cache=per-workspace` but `--offline` is also set.
    /// The warmer skips all work; the C118 annotation surfaces the
    /// override for operator awareness (FR-003 + FR-011).
    OfflineInhibited,
}

impl CacheWarmingMode {
    /// Wire-string value for the FR-011 doc-scope annotation.
    pub fn as_wire_str(&self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::PerWorkspace => "per-workspace",
            Self::OfflineInhibited => "offline-inhibited",
        }
    }
}

/// Spec 1697: the Helm reader's options. Built once per scan from the
/// environment in `catalog/context.rs`; this file reads no variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelmOptions {
    /// Whether to shell out to `helm template` (`--helm-render`).
    pub render: HelmRenderMode,
    /// How long one `helm template` run may take (milestone 203, FR-002).
    pub timeout: Duration,
}

/// No rendering, the default timeout: a context built outside a scan (a
/// test's, and the resolved phase's, spec 1700).
pub static HELM_OPTIONS_OFF: HelmOptions = HelmOptions { render: HelmRenderMode::Off, timeout: DEFAULT_RENDER_TIMEOUT };

/// Milestone 188 (#455) — CLI-mode selector for the optional `helm
/// template` shell-out. See `--helm-render` flag on `ScanArgs` +
/// contracts/cli-flags.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HelmRenderMode {
    /// Default. waybill does NOT invoke the `helm` binary. Extraction
    /// runs unrendered per FR-013.
    #[default]
    Off,
    /// Operator passed `--helm-render`. waybill attempts to shell out
    /// to `helm template <chart-dir>`; on failure (missing binary,
    /// non-zero exit, timeout), falls back to Off behavior per FR-012.
    OptIn,
}

/// The scan's cargo options: the configurations given, in command-line order,
/// and whether the host's cargo home may be read (spec 1988,
/// `--cargo-host-cache`).
#[derive(Debug, Default)]
pub struct CargoOptions {
    pub configurations: Vec<CargoBuildConfig>,
    pub host_cache: bool,
}

/// No configuration, and no host read (archive members, tests, other commands).
pub static CARGO_OPTIONS_OFF: CargoOptions = CargoOptions { configurations: Vec::new(), host_cache: false };

/// Per-file size cap default (milestone 144). Raised from the
/// pre-144 200 MB to accommodate Yocto debug RPMs (kernel-dbg ~280 MB,
/// gcc-dbg ~380 MB) which were silently dropped by the old cap. The
/// cap is now operator-overridable via `--max-rpm-bytes <N>` (clap
/// flag wired through `RpmReaderConfig.cap_bytes`).
pub const DEFAULT_RPM_FILE_BYTES: u64 = 512 * 1024 * 1024;

/// The render timeout when nothing sets one.
pub const DEFAULT_RENDER_TIMEOUT: Duration = Duration::from_secs(60);

/// One `--cargo-build-args` value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoBuildConfig {
    pub package: String,
    pub target: Option<String>,
    pub features: BTreeSet<String>,
    pub no_default_features: bool,
    pub all_features: bool,
    /// The value as given, for the record.
    pub args: String,
}

/// How the caller invoked waybill — image-tarball extraction vs. plain
/// directory. Drives scan-mode-aware scoping decisions like npm-internals
/// inclusion (feature 005 US1): `Image` includes npm's own internal
/// packages because the container IS the target; `Path` excludes them
/// because the target is the application, not the tooling that installed
/// its dependencies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScanMode {
    /// `waybill sbom scan --path <dir>` — target is an application source tree.
    Path,
    /// `waybill sbom scan --image <tarball>` — target is a full container filesystem.
    Image,
}

/// The file tier's options for one scan (spec 1700): built and validated
/// once, before the scan, and read by every run of the file tier (the
/// scan's and each opened archive's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTierOptions {
    /// `--file-inventory`, with `--file-inventory-source-shapes` folded
    /// into `SourceTree`.
    pub mode: FileInventoryMode,
    /// `--file-inventory-size-limit`.
    pub size_limit_bytes: u64,
    /// #934: honour the default-descent skip set (`build/`, `dist/`, …):
    /// `true` for a directory scan, `false` for an image rootfs.
    pub skip_build_dirs: bool,
}

impl FileTierOptions {
    /// No file tier: a context built outside a scan.
    pub const OFF: FileTierOptions =
        FileTierOptions { mode: FileInventoryMode::Off, size_limit_bytes: 0, skip_build_dirs: true };

    /// The options from the flags. An unknown mode, or a shape
    /// restriction under any mode but `source-tree`, is an error; the
    /// texts are the ones the scan command has always printed.
    pub fn from_flags(
        mode: &str,
        source_shapes: Option<crate::source_shape::SourceShapeSet>,
        size_limit_bytes: u64,
        image_scan: bool,
    ) -> Result<Self, String> {
        let parsed = FileInventoryMode::parse(mode).ok_or_else(|| {
            format!("--file-inventory expects one of: off, orphan, full, source-tree (got: {mode:?})")
        })?;
        let mode = match (parsed, source_shapes) {
            (FileInventoryMode::SourceTree { .. }, restriction) => FileInventoryMode::SourceTree { restriction },
            (_, Some(_)) => {
                return Err(format!(
                    "--file-inventory-source-shapes is only meaningful when \
                     --file-inventory=source-tree (got: --file-inventory={mode:?}). \
                     See specs/671-file-tier-cpython/contracts/source_shape_restriction.md."
                ));
            }
            (other, None) => other,
        };
        Ok(FileTierOptions { mode, size_limit_bytes, skip_build_dirs: !image_scan })
    }
}

/// Operator-facing file-inventory mode per FR-015. Wired through
/// from the `--file-inventory` CLI flag to the orphan walker.
///
/// **Milestone 671**: added [`FileInventoryMode::SourceTree`] variant.
/// Because the new variant carries an `Option<SourceShapeSet>` (a
/// `BTreeSet`, not `Copy`), the enum no longer derives `Copy`.
/// Existing call sites in `scan_cmd.rs` compare via `!=` /  `match`
/// / borrow — no by-value dispatch broke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileInventoryMode {
    /// **Default (US1.B)**: no file-tier emission. Preserves
    /// byte-identity with pre-milestone-133 SBOMs. US1.C flips
    /// this default to [`FileInventoryMode::Orphan`].
    Off,
    /// **US1.C default (planned)**: emit file-tier components for
    /// content surviving the FR-005 allowlist AND failing the
    /// FR-011 hybrid dedupe.
    Orphan,
    /// **US3**: emit a file-tier component for every regular file
    /// surviving the FR-005 allowlist, regardless of dedupe
    /// coverage. Used by forensic / compliance consumers cataloguing
    /// every hash on disk.
    Full,
    /// **Milestone 671** — surfaces source-code file extensions
    /// (`.py`, `.c`, `.h`, etc., per `crate::source_shape::SourceShape::ALL`)
    /// as file-tier components. Opt-in only; default-mode byte-
    /// identity preserved (FR-007).
    ///
    /// - `restriction: None` → all 21 FR-002 shapes eligible.
    /// - `restriction: Some(set)` → only shapes in the set are
    ///   eligible; remaining FR-002 extensions get `shape_skipped`.
    ///
    /// The restriction subset arrives via a companion CLI flag
    /// (`--file-inventory-source-shapes`, wired by T009 in
    /// `scan_cmd.rs`). The [`Self::parse`] function's string layer
    /// only handles the mode value (`"source-tree"`); the CLI
    /// combines the two flag values into the final variant.
    SourceTree {
        restriction: Option<crate::source_shape::SourceShapeSet>,
    },
}

impl FileInventoryMode {
    /// Parse the operator-facing string form. Accepts `off`,
    /// `orphan`, `full`, `source-tree` case-insensitively. Returns
    /// `None` for unknown values so the CLI layer can produce a
    /// clap-style error message.
    ///
    /// The `source-tree` value maps to `SourceTree { restriction: None }`;
    /// the restriction subset arrives via `--file-inventory-source-shapes`
    /// and is combined at the CLI layer.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "off" => Some(Self::Off),
            "orphan" => Some(Self::Orphan),
            "full" => Some(Self::Full),
            "source-tree" => Some(Self::SourceTree { restriction: None }),
            _ => None,
        }
    }
}

/// Spec 1701: the closure read's options for one scan, built once by the
/// scan command from `--nix-closure`, `--offline`, `--nix-closure-attr`,
/// `--nix-closure-timeout-secs` and `--nix-allow-ifd`.
#[derive(Debug, Clone)]
pub struct ClosureOptions {
    pub requested: bool,
    pub offline: bool,
    /// The flake to read, spelled as the operator gave it. The scan's own
    /// root is canonical; `nix` has always been handed this spelling.
    pub project: std::path::PathBuf,
    pub config: ClosureConfig,
}

/// What the operator asked for.
#[derive(Debug, Clone)]
pub struct ClosureConfig {
    /// What `--nix-closure-attr` named, classified (m1066).
    pub attribute: AttrRequest,
    pub budget: Duration,
    /// Milestone 1283 — the import-from-derivation policy requested
    /// (`--nix-allow-ifd`), verified by [`preflight`] before anything the
    /// repository controls is evaluated.
    pub ifd_policy: IfdPolicy,
}

/// What `--nix-closure-attr` asked for (contracts/attribute-selection.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttrRequest {
    /// Flag absent: `packages.<system>.default`, or a sole system
    /// configuration when the flake has no `packages` output (FR-002).
    Auto,
    /// A name under `packages.<system>`: today's meaning.
    PackageName(String),
    /// A full output path, evaluated as given.
    FullPath(String),
}

/// Milestone 1283 (#1283) — the import-from-derivation policy the operator
/// requested.
///
/// `Refuse` unless `--nix-allow-ifd` was passed. [`Self::setting`] is the only
/// source of the value placed after [`IFD_SETTING`] in any `nix` argv, so a
/// scan cannot half-allow: one call site allowing and another refusing would
/// let the closure be read while the license evaluation was refused (research
/// R1). Requesting is not having, so every evaluating entry point takes an
/// [`IfdPolicyVerified`], which only [`verify_for`] produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IfdPolicy {
    #[default]
    Refuse,
    Allow,
}

impl IfdPolicy {
    /// The value nix is passed for [`IFD_SETTING`].
    pub fn setting(&self) -> &'static str {
        match self {
            Self::Refuse => "false",
            Self::Allow => "true",
        }
    }

    /// The C217 `import-from-derivation` value.
    pub fn wire(&self) -> &'static str {
        match self {
            Self::Refuse => "refused",
            Self::Allow => "allowed",
        }
    }
}
