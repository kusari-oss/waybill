//! waybill's OCI registry image pull (spec 2025, T013; layer 4): image
//! references, registry auth, the blob cache, referrers and the
//! docker-save tarball the scanner extracts.

#![deny(clippy::unwrap_used)]

pub mod oci_pull;
