# Feature Specification: A Helm subchart is read as the chart it is (#2154, #1870, #1869, #1871, #2156)

**Feature Branch**: `1996-helm-subcharts`
**Created**: 2026-12-23
**Status**: Draft
**Input**: Batch 2 of the `agent-queue` (goal mode): "Helm II". #2156's Helm slice only (an unreadable template); the rest of #2156 stays open.

## Measured on main `90c29ff` (2026-12-23)

`measurements/probe.sh` (`measurements/specify-time.md`). Each tree is a chart, `waybill-fixture-chart` 1.2.3, with one dependency (`waybill-fixture-packed` 0.2.0) and one template image (`waybill-fixture-image`), plus:

| Tree | What it adds | Today |
|---|---|---|
| `plain` | nothing (control) | the chart, its dependency and its image |
| `packed` | `charts/waybill-fixture-packed-0.2.0.tgz`, a valid packaged chart with its own template image `waybill-fixture-subimage` | **#1870:** the subchart is also `pkg:npm/waybill-fixture-packed@0.2.0` (analyzed tier, technique `filename`). **#1869:** its `Chart.yaml` is recorded under the host's temporary directory (`var/folders/…/T/waybill-helm-subchart-<random>/…`, 4 places: occurrence location, source files, workspace directory), so **two scans differ**. **Also:** `waybill-fixture-subimage` is not in the document |
| `bad` | the same file holding `not a tarball` | **#2154:** `pkg:npm/waybill-fixture-packed@0.2.0` beside the C255 `unreadable-entry` record spec 1994 added |
| `dir` | the subchart as a directory, `charts/waybill-fixture-packed/` | **#1871:** not read: no `pkg:helm/local/waybill-fixture-packed`, no subimage, nothing recorded |
| `tpl` | a second root template that cannot be read (mode 000), naming `waybill-fixture-hidden` | **#2156:** the image is absent and C255 records nothing |
| `npm-tgz` | `vendor/waybill-fixture-lib-3.1.0.tgz`, no chart (control) | `pkg:npm/waybill-fixture-lib@3.1.0` |

**Where the npm component comes from:** the artifact-file walk's path resolver names any `<name>-<version>.tgz` an npm package (an npm cache blob or `npm pack` output). The binary walker already skips a Helm subchart archive; the artifact walk does not.

## Clarifications

### Session 2026-12-23 (goal mode)

