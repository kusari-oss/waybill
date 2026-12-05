//! Filling the [`CatalogContext`](super::CatalogContext) from the process
//! environment (spec 1690, #1833).
//!
//! The scan command passes some flags to readers by setting environment
//! variables. A cataloger must not read them: this module does, once,
//! where the context is built, and the cataloger reads the context. It is
//! the one place these variables are named outside the scan command.
//!
//! A `WAYBILL_GRADLE_*` variable set by hand has no effect on a scan: the
//! scan command writes all five on every run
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
    }
}

/// Whether the CMake reader emits vendored `add_subdirectory()` trees: the
/// variable `--include-vendored` sets. Spec 1693: read here, as the gradle
/// options are, so the cataloger reads the context. The accepted spellings
/// are the ones `read_all` accepted before.
pub(crate) fn include_vendored_from_env() -> bool {
    std::env::var("WAYBILL_INCLUDE_VENDORED").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false)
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
