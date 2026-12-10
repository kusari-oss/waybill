# Implementation Plan: googletest's test scope in the ROCm SDK: the googletest libraries rdctst ships are test payload

**Branch**: `1716-googletest-test-scope` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1716-googletest-test-scope/spec.md`

## Summary

One step in the test-scope pass. It applies to a library carrying a test framework's runner evidence that:
- ships beside a test-scoped component;
- has no owner;
- is reached by no runtime evidence.

Such a library becomes Test, with C62 `test-framework-library` (R4).

The step reuses spec 1715's runtime-evidence fixpoint. Spec 1705's every-copy rule, unchanged, then scopes googletest's nested copies (R3).

**Predicted on the SDK:**
- **The pair:** 2 libraries `test-framework-library`.
- **googletest:** 446 copies `inherited`.
- **Nothing else changes.**

**Controls (R1):** all scope nothing:
- googletest's own install: owned by its records, and beside no test;
- Fedora's `gtest`: OS-owned;
- Debian's and Homebrew's: static only;
- spec 1706's products tree: beside no test.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only: spec 1706's runner evidence key, spec 1715's `naming::Index` and `hold_fixpoint`, spec 1705's `inherit_nested_scope`, `serde_json`, `tracing`. **Zero new Cargo dependencies.**
**Storage**: N/A. In process per scan; no new annotation key.
**Testing**: `cargo nextest` (the gate), plus a new test file `waybill-cli/tests/framework_library_scope.rs`.
- **Fixtures:** synthetic `waybill-fixture-*` trees with ELF libraries carrying googletest's runner symbol or string, built with the helpers in `tests/test_runner_evidence.rs` and `common::installed_lib`. Each nests a bundled tree, found through its compiled-source paths.
- **Baselines:** saved at the base; `WAYBILL_UPDATE_FRAMEWORK_LIBRARY_SCOPE` regenerates them.
- **Unit tests:** in `test_scope.rs`.
- **Real controls:** built by `measurements/build-controls.sh`, scanned before and after.
- **Mutations** and **schema validation**, as in spec 1715.

**Target Platform**: Every platform waybill builds on.
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**: No measurable change: a handful of candidates per tree.
**Constraints**:
- byte-identical output wherever no library meets the rule (FR-007);
- no scope from a name (FR-010);
- the existing test-scope wire forms (FR-008).

**Scale/Scope**:
- **SDK:** 2 candidates, both scoped; 446 inherited copies.
- **Controls:** 5 runner-carrying libraries in googletest's own install, none scoped.
- **Corpus:** 0.

## Constitution Check

| Principle | Assessment |
|---|---|
| I. Pure Rust, statically linked | Pass. No new crate. |
| III. Fail closed | Pass. All three signals are required. Any runtime evidence, any owner or a missing test neighbour leaves the library runtime. Same-PURL copies go together. |
| IV. Type-driven correctness | Pass. A new `TestRule` variant; `c62()` and `scope()` stay exhaustive. |
| V. Specification compliance | Pass. The existing test-scope constructs in all three formats. C62 gains one value; no new row. |
| VII. Test isolation | Pass. Synthetic fixtures. Real controls are built in containers and never committed; only their scripts and counts are. |
| IX. Accuracy | Pass. The evidence is the library's own bytes (spec 1706), and the signals are other components' state. The controls show the rule clean where a framework library is a product. |
| X. Transparency | Pass. C62 names the rule, and C226 counts it. Held libraries go into `kept-runtime`, and every candidate's signal values are a debug event. |
| II, VI, XI, XII | N/A or unchanged. |

**Post-design re-check:** Pass.

## Project Structure

### Documentation

```text
specs/1716-googletest-test-scope/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/framework-library-rule.md
├── checklists/requirements.md
├── measurements/
│   ├── build-gtest.sh, build-controls.sh   # the real controls (R1)
│   ├── controls.md          # (task) the controls' scans, before and after
│   ├── predictions.md       # (task)
│   ├── sdk-after.md         # (task)
│   ├── goldens.md           # (task)
│   └── mutations.md         # (task)
└── tasks.md
```

### Source code

```text
waybill-cli/src/scan_fs/test_scope.rs              # TestRule::TestFrameworkLibrary; framework_library_step; NAMING; scoped_by_this_feature
waybill-cli/src/scan_fs/test_scope/naming.rs       # unchanged (hold_fixpoint reused)
docs/reference/sbom-format-mapping.md              # C62 value, C226 scoped key, A13 purpose note
waybill-cli/tests/framework_library_scope.rs (+ fixtures/framework_library_scope/)
```

**Structure Decision.** The step belongs in `test_scope::apply`, beside spec 1715's steps:
- it needs their result (Test neighbours);
- it reuses their evidence fixpoint;
- it must run before `inherit_nested_scope`, which `scan_cmd` already calls after `apply`.

## Spec amendment at plan (from research R1)

SC-003's controls: Debian's `libgtest-dev` and Homebrew's googletest bottle ship only static archives. Spec 1709 never opens those, so they carry no runner evidence and cannot test the rule. Fedora's shared `gtest` replaces them as the OS-owned control; they stay listed, as static-only.

## Predictions to make before the measuring run

1. **SC-001:** the pair, 2 components `test-framework-library`, with each signal's value (R2).
2. **SC-002:** 446 googletest copies `inherited` (R3); abseil-cpp, fmt and ptl unchanged.
3. **SC-003:** each control's runner-carrying libraries and their decisions: googletest's own install, 5 `owned`/`not-beside`; Fedora, Debian and Homebrew, none.
4. **SC-004:** committed baselines, 0 changes. No committed tree has a runner-carrying library beside a test-scoped component; spec 1706's products tree has none beside a test. Corpus: 0.
5. **SC-006:** sizes (R8) and time within noise.

## Complexity Tracking

None.
