//! Spec 1713 (#1900): reading a licence file's text, and the keys that
//! record the licence files a component's licences came from. The licence
//! file cataloger (`scan_fs::package_db::licence_files` in `waybill-cli`)
//! and the Go reader both classify licence files with [`text::classify`].

pub mod known;
pub mod text;

/// C263: the licence files that gave a component its declared licences
/// (component scope, a JSON array of root-relative paths). SPDX 2.3 and
/// SPDX 3 carry it as an annotation; CycloneDX carries the same paths in
/// each licence's native `url`.
pub const ANN_LICENCE_FILES: &str = "waybill:licence-files";
/// Internal: each licence this feature added, keyed by its expression:
/// `{"MIT": {"path": …}, "LicenseRef-…": {"path": …, "text": …}}`. The
/// emitters read it for CycloneDX `url`/`text` and the SPDX extracted
/// texts. Never emitted (`root_selector::is_internal_emission_key`).
pub const LICENCE_SOURCES_KEY: &str = "waybill:licence-sources";
