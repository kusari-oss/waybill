# Implementation Plan: archives and paths (#1881, #1880, #1979, #1977, #1856)

**Branch**: `2003-archive-paths` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

## Summary

Five fixes where each rule lives: the member's request (`scan_fs/mod.rs` `for_member`), the member's resolved pass and the archive merge (`scan_fs/mod.rs`, `archive/merge.rs`, `command_passes.rs`), the find-coverage sum (`cmake/searches.rs`) and build-tree read (`cmake.rs`), the workspace-member pass (`scan_fs/mod.rs`, `pre_join_passes.rs`), and the Yocto recipe reader (`yocto/recipe.rs`).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`. **Dependencies**: existing only. **Testing**: `cargo nextest run --workspace`; `waybill-cli/tests/archive_paths.rs` (in `it`). **Constraints**: documents change only as predicted (`measurements/predictions.md`).

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependencies |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: no new `waybill:*` field |
| VI. Three crates | Pass: `waybill-cli` only |
| VII. Test isolation | Pass: synthetic trees, `--offline`, fresh `HOME` |
| VIII. Completeness | Pass, strengthened: members' skips and searches are counted |
| IX. Accuracy | Pass, strengthened: an excluded directory stays excluded inside an archive |
| X. Transparency | Pass, strengthened: paths are the scan root's |

## Phases

Research in the spec's table; tasks in [tasks.md](tasks.md). `update-agent-context.sh` is not run, per the project's rule.
