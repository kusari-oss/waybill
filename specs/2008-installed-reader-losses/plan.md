# Implementation Plan: a reader that skips part of an input says so, for the installed, image and repository readers (#2156)

**Branch**: `2008-installed-reader-losses` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

## Summary

Each site in the spec's table records beside its `warn!`, using spec 2007's sink (`scan_fs/catalog/losses.rs`): `unreadable`, `lost(…, Lost::Limit)`, `unnamed` and `form_not_read`. git-submodule, ipk, therock and yocto read during the shared walk or their `finalize`, where the sink is already open.

installed-lib decides its skips later, in `pass:installed-lib-resolve`, after the OS-package claims are known (spec 1531, research R2). That is after the pilot's sink has been attached. The pass opens a sink of its own, and `scan_path` attaches it after the passes run, by the same rules as `CatalogOutputs::attach`.

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`. **Dependencies**: existing only (`flate2` and `tar` for the `.ipk` test inputs, `git` for the git-submodule trees, as `git_submodule_reader.rs` uses it). **Testing**: `cargo nextest run --workspace`; `waybill-cli/tests/installed_reader_losses.rs`, a module of `it`. **Constraints**: documents change only as predicted (`measurements/predictions.md`).

## Design

| Piece | Where | Rule |
|---|---|---|
| A sink's records | `catalog/dispatch.rs` | `attach`'s mapping becomes `sink_records(sink, root, statuses)`, which returns the C255 entries and C341 items. `attach` and `scan_path` both call it |
| installed-lib's post-pass | `joined_entry_passes.rs`, `scan_fs/mod.rs` | `INSTALLED_LIB_RESOLVE` runs `resolve` inside `losses::during`, and keeps the sink on the stage, under the pass's `InstalledLibCoverage` write. After `run_passes`, `scan_path` adds its C255 entries to `cataloger_failures` and its C341 items to the document's `UNNAMED_DECLARATIONS_DOC` (`normalised`) |
| installed-lib's reasons (D2) | `installed_lib/resolve.rs` 362 | owned and unrecognised are not recorded; the three version reasons are `form_not_read(name)`; `malformed` is `unreadable`, or `Lost::Limit` when the file is over `MAX_FILE_BYTES` |
| ipk (D4) | `ipk_file.rs` `on_ipk_file` | a salvaged or unsalvageable archive records the `.ipk`: `Lost::Limit` for `ControlOversize`, else `unreadable` |
| yocto recipe body (D5) | `yocto/recipe_body.rs` | a top-level read failure records the `.bb`; an include that exists and fails records the include; the depth limit records the include not read |
| Sites | the readers in the spec's table | one call beside each F, E, N, U and L site |

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependencies |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: no new key or reason. C255 and C341 carry these readers' records under their existing reasons |
| VI. Three crates | Pass: `waybill-cli` only |
| VII. Test isolation | Pass: synthetic trees with `waybill-fixture-*` names, `--offline`, fresh `HOME`, git with no system or global config |
| VIII. Completeness | Pass, strengthened: a document with a lost part is never `complete` |
| IX. Accuracy | Pass: no component is added or removed (FR-006) |
| X. Transparency | Pass, strengthened: the lost file, the declaration and the limit are named |

## Phases

Research is the spec's table and `measurements/` (`classify.md`). Tasks are in [tasks.md](tasks.md). `update-agent-context.sh` is not run, per the project's rule.
