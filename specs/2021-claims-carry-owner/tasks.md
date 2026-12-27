# Tasks: spec 2021

- [ ] T001 `Owner`, `Owned`, `Ownership`, `CatalogOutput::with_ownership`, `ClaimUnions.ownership` and the dispatch concatenation in `waybill-cli/src/scan_fs/catalog/{mod,dispatch}.rs`
- [ ] T002 Plumbing: `DbScanResult.ownership`, `ScanStage.ownership`, `CommandState.ownership` and input `Ownership`, in `scan_fs/package_db/mod.rs`, `scan_fs/mod.rs` and `cli/command_passes.rs`
- [ ] T003 [US2] dpkg, opkg, apk, alpm and rpm listings, with claims derived from them; a unit test per reader comparing claims to the old producer, in `scan_fs/package_db/{dpkg,opkg,apk,alpm,rpm}.rs`
- [ ] T004 [US2] pip: `record_files` moves to `pip/dist_info.rs`; the pip cataloger emits `Source(METADATA) → Files`
- [ ] T005 [US2] `owned_files::components` takes the ownership and finds each component's listing by `Source`, then by `Package`; the re-parsing listers are deleted; `pass:bsi-owned-files` reads `Ownership`
- [ ] T006 [US1] gem, npm and brew emit `Owned::Under`; `owned_files` expands `Under` without following directory symlinks
- [ ] T007 [US1, US3] Tests in `waybill-cli/tests/bsi_owned_files.rs`: gem, npm (nested), brew (keg and prefix symlink), plain byte-identical, gem ELF reported once, deb/gem shared path
- [ ] T008 Measure both images on the head against `measurements/base.md`; write `measurements/after.md`
- [ ] T009 Mutations in `measurements/mutations/mutations.py`; CHANGELOG `[Unreleased]`; the entry in `docs/development/spec-notes.md`; the follow-up tracking issue (opkg `var/lib` claims, npm lockfile installs, gem wrappers, Maven co-owner)
