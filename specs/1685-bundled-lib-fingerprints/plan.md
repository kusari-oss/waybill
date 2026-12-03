# Implementation Plan: Symbol fingerprints for common bundled C libraries

**Branch**: `1685-bundled-lib-fingerprints` | **Date**: 2026-12-03 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1685-bundled-lib-fingerprints/spec.md` (#1527).

## Summary

**What it adds:** built-in fingerprints, so that a bundled, renamed copy of a common C library is identified by the public API it **defines**.

**How it is built:**
- **A second built-in table, `BUNDLED_LIBRARIES`:** it is matched on every scan, against a new `defined_symbols` list (imports never count).
  - It is separate from the existing 7 fingerprints because the external corpus *replaces* those 7 when an operator opts in (research R4).
- **Output:** a match emits exactly what the existing fingerprint path emits (`pkg:generic/<library>`, no version).
- **Absorbed into a stronger identification:** a match becomes evidence on an existing identification instead of a second component:
  - a curated version string on the same file, through the existing in-file corroboration (R6);
  - an installed-library record listing the file, through spec 1645's reconciliation, extended (R7).

**Measured first (FR-001, T001–T007):**
- **What is measured:** which of the 15 libraries the SDK actually ships, which waybill already identifies, and how precise each candidate fingerprint is.
- **Where:** the SDK and the runner's own libraries in the fixture repository's CI, and the public corpus locally.
- **Read by:** an independent reader, `readelf`.

**Decided by that measurement:** each fingerprint's symbols and required count follow a stated rule (R5): every copy that is the library must match, no other file may, and at least 6 symbols are required.

## Technical Context

- **Language/version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only.
  - `object` (`.dynsym`, Mach-O symbols, PE exports, already read);
  - `serde_json`, `tracing`.
  - **Zero new Cargo dependencies** (FR-011).
- **Measurement tools (development only, never shipped):**
  - Python 3 stdlib, run with `-I -B`;
  - `readelf` (binutils) in CI and in a `debian` container locally;
  - `docker` for the `image-postgres16` root filesystem.
- **Storage:** N/A. The table is `const` data; everything else is in process per scan.
- **Testing:**
  - `cargo nextest` plus doctests via `scripts/pre-pr.sh`;
  - synthetic ELF fixtures built in-test (`tests/common/installed_lib.rs`, extended with a soname plus `.dynsym` plus private-version helper, R10);
  - `assert_parity`;
  - mutations per SC-007.
- **Target platform:** all hosts scan; the new fingerprints match ELF files only, which is the measured case (research R3).
- **Project type:** single Rust workspace (`waybill-cli`).
- **Performance goal (SC-005, R9):** the branch's median is at most `main`'s median, plus `main`'s spread, plus the median change in `symbols_ms`, all from one `measure-full` run. `after.md` records whether `symbols_ms` is wall time or summed across worker threads, and reports the wall-clock difference beside the bound, as spec 1684 did.
- **Constraints:**
  - no version from a file name, soname or symbol version;
  - no network at scan time;
  - the existing 7 fingerprints and the external corpus unchanged;
  - documents of trees with no new match byte-identical.
- **Scale:**
  - up to 15 fingerprints × up to 12 symbols;
  - the SDK's 1,914 binary-tier candidates (spec 1684's `measure-full` timing line);
  - the runner's `/usr/lib`, of a size T003 records.

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency; the measurement tools are development-only. |
| III. Fail closed | Pass. A file below the required count is not identified. An ambiguous record is not merged. |
| IV. Type-driven correctness | Pass. The table's entries are typed (`BundledFingerprint`, `Provenance`), reconciliation reuses spec 1645's `Verdict` enum, and table invariants (sorted, unique, `6 ≤ required ≤ len`, non-empty `record_names`) are asserted by tests. |
| V. Specification compliance | Pass. One new row, C253 `waybill:record-declared-name` (FR-013), after checking that no native CycloneDX or SPDX field holds a former component name. Identity uses `pkg:generic`, as the existing path does, and the fields are those of the existing fingerprint wire (contract). |
| VII. Test isolation | Pass. Synthetic ELF bytes with `waybill-fixture-*` file names, and no SDK bytes in the repository. The SDK is measured in the fixture repository's CI only. |
| VIII. Completeness | Improved. Bundled copies that nothing identifies today get an identity (SC-001; the count comes from T004). |
| IX. Accuracy | Guarded. Each fingerprint is accepted only at 0 measured false matches (SC-002), and matches count only defined symbols (FR-012). A library that cannot reach that is deferred, not shipped (R5). |
| X. Transparency | Pass. `waybill:fingerprint-symbols-matched` says how much matched; reconciliation verdicts are in the census log, and a counters line reports matches by outcome. |
| XI / XII. Enrichment, external data | Pass. No scan-time data source. Provenance is recorded per fingerprint for #1667. |

No violations. Complexity tracking: none.

**Re-check after design:** unchanged. R4's decision (a second table) keeps Principle V's contract with the external corpus (`bundled_records()` stays identical to its seed). It is recorded as an amendment to FR-005's mechanism, not to its intent.

## Project Structure

### Documentation (this feature)

```text
specs/1685-bundled-lib-fingerprints/
├── spec.md
├── plan.md               # this file
├── research.md           # R1–R10
├── data-model.md
├── quickstart.md
├── contracts/
│   └── fingerprints.md
├── measurements/         # T001–T007, T017, T020–T021
│   ├── extract_api.py    # upstream API lists, pinned (R2)
│   ├── api/              # <slug>.txt, one per library
│   ├── api-sources.md    # URL, tag, sha256; deferrals
│   ├── fingerprints.py   # the readelf probe (R1), identical to the fixture copy
│   ├── corpus_census.py  # runs the probe over the public corpus locally
│   ├── join_gap.py       # FR-001b
│   ├── select.py         # R5 rule → selection.md, precision.md
│   ├── predict_goldens.py# FR-001d
│   ├── census.md         # what the measurement found
│   └── after.md
├── checklists/requirements.md
└── tasks.md
```

### Source code

```text
waybill-cli/src/scan_fs/binary/
├── bundled_fingerprints.rs   # NEW: BUNDLED_LIBRARIES, Provenance, match_defined(), guard + table tests
├── scan.rs                   # defined_symbols collected beside symbol_names (R3)
├── entry.rs                  # BinaryScan::defined_symbols
└── mod.rs                    # match BUNDLED_LIBRARIES after the existing fingerprints; counters line
waybill-cli/src/scan_fs/library_identity.rs   # fingerprint entries in findings()/reconcile() (R7)
waybill-cli/tests/common/installed_lib.rs     # soname + .dynsym + .gnu.version_d helper (R10)
waybill-cli/tests/bundled_fingerprints.rs     # NEW: US1–US3 integration tests
docs/reference/binary-identity.md             # the new table, the defined-symbol rule, the counters
```

**Structure decision:** one new module holds the table and its matcher. It keeps the 7-entry `symbol_fingerprint.rs` and the external-corpus machinery untouched, which is what keeps FR-009 and the contract's "does not change" list true.

## Phase order

1. **Measure (T001–T007).**
   - Pin the API sources.
   - Run the SDK and runner census (CI) and the corpus census (local).
   - Join with main's output (FR-001b).
   - Apply R5 (symbols, required count, precision).
   - Predict golden changes (FR-001d).
   - Decide the final library list and deferrals.
   - **Stop point:** if the join shows no unidentified bundled copy on the SDK, report to the user before building. SC-001 would then rest on the corpus and the runner's libraries alone.
2. **Foundation:** `defined_symbols` and the table with its invariants.
3. **US1:** matching and emission. **US3:** precision tests and the below-count fixture. **US2:** reconciliation.
4. **Polish:**
   - docs, CHANGELOG and CLAUDE.md;
   - the gate;
   - re-measure (`measure-full`) and the corpus golden dispatch against FR-001d's predictions;
   - privacy check and PR.

## Complexity Tracking

None.
