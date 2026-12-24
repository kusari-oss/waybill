# Feature Specification: pip's document says what its requirements say, II (#2103, #2110, #1551)

**Feature Branch**: `1999-pip-truth-ii`
**Created**: 2026-12-23
**Status**: Draft
**Input**: Batch 5 of the `agent-queue` (goal mode). Re-verified on main `a1e1f7d`:
- #1586 was fixed by spec 1615 (#1614, #1620), and is closed with a measured comment.
- #2125's raw-name half was fixed by spec 1993 (#1781). It is commented on, and its `Pipfile` half, a new reader input, stays open outside the queue.

## Measured on main `a1e1f7d` (2026-12-23)

Probe: `measurements/probe.sh` (`measurements/specify-time.md`).

| Issue | Tree | Today |
|---|---|---|
| #2103 | `vcs`: `requirements.txt` holding `git+https://github.com/example/waybill-fixture-gitpkg.git@v1.0` | `pkg:github/example/waybill-fixture-gitpkg@v1.0` is **source** tier and carries C151 `distribution name not in the requirement`, which C151 reserves for design tier. Without the ref it is design tier with the same reason. The named form `waybill-fixture-named @ git+…@v1.0` is design tier, with the reason `its ref is in vcs_url, not a release version` |
| #2110 | `editable`: `-e ../outside-a` and `../outside-b`, both outside the scan root | `../outside-b` is a C341 `path-outside-scan-root` record and counts as `declarations-unread: 1 pip`. `-e ../outside-a` is in neither |
| #1551 | `cmake`: `find_package(openssl 1.1.0)` with `FetchContent_Declare(openssl URL …-1.1.0.tar.gz)` | `pkg:generic/openssl@1.1.0` has no `waybill:requirement-ranges`. The control `find_package` alone gives a design-tier component with `[">=1.1.0"]`. Measured at implement time: the reader pairs the search into the fetch (spec 1614 R7.1), and the reconciler never sees it |
| #1551 | `pip-recon`: `requirements.txt` `waybill-fixture-pad>=1.0` beside `uv.lock` pinning 1.2.0 | the reconciler matches (DEBUG log) and the survivor `@1.2.0` has no range: the zip the issue names |

## Clarifications

### Session 2026-12-23 (goal mode)

Decided by default (agent), for review in the PR:
- **D1 (#2103):** an unnamed VCS requirement is design tier, with or without a ref, as the named VCS form already is. C151's contract (design tier only) is unchanged (FR-001).
- **D2 (#2110):** an editable line (`-e`, `--editable`, `--editable=`) whose target is a local path is read exactly as the plain path line is:
  - outside the scan root: a C341 record;
  - another project: an edge;
  - the file's own project: nothing.

  An editable VCS or URL line stays unread, as today: reading it would be new components, outside the issue (FR-002).
Decided by the maintainer:
- Q: #1551's reconciler defect is real (measured through pip), but the issue's own CMake repro never reaches the reconciler: since spec 1614 (R7.1) the CMake reader pairs a `find_package` into the same-named fetch and drops its range. What does the batch do? → A: Fix both. That's D3 and D4.

Decided by default (agent), continued:
- **D3 (#1551, reconciler):** each design-tier hit the reconciler matches keeps its ranges whether or not it carries a manifest. Whenever every hit has a manifest, `waybill:requirement-ranges` and `waybill:source-manifests` are byte-identical to today (FR-003).
- **D4 (#1551, CMake R7.1):** a `find_package` paired into a fetch adds its requirement to the fetch's `requirement_ranges`, sorted and once each, as a search's own ranges are (FR-003).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - An unnamed VCS requirement is a declaration (Priority: P1)

**Independent Test**: scan `vcs`: `pkg:github/example/waybill-fixture-gitpkg@v1.0`, design tier, C151.

**Acceptance Scenarios**:
1. **Given** `vcs`, **When** scanned, **Then** the component is design tier, still with C151 and its ref, in all three formats.
2. **Given** the same line in two files, **When** scanned, **Then** one component, design tier, with C151.

---

### User Story 2 - An editable path outside the scan root is recorded (Priority: P1)

**Independent Test**: scan `editable`: C341 lists `-e ../outside-a`'s target and `../outside-b`, and the count is `declarations-unread: 2 pip`.

**Acceptance Scenarios**:
1. **Given** `editable`, **When** scanned, **Then** C341 holds both paths with `path-outside-scan-root`, and C104's reason counts 2.
2. **Given** `-e .` in a project's own `requirements.txt`, **When** scanned, **Then** nothing, as for `.`.
3. **Given** `-e ./sub` naming another project in the scan, **When** scanned, **Then** the same edge as `./sub`.

---

### User Story 3 - A reconciled requirement range is kept (Priority: P2)

**Independent Test**: scan `cmake`: the fetch carries `waybill:requirement-ranges` `[">=1.1.0"]`; scan `pip-recon`: `@1.2.0` carries `["waybill-fixture-pad>=1.0"]`.

**Acceptance Scenarios**:
1. **Given** `cmake`, **When** scanned, **Then** the range is on the survivor in all three formats.
2. **Given** an npm design-tier hit with a manifest, **When** reconciled, **Then** ranges and manifests are as today.

---

### Edge Cases
- **`-e git+https://…#egg=x`:** unread, as today (D2).
- **`--editable=../x`:** read as `-e ../x`.
- **A hit with a manifest and no range:** its manifest is listed and no range is invented. Until now the zip could pair that manifest with another hit's range.

## Requirements *(mandatory)*

### Functional Requirements
- **FR-001**: An unnamed VCS requirement MUST be design tier, with C151 (D1).
- **FR-002**: An editable line whose target is a local path MUST be read as the plain path line is (D2).
- **FR-003**: Every range of every design-tier hit the reconciler matches, and of every search paired into a fetch, MUST reach the surviving component (D3, D4).
- **FR-004**: No other document MAY change, except as predicted before the change was run.

No new `waybill:*` field or value (Principle V).

## Success Criteria *(mandatory)*

- **SC-001**: In `vcs`, 0 source-tier components carry C151.
- **SC-002**: In `editable`, 2 unread declarations are recorded where there was 1.
- **SC-003**: In `cmake`, the survivor carries the range that was dropped.
- **SC-004**: Every committed document, corpus golden, quality target and bench fixture changes only as predicted.
- **SC-005**: Each decision point fails a test when mutated.

## Assumptions
- **A1**: an editable VCS or URL requirement's reading is a separate change (#2164).
