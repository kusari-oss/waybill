# Tasks: spec 2021

- [X] T001 `Owner`, `Owned`, `Ownership`, `CatalogOutput::with_ownership`, `ClaimUnions.ownership` and the dispatch concatenation in `waybill-cli/src/scan_fs/catalog/{mod,dispatch}.rs`
- [X] T002 Plumbing: `DbScanResult.ownership`, `ScanStage.ownership`, `CommandState.ownership` and input `Ownership`, in `scan_fs/package_db/mod.rs`, `scan_fs/mod.rs` and `cli/command_passes.rs`
- [X] T003 [US2] dpkg, opkg, apk, alpm and rpm listings, with claims derived from them, in `scan_fs/package_db/{dpkg,opkg,apk,alpm,rpm}.rs`; frozen-copy claim tests in dpkg and apk, alpm's ownership test, opkg's and alpm's claim tests kept (rpm's rpmdb fixtures carry no file lists)
- [X] T004 [US2] pip: `record_files` moves to `pip/dist_info.rs`; the pip cataloger emits `Source(METADATA) → Files`
- [X] T005 [US2] `owned_files::components` takes the ownership and finds each component's listing by `Source` and `Purl`, then by `Package`; D8 adopts an unparented existing component; the re-parsing listers are deleted; `pass:bsi-owned-files` reads `Ownership`
- [X] T006 [US1] gem, npm and brew emit `Purl → Owned::Under`; `owned_files` expands `Under` without following directory symlinks
- [X] T007 [US1, US3] Tests in `waybill-cli/tests/bsi_owned_files.rs`: gem (platform and default gems, extension adopted once), npm (nested, scoped, a project's own files), brew (keg and prefix symlink, cask), opkg `var/lib`, deb/gem shared path; each with a plain scan nesting nothing
- [X] T008 Measure both images on the head against `measurements/base.md`; write `measurements/after.md`
- [X] T009 Mutations in `measurements/mutations/mutations.py`; CHANGELOG `[Unreleased]`; the entry in `docs/development/spec-notes.md`
