# Implementation Plan: Fingerprint records: what a record should be able to say (#1832)

**Branch**: `1963-fingerprint-record-model` | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1963-fingerprint-record-model/spec.md`

## Summary

An investigation. It measures what a fingerprint record must be able to say on real binaries, then writes one design note (`design.md`) that settles:
- the record model, as evidence on spec 1962's library entries;
- how an uncertain identification appears in each format;
- where every current record and flag goes.

**Measurements:**
- a census workflow in the TheRock fixture repository, on Linux, macOS and Windows runners, modelled on spec 1688's `census-defined`;
- local probes over Homebrew's Mach-O libraries;
- the libraries' own symbol ledgers (OpenSSL's `libcrypto.num` at release tags, zlib's `zlib.map`).

**No waybill code changes.**

## Technical Context

**Language/Version**:
- **Probes:** Python 3 (standard library, run with `-I -B`) and POSIX shell.
- **Binary readers:** `readelf` (binutils) for ELF, Apple `nm` for Mach-O, `llvm-readobj` for PE.
- **waybill:** Rust stays at the pinned 1.98.1 and is unchanged.

**Primary Dependencies**: none new. In CI: GitHub's Ubuntu, macOS and Windows runners. Inputs installed there, verified at the task:
- Homebrew `libressl`;
- an Alpine container's `libressl`;
- Ubuntu's `android-libboringssl`;
- an OpenSSL 1.1 image.

**Storage**: committed files only.
- The note: `specs/1963-fingerprint-record-model/design.md`.
- Measurements and local probes: `measurements/`.
- The census workflow and its script: in `kusari-sandbox/waybill-fixture-therock-sdk`. The spec records the run IDs and the script's SHA-256.

**Testing**: no tests. A probe is re-run on its recorded inputs to reproduce its numbers (SC-005); the census reruns by dispatch.
**Target Platform**: macOS locally; Ubuntu 24.04, macOS and Windows GitHub runners.
**Project Type**: investigation (documentation and measurement) for a CLI.
**Performance Goals**: none.
**Constraints**:
- no change to emitted documents (FR-012), and no new Cargo dependency (FR-013);
- TheRock only through the fixture workflows (FR-010);
- no tool comparisons in public artifacts (FR-011).
**Scale/Scope**:
- 29 current records and 9 version-2 fields or groups;
- 6 cases and 6 discriminators;
- 2 libraries for the version question;
- 3 binary formats.

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No dependency; the probes are outside the product. |
| IV. Type-driven correctness | Pass. The note proposes a typed model with closed evidence and discriminator kinds (spec Decision 5). |
| V. Specification compliance | Pass. The note's output shapes must use native fields first and audit every `waybill:` row (FR-008). CycloneDX's `evidence.identity` array is measured to carry clarification 1's candidates (R5). |
| VII. Test isolation | Pass. No test is added or changed. |
| VIII/IX. Completeness, accuracy | Pass. An ambiguous identification is never presented as one library (clarification 1). A version from symbols only where measured as decisive (clarification 4). |
| X. Transparency | Pass. Candidates and the evidence behind them stay visible in the document. |
| XII. External data | Pass. The ledgers are read at design time; nothing new at scan time. |

Re-checked after design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1963-fingerprint-record-model/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/
│   ├── design-note.md      # what design.md must contain
│   └── measurement.md      # the shape of every measurement file
├── design.md               # the deliverable (tasks)
├── measurements/           # probes, run IDs, derived tables (tasks)
├── checklists/requirements.md
└── tasks.md                # /speckit-tasks
```

### Source Code (repository root)

None in waybill. In `kusari-sandbox/waybill-fixture-therock-sdk`:

```text
.github/workflows/census-1963.yml    # Linux (SDK, postgres:16, /usr, Alpine LibreSSL, BoringSSL, OpenSSL 1.1), macOS (Cellar + libressl), Windows (System32 + Git for Windows)
census/fingerprint_records.py        # the probe: per root, per binary, the record overlap and the discriminators
```

**Structure Decision**: measurements run where the inputs are: CI runners for TheRock, other operating systems and packages; locally for Homebrew's Mach-O libraries and the ledgers. This is the precedent of specs 1685–1706. The derived numbers are committed to this spec.

## Sequencing

1. **Hypothesis down first.** `data-model.md` states the hypothesis H1 and the tables the note must fill, so the measurements are designed against it.
2. **Local probes:**
   - Homebrew's `openssl@3`, `gnutls`, `sqlite`, `pcre2`: their exports against the 29 records;
   - the OpenSSL and zlib ledgers: derived version ranges.
3. **The census workflow:** written, dispatched, and its results derived into `measurements/`.
4. **The SPDX output audit** (R5's prediction).
5. **`design.md`:** the case table, disposition table, migration table, output shapes and question decisions.
6. **The implementation issue** (FR-014).

## Complexity Tracking

| Item | Why needed | Simpler alternative rejected because |
|---|---|---|
| A census workflow in another repository | TheRock may not be scanned locally (FR-010), and Windows and Linux inputs need runners | local-only measurement covers neither PE nor ELF distribution builds |
| OpenSSL ledgers read at several tags | the ledger is renumbered at each major release (R4) | `master` alone says nothing about 1.1 against 3.x |
