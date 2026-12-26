# Implementation Plan: a reader for Deno (#2075)

**Branch**: `2015-deno-reader` | **Date**: 2026-12-26 | **Spec**: [spec.md](spec.md)

## Summary

A new cataloger, `deno`, in `package_db/deno.rs`. It registers `**/deno.json`, `**/deno.jsonc` and `**/deno.lock`, and reads each Deno project directory's config, lock and import map (D1 to D7). Each entry's `depends` holds exact package URLs, which `resolve_exact_purl_dep` resolves across ecosystems: a jsr package depends on an npm one, the project on both, on remote modules, and on members. The registration follows spec 1970 (`gem_file`, `crate_file`, commit `5db72c430`), and the reader's shape follows `dart.rs`.

## Technical Context

- **Language/Version:** Rust, pinned by `rust-toolchain.toml`.
- **Dependencies:** existing only (`serde_json`; npm's `jsonc::strip_comments`, `NpmIntegrity`, `build_npm_purl`, made `pub(crate)`).
- **Testing:** `cargo nextest run --workspace`. The new `waybill-cli/tests/deno_reader.rs` is a module of `it`.
- **Verification:** `make verify-local`, then `make verify-pr` (spec 2014).

## Research (the read-only map, 2026-12-26)

- **R1, registration** (copying spec 1970):
  - `ReaderId::DENO` and `ALL_READER_IDS` (`walk_registry/mod.rs`);
  - `BUILTIN_CATALOGERS` (`catalog/builtin.rs`), and its count tests (48 to 49 in `builtin.rs` and `tests/cataloger_selection.rs`);
  - `package_db/mod.rs`'s order and pinned-list tests;
  - `tests/cataloger_reachability.rs`'s module list;
  - `catalog/tag_consistency.rs`'s trees;
  - a `tags.tsv` row in spec 1703's measurements;
  - every committed golden with a C256 `ran` array, and the pre-join-pass logs' `registered_readers`, regenerated and checked as spec 1970's `check_c256.py` and `check_walker_logs.py` did.
- **R2, tags and covers:** `jsr`, `npm` and `generic`. Deno emits npm packages, so `ecosystem:npm` now selects it. `s1703_equivalent_selections_give_the_same_record` asserts that `-npm` equals `-ecosystem:npm`, which stops being true: that test changes, and the change is predicted.
- **R3, retiring the `deno` kind:**
  - `passed_over.rs`: `kind_of`, `COLLECTED`, `tracking_issue`, `reader_of` (Deno files under a skipped directory become `directory-skipped`), and its unit tests;
  - `report/ecosystems.data` rows 19 and 20, and `ecosystems.rs` `ecosystem_for_marker` (a `deno` arm);
  - `report/significance.rs`;
  - `compositions.rs` `kind_ecosystem`;
  - the tests that expect `deno` to be `no_reader` (`repo_report_ecosystems.rs`, `passed_over_inputs.rs`, which ends `inputs-without-reader: compose, deno`).
- **R4, Pants:** `pants_jvm/mod.rs:273` registers `**/*.lock`. Patterns match basenames, so every `*.lock` is dispatched to it, and the census counts it as claimed. The reader's own filter is `3rdparty/jvm/`. Deno's `deno.lock` is excluded at registration: a basename the pattern no longer matches.
- **R5, identity tables:**
  - Nothing rejects `jsr`.
  - `vocab.rs` `reader_ecosystem` needs `deno`, so that C105 `declarations-unread` names a real type.
  - `scan_fs/mod.rs:985`'s name-version edge keys gain `jsr`.
- **R6, reason strings:** two new strings are locked in `unresolved_reason_universal.rs` and the spec 236 contract. The file count goes from 22 to 23.

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependencies |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass, with a recorded exception: `pkg:jsr` is a proposed type (#457), by the maintainer's decision, as `pkg:helm` is |
| VII. Test isolation | Pass: synthetic `waybill-fixture-*` trees, `--offline` |
| VIII. Completeness | Pass, strengthened: Deno projects are no longer passed over |
| IX. Accuracy | Pass: a bare npm name the lock holds at several versions leaves the list unread rather than guessed |
| X. Transparency | Pass: other hosts' URLs are C341 records |

## Phases

The research is the probe and the census (`measurements/`). The tasks are in [tasks.md](tasks.md).
