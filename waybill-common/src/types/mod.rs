/// Spec 1955: every `waybill:` key a component's annotation map may hold.
pub mod annotation_keys;
pub mod bomref;
pub mod cpe;
pub mod hash;
pub mod license;
pub mod purl;
pub mod sbom_version;
pub mod timestamp;
/// Spec 1954: the closed vocabularies a component carries.
pub mod vocab;

pub use sbom_version::{SbomVersion, SbomVersionError};
