# Implementation Plan: The original 7 symbol fingerprints count only symbols a file defines

**Branch**: `1688-defined-symbol-fingerprints` | **Date**: 2026-12-04 | **Spec**: [spec.md](spec.md)
**Input**: `specs/1688-defined-symbol-fingerprints/spec.md` (#1814).

## Summary

**The defect:** the 7 built-in fingerprints, and the external corpus, match against `BinaryScan::symbol_names`. For ELF that is every `.dynsym` entry and for Mach-O every global symbol, imports included. A program that calls sqlite is reported as containing sqlite.

**The change, in one place (research R1):**
- `scan.rs` builds `symbol_names` from defined symbols only: ELF `.dynsym` entries that are not undefined, Mach-O global symbols that are not undefined. PE export names are unchanged.
- The three readers of `symbol_names` (the built-in 7, the corpus's v1 records, the v2 bridge) then follow one rule, which is FR-002 and FR-006.
- `defined_symbols` stays ELF-only, so spec 1685's 15 are untouched (FR-007).
- The version-string corroboration count follows automatically (FR-004, R3).

**Predictions, written before code (FR-001):**
- **Goldens:** 0 changes (R7).
- **SDK:** `librocprof-sys.so.1.7.0` leaves `pkg:generic/sqlite`. Every other change comes from a fresh census with a per-file join against today's document (R4, R5).

## Technical Context

- **Language/version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only: `object` 0.36 (`ObjectSymbol::is_undefined`, `is_global`), the fingerprint matchers. **Zero new Cargo dependencies** (FR-008).
- **Measurement only:** Python 3 stdlib (`-I -B`); `readelf` on Linux, Apple `nm` on macOS, `llvm-readobj` on Windows, all in the fixture repository's CI (R4).
- **Storage:** N/A, in process per scan.
- **Testing:** `cargo nextest` plus doctests via `scripts/pre-pr.sh`; unit tests in `scan.rs`; integration tests through `assert_parity`; corpus-path tests seeding a cache directory, as `airgapped_fingerprint_roundtrip.rs` does; mutations (SC-006).
- **Target platform:** all hosts. ELF, Mach-O and PE are read on every host.
- **Performance:** one filter on a list already iterated. The ELF `defined_symbols` copy is reused instead of a second iteration.
- **Constraints:** symbol lists and required counts unchanged (FR-003); no new annotation.
- **Scale:** on the SDK, 1 import-only match removed (spec 1685's census). The runner has 28 and `postgres:16` 3, but neither is a scanned target.

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass. A file with too few defined symbols is not identified. The census workflow fails when a reader tool is missing instead of reporting zero (R4). |
| IV. Type-driven correctness | Pass. One construction site decides the rule for every consumer, so no consumer can apply the old one. |
| V. Specification compliance | Pass. No new catalog row or annotation. Existing values change (R8). |
| VII. Test isolation | Pass. Synthetic `waybill-fixture-*` files; corpus tests use a seeded temporary cache; the SDK is measured in fixture CI only. |
| VIII. Completeness | Pass. No real copy may be lost (SC-002, measured). A program that calls a library keeps its dynamic-linkage edge to it. |
| IX. Accuracy | Improved. False "contains" claims are removed: 28 on the runner and 3 on `postgres:16` by spec 1685's census. |
| X. Transparency | Pass. The linkage edge still records the dependency; nothing is claimed that was not observed. |

No violations. Complexity tracking: none. **Re-check after design:** unchanged.

## Project Structure

```text
specs/1688-defined-symbol-fingerprints/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── measurements/     # defined_symbols.py, existing7.json, census/, census.md, join_before.py, join_after.py, join_roots.py, after.md, mutations.md
└── checklists/requirements.md

waybill-cli/src/scan_fs/binary/scan.rs                # symbol_names: defined only (ELF, Mach-O)
waybill-cli/src/scan_fs/binary/entry.rs               # BinaryScan field docs
waybill-cli/src/scan_fs/binary/symbol_fingerprint.rs  # doc comment; unit tests
waybill-cli/tests/defined_symbol_fingerprints.rs      # NEW: ELF, Mach-O, PE, corroboration, corpus v1 and v2
```

**Fixture repository** (`kusari-sandbox/waybill-fixture-therock-sdk`): `census/defined_symbols.py` and `.github/workflows/census-defined.yml` (linux: SDK, runner `/usr`, `postgres:16`; macos-latest; windows-latest). With `waybill_ref` and `base_ref`, the same workflow also scans every root with waybill at both refs, which is how SC-002 and SC-003 are measured beyond the SDK.

**Structure decision:** single crate, `waybill-cli` only.

## Complexity Tracking

None.
