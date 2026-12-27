# Tasks: spec 2019

Verification is linear (`docs/development/verify.md`): this list holds the spec's own work only. `make verify-local` and `make verify-pr` run on the committed head; their results go in the PR body.

- [X] T001 The classifier and the listers, with unit tests: `scan_fs/package_db/owned_files.rs`.
- [X] T002 The pass: `pass:bsi-owned-files` in `cli/command_passes.rs`, `CommandState.profile`, gated on the profile and the installed-tree verdict; the skipped-file log line.
- [X] T003 Tests: `tests/bsi_owned_files.rs` (dpkg, apk, alpm, opkg, rpm, pip; plain unchanged; source tree unchanged; no duplicates; hard link; file-tier orphan replaced) and its `mod` line in `it.rs`.
- [X] T004 Probe on the head: `measurements/probe.py`'s count against the head's profiled scan of the postgres16 rootfs (SC-002), in `after.md`.
- [X] T005 Docs: the mapping doc's BSI section, CHANGELOG, spec-notes.
- [X] T006 Mutations: `measurements/mutations/mutations.py`.
- [X] T007 Follow-up issue: gem, npm `node_modules`, Homebrew owned files (#2208).
- [X] T008 `measurements/after.md`, predictions; commit.
