# Implementation Plan: what a scan passes over (#2040, #2077, #2164)

**Branch**: `2004-passed-over-inputs` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

## Summary

The files are collected during the shared walk (spec 664's `walk_registry`), not by a walk of their own:
- a `--path` scan registers `passed-over`, a registration that is not a cataloger, so no `--catalogers` term selects or deselects it;
- its `descend_into` opens `build`, `dist`, `target` and `out`, and the dot-directories the manifest readers enter, with dispatch under them to this registration alone; the shared walk applies `--exclude-path`;
- after the walk, `passed_over::extract` sorts what it collected: under a skipped directory, a reader's file (FR-001); elsewhere, an input with no reader (FR-002).

The pre-join pass `pass:passed-over-inputs`, after the components are final, drops every file a component lists as read.

The first gives C255 entries with a new reason, `directory-skipped`, and a new loss class, `Skipped`. The second gives one new document fact, `waybill:inputs-without-reader` (C348). Completeness gets a C105 code for each (FR-003). The pip requirements parser reads `-e <vcs|url>` as the line without `-e` (FR-004).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`. **Dependencies**: existing only. **Testing**: `cargo nextest run --workspace`; `waybill-cli/tests/passed_over_inputs.rs` (a module of `it`). **Constraints**: documents change only as predicted (`measurements/predictions.md`); no walk of its own (the walker audit, spec 664 FR-008), cost measured on the largest quality targets.

## Design

| Piece | Where | Rule |
|---|---|---|
| C255 reason | `scan_fs/catalog/mod.rs` `Reason::DirectorySkipped` → `directory-skipped` | A file under a skipped `build`/`dist`/`target`/`out` that a reader recognises, and no component lists as a source file |
| Loss class | `scan_fs/catalog/failures.rs` `Loss::Skipped` | Completeness: `inputs-in-skipped-directories: <catalogers>`. CycloneDX compositions: `incomplete`, as for a known gap. Root selection (`root_selector.rs`): no effect. Spec 1695's withdrawal is for a reader that lost a project it read, not a deliberate skip. `--fail-on-lost-reader` (`scan_cmd.rs`): not lost, as for `Chosen` |
| Recognised files | `passed_over::reader_of`: file name → cataloger | The readers' manifests and lockfiles: npm, pip, cargo, go, maven, gradle, gem, composer, mix, rebar, dart, swift, cocoapods, sbt, cabal/stack, cmake, conan, vcpkg, helm, bazel, nuget. Each cataloger name is the one C255 already uses |
| C348 | `scan_fs/passed_over.rs`, a `DocumentFact` (as spec 1978's C341) | `[{"file","kind"}]`, sorted by kind then file; absent when empty |
| Kinds | the same module | D3's table. `setup.py` only with `import setuptools`/`from setuptools`/`import distutils`/`from distutils`. `environment.y*ml` only with a top-level `dependencies:` line. `Pipfile` only without `Pipfile.lock`. The no-reader names in `report/ecosystems.data`, minus Nix |
| C105 codes | `generate/graph_completeness/reason_codes.rs` | `InputsInSkippedDirectories { catalogers, ecosystems }` and `InputsWithoutReader { kinds }`, both lowering C104 to `partial`, or `unknown` with no other component |
| WARN | `pass:passed-over-inputs` | D5: one per kind and one for skipped directories, with a count, up to three files, and the tracking issue |
| `-e` | `scan_fs/package_db/pip/requirements*` | after `-e`/`--editable`, a VCS or URL reference is parsed as a plain line; a local path keeps spec 1999's handling |
| Image scans | `build_pilot_registry` | the registration is made only for a `--path` scan (D6) |

Paths in both records are relative to the scan root, `/`-separated. The walk reads no file outside the scan root and follows no symlink out of it.

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependencies |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: one new key, `waybill:inputs-without-reader` (C348), with FR-005's audit. C255 gains a value, `directory-skipped`, under C255's own audit. Nothing native is duplicated |
| VI. Three crates | Pass: `waybill-cli`; the key's registration is in `waybill-common` (spec 1955) |
| VII. Test isolation | Pass: synthetic trees with `waybill-fixture-*` names, `--offline`, fresh `HOME` |
| VIII. Completeness | Pass, strengthened: a scan that passed over an input no longer says `complete` |
| IX. Accuracy | Pass: no component is added or removed by the records, and a file a component lists is never listed as unread |
| X. Transparency | Pass, strengthened: the skipped and unread files are named |

## Phases

Research is the spec's tables and `measurements/census.txt`. Tasks are in [tasks.md](tasks.md). `update-agent-context.sh` is not run, per the project's rule.
