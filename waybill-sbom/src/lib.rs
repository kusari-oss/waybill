//! waybill's document layer (spec 2025, Constitution Principle VI, layer 3):
//! the CycloneDX, SPDX and OpenVEX writers (`generate`), and the document
//! code they use: the cross-tier binding (`binding`), the format-parity
//! catalog and extractors (`parity`), the operator supplement
//! (`supplement`), the deps.dev outcome annotation (`deps_dev_outcome`,
//! `deps_dev_system`) and the image source (`image_source`). `waybill-cli`
//! re-exports each at its old path.

pub mod binding;
pub mod deps_dev_outcome;
pub mod deps_dev_system;
pub mod generate;
pub mod image_source;
pub mod parity;
pub mod supplement;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
