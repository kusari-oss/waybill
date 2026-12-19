# Implementation Plan: A component's licence is what its own data says, read once and written once

**Branch**: `1979-truthful-licences` | **Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1979-truthful-licences/spec.md`

## Summary

Four readers lose a licence the input states, or state one it never said:

- **#2044:** deps.dev's licence merge, shared by every ecosystem, appends any spelling that differs as a string. SPDX then joins two copies of one `OR` choice with `AND`.
- **#2043:** composer parses each locked package's licence and drops it.
- **#2056:** Go reads only an SPDX header from a module's licence file.
- **#2046:** vcpkg ignores overlay-port configuration, and reads each port's manifest as a project's.

The approach (research R1–R8):
- **Comparison:** licences are compared by structural meaning, from the `spdx` crate's parse.
- **Lookups:** the package's own licence wins over a lookup's when it parses, and the other value goes in a new record (C343).
- **Composer:** reads the lock licence through the `composer.json` rules.
- **Go:** reuses spec 1713's licence-file classifier and plumbing.
- **vcpkg:** reads `overlay-ports` and treats ports as ports, recording a non-zero `port-version` separately (C344).
- **#2019:** isolates the deps.dev cache in tests.

## Technical Context

**Language/Version**: Rust stable, workspace toolchain pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only.
- `spdx` (the comparison, already behind `SpdxExpression`);
- `serde`/`serde_json` (vcpkg configuration and records);
- `tracing`;
- dev: `wiremock`, already used by `depsdev_source.rs`'s tests.

**Zero new Cargo dependencies** (FR-017).
**Storage**: N/A. In process per scan. The deps.dev disk cache is unchanged in format; tests point it at `target/deps-dev-cache` (R8).
**Testing**: `cargo nextest` per the revised loop:
- per step: a build-time subset plus `cargo clippy --workspace --all-targets`;
- per user story: one full nextest run;
- `scripts/corpus-diff-local.sh` before the PR;
- the gate at the end.

New suite `tests/truthful_licences.rs`. The deps.dev cases run in process against `wiremock` (unit tests in `depsdev_source.rs`), never the network.
**Target Platform**: as waybill (Linux, macOS, Windows).
**Project Type**: CLI (the scanner).
**Performance Goals**: no measurable change.
- Per component: one parse per lookup expression.
- Per Go module: one directory listing and at most one capped file read.
- Per vcpkg project: one configuration read.

**Constraints**: a scan writes nothing into its tree (spec 1975); vcpkg overlay paths are read only within the scan root; the lookup adds no request.
**Scale/Scope**: four reader paths, one enrichment rule, two records, one test-isolation fix.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
|---|---|---|
| I. Pure Rust | no new crate, no C | pass |
| III. Fail closed | unreadable or oversized licence files and manifests give no licence and are logged; nothing invented | pass |
| IV. Type-driven | the comparison is a typed key, not string surgery; port-version is an integer | pass |
| V. Specification compliance | output validated with the CycloneDX schema and `spdx3-validate` (FR-015). Native-field audit for C343 and C344 cited (R3, R7): no format has a field for "another source's differing licence" or a packaging revision. The version stays upstream so purl and CPE stay valid and matchable | pass |
| VI. Three crates | `same_meaning` in `waybill-common`, the rest in `waybill-cli` | pass |
| VII. Test isolation | #2019's fix and `[env]` cache dir (R8); deps.dev tests in process | pass |
| VIII–X. Completeness, accuracy, transparency | Removes a false `AND` claim. Licences the input states reach the document. A disagreement is recorded, never silently resolved | pass |
| XII. External data enrichment | the package's own data is authoritative; the lookup enriches where it states nothing, and is recorded where it differs | pass |

No violations; Complexity Tracking is empty.

**Re-check after design:** unchanged. The two records are component-scope `waybill:` rows with audits cited (R3, R7), and no new format construct.

## Project Structure

### Documentation (this feature)

```text
specs/1979-truthful-licences/
├── spec.md
├── plan.md              # this file
├── research.md          # R0–R9
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── licence-rules.md
│   └── records.md
├── measurements/
│   ├── fetch_trees.sh   # pinned real trees
│   ├── real_trees.sh    # offline / online scans
│   ├── licence_classes.py
│   ├── own_data.py
│   └── before.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-common/src/types/license.rs          # same_meaning (R1)
waybill-cli/src/enrich/depsdev_source.rs     # the own-data rule, C343 (R2)
waybill-cli/src/enrich/clearly_defined_source.rs  # concluded de-dup by meaning (R2)
waybill-cli/src/scan_fs/package_db/composer.rs     # lock licences (R5)
waybill-cli/src/scan_fs/package_db/golang/legacy.rs  # module licence files (R6)
waybill-cli/src/scan_fs/package_db/vcpkg.rs        # overlay ports, C344 (R7)
waybill-cli/src/generate/cyclonedx/…, spdx/annotations.rs, spdx/v3_annotations.rs  # only if C343/C344 need explicit rows (component annotations normally flow through)
waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs  # c343, c344
waybill-common/src/types/annotation_keys.rs  # COMPONENT_KEYS gains both (spec 1955)
docs/reference/sbom-format-mapping.md        # C343, C344 rows
waybill-cli/tests/conclude_licenses.rs       # #2019 isolation (R8)
waybill-cli/tests/truthful_licences.rs       # new suite
.cargo/config.toml                           # WAYBILL_DEPS_DEV_CACHE_DIR (R8)
```

**Structure Decision**: the existing three-crate workspace. Each fix sits in the reader or enrichment pass that owns the data; the one shared piece, the comparison, goes in `waybill-common`.

## Complexity Tracking

None.
