# Implementation Plan: pip reads the requirements files and locks it passed over in silence (#1583, #2041, #2039)

**Branch**: `2011-pip-unread-inputs` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

## Summary

**#2041:** `is_requirements_file` takes any `*requirements*.txt`, and any `.txt` directly in a `requirements` directory, except a newly read name containing `constraint`. The walker's patterns gain `**/requirements/*.txt`. `classify_requirements_scope_under` gains two rules:
- a `requirements/<stem>.txt` takes a scope word from its stem's tokens;
- a newly read file no rule scopes gets `RequirementsScope::Unknown`, which is C155 `unknown` with no lifecycle scope.

**#1583:** `requirements_txt::plan_includes` runs once, before the per-root reads. It lists the files each project root reads under their names, follows their `-r` lines, and records the D3 losses. It returns:
- the newly read names to skip under D4;
- each file read only through an include, with its D2 scope and the files that include it.

`read_included` reads those files after the per-root loop.

**#2039:** `pip/pylock.rs` reads `pylock.toml` and `pylock.<name>.toml` in each project root, beside `uv.lock`. The walker's patterns and `has_python_project_marker` include them.

**D5:** `merge_without_override` removes `unknown` when a runtime file also declares the package, and keeps it against a scoped file. `ci_scope::apply` (R8) keeps `unknown`.

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`. **Dependencies**: existing only (`toml`). **Testing**: `cargo nextest run --workspace`; `waybill-cli/tests/pip_unread_inputs.rs`, a module of `it`. **Constraints**: documents change only as predicted (`measurements/predictions.md`).

## Design

| Piece | Where | Rule |
|---|---|---|
| Names | `pip/requirements_txt.rs` `is_requirements_file`, `classify_requirements_scope_under`; `pip/mod.rs` `registration` | FR-003, D4 (by name) |
| Includes | `pip/requirements_txt.rs` `plan_includes`, `read_included`; `pip/mod.rs` `finalize_with` | FR-001, FR-002, D1 to D4 |
| `unknown` | `pip/requirements_txt.rs` `RequirementsScope::Unknown`; `pip/mod.rs` `merge_without_override`; `scan_fs/ci_scope.rs` | D5 |
| pylock | `pip/pylock.rs`; `pip/mod.rs` `registration`, `finalize_with`, `has_python_project_marker` | FR-004, D6 |

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependencies |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: hashes and the artifact URL go to the native fields uv.lock's components already use; C155 and C157 gain one value each |
| VI. Three crates | Pass: `waybill-cli` only |
| VII. Test isolation | Pass: synthetic trees, `--offline` |
| VIII. Completeness | Pass, strengthened: declared and locked packages on disk are reported, and an include that cannot be read is recorded |
| IX. Accuracy | Pass: a file whose name gives no scope says `unknown` rather than runtime, and constraints files are not read as declarations |
| X. Transparency | Pass, strengthened |
| Scan root | Pass: a `-r` target outside the scan root, or a link out of it, is never opened |

## Phases

Research is the probe (`measurements/`). Tasks are in [tasks.md](tasks.md). `update-agent-context.sh` is not run, per the project's rule.
