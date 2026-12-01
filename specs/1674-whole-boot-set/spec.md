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

### User Story 2 - The project compiler's whole set appears, scoped by evidence, if outcome B or C (Priority: P2)

This story applies if the record names B or C. Under C (the recorded outcome), a scanner user sees the project compiler's whole boot-library set as components wherever that compiler's output ships, each installed (runtime in every format) and carrying C203 `compiler-output-present`, which says linkage was not established (FR-011).

**Why this priority**: it is conditional on US1.

**Independent Test**: a stub-nix closure fixture whose runtime listing holds the project compiler's output produces the whole set, runtime in every format with C203 `compiler-output-present`, and passes the three-format parity check; with the output absent from the listing, nothing is added.

**Acceptance Scenarios**:

1. **Given** a closure whose project compiler's member ships, **When** it is scanned, **Then** every library in that compiler's set is a component, and each one this spec adds is runtime in CycloneDX, SPDX 2.3 and SPDX 3, with C203 `compiler-output-present`.
2. **Given** a bootstrap compiler, **Then** its neither-group libraries stay out. An advisory match only there is recorded and filed as a follow-up, not added here.
3. **Given** a closure with no GHC, or a non-closure Haskell scan, **Then** the output is byte-identical to main.

### Edge Cases

- One version is shipped by both compilers: one component, not two (the deduplication rule of spec 1655).
- The positive control returns nothing (an OSV outage or an API change): the run is void and is re-run, never recorded as a clean result.
- A compiler release has no row in the dependency table: the record says so for that compiler, and nothing is inferred for it.
- The project compiler's output is in a runtime closure (measured on moat, openai and slack-web, run 46487971150): the whole set ships as files. Each library is scoped by its link evidence (FR-011), not filed as a separate defect.
- A runtime-closure reference can come from any byte holding the store hash, not only from a link (Nix reference scanning). So closure membership alone gives low confidence, never high.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The probe MUST read the closure and the committed tables, never waybill output. The one exception is classifying a library as already a component, which needs the current golden documents and MUST be labelled as read from them.
- **FR-002**: The probe MUST be committed beside the spec, run as `python3 -I -B`, and record the run date and the sha256 of every input.
- **FR-003**: The OSV queries MUST include the spec 1655 control and the `base`/`process` positive control in the same run as the neither-group queries.
- **FR-004**: The decision MUST follow the outcomes in research R6. **A**: no compiler output is in any runtime closure, no neither-group library is linked, and none matches an advisory, so there is no code change and #1709 is closed with the record. **B**: same runtime result as A, but advisories match neither-group libraries the project compiler ships, so that compiler's whole set is added, marked build-only. **C** (revised 2026-11-30): a project compiler output is in a runtime closure, or a neither-group library is linked. The project compiler's whole set is added, each library scoped by evidence (FR-011). The project prefers a false positive that states its low confidence over an omission.
- **FR-005**: Selection MUST be decided by compiler role (C219) and closure membership, never by a list of names.
- **FR-006**: Existing components MUST keep their purl, version, C218/C219 annotations and edges. Spec 1671's and spec 1672's behaviour MUST be unchanged.
- **FR-007**: No vulnerability data may appear in waybill output. OSV is used only for measurement.
- **FR-008** (B only; not reached): Each added library MUST carry CycloneDX `scope: excluded`, SPDX 2.3 `BUILD_TOOL_OF`, SPDX 3 `usesTool` / `scope: build`, and a C203 reason.
- **FR-009** (B or C): A corpus invariant MUST check each added library's scope against its evidence (FR-008 or FR-011) in all three formats. The selection MUST be mutation-tested.
- **FR-011** (C; revised 2026-11-30 after reading the vendored CycloneDX 1.6 schema): For a target whose project compiler's closure member ships (not marked absent, decided by the runtime closure, static linking or the walk), every library of that compiler's set that no component holds is added:
  - CycloneDX: no `scope`, so `required`. The schema defines `optional` as "not capable of being called due to them not being installed" and says "Components that are installed but … prohibited from being called must be scoped as 'required'". The compiler's output installs these files.
  - SPDX 2.3 and SPDX 3: no build, optional or other non-runtime marker; the table's edges are plain dependencies.
  - C203 `compiler-output-present` carries the low confidence: the files ship, and no shipped file outside the compiler's output was shown to link the library (measured: none did on the three targets, `measurements/whole-set.md`). `evidence.identity` confidence is not lowered: the identity is not in doubt, the table names the version the compiler ships.
  - waybill does not read ELF files to separate linked from present-only libraries: every library the measurement could classify was present-only, so a linked shape would have no case to emit.
  - Targets whose compiler member does not ship keep spec 1655/1671 behaviour.
- **FR-012**: Spec 1671's bootstrap-compiler marking is unchanged. An advisory match only on a bootstrap compiler's library is recorded and filed as a follow-up.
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
- **SC-005** (B or C): goldens change only on the five closure targets, are regenerated through the `public-corpus.yml` dispatch, and every changed line is explained by the record. Negative controls are byte-identical, and the new invariant passes on all five.

## Assumptions

- The five closure corpus targets and their pins are those on main at the time of measurement.
- Runtime closure membership is read on Linux (x86_64), as the corpus goldens are (memory: moat golden is Linux-only). Capturing it may need a branch-only CI job, as spec 1672 used.
- "Advisory matches" means OSV returns the advisory for that name and version. A match on another version doesn't count.
- One gate, one PR.
