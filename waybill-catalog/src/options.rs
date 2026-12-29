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
