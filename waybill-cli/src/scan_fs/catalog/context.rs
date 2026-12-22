//! Filling the [`CatalogContext`](super::CatalogContext) from the process
//! environment (spec 1690, #1833).
//!
//! The scan command passes some flags to readers by setting environment
//! variables. A cataloger must not read them: this module does, once,
//! where the context is built, and the cataloger reads the context. It is
//! the one place these variables are named outside the scan command.
//!
//! A `WAYBILL_GRADLE_*` variable set by hand has no effect on a scan: the
//! scan command writes all six on every run
//! (`specs/1690-catalog-document-facts/measurements/gradle-options.md`).

use crate::scan_fs::package_db::gradle::GradleOptions;

/// The gradle reader's options, as the scan command exported them.
pub(crate) fn gradle_options_from_env() -> GradleOptions {
    GradleOptions {
        resolve: env_flag("WAYBILL_GRADLE_RESOLVE"),
        resolve_buildscript: env_flag("WAYBILL_GRADLE_RESOLVE_BUILDSCRIPT"),
        daemon: env_flag("WAYBILL_GRADLE_DAEMON"),
        timeout_secs: std::env::var("WAYBILL_GRADLE_TIMEOUT_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(300),
        extra_configurations: std::env::var("WAYBILL_GRADLE_EXTRA_CONFIGURATIONS")
            .ok()
            .map(|s| s.split(',').filter(|p| !p.is_empty()).map(String::from).collect())
            .unwrap_or_default(),
        host_cache: env_flag("WAYBILL_GRADLE_HOST_CACHE"),
    }
}

/// Whether the CMake reader emits vendored `add_subdirectory()` trees: the
/// variable `--include-vendored` sets. Spec 1693: read here, as the gradle
/// options are, so the cataloger reads the context. The accepted spellings
/// are the ones `read_all` accepted before.
pub(crate) fn include_vendored_from_env() -> bool {
    std::env::var("WAYBILL_INCLUDE_VENDORED").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false)
}

/// Whether the binary tier reports binaries under test-input directories:
/// the variable `--include-test-binaries` sets. Spec 1699: read here, where
/// `scan_path` read it before. The accepted spellings are unchanged.
pub(crate) fn include_test_binaries_from_env() -> bool {
    std::env::var("WAYBILL_INCLUDE_TEST_BINARIES").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false)
}

/// The `.rpm` file reader's configuration: the variables `scan_path` sets
/// from `--max-rpm-bytes` and `--rpm-distro` on every scan. Spec 1694: read
/// here, after `scan_path` has set them. The accepted spellings are the
/// ones `read_all` accepted before: a size cap above 0, and a non-empty
/// distribution identifier.
pub(crate) fn rpm_config_from_env() -> crate::scan_fs::package_db::rpm_file::RpmReaderConfig {
    use crate::scan_fs::package_db::rpm_file;
    rpm_file::RpmReaderConfig {
        cap_bytes: std::env::var("WAYBILL_MAX_RPM_BYTES")
            .ok()
            .and_then(|s| s.parse().ok())
            .filter(|&v: &u64| v > 0)
            .unwrap_or(rpm_file::DEFAULT_RPM_FILE_BYTES),
        distro_override: std::env::var("WAYBILL_RPM_DISTRO").ok().filter(|s| !s.is_empty()),
    }
}

/// The Go reader's options, as the scan command exported them. Spec 1694:
/// the spellings are the ones the reader accepted when it read them itself.
pub(crate) fn go_options_from_env() -> crate::scan_fs::package_db::golang::GoOptions {
    use crate::scan_fs::package_db::golang::warm_cache::CacheWarmingMode;
    crate::scan_fs::package_db::golang::GoOptions {
        no_proxy_fetch: std::env::var("WAYBILL_NO_GO_PROXY_FETCH").map(|v| !v.is_empty() && v != "0").unwrap_or(false),
        warm_cache_mode: match std::env::var("WAYBILL_WARM_GO_CACHE_MODE").as_deref() {
            Ok("per-workspace") => CacheWarmingMode::PerWorkspace,
            Ok("offline-inhibited") => CacheWarmingMode::OfflineInhibited,
            _ => CacheWarmingMode::Off,
        },
        warm_cache_concurrency: std::env::var("WAYBILL_WARM_GO_CACHE_CONCURRENCY")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(4),
        // Spec 1990 (research R1): `1` only for the flag on a directory scan.
        host_cache: crate::scan_fs::package_db::golang::host_cache::allowed(),
    }
}

