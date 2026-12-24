# Feature Specification: the document's subject and its completeness, from the right components (#2149, #1867, #1585)

**Feature Branch**: `2000-root-and-subject` (stacked on #2167)
**Created**: 2026-12-24
**Status**: Draft
**Input**: Batch 6 of the `agent-queue` (goal mode, overnight stack). Re-verified first:
- #1851 was fixed by spec 1695, and is closed with the measurement.
- #1585 is done here for its submodule half only.

## Measured on the base (`675047c`, main plus #2167's test layout)

`measurements/probe.sh` (`measurements/specify-time.md`).

| Issue | Tree | Today |
|---|---|---|
| #2149 | `archive-two` (two source tarballs, each with a `Gemfile`) | 1 orphan, `waybill-fixture-a-1.0.0.tar.gz`. `…-b-2.0.0.tar.gz` is linked by nothing yet carries no orphan reason. A temporary print showed why: `compute_graph_completeness` drops the file-tier `Gemfile` component, then seeds `components[2]` of the shorter list, which is archive `b` |
| #1867 | `x/go.mod` and `x/py/pyproject.toml` | root `t@0.0.0`, `synthetic-placeholder`. The LCP rule took pip's directory marker `x/py` to be at `x`, so two modules matched and neither won |
| #1585 | a real repository with `third_party/x` as a gitlink submodule holding `pyproject.toml` | root `pkg:pypi/waybill-fixture-x@2.0.0`, the vendored project |
| #1585 | `tools/package.json`, nothing at the top | root `pkg:npm/waybill-fixture-tool@1.0.0` |
| #1851 | cargo `rust/`, npm `web/`, npm `legacy/` with a v1 lock | root the placeholder, C104 naming the lost npm reader: **fixed by spec 1695** |

## Clarifications

### Session 2026-12-24 (goal mode, overnight; no maintainer available)

Decided by default (agent), for review in the PR:
- **D1 (#2149):** the completeness calculation re-finds the selected main module by package URL after its file-tier filter (FR-001).
- **D2 (#1867):** the LCP tiebreaker reads each candidate's directory from `waybill:workspace-member`, the scan's own derivation, when every candidate has exactly one. Otherwise it keeps the manifest-parent rule (FR-002).
- **D3 (#1585):** a main module whose directory lies inside a declared git submodule is not a root candidate (FR-003). The `tools/` case is **not** changed: from the tree alone it is indistinguishable from a repository whose one project lives in a subdirectory, so it is left to the maintainer, and #1585 stays open for it.

## Requirements

- **FR-001**: The completeness seed MUST be the selected subject, whatever components are filtered before seeding.
- **FR-002**: The LCP rule MUST compare projects' own directories.
- **FR-003**: A main module inside a git submodule MUST NOT be the subject by inference.
- **FR-004**: No other document MAY change, except as predicted before the change ran.
- **FR-005**: The one new key, `waybill:root-in-submodule`, MUST stay internal: registered as internal in the key list (spec 1955) and withheld from every document. Principle V audit: CycloneDX 1.6, SPDX 2.3 and SPDX 3 all carry the fact this key decides — which component is the document's subject — in their native subject field, and waybill writes it there. The key itself records only an input to that choice, which no format emits, so there is no native construct for it to duplicate or displace.

## Success Criteria

- **SC-001**: `archive-two` reports 2 orphans, both archives.
- **SC-002**: the nested tree's root is the Go module, `longest-common-prefix`.
- **SC-003**: the submodule tree's subject is not the vendored project. Its control, the same project outside a submodule, is unchanged.
- **SC-004**: every committed document, corpus golden and quality target changes only as predicted.
- **SC-005**: each decision point fails a test when mutated.
