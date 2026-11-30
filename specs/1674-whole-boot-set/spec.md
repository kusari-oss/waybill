# Feature Specification: Should each GHC compiler's whole boot-library set be components?

**Feature Branch**: `1674-whole-boot-set`
**Created**: 2026-11-30
**Status**: Draft
**Input**: #1709. Refs #1708, #1696.

## Context

Under `--nix-closure`, a closure document names each GHC compiler it found (C219, project and bootstrap). Spec 1655 adds only the boot libraries that a present boot library reaches through the committed dependency table (`ghc_boot_dependencies.tsv`). That adds 8 to 12 distinct components per closure corpus target: moat 11, openai 8, shellcheck 10, slack-web 12, slacklinker 9 (measured, spec 1655). Each compiler's whole set would be 35 to 42 libraries, with two compilers per closure, before deduplicating shared versions. Spec 1671 marks a bootstrap compiler's boot libraries as not in the artifact. Spec 1672 stops edges from reaching packages that only the bootstrap compiler built.

The open question is whether the libraries in neither group, a compiler's boot libraries that are neither already components nor added by spec 1655, belong in the document. This spec answers it by measurement first. It changes code only if the measurement calls for a change.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The question is answered by measurement (Priority: P1)

A maintainer deciding #1709 gets a committed, reproducible record that, for each of the five closure corpus targets and each compiler, splits the whole boot-library set into three groups: already a component, added by spec 1655, and neither. For the neither group, the record also says whether any scanner advisory matches it and whether it is in the runtime closure.

**Why this priority**: every later step depends on it. If the outcome is A, this record is the whole deliverable.

**Independent Test**: re-running the committed probe on the recorded inputs reproduces the recorded counts and advisory IDs. The positive control (`base`, `process`) returns advisories in the same run.

**Acceptance Scenarios**:

1. **Given** the five closure corpus targets on main, **When** the probe runs, **Then** each target lists each C219 compiler's set split into the three groups, with distinct-purl counts after deduplicating across the two compilers.
2. **Given** the neither group, the spec 1655 names (control) and `base`/`process` (positive control), **When** the probe queries OSV under ecosystem Hackage and by purl, **Then** every advisory ID returned is recorded. An empty result counts only if the positive control returned advisories in that same run.
3. **Given** each target's selected outputs, **When** the runtime closure is read from the store, **Then** the record states, per compiler, whether the compiler's output is in the runtime closure, and, for every neither-group library, whether its code is linked into a shipped executable. Boot libraries have no store path of their own (research R3).
4. **Given** the record, **Then** it names exactly one outcome, A, B or C, and quotes the rows that decide it.

### User Story 2 - Build-only boot libraries appear, if outcome B (Priority: P2)

This story applies only if the record names B. A scanner user sees the project compiler's whole boot-library set as components, each marked as not shipped in every format, so advisories against them can be matched without anyone reading them as runtime code.

**Why this priority**: it is conditional on US1.

**Independent Test**: a stub-nix closure fixture with `waybill-fixture-*` boot libraries produces the whole set, marked build-only, and passes the three-format parity check.

**Acceptance Scenarios**:

1. **Given** a closure with a project compiler, **When** it is scanned, **Then** every library in that compiler's set is a component carrying a non-runtime marker in CycloneDX, SPDX 2.3 and SPDX 3, with C203 naming the reason.
2. **Given** a bootstrap compiler, **Then** its neither-group libraries stay out. An advisory match only there is recorded and filed as a follow-up, not added here.
3. **Given** a closure with no GHC, or a non-closure Haskell scan, **Then** the output is byte-identical to main.

### Edge Cases

- One version is shipped by both compilers: one component, not two (the deduplication rule of spec 1655).
- The positive control returns nothing (an OSV outage or an API change): the run is void and is re-run, never recorded as a clean result.
- A compiler release has no row in the dependency table: the record says so for that compiler, and nothing is inferred for it.
- A neither-group library is in the runtime closure: this is outcome C, a separate defect, filed as its own issue.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The probe MUST read the closure and the committed tables, never waybill output. The one exception is classifying a library as already a component, which needs the current golden documents and MUST be labelled as read from them.
- **FR-002**: The probe MUST be committed beside the spec, run as `python3 -I -B`, and record the run date and the sha256 of every input.
- **FR-003**: The OSV queries MUST include the spec 1655 control and the `base`/`process` positive control in the same run as the neither-group queries.
- **FR-004**: The decision MUST follow the three outcomes. **A**: no compiler output is in any runtime closure, no neither-group library is linked, and none matches an advisory, so there is no code change and #1709 is closed with the record. **B**: same runtime result as A, but advisories match neither-group libraries the project compiler ships, so that compiler's whole set is added, marked build-only. **C**: a compiler output is in a runtime closure, or a neither-group library is linked. Either is filed separately (one defect per finding: the compiler shipped, or the library missing) and is out of this spec.
- **FR-005**: Selection MUST be decided by compiler role (C219) and closure membership, never by a list of names.
- **FR-006**: Existing components MUST keep their purl, version, C218/C219 annotations and edges. Spec 1671's and spec 1672's behaviour MUST be unchanged.
- **FR-007**: No vulnerability data may appear in waybill output. OSV is used only for measurement.
- **FR-008** (B only): Each added library MUST carry CycloneDX `scope: excluded`, SPDX 2.3 `BUILD_TOOL_OF`, SPDX 3 `usesTool` / `scope: build`, and a C203 reason.
- **FR-009** (B only): A corpus invariant MUST check FR-008 in all three formats. The selection MUST be mutation-tested.
- **FR-010**: Zero new Cargo dependencies.

### Key Entities

- **Boot-library set**: the libraries a GHC release ships, from `ghc_boot_dependencies.tsv`, keyed by compiler version.
- **Group**: one of already a component, added by spec 1655, or neither, per target and compiler.
- **Outcome record**: `measurements/` in this spec directory, holding the counts, the advisory IDs, runtime membership, and the named outcome.

## Success Criteria *(mandatory)*

- **SC-001**: For all five closure targets, the record gives the three-group split and the deduplicated count, and re-running the probe reproduces both.
- **SC-002**: Every OSV query in the record comes from a run in which the positive control returned at least one advisory.
- **SC-003**: The record names one outcome and quotes the rows that decide it.
- **SC-004** (A): no source or golden file changes; #1709 is closed citing the record.
- **SC-005** (B): goldens change only on the five closure targets, are regenerated through the `public-corpus.yml` dispatch, and every changed line is explained by the record. Negative controls are byte-identical, and the new invariant passes on all five.

## Assumptions

- The five closure corpus targets and their pins are those on main at the time of measurement.
- Runtime closure membership is read on Linux (x86_64), as the corpus goldens are (memory: moat golden is Linux-only). Capturing it may need a branch-only CI job, as spec 1672 used.
- "Advisory matches" means OSV returns the advisory for that name and version. A match on another version doesn't count.
- One gate, one PR.
