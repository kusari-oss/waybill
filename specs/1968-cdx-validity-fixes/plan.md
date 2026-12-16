# Implementation Plan: CycloneDX validity fixes (#2007, #1928, #1633)

**Branch**: `1968-cdx-validity-fixes` | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1968-cdx-validity-fixes/spec.md`

## Summary

Two fixes that make waybill's CycloneDX documents pass their own schema.
- **#2007:** the three Gradle ladder readers name a Maven component by its artifact, as the pom and `gradle.lockfile` readers already do. Their `group:artifact` dependency names keep resolving through the edge index's existing `<group>:<name>` key. A package found by Gradle and a pom becomes one component, `source` tier when either record was. The deduplicator's order becomes total.
- **#1633** (folded in at T008, clarification 3): the builder holds back whichever main module is the subject, whatever their number, generalising spec 1618's CMake clause.
- **#1928:** `license.id` takes an identifier only when the version being written lists it. Each version's list is its own embedded `spdx.schema.json`; an unlisted identifier goes to `license.name`. The test validator serves those same files instead of an "any string" stub.

## Technical Context

**Language/Version**: Rust stable, workspace toolchain pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `serde`/`serde_json`, the `spdx` crate (unchanged, 0.10.9), `jsonschema` 0.46 (tests). **Zero new Cargo dependencies.**
**Storage**: two embedded JSON files (CycloneDX's `spdx.schema.json` for 1.6 and 1.7: 14,269 and 15,883 bytes). No runtime state.
**Testing**: `cargo nextest`, a build-time subset per step and the gate as the only full suite. The shared CycloneDX validators with the real license lists; the masked document diff with controls.
**Target Platform**: all of waybill's.
**Project Type**: CLI and its output documents.
**Performance Goals**: no measurable change. The list is read once per process, and the deduplicator's extra tie-breakers run only on ties.
**Constraints**: documents change only as predicted (research R6). Corpus goldens change only through `public-corpus.yml`.
**Scale/Scope**:
- 3 Gradle naming sites, one deduplicator rule plus the order, one license function, one validator module;
- predicted changes: 6 committed documents (17 names) for #2007; 2 committed documents (1 a corpus golden) for #1928.

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No new dependency; the lists are JSON data. |
| III. Fail Closed | Pass. An identifier the version's list lacks is still recorded (in `name`), never dropped. A list that fails to load is a build-time test failure, not a scan that writes unvalidated ids. |
| IV. Type-Driven Correctness | Pass. The gate is keyed by `CycloneDxVersion`, an enum, so the version cannot be a free string. |
| V. Specification Compliance | Pass. The fix makes output conform to the schema each document declares. `license.name` is CycloneDX's field for a license not given by id. |
| VII. Test Isolation | Pass. Fixtures in temporary trees; the validators read committed files. |
| IX. Accuracy | Pass. One package is one component. The merged tier keeps the pom's build-authoritative `source`. No license is lost or relabelled: the identifier text is unchanged, only its slot. |
| X. Transparency | Pass. An identifier stays readable in `name`, and a measured consumer reads it as an SPDX identifier (research R4). |

Re-checked after design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1968-cdx-validity-fixes/
├── spec.md
├── plan.md               # this file
├── research.md           # R1–R7
├── data-model.md
├── quickstart.md
├── contracts/output.md
├── measurements/
│   ├── license_lists.py, license_lists.txt     # R5
│   ├── unlisted_ids.py, unlisted_ids.txt       # R6 (#1928)
│   ├── maven_colon_names.tsv                   # R6 (#2007)
│   └── consumer_probe.sh, consumer_probe.txt   # R4
├── checklists/requirements.md
└── tasks.md              # /speckit-tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/gradle/{static_parser,cache_reader,subprocess}.rs   # name: artifact
waybill-cli/src/resolve/deduplicator.rs           # Maven design→source on merge; total order; sorted group iteration
waybill-cli/src/generate/cyclonedx/builder.rs     # #1633: hold back the subject main module whatever the count
waybill-cli/src/generate/cyclonedx/spdx-1.6.schema.json, spdx-1.7.schema.json   # CycloneDX's own lists (new data)
waybill-cli/src/generate/cyclonedx/licenses.rs    # the per-version gate in array_entry; render_licenses takes the version
waybill-cli/src/generate/cyclonedx/{builder,metadata}.rs   # pass the version to render_licenses
waybill-cli/tests/common/cdx_schema.rs            # a retriever per version serving the real list
waybill-cli/tests/cdx_validity.rs                 # new suite: US1, US2
CHANGELOG.md                                      # both fixes, as wire changes
```

**Structure Decision**: the existing workspace. The gate lives where the slot is chosen (`array_entry`). The version comes from `CycloneDxConfig.version`, which the builder already holds.

## Design

1. **Gradle names** (R1): `name: coord.artifact.clone()` (`entry.artifact` in `subprocess.rs`) at the three sites; dependency lists unchanged.
2. **Deduplicator** (R2, R3):
   - after the Go rule, a Maven rule: winner `design` and a merged copy `source` → `source`;
   - `total_order` gains the name, then the canonical serialisation;
   - groups are drained in sorted-key order (a `BTreeMap` of the key), not `HashMap` order. This is defensive: it fixes the order seen before the final sort and by `fold_declared_not_cached`, not the order within a group (research R3).
3. **License gate** (R5):
   - `licenses.rs`: a private `OnceLock<HashSet<String>>` per version, from `include_str!("spdx-1.6.schema.json")` and `-1.7` (`enum`), read only through `fn version_lists(version, id: &str) -> bool`, so the set never leaves the module;
   - `array_entry(value, ack, version)`: `license.id` when `as_spdx_id()` is `Some(id)` and the version's list contains `id`, otherwise `name`;
   - `render_licenses` takes the version, and the builder and metadata pass `self.config.version`.

   A parse failure of the embedded files is a test failure (`s1968_the_embedded_lists_load`). At runtime the gate then treats every id as unlisted, which writes `name` and stays valid.
4. **Validator** (R7): `CdxRefRetriever { version }`, serving `src/generate/cyclonedx/spdx-<v>.schema.json`. A control: a document with `license.id` `SMAIL-GPL` fails `cdx16_validator()` and passes `cdx17_validator()`.
5. **Order of work**:
   1. Validator first, with its control. Running every committed CycloneDX document through it must report exactly R6's two documents among its **license** failures (the known answer). R6 checked only `license.id` values, so whether any document fails the schema for another reason is unknown until T005 runs. Each such failure is either fixed or named, with its cause, in the test's exclusion list, and SC-001 is amended to name it.
   2. The license gate, re-checked over all of them (0 failures).
   3. The Gradle names and deduplicator, with the reproduction and three scans byte-identical.
   4. Predictions, then regeneration and the masked diff.
   5. Census and corpus.

## Complexity Tracking

None: no constitution violation to justify.
