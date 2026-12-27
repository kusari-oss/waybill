# Tasks: spec 2020

The spec's own work only. `make verify-local` and `make verify-pr` run on the committed head, and their results go in the PR body.

- [X] T001 Shared walker: directory and file-symlink containment (`walk_registry/walker.rs`), census reason.
- [X] T002 `safe_walk`: file-symlink containment (`walk.rs`).
- [X] T003 Tests: `scan_root_containment.rs` (mod line in `it.rs`); `binary_symlink_identity`, `installed_lib_us1` updated.
- [X] T004 Measured both images, main against head (`measurements/base-head.txt`).
- [X] T005 Docs: CHANGELOG, spec-notes, spec 1681 FR-003 marked reversed.
- [X] T006 Mutations: `measurements/mutations/mutations.py`.
