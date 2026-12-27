# Plan: spec 2019, under the BSI profile every executable file a package owns is a component

**Spec:** [spec.md](spec.md) · **Branch:** `2019-bsi-executable-components`

## Summary

A command pass, `pass:bsi-owned-files`, runs before `pass:resolved-phase` (the file tier) only under `--profile bsi-tr-03183` on an installed tree or image. For each package component a D2 reader made, it lists the package's files from the database on disk. It reads each regular file's first bytes, keeps the executable ones (content, then extension), hashes them (SHA-256 and SHA-512, one read), and adds one file-level component per file, nested in its owner by `parent_purl`. Running before the file tier means the file tier's dedupe sees their hashes, so an owned file is never also a file-tier orphan (D5).

## Technical Context

- **Language/Version:** Rust, pinned. No new dependency (`binary::digest_file` already gives SHA-256 and SHA-512 in one read).
- **Testing:** a new `tests/bsi_owned_files.rs`, with trees built in code (dpkg, apk, alpm, opkg; rpm from the cached Rocky `rpmdb.sqlite` that `os_readers_on_trait` uses; pip `RECORD`), each with and without the profile; unit tests for the classifier and each lister.
- **Verification:** `make verify-local`, then `make verify-pr`. The corpus scans without the profile: no golden changes (SC-003).

## Research (the read-only map, 2026-12-26)

- **R1, where the pass runs:** `cli/command_passes.rs`, a `Simple` pass before `RESOLVED_PHASE`. `CommandState` has `components`, `root_path`, `document_facts` (pip's `RECORD_OWNERS`) and `test_scope_inputs` (the installed-tree verdict: `InstalledTree::{Image, Recognised}`); it gains `profile`. A pass here gets scope, tier filtering and orphan reasons from the passes after it, which a pass at spec 2017's late hook (`scan_cmd.rs`, before generation) would not.
- **R2, the lists, per owner:**
  - dpkg `var/lib/dpkg/info/<name>.list`, then `<name>:<arch>.list` (as `file_hashes::hash_package_files`);
  - opkg `usr/lib/opkg/info/<name>.list` and `var/lib/opkg/info/<name>.list`;
  - apk `apk::read_file_lists` and rpm `rpm::read_file_lists`, both keyed by name;
  - alpm `var/lib/pacman/local/*/` (`desc` `%NAME%`, `files` `%FILES%`);
  - pip: the component's `.dist-info/RECORD`, read directly. The pip reader's owner index (`RecordOwners`) is reachable only through the Cataloger interface (`tests/cataloger_reachability.rs`, spec 1696).

  Owners are told apart by PURL type (`deb`, `opkg`, `apk`, `rpm`, `alpm`, `pypi`).
- **R3, classification:** magic (`\x7fELF`, `MZ`, the Mach-O magics) or `#!`, then D3's extensions. The file tier's own classifier excludes `.py`/`.pl` before content (`content_shape.rs:121`), so it is not reused.
- **R4, the component:** as `binary/entry.rs:642` builds a file-level binary: `pkg:generic/<name>?file-sha256=<sha>`, SHA-256 + SHA-512, `evidence.source_file_paths` the path, `parent_purl` the owner. The profile's `bsi::deployable` and `bsi::properties` already treat `?file-sha256=` components (spec 1712, 2017).
- **R5, duplicates:** skip a file whose path or SHA-256 an existing component already has (the binary tier's pip-owned binaries, `owned::attach`); one component per (device, inode).
- **R6, image files:** on disk until generation, except under `--fast-container-extract` (`ExtractMode::OsPackageMetadataOnly`).

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: no `waybill:` key; containment and hashes are native |
| VII. Test isolation | Pass: trees in code, `--offline` |
| VIII. Completeness | Pass: skipped files counted (FR-004) |
| IX. Accuracy | Pass: only files the package database lists, judged by their bytes first |

## Phases

The tasks are in [tasks.md](tasks.md).
