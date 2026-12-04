# Implementation Plan: Test-scope executables named by Catch2 discovery scripts

**Branch**: `1686-catch-discovery-scope` | **Date**: 2026-12-04 | **Spec**: [spec.md](spec.md)
**Input**: `specs/1686-catch-discovery-scope/spec.md` (#1574, option B).

## Summary

Spec 1533 counts every `include()` in an installed CTest file as `unresolved`. This spec recognises one measured shape of discovery script, HIP's Catch2 `_include.cmake`, which names its executable as `<script dir>/../<name>` through three fixed commands.

**How it works:**
- **Recognition (research R3):** a recognised script's executable is resolved the way CMake's `file(REAL_PATH)` resolves it, inside the scan root (R4).
- **Declaration:** the executable is declared a test location with the new C62 value `ctest-discovery-script` (R5).
- **Everything else** stays unresolved, as today. Nothing is evaluated.

**Measured:** all 54 HIP scripts match, naming 54 ELF executables (0.485 GB). No corpus golden carries C226, so no golden changes are expected.

## Technical Context

- **Language/version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only.
  - `installed_lib::cmake_version::{commands, strip_comments}` (the CMake tokeniser `ctest.rs` uses);
  - `installed_lib::location::resolve_in_root`;
  - spec 1533's `resolve_ctest`, `TestDeclarations` and `TestRule`;
  - `serde_json`.
  - **Zero new Cargo dependencies** (FR-007).
- **Measurement only:** Python 3 stdlib (`-I -B`) in the fixture repository's CI; a local `cmake` for R2.
- **Storage:** N/A, in process per scan.
- **Testing:** `cargo nextest` plus doctests via `scripts/pre-pr.sh`; unit tests for `recognise()`; integration tests on synthetic `waybill-fixture-*` trees through `assert_parity`; mutations M1–M3.
- **Target platform:** all hosts. Symbolic-link cases are `#[cfg(unix)]` (file-scope gate per the Windows clippy rule).
- **Performance:** one extra small text read per `include()`. 54 on the SDK.
- **Constraints:** recognition, not evaluation (FR-003); no network; files are only read.
- **Scale:** 1 CTest file with includes and 54 scripts on the SDK; 0 in the corpus.

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass. Any deviation, missing script or unreadable path stays `unresolved`. A missing executable is `not-shipped`, never guessed. |
| IV. Type-driven correctness | Pass. `TestRule` gains a variant, and its order sets precedence (R5). `recognise()` is all or nothing. |
| V. Specification compliance | Pass. The scope uses the native carriers spec 1533 uses (CycloneDX `scope`, SPDX 3 `primaryPurpose`). C62 gains a value in its open set, and C226 gains a key; both rows are updated. No new row. |
| VII. Test isolation | Pass. Synthetic trees, and no SDK bytes in the repository. The SDK is measured in the fixture repository's CI only. |
| VIII. Completeness | Improved. 54 test executables, 0.485 GB, gain the test scope. |
| IX. Accuracy | Guarded. Only the exact measured shape is read, and the 24 helpers no script names stay unscoped. Option A, a naming rule, is not adopted. |
| X. Transparency | Pass. A distinct C62 value, and C226 counts by outcome and by rule. |

No violations. Complexity tracking: none. **Re-check after design:** unchanged.

## Project Structure

```text
specs/1686-catch-discovery-scope/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── measurements/       # catch_discovery.py, census.md, upstream-forms/, after.md, mutations.md
└── checklists/requirements.md

waybill-cli/src/scan_fs/package_db/installed_lib/
├── discovery.rs        # NEW: recognise()
├── ctest.rs            # include() words kept
├── resolve.rs          # resolve_ctest resolves recognised includes (R4)
└── mod.rs              # module registration
waybill-cli/src/scan_fs/test_scope.rs     # TestRule::CtestDiscoveryScript
waybill-cli/tests/catch_discovery_scope.rs   # NEW: integration tests
waybill-cli/tests/installed_test_scope.rs    # C226 expected object gains the key
docs/reference/sbom-format-mapping.md        # C62, C226
```

## Phase order

1. **Measure:** commit the census probe and its two runs; generate and commit the upstream forms (R2); check the golden prediction (R5).
2. **Foundation:** `TestRule::CtestDiscoveryScript`, and the `include()` words in `ctest::Parsed`.
3. **US1:** `recognise()` and the resolution in `resolve_ctest`.
4. **US2:** the deviation tests.
5. **Polish:** docs, CHANGELOG and CLAUDE.md; mutations; the gate; the `measure-full` re-measure; the corpus dispatch; the PR.

## Complexity Tracking

None.
