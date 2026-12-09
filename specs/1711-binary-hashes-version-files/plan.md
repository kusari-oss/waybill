# Implementation Plan: Binary hashes in the hash fields, and CMake's other version-file spellings

**Branch**: `1711-binary-hashes-version-files` | **Date**: 2026-12-09 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1711-binary-hashes-version-files/spec.md`

## Summary

**Hashes (#1904).** File-level binary components already compute their SHA-256 and put it in the PURL. Two builders discard it on the way to the hash field (`with_sha256_placeholder`). They will keep it, as the static-library and archive builders do, so all three formats carry it with no emitter change.
- No pass moves a file's hash onto a package (research R2).
- The file tier's hash-coverage rule removes nothing on the SDK or the corpus (R3).
- The CISA rows 12 and 13 recipes report the share, and a new corpus invariant I17 checks every `file-sha256` component.

**CMake (#1919).** The reader accepts CMake's four version-file spellings, exactly as CMake 4.5.1 was measured to read them (R4):
- exact case;
- `-version` before `Version` when both exist for one config.

A version file the config `include()`s literally from its own directory is read too (clarification A), and is marked with new row C261. CMake's own version selection never reads that file (measured, R4).

Spec 1710's guard narrows from "a file named `*version.cmake`" to "a CMake version record from this directory" (R6).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `waybill_common::types::hash::ContentHash`, `installed_lib::cmake_version::{commands, strip_comments, parse}`, `location::resolve_in_root`, the parity extractor macros, `serde_json`. **Zero new Cargo dependencies** (FR-017).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest` plus doctests (constitution 4.1.0).
- **New tests:** an integration test `tests/binary_hashes_version_files.rs` with baselines saved at the base `d26b5360` (`WAYBILL_UPDATE_BINARY_HASHES_VERSION_FILES`), and the corpus invariant I17.
- **Mutation checks:** on the two builders, the spelling list, the `-version` precedence, the include rule and the guard.
**Target Platform**: Linux, macOS, Windows hosts (no platform code).
**Project Type**: CLI (`waybill`).
**Performance Goals**: no added file reads or hashing. SDK scan time within run-to-run noise (SC-008). Document growth measured (predicted +1% to +2% per format).
**Constraints**: byte-identical output on trees with neither shape (FR-014). Every changed baseline predicted per file (`measurements/baselines-predicted.tsv`: 217 files, 385 components).
**Scale/Scope**: SDK 1,868 components gain a hash, 2 CMake records added. Corpus: 1 component in `image-postgres16`.

## Constitution Check

| Principle | Assessment |
|---|---|
| I. Pure Rust, statically linked | Pass. No dependency added. |
| II. eBPF-only observation | N/A (scan mode). |
| III. Fail closed | Pass. An unreadable or non-literal included file is not read, so no version is guessed. A computed version stays `computed-version`. |
| IV. Type-driven correctness | Pass. `Record.included_by: Option<PathBuf>` instead of a flag. The `RecordKind` matches stay exhaustive. No new `unwrap` outside tests. |
| V. Specification compliance | Pass and the point of US1: the hash moves into the formats' native fields (`hashes`, `checksums`, `verifiedUsing`). The CISA coverage matrix is corrected to measure the share. C261 is used only after a native-field audit found no slot (contract). CycloneDX 1.6 and 1.7 schema validation unchanged (hash entries already validate on static libraries). |
| VI. Three-crate architecture | Pass. `waybill-cli` only. |
| VII. Test isolation | Pass. Synthetic `waybill-fixture-*` binaries and CMake files. The SDK is measured locally, never committed. |
| VIII. Completeness | Pass. Two more CMake versions read on the SDK; one more export-set location attached. |
| IX. Accuracy | Pass. A hash is only ever the digest of that component's own bytes (R2). The `-version` precedence follows CMake. Stray modules no longer suppress a package. |
| X. Transparency | Pass. C261 tells consumers a version comes from a file CMake's version selection does not read. The CISA recipe states the share instead of implying full coverage. |
| XI/XII. Enrichment | N/A. |

Re-check after Phase 1: unchanged. The design adds one field (`included_by`), one row (C261) and one invariant (I17); none conflicts with a principle.

## Project Structure

### Documentation (this feature)

```text
specs/1711-binary-hashes-version-files/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/
│   ├── c261-cmake-version-included-by.md
│   ├── i17-file-hash-present.md
│   └── cisa-hash-recipes.md
├── measurements/
│   ├── base.md                    # SDK and corpus at d26b5360
│   ├── baselines-predicted.tsv    # 217 committed baselines, per format
│   ├── hash_coverage.py, hashless_per_document.py, cmake_probe.sh
│   └── (implementation adds) sdk-after.md, goldens.md, mutations.md
├── checklists/requirements.md
└── tasks.md                       # /speckit-tasks
```

### Source Code

```text
waybill-cli/src/scan_fs/binary/entry.rs                       # two builders keep the hash; helper removed
waybill-cli/src/scan_fs/package_db/installed_lib/mod.rs       # four spellings; -version precedence; included records; Record.included_by
waybill-cli/src/scan_fs/package_db/installed_lib/targets.rs   # Parsed.version_includes
waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs   # guard from records; C261 on the entry
waybill-cli/src/parity/extractors/{mod,cdx,spdx2,spdx3}.rs    # C261
waybill-cli/tests/binary_hashes_version_files.rs              # new
waybill-cli/tests/fixtures/binary_hashes_version_files/       # baselines saved at d26b5360
waybill-cli/tests/corpus_harness_195/invariants/{mod.rs,checks/file_hash_present.rs,checks/mod.rs}  # I17
docs/reference/sbom-format-mapping.md                         # C261; C225 text (guard, spellings)
docs/reference/sbom-invariants.md                             # I17
docs/cisa-2026-coverage.md                                    # rows 12-13, Appendix A recipes
CHANGELOG.md, CLAUDE.md
```

**Structure decision**: as above; no new module. Existing baselines regenerate through their own variables: `WAYBILL_UPDATE_BINARY_TIER_BASELINE`, `_CATALOGER_PASS_HOOKS`, `_CATALOGER_SELECTION`, `_FILE_TIER_BASELINE`, `_INSTALLED_RECORD_SCOPE_GOLDENS`, `_LLVM_RUNTIME_OWNERSHIP`, `_OS_READERS_BASELINE`, `_CDX_GOLDENS` (pkg_alias_binding; run that test alone), `_ROCM_VERSIONS_GRAPH`, `_SHIPPED_BINARIES_COMPLETE`, `_TEST_RUNNER_EVIDENCE`, `_VERSION_BOUNDARY_GOLDENS`, `_WILDCARD_PINS_NOTE_OS`.

## Order of work

1. **Base.** Save the new test's baselines at `d26b5360`, before any code change.
2. **US1 hashes.** Change the builders. Regenerate the 13 suites and check each changed file against `baselines-predicted.tsv`: same files, and per file exactly the predicted number of components gaining one SHA-256 equal to their PURL digest, with no other change (normalized diff).
3. **US3 spellings, then US4 includes, then the guard.** Unit and integration tests for each. Predict the SDK counts (R7) before the run.
4. **US2.** Write the CISA recipes and I17, then the docs.
5. **SDK after-run.** Counts against R7; sizes; three timing runs each, base vs branch, alternating.
6. **Mutations.** Then the gate, then the corpus regen: predicted `image-postgres16` only. Every task ticked before the corpus dispatch; the corpus result goes in the PR description.

## Complexity Tracking

None.
