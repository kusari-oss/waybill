//! A file's SHA-256 and SHA-512, computed together (spec 1712, #1905): the
//! binary tier's file-level identity, and the hashes every reader that
//! records a file's own bytes gives it.

use std::path::Path;

use sha2::{Digest, Sha256, Sha512};
use waybill_common::types::hash::{ContentHash, HashAlgorithm};

/// Spec 1712 (#1905): a file's SHA-256 (its identity) and SHA-512 (BSI
/// TR-03183-2's hash of the deployable component), lowercase hex, always
/// computed together from one read of the file (FR-002).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileDigests {
    pub sha256: String,
    pub sha512: String,
}

impl FileDigests {
    /// Both digests, SHA-256 first, as a component's hashes.
    pub fn hashes(&self) -> Vec<ContentHash> {
        vec![
            ContentHash::sha256(&self.sha256).expect("Sha256 hex is always well-formed"),
            ContentHash::with_algorithm(HashAlgorithm::Sha512, &self.sha512).expect("Sha512 hex is always well-formed"),
        ]
    }
}

/// Spec 1712: both digests of bytes already in memory.
pub fn digests(bytes: &[u8]) -> FileDigests {
    FileDigests { sha256: format!("{:x}", Sha256::digest(bytes)), sha512: format!("{:x}", Sha512::digest(bytes)) }
}

/// Spec 1712: both digests of a file, streamed once, each chunk fed to both
/// hashers (an archive can be gigabytes).
pub fn digest_file(path: &Path) -> std::io::Result<FileDigests> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let (mut a, mut b) = (Sha256::new(), Sha512::new());
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        a.update(&buf[..n]);
        b.update(&buf[..n]);
    }
    Ok(FileDigests { sha256: format!("{:x}", a.finalize()), sha512: format!("{:x}", b.finalize()) })
}