/// The Helm reader's options. Spec 1697: read here, with the spellings
/// `read_all` and the reader accepted when they read the variables
/// themselves. Rendering is on for `1` or `true` (any case) in the
/// variable `--helm-render` sets. The timeout (milestone 203, FR-002) is
/// seconds clamped to 1 to 3600, default 60; a value that does not parse
/// falls back to the default rather than stopping the scan.
pub(crate) fn helm_options_from_env() -> crate::scan_fs::package_db::helm::HelmOptions {
    use crate::scan_fs::package_db::helm::{HelmOptions, HelmRenderMode, DEFAULT_RENDER_TIMEOUT};
    const MIN_SECS: u64 = 1;
    const MAX_SECS: u64 = 3600;
    let render = std::env::var("WAYBILL_HELM_RENDER").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false);
    HelmOptions {
        render: if render { HelmRenderMode::OptIn } else { HelmRenderMode::Off },
        timeout: std::env::var("WAYBILL_HELM_RENDER_TIMEOUT_SECS")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .map(|n| std::time::Duration::from_secs(n.clamp(MIN_SECS, MAX_SECS)))
            .unwrap_or(DEFAULT_RENDER_TIMEOUT),
    }
}

/// Whether the scan is offline: the variable `--offline` sets.
pub(crate) fn offline_from_env() -> bool {
    std::env::var("WAYBILL_OFFLINE").is_ok()
}

