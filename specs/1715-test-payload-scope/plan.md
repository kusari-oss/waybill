# Implementation Plan: test payload that installed tests name is test-scoped, and the ROCm SDK's samples and examples are decided

**Branch**: `1715-test-payload-scope` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1715-test-payload-scope/spec.md`

## Summary

Three rules in the test-scope pass, fed by one new reading in the binary tier:
- **Named by a test (US1).** The binary tier reads, from each binary's string region, the names of files present in the tree: a whole string, or a path's last segment (R1). It also records the directory segments of the binary's compiled-source paths (R5). The test-scope pass then gives Test scope to a file a test-scoped binary names, in either of two places (R2):
  - **its own directory,** unless that directory is an install-layout directory such as `bin/`;
  - **a directory named by one of the namer's source segments,** layout and build-tree names excluded.

  The rule is transitive. A file a runtime binary names under the same relation, or depends on, stays runtime (R3).
- **Samples and examples (US3).** In installed trees, file components under spec 1618's example names, or a `-samples`/`-examples` directory, are Development (R7).
- **Libraries only tests link (US2): no rule.** `rdctst` neither links nor names its gtest pair, and no SDK library has only test-scoped dependents (R4). The spec is amended to record this.

Predicted on the SDK (research):
- **`named-by-test`:** 304 components, 58 in catch_tests and 246 rocrtst PURLs.
- **`installed-example-directory`:** 68 components.
- **`not-named`:** 30, the 3 catch_tests helpers and 27 memory-fault kernels.
- **`kept-runtime`:** 0.
- **Corpus:** 0 targets change.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only. The binary reader's `scan_binary` and string region, and spec 1534's embedded-path extraction (`paths_in`, `source_kind`, `TOOLCHAIN`). Also `cmake::projects::EXAMPLE_DIRS` (spec 1618), plus `serde_json` and `tracing`. **Zero new Cargo dependencies.**
**Storage**: N/A. Two internal annotations carry the binary tier's reading to the test-scope pass in process. They are never emitted.
**Testing**: `cargo nextest` (the gate), plus a new test file `waybill-cli/tests/test_payload_scope.rs`.
- **Fixtures:** synthetic `waybill-fixture-*` installed trees. Their ELF files are built with `common::installed_lib::elf_with_dynamic`, with chosen `.rodata`.
- **Baselines:** saved at the base commit; `WAYBILL_UPDATE_TEST_PAYLOAD_SCOPE` regenerates them.
- **Unit tests:** for `file_names::named` and the closure.
- **Probe:** an `#[ignore]` test (R12).
- **Validity:** schema checks against CycloneDX 1.6/1.7, SPDX 2.3 and `spdx3-validate` 0.0.5, each with a positive control.
- **Mutation testing:** of the rule's guards.

**Target Platform**: Every platform waybill builds on. The inputs are ELF, Mach-O and PE trees, readable on any host.
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**: No measurable change in SDK wall time: 3 alternating rounds, base against branch. The new work is one linear pass over string regions the reader already holds, and a closure over at most a few thousand components.
**Constraints**:
- byte-identical output wherever no new rule applies (FR-010);
- the existing test-scope wire forms only (FR-008);
- no scope from a name or a location alone (FR-012).

**Scale/Scope**:
- **SDK:** 654 test-scoped and 1,014 runtime ELF files; 3,012 binary paths; 372 components change scope.
- **Corpus:** 0 targets have a test-scoped binary (R10).

## Constitution Check

| Principle | Assessment |
|---|---|
| I. Pure Rust, statically linked | Pass. No new crate. |
| III. Fail closed | Pass. A name must be a whole string or a path's last segment, in an admissible directory. Any runtime namer or dependent holds a file runtime, and a cycle with a runtime member stays runtime. A partial reach scopes nothing. |
| IV. Type-driven correctness | Pass. New `TestRule` variants keep `c62()` and `scope()` exhaustive. `Strength` is an enum, not a character. |
| V. Specification compliance | Pass. Scope uses the formats' existing test-scope constructs (CycloneDX `excluded`, SPDX 2.3's inverted relationship, SPDX 3's `LifecycleScopedRelationship`). C62 gains three values and C226 two keys; no new row. |
| VII. Test isolation | Pass. Synthetic `waybill-fixture-*` trees only. |
| VIII. Completeness | Pass. No component is added or removed; scope only. |
| IX. Accuracy | Pass. Test scope comes only from a test's own bytes (FR-012), and Development from a directory name only in installed trees, as the user chose (Q2). Measured false matches are excluded by rule (R2: `bin`, `lib`; R3: RDC's own kernel copies). |
| X. Transparency | Pass. C62 names the rule per component. C226 counts each rule and lists what was left (`not-named`) and what runtime evidence held (`kept-runtime`). |
| II, VI, XI, XII | N/A or unchanged. |

