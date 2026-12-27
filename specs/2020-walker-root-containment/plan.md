# Plan: spec 2020

- **`scan_fs/walk_registry/walker.rs`:**
  - `SharedWalker.canonical_root`;
  - after canonicalizing a directory, refuse it if it is not under the root (census `OutsideRoot`);
  - file symlinks through `contained_file`: the link if it resolves inside, else `resolve_in_root`'s target if that is a regular file.
- **`scan_fs/walk.rs` `safe_walk`:** do not yield a file symlink whose canonical target leaves the root. It logs the skip; it has no census.
- **`report/census.rs`:** `SkipReason::OutsideRoot` (`outside_root`).
- **Tests:**
  - new `tests/scan_root_containment.rs`;
  - `binary_symlink_identity::us1_links_out_of_the_root…` now asserts FR-003 reversed;
  - `installed_lib_us1::a_symlink_resolves_inside_the_root…`: the absolute link's target sits in a `pkgconfig` directory, since the walker now dispatches the target.
- **Constitution:** VII (test isolation) and IX (accuracy, no host content): pass.