Decided by default (agent), for review in the PR:
- **D1 (#2154, #1870):** a `.tgz` in a chart's `charts/` directory, beside the chart's `Chart.yaml`, is a Helm subchart and never another ecosystem's package. Unreadable, it stays the recorded loss (FR-001).
- **D2 (#1869):** a packaged subchart's files are named relative to the scan root as `charts/<file>.tgz!/<dir>/<member>`, the form opened archives and spec 1993's records use, in every field (FR-002).
- **D3 (#1871):** a directory subchart, `charts/<name>/Chart.yaml`, is read as a packaged one, named `charts/<name>/<member>`. Its own `Chart.yaml` gives the subchart component's version, as a packaged subchart's does; the parent's dependency keeps its own version. The directory subchart's own dependencies keep the `Chart.yaml` source mechanism (`helm-chart-yaml`); `helm-charts-tgz` stays for what a packaged subchart declares (FR-003).
- **D4 (found at specify):** a subchart's own template images are read, packaged or directory, under the parent's extraction mode (FR-004).
- **D5 (#2156, Helm):** a template that cannot be read is a C255 `unreadable-entry` partial loss naming it (FR-005).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A packaged subchart is one Helm component, not an npm one (Priority: P1)

A consumer scanning a chart with a packaged subchart sees the subchart as a Helm chart. Today it is also an npm package, so a vulnerability scanner matches npm advisories against a Helm chart.

**Why this priority**: a false component of the wrong ecosystem.

**Independent Test**: scan `packed` and `bad`: no `pkg:npm/` component; `npm-tgz` keeps its npm package.

**Acceptance Scenarios**:

1. **Given** `packed`, **When** scanned, **Then** no component is `pkg:npm/waybill-fixture-packed@0.2.0`; `pkg:helm/local/waybill-fixture-packed@0.2.0` is there.
2. **Given** `bad`, **When** scanned, **Then** no npm component, and the C255 `unreadable-entry` record stays.
3. **Given** `npm-tgz`, **When** scanned, **Then** `pkg:npm/waybill-fixture-lib@3.1.0` is there as today.

---

### User Story 2 - The same chart gives the same document (Priority: P1)

Two scans of one chart give one document, and no field names a path on the scanning host.

**Why this priority**: a document that changes per run cannot be compared, signed or diffed; a host path leaks the scanning machine's layout.

**Independent Test**: scan `packed` twice: identical documents, no `waybill-helm-subchart-` path; the subchart's files read `charts/waybill-fixture-packed-0.2.0.tgz!/waybill-fixture-packed/Chart.yaml`.

**Acceptance Scenarios**:

1. **Given** `packed` scanned twice, **When** the documents are compared, **Then** they are identical apart from serial number and timestamp, in all three formats.
2. **Given** `packed`, **When** scanned, **Then** no field holds a temporary directory, and the subchart's source file is `charts/waybill-fixture-packed-0.2.0.tgz!/waybill-fixture-packed/Chart.yaml`.

---

### User Story 3 - A directory subchart and every subchart's images are read (Priority: P2)

A chart's dependency present as a directory under `charts/` is part of what the chart deploys, and so are the images every subchart's templates name.

**Why this priority**: components missing with nothing saying so.

**Independent Test**: scan `dir` and `packed`: the subchart component and `waybill-fixture-subimage` are in both.

**Acceptance Scenarios**:

1. **Given** `dir`, **When** scanned, **Then** `pkg:helm/local/waybill-fixture-packed@0.2.0` is there, citing `charts/waybill-fixture-packed/Chart.yaml`.
2. **Given** `dir` and `packed`, **When** scanned, **Then** `pkg:docker/example.invalid/waybill-fixture-subimage@1.0` is there, citing the subchart's template.
3. **Given** `plain`, **When** scanned, **Then** the document is unchanged.

---

### User Story 4 - An unreadable template is recorded (Priority: P3)

A template the reader could not open is a part of the chart lost, recorded as spec 1994's other Helm losses are.

**Why this priority**: completes spec 1994's Helm partial losses (#2156's Helm slice).

**Independent Test**: scan `tpl`: C255 `unreadable-entry` naming `templates/locked.yaml`; C104 not `complete`.

**Acceptance Scenarios**:

1. **Given** `tpl`, **When** scanned, **Then** C255 holds `{"cataloger":"helm","file":"templates/locked.yaml","reason":"unreadable-entry"}` and C105 `cataloger-input-partial: helm`; the readable template's image is there.

---

### Edge Cases

- **A `.tgz` in `charts/` with no `Chart.yaml` beside it:** not a subchart; unchanged.
- **A subchart inside a subchart:** named by the chain, `charts/a.tgz!/a/charts/b.tgz!/b/…` or `charts/a/charts/b/…`, to the existing recursion depth.
- **A directory under `charts/` with no `Chart.yaml`:** not a subchart; unchanged.
- **Rendered mode (`--helm-render`):** `helm template` renders subcharts itself; D4 changes only the unrendered read.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A `.tgz` in a `charts/` directory beside a `Chart.yaml` MUST NOT be reported as a component of any ecosystem other than Helm. An unreadable one stays the C255 `unreadable-entry` record (D1).
- **FR-002**: A packaged subchart's files MUST be named relative to the scan root, `charts/<file>.tgz!/<dir>/<member>`, in every field of every format; no temporary path MAY appear. Two scans of one tree MUST give identical documents (D2).
- **FR-003**: A directory subchart MUST be read as a packaged one, its files named `charts/<name>/<member>`, its component versioned from its own `Chart.yaml` (D3).
- **FR-004**: In the unrendered read, a subchart's template images MUST be read as the parent's are (D4).
- **FR-005**: A template the reader cannot read MUST be a C255 `unreadable-entry` record naming it, scan-root-relative, beside the rest of the chart (D5).
- **FR-006**: No other document MAY change, except as predicted before the change.

No new `waybill:*` field: FR-005 uses spec 1994's C255 reason; the other requirements change which components and paths are written (Principle V).

### Key Entities

- **Subchart**: a chart under a parent's `charts/`, packaged (`.tgz`) or as a directory. One `pkg:helm/local/<name>@<version>` component, its dependencies and images.
- **Scan-root path**: where a file is, relative to the scan root; inside a packaged subchart, `<archive>!/<member>`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 0 npm components in `packed` and `bad`; `npm-tgz` unchanged.
- **SC-002**: two scans of `packed` are identical in all three formats; 0 fields name a temporary directory.
- **SC-003**: `dir` and `packed` each hold the subchart component and the subchart's image.
- **SC-004**: `tpl` records its unreadable template in C255.
- **SC-005**: `plain` and `npm-tgz` are identical, whole document, in every format; every other committed document, corpus golden, quality target and bench fixture changes only as predicted (spec 1994's census: no corpus golden or quality target holds a Helm component).
- **SC-006**: each decision point fails a test when mutated.

## Assumptions

- **A1**: the two Helm components a dependency gives (`pkg:helm/<repo>/<name>` from the parent's entry and `pkg:helm/local/<name>` from the chart itself) stay two; one identity for both is #2150's question.
- **A2**: the recursion depth limit is unchanged.
