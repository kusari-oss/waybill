//! Where `--image <ref>` resolution got the image, which the document
//! writers record (spec 2025 phase 4h: from `cli::scan_cmd`).

use clap::ValueEnum;

/// Image source for `--image <ref>` resolution. Selected via
/// `--image-src` (comma-separated, in order of preference).
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageSource {
    /// Local docker daemon: shell out to `docker image inspect` to
    /// probe, then `docker save` to materialize a tarball.
    Docker,
    /// Milestone 206 (#440) — local podman image cache. Filesystem-only
    /// (no daemon/REST API). Requires the target image be pre-pulled
    /// via `podman pull` or `podman build`. Rootless preferred;
    /// rootful supported when waybill has read access to
    /// `/var/lib/containers/storage/`. Linux-only per spec Assumption 1.
    Podman,
    /// OCI distribution-spec registry pull (the milestone-031+
    /// `oci_pull` path).
    Remote,
}
