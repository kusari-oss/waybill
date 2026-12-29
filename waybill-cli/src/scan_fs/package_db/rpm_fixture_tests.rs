//! rpm's tests that read the fixtures cache (spec 2025: kept in
//! `waybill-cli` when the reader moved to `waybill-os-packages`, because this
//! crate's build script provides `WAYBILL_FIXTURES_DIR`).
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::time::Duration;

use waybill_os_packages::rpm::{iter_rpmdb_within, try_read, RpmPartial, ITERATION_BUDGET};

fn synth_rootfs_with_rpmdb(dir: &Path, os_id: &str, rpmdb_bytes: &[u8]) -> PathBuf {
    let rpm_dir = dir.join("var/lib/rpm");
    std::fs::create_dir_all(&rpm_dir).unwrap();
    std::fs::write(rpm_dir.join("rpmdb.sqlite"), rpmdb_bytes).unwrap();
    let etc = dir.join("etc");
    std::fs::create_dir_all(&etc).unwrap();
    std::fs::write(etc.join("os-release"), format!("ID=\"{os_id}\"\n")).unwrap();
    dir.to_path_buf()
}

/// The bench fixtures' 11-package database (the fixtures cache).
fn fixture_rootfs(dir: &Path) -> Option<PathBuf> {
    let db = PathBuf::from(env!("WAYBILL_FIXTURES_DIR")).join("rpm/rhel-image/var/lib/rpm/rpmdb.sqlite");
    let bytes = std::fs::read(&db).ok()?;
    Some(synth_rootfs_with_rpmdb(dir, "rhel", &bytes))
}

/// Spec 1994 (#1864): a read cut short by its budget keeps what it read
/// and says so.
#[test]
fn s1994_a_read_past_its_budget_is_incomplete() {
    let dir = tempfile::tempdir().unwrap();
    let Some(root) = fixture_rootfs(dir.path()) else {
        eprintln!("skipping: the fixtures cache has no rpm database");
        return;
    };
    let db = root.join("var/lib/rpm/rpmdb.sqlite");
    let mut n = 0;
    let partial = iter_rpmdb_within(&root, None, Duration::ZERO, |_, _| n += 1).unwrap();
    assert_eq!(partial, vec![RpmPartial::Incomplete(db)]);
    assert!(n < 11, "{n} rows visited past a zero budget");
    let mut all = 0;
    let whole = iter_rpmdb_within(&root, None, ITERATION_BUDGET, |_, _| all += 1).unwrap();
    assert!(whole.is_empty(), "{whole:?}");
    assert_eq!(all, 11);
}

/// Spec 1994 (#1864): a read that stops at an error (here, pages past
/// the end of a truncated file) keeps what it read and says so.
#[test]
fn s1994_a_read_stopped_by_an_error_is_incomplete() {
    let dir = tempfile::tempdir().unwrap();
    let Some(root) = fixture_rootfs(dir.path()) else {
        eprintln!("skipping: the fixtures cache has no rpm database");
        return;
    };
    let db = root.join("var/lib/rpm/rpmdb.sqlite");
    let bytes = std::fs::read(&db).unwrap();
    std::fs::write(&db, &bytes[..bytes.len() / 2]).unwrap();
    let (entries, partial) = try_read(&root, None).unwrap();
    assert_eq!(partial, vec![RpmPartial::Incomplete(db)]);
    assert!(entries.len() < 11, "{}", entries.len());
}

/// Spec 1994 (#1864): a non-empty `-wal` is unread; an empty one is not.
#[test]
fn s1994_only_a_non_empty_wal_is_unread() {
    let dir = tempfile::tempdir().unwrap();
    let Some(root) = fixture_rootfs(dir.path()) else {
        eprintln!("skipping: the fixtures cache has no rpm database");
        return;
    };
    let wal = root.join("var/lib/rpm/rpmdb.sqlite-wal");
    std::fs::write(&wal, b"").unwrap();
    assert_eq!(try_read(&root, None).unwrap().1, vec![]);
    std::fs::write(&wal, b"waybill-fixture-wal-frames").unwrap();
    let (entries, partial) = try_read(&root, None).unwrap();
    assert_eq!(partial, vec![RpmPartial::WalUnread(wal)]);
    assert_eq!(entries.len(), 11);
}
