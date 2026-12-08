# Implementation Plan: Recognise shipped test and benchmark programs by what is inside them

**Branch**: `1706-test-runner-evidence` | **Date**: 2026-12-08 | **Spec**: [spec.md](spec.md)
**Input**: #1896. Base commit `dee52f9a`.

## Summary

1. **A candidate census** finds non-ROCm trees that ship test or benchmark programs, and fixes the control trees.
2. **An evidence census** records, per file in every tree, what identifies a test or benchmark framework's runner.
3. **The rule** with zero false positives on the controls and the most coverage is adopted. It is added to spec 1533's test-scope pass, recorded with new C62 values and counted in C226.

Everything about ROCm, other projects and the controls is measured in the fixture repository's CI only.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only:
- `object` 0.36, for symbols (imported names only if the census needs them);
- `scan_fs::test_scope`;
- `serde_json`, `tracing`.

**Zero new Cargo dependencies** (FR-012).
**Storage**: N/A.
**Testing**:
- synthetic trees from at least two framework families;
- controls built the same way (a framework library as a product, a product tool named `*-test`, a self-test product);
- baselines at the base source, and mutations;
- fixture-repository CI for every real-tree count.

**Target Platform**: Linux, macOS, Windows. The evidence census covers ELF; Mach-O and PE only where a candidate tree has them.
**Performance Goals**: no measurable change in scan time. The evidence is read from what the binary tier already parses, plus at most a fixed list of imported names.
**Constraints**:
- byte-identical documents on trees with no runner evidence (FR-011);
- no name, path or vendor evidence (FR-005);
- OS-owned files excluded (FR-014).

## Constitution Check

| Principle | Status |
|---|---|
| I/III. No guesses, fail closed | Pass. A rule is adopted only with zero control false positives; otherwise nothing is scoped (FR-009). |
| V. Native first | Pass. Scope is native (CycloneDX `scope`, SPDX relationships and purposes); only C62 and C226 values are added. |
| IX. Accuracy | Pass. Every scoped component names its evidence. |
| X. Transparency | Pass. Candidates not scoped are counted with their reason. |
| Pre-PR verification | The full gate, default features; corpus run; fixture CI at the branch. |

## Project Structure

```text
specs/1706-test-runner-evidence/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/document.md
└── measurements/
    ├── environment.md
    ├── candidates.md      # R3: the candidate census, and which trees were kept
    ├── baseline.md        # FR-001/FR-003: evidence per tree, predicted then measured
    ├── rule.md            # FR-004/FR-006: each candidate rule's coverage and control false positives; the decision
    ├── goldens.md         # FR-011: documents predicted to change
    ├── after.md           # SC-001 to SC-005
    └── mutations.md
waybill-cli/src/scan_fs/binary/scan.rs       # imported runner names, only if rule.md needs them
waybill-cli/src/scan_fs/binary/test_runner.rs # the evidence: framework, how, program or library
waybill-cli/src/scan_fs/test_scope.rs         # the rule, C62 values, C226 counts
waybill-cli/tests/test_runner_evidence.rs
docs/reference/sbom-format-mapping.md (C62, C226), docs/architecture/scanning.md, CHANGELOG.md, CLAUDE.md
(fixture repository) .github/workflows/census-1706.yml, census/test_runners.py, census/candidates_1706.py
```

## Phases

1. **Candidate census** (R3), then **evidence census** at `dee52f9a` on the ROCm SDK, the chosen trees and the controls. Each count predicted first. The rule is chosen in `rule.md`; **if no rule is clean, stop** (FR-009).
2. **Evidence:** `test_runner.rs`, plus `scan.rs` if needed. Base baselines for the synthetic trees.
3. **The rule** in `test_scope.rs`, C62 and C226 (US2).
4. **Framework libraries** (US3), only if `rule.md` adopts a signal.
5. **After:**
   - the census at the branch (SC-001 to SC-004, including googletest in the ROCm SDK);
   - mutations;
   - docs;
   - the gate;
   - the PR;
   - the corpus run with golden changes predicted.

## Risks

- **No non-ROCm candidates qualify.** Then SC-004 cannot be met and no rule is adopted. The census reports this as a finding.
- **Self-test products.** A product calling a framework runner from a sub-command looks like a test program by symbols. The "entry is the framework's" evidence (R2) is what separates them; the controls must include one.
- **Stripped, statically linked programs** may keep no runner evidence. The census counts them, and they stay unscoped.

## Complexity Tracking

None.
