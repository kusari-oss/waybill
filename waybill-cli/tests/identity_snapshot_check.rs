//! Spec 1962 (T023, SC-007): `scripts/check-identity-snapshot.sh`'s logic,
//! against a local copy (`--against`), so no network is needed. The script
//! is bash, hence Unix only; CI's lint job runs it for real.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn libraries() -> PathBuf {
    repo().join("waybill-cli/src/scan_fs/binary/identity/snapshot/libraries")
}

/// A copy of the snapshot pinned to `commit`.
fn pinned_copy(commit: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("libraries")).unwrap();
    for e in std::fs::read_dir(libraries()).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), dir.path().join("libraries").join(e.file_name())).unwrap();
    }
    std::fs::write(dir.path().join("snapshot.json"), format!("{{\n  \"commit\": \"{commit}\",\n  \"date\": null\n}}\n")).unwrap();
    dir
}

/// The script's exit status and stderr, comparing `snapshot` with the
/// real snapshot's files.
fn check(snapshot: &Path) -> (Option<i32>, String) {
    let out = Command::new("bash")
        .arg(repo().join("scripts/check-identity-snapshot.sh"))
        .arg("--snapshot")
        .arg(snapshot)
        .arg("--against")
        .arg(libraries())
        .output()
        .unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn s1962_the_snapshot_check_passes_an_identical_copy_and_fails_any_change() {
    let commit = "a".repeat(40);
    let same = pinned_copy(&commit);
    assert_eq!(check(same.path()), (Some(0), String::new()));

    // One byte changed in one entry.
    let changed = pinned_copy(&commit);
    let zlib = changed.path().join("libraries/zlib.json");
    let mut bytes = std::fs::read(&zlib).unwrap();
    let i = bytes.iter().position(|b| *b == b'1').unwrap();
    bytes[i] = b'2';
    std::fs::write(&zlib, bytes).unwrap();
    let (status, err) = check(changed.path());
    assert_eq!(status, Some(1), "{err}");
    assert!(err.contains("differs"), "{err}");

    // A file added.
    let added = pinned_copy(&commit);
    std::fs::write(added.path().join("libraries/waybill-fixture.json"), b"{}").unwrap();
    assert_eq!(check(added.path()).0, Some(1));

    // Not pinned, or pinned to something that is not a commit.
    let (status, err) = check(pinned_copy("unpinned").path());
    assert_eq!(status, Some(1));
    assert!(err.contains("unpinned"), "{err}");
    assert_eq!(check(pinned_copy("main").path()).0, Some(1));
}