**Post-design re-check:** Pass. The two internal annotations follow spec 1706's `EVIDENCE_KEY` precedent and are filtered by `is_internal_emission_key`.

## Project Structure

### Documentation

```text
specs/1715-test-payload-scope/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/{naming-rule.md, example-directories.md, wire.md}
├── checklists/requirements.md
├── measurements/
│   ├── inputs.jq            # namers, runtime binaries, all binary paths, from a document
│   ├── predict_reach.py     # the rule over the probe's output: a prediction
│   ├── probe.md             # (task) the committed probe's SDK output, summarised
│   ├── predictions.md       # (task) per file, before the measuring run
│   ├── sdk-after.md         # (task)
│   ├── goldens.md           # (task) every baseline change, classified
│   └── mutations.md         # (task)
└── tasks.md                 # /speckit-tasks
```

### Source code

```text
waybill-cli/src/scan_fs/binary/file_names.rs     # new: Strength, named(), the two keys (R1, R5)
waybill-cli/src/scan_fs/binary/discover.rs       # Discovered.tree_names (R5)
waybill-cli/src/scan_fs/binary/embedded_paths.rs # EmbeddedPathFinding.compiled_source_dirs (R5)
waybill-cli/src/scan_fs/binary/mod.rs            # write the two annotations beside spec 1706's evidence
waybill-cli/src/scan_fs/binary/probe_1715.rs     # #[ignore] probe (R12), registered under cfg(test)
waybill-cli/src/scan_fs/test_scope.rs            # TestRule variants, scope(), order of steps, C226 keys
waybill-cli/src/scan_fs/test_scope/naming.rs     # new: Index, closure, NamingOutcome (R2, R3, R6)
waybill-cli/src/cli/scan_cmd.rs                  # pass relationships to test_scope::apply
waybill-cli/src/generate/root_selector.rs        # the two internal keys
docs/reference/sbom-format-mapping.md            # C62 values, C226 keys
waybill-cli/tests/test_payload_scope.rs (+ fixtures/test_payload_scope/)
```

**Structure Decision.** The reading lives in the binary tier, the only place the string region exists. The decision lives in the test-scope pass, which already owns installed-tree test scope and C226. The closure gets its own submodule, because it is the one piece with a fixed point and its own unit tests.

## Spec amendments made at plan (from research)

| Item | Change | Why |
|---|---|---|
| FR-003 | The same-directory arm is closed when the directory's own name is an install-layout name. The two lists are named and cited. | R2: `bin/` would test-scope `MIOpenDriver` and two benchmark tools; a `lib` segment would test-scope `librocprofiler-sdk.so`. |
| FR-004 | "Named by" is FR-001's relation (FR-002 and FR-003). | R3: RDC names its own copies of a rocrtst kernel name; name-anywhere would hold 27 rocrtst kernels runtime. |
| FR-009, US2, SC-003 | Finding recorded; no rule. | R4: no link, no name, 0 instances. |
| SC-001, FR-007 | 58 scoped; 3 not named (`uuidList` added). | R13: `uuidList` is named only in `DeviceTest`'s code. |
| Context | Notes that its figures were raw bytes. | R13. |

## Predictions to make before the measuring run

1. **SC-001, SC-002:** the per-file list from the committed probe plus `predict_reach.py`: 58 + 270 files (304 components), with each file's namer and arm.
2. **FR-007:** the 30 `not-named` paths.
3. **SC-004:** the 68 sample and example components.
4. **SC-005:** `kept-runtime` empty. Every reached file is listed with its namer and reviewed.
5. **SC-006, committed baselines:** predicted unchanged, unless a fixture's test program names a tree file as a whole string. The probe runs over each test-scope suite's fixture trees first (spec 1533, 1686 and 1706 suites) and lists any hit. The corpus: 0.
6. **SC-008:** sizes +0.2% or less per format; wall time within noise (R11).

## Complexity Tracking

None. No constitution violation to justify.