/// Bool env-flag parser: "1", "true", "yes" (case-insensitive) → true.
/// Anything else (missing, "0", empty, garbage) → false.
fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .map(|v| {
            let v = v.trim();
            v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("yes")
        })
        .unwrap_or(false)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::package_db::golang::warm_cache::CacheWarmingMode;
    use crate::scan_fs::package_db::rpm_file::DEFAULT_RPM_FILE_BYTES;
    use crate::testing::EnvGuard;

    /// Spec 1694 (FR-009): each spelling `read_all` accepted for the rpm
    /// reader's two variables, and each it treated as unset.
    #[test]
    fn the_rpm_configuration_keeps_its_spellings() {
        let mut g = EnvGuard::acquire();
        for (cap, want) in [
            (Some("4096"), 4096),
            (Some("0"), DEFAULT_RPM_FILE_BYTES),
            (Some("-1"), DEFAULT_RPM_FILE_BYTES),
            (Some("many"), DEFAULT_RPM_FILE_BYTES),
            (Some(""), DEFAULT_RPM_FILE_BYTES),
            (None, DEFAULT_RPM_FILE_BYTES),
        ] {
            match cap {
                Some(v) => g.set("WAYBILL_MAX_RPM_BYTES", v),
                None => g.remove("WAYBILL_MAX_RPM_BYTES"),
            }
            assert_eq!(rpm_config_from_env().cap_bytes, want, "{cap:?}");
        }
        for (distro, want) in [(Some("poky"), Some("poky")), (Some(""), None), (None, None)] {
            match distro {
                Some(v) => g.set("WAYBILL_RPM_DISTRO", v),
                None => g.remove("WAYBILL_RPM_DISTRO"),
            }
            assert_eq!(rpm_config_from_env().distro_override.as_deref(), want, "{distro:?}");
        }
    }

    /// Spec 1699: `--include-test-binaries`, with the spellings
    /// `scan_path` accepted when it read the variable itself.
    #[test]
    fn s1699_include_test_binaries_keeps_its_spellings() {
        let mut g = EnvGuard::acquire();
        for (v, want) in [
            (Some("1"), true),
            (Some("true"), true),
            (Some("TRUE"), true),
            (Some("yes"), false),
            (Some("0"), false),
            (Some(""), false),
            (None, false),
        ] {
            match v {
                Some(v) => g.set("WAYBILL_INCLUDE_TEST_BINARIES", v),
                None => g.remove("WAYBILL_INCLUDE_TEST_BINARIES"),
            }
            assert_eq!(include_test_binaries_from_env(), want, "{v:?}");
        }
    }

    /// Spec 1697 (FR-010): the Helm reader's two variables, with the
    /// values the reader's own tests held before they moved here.
    #[test]
    fn the_helm_options_keep_their_spellings() {
        use crate::scan_fs::package_db::helm::HelmRenderMode;
        use std::time::Duration;
        let mut g = EnvGuard::acquire();
        for (v, want) in [
            (None, 60),
            (Some("42"), 42),
            (Some("0"), 1),
            (Some("99999"), 3600),
            (Some("notanumber"), 60),
            (Some(""), 60),
            (Some("-5"), 60),
        ] {
            match v {
                Some(v) => g.set("WAYBILL_HELM_RENDER_TIMEOUT_SECS", v),
                None => g.remove("WAYBILL_HELM_RENDER_TIMEOUT_SECS"),
            }
            assert_eq!(helm_options_from_env().timeout, Duration::from_secs(want), "{v:?}");
        }
        for (v, want) in [
            (Some("1"), HelmRenderMode::OptIn),
            (Some("true"), HelmRenderMode::OptIn),
            (Some("TRUE"), HelmRenderMode::OptIn),
            (Some("yes"), HelmRenderMode::Off),
            (Some("0"), HelmRenderMode::Off),
            (Some(""), HelmRenderMode::Off),
            (None, HelmRenderMode::Off),
        ] {
            match v {
                Some(v) => g.set("WAYBILL_HELM_RENDER", v),
                None => g.remove("WAYBILL_HELM_RENDER"),
            }
            assert_eq!(helm_options_from_env().render, want, "{v:?}");
        }
    }

    /// Spec 1694 (FR-009): the Go reader's three variables.
    #[test]
    fn the_go_options_keep_their_spellings() {
        let mut g = EnvGuard::acquire();
        for (v, want) in [(Some("1"), true), (Some("true"), true), (Some("no"), true), (Some("0"), false), (Some(""), false), (None, false)] {
            match v {
                Some(v) => g.set("WAYBILL_NO_GO_PROXY_FETCH", v),
                None => g.remove("WAYBILL_NO_GO_PROXY_FETCH"),
            }
            assert_eq!(go_options_from_env().no_proxy_fetch, want, "{v:?}");
        }
        for (v, want) in [
            (Some("per-workspace"), CacheWarmingMode::PerWorkspace),
            (Some("offline-inhibited"), CacheWarmingMode::OfflineInhibited),
            (Some("off"), CacheWarmingMode::Off),
            (Some("Per-Workspace"), CacheWarmingMode::Off),
            (None, CacheWarmingMode::Off),
        ] {
            match v {
                Some(v) => g.set("WAYBILL_WARM_GO_CACHE_MODE", v),
                None => g.remove("WAYBILL_WARM_GO_CACHE_MODE"),
            }
            assert_eq!(go_options_from_env().warm_cache_mode, want, "{v:?}");
        }
        for (v, want) in [(Some("9"), 9), (Some("0"), 0), (Some("-2"), 4), (Some("x"), 4), (None, 4)] {
            match v {
                Some(v) => g.set("WAYBILL_WARM_GO_CACHE_CONCURRENCY", v),
                None => g.remove("WAYBILL_WARM_GO_CACHE_CONCURRENCY"),
            }
            assert_eq!(go_options_from_env().warm_cache_concurrency, want, "{v:?}");
        }
    }
}
