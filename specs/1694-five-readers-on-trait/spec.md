# Feature Specification: yocto, pants_go, golang, rpm_file and ipk_file run through the interface

**Feature Branch**: `1694-five-readers-on-trait`
**Created**: 2026-12-05
**Status**: Draft
**Input**: #1483 (slice 3a). Related: #1545. Builds on specs 1689, 1690, 1692 and 1693.

## Context

**Where spec 1693 left things.** 24 readers run through one interface. Seven readers that use the shared walk are still registered and run by hand: yocto, pants_go, golang, rpm_file, ipk_file, maven and go_binary.

**The five of this slice** (read from the code at `main`, `9eddd9d5`, 2026-12-05; each row is confirmed by measurement before code, FR-001):

| Reader | What the walk gives it | How it is run today | What it returns |
|---|---|---|---|
| yocto | three lists of paths (recipes, appends, layer configuration) | by `read_all`, after the walk; an empty list is passed as "none", and the reader then walks the tree itself | entries |
| golang | `go.mod` paths | by `read_all`, later than the catalogers; same "empty means walk again" rule | entries, and a record of signals that `read_all` copies into about eight document-scope fields and reads again further on (production and test-only imports, main modules) |
| pants_go | BUILD file paths | the paths are carried out of the dispatcher for an enrichment step in a later phase; a separate call emits its entries | entries (separate call); paths for the later phase |
| rpm_file | each `.rpm` file, as it is met | it produces its entries during the walk, not afterwards | entries |
| ipk_file | each `.ipk` file, as it is met | as rpm_file | entries |

**Two things differ from every reader moved so far.**

1. **When they run.** yocto and golang are run by `read_all` at their place among readers that do not use the shared walk, well after the 24 catalogers have finished. As catalogers they finish with the others. Nothing they take is produced in between (to be confirmed, FR-001), but the order of log lines relative to other readers can change. Their content must not.
2. **Where their configuration comes from.** rpm_file takes a size cap and a distribution override read from the environment inside `read_all`, and the distribution version, which `read_all` works out from the scanned tree itself. Neither is in the scan-wide context today.

**Not in this slice.** maven and go_binary take the set of paths that installed-package readers have claimed. Those readers do not use the shared walk and are not on the interface, so claims cannot be handed over yet (slice 3b). The binary tier, the file tier and archives are slice 3c.

**Staying, by name.** Two things in the same modules are not these readers and are still called directly afterwards: the Pants Go enrichment step, which is a later pass over the scan's result, and the Yocto image-manifest reader, which is a separate reader that does not use the shared walk.

**This feature** moves the five onto the interface. No document changes.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Every document is what it was (Priority: P1)

A user scanning a Go module, a Yocto layer, a Pants Go project, or a tree holding `.rpm` and `.ipk` files gets the document they got before, byte for byte.

**Why this priority**: this is a restructuring; any observable change is a defect.

**Independent Test**: scan the baseline trees saved at the base commit; compare documents and warnings.

**Acceptance Scenarios**:

1. **Given** the baseline trees, **When** scanned after the change, **Then** every document is byte-identical to its saved baseline, and the set of warnings is the same.
2. **Given** the format goldens and the 87 corpus goldens, **When** regenerated on the branch, **Then** none changes.
3. **Given** one tree, **When** scanned three times, **Then** the three results are identical.

---

### User Story 2 - The five run only through the interface (Priority: P1)

A maintainer adding, selecting or replacing one of these readers works with one interface and does not edit the dispatcher.

**Why this priority**: selecting catalogers (#1484), per-cataloger documents (#1485) and outside catalogers (#453) all need every reader to be reachable one way.

**Independent Test**: search the source for callers of the five outside the interface; count the dispatcher's hand-carried fields.

**Acceptance Scenarios**:

1. **Given** the source tree, **When** searched, **Then** none of the five is registered, run or read from outside the interface, and the search is shown to find each of today's direct calls at the base commit.
2. **Given** the dispatcher's hand-carried output, **When** counted, **Then** it has lost every field these five held, and only maven's and go_binary's remain beside the catalog.
3. **Given** the built-in list, **When** read, **Then** it has 29 entries, and each of the five declares what it covers.

---

### User Story 3 - Later steps still get what they read (Priority: P1)

The steps that run after the readers and read what golang and pants_go learned (the Go graph-completeness signals, import sets and main modules; the BUILD paths for Pants Go enrichment) receive the same values.

**Why this priority**: those values decide document rows and component scopes; losing one silently changes a document that the baselines may not cover.

**Independent Test**: for each such value, a baseline tree whose document changes if the value is dropped (shown by a mutation).

**Acceptance Scenarios**:

1. **Given** a Go module with production and test-only imports, **When** scanned, **Then** every row and scope derived from golang's signals is what it was.
2. **Given** a Pants Go project, **When** scanned, **Then** the enrichment step produces what it produced.
3. **Given** a tree with none of these five ecosystems, **When** scanned, **Then** nothing from them appears, as before.

---

### Edge Cases

- A tree where the walk finds no `go.mod` or no Yocto files: today the reader is told "no list" and walks the tree itself. The measurement says when that second walk finds anything the first did not, and the behaviour in that case is kept.
- The shared walk's depth limit differs from a reader's own walk: a file deeper than the shared limit.
- An `.rpm` larger than the size cap, and a cap or distribution override set in the environment.
- A tree with no distribution information, and one with it: the distribution version reaches rpm_file as it does today.
- A reader's log lines appear earlier relative to other readers' than before; no line is added, removed or reworded.
- A scan inside an archive (spec 1683): the five run for the inner scan as they do for the outer.
- Each scan-wide switch one of the five takes (FR-001 lists them) keeps its effect.

## Requirements *(mandatory)*

### Functional Requirements

**Measured before code**

- **FR-001**: For each of the five, the measurement MUST list every scan-wide value it takes and where that value comes from, every consumer of its output between the walk and the emitters, its position among registrations and in the output, and anything produced between the catalogers' finish and its own run today that it reads. With file and line.
- **FR-002**: The measurement MUST state what the "empty list means walk again" rule does for yocto and golang: on which trees the second walk runs, and whether any document depends on it. It MUST include one tree where it runs.
- **FR-003**: Baselines MUST be saved at the base commit, before any production change: the three documents and the warnings for a Go module, a Yocto layer, a Pants Go project, and a tree holding an `.rpm` and an `.ipk` file, and that tree inside a tar archive. A control test MUST assert that each of the five contributes visibly to its baseline, and that the document rows fed by golang's signals are present.
- **FR-004**: The measurement MUST list every environment variable these five read, with the spellings each accepts.

**The five readers**

- **FR-005**: yocto, pants_go, golang, rpm_file and ipk_file MUST implement the interface. None MUST be registered, run or read from outside it.
- **FR-006**: Each MUST keep the position its entries have in the output today.
- **FR-007**: A reader that produces its entries during the walk MUST return them through the interface like any other, with the same entries in the same order.
- **FR-008**: A value a later step reads (golang's signals, the Pants Go BUILD paths) MUST reach that step through the interface as an internal fact (spec 1693), and MUST NOT be serialised.
- **FR-009**: A reader MUST NOT read an environment variable that a flag or the scan itself sets; each such value MUST come from the scan-wide context and keep the spellings it accepts (two for rpm_file, three for golang; `measurements/environment.md`). `WAYBILL_OFFLINE` stays read inside the Go graph resolver, where it is a deliberate safety net for callers that pass no value; the measurement gives the reason. Variables that belong to the user's Go environment (`GOPROXY`, `GOWORK` and the like) and tuning knobs no flag sets stay where they are read. The distribution version MUST reach rpm_file through the context.
- **FR-010**: Each MUST declare the ecosystems it covers.
- **FR-011**: The "empty list means walk again" behaviour MUST be kept wherever FR-002 shows a document depends on it. Where it shows none does, it MAY be removed, and the measurement MUST be cited.

**Unchanged**

- **FR-012**: No document, flag, environment variable or log line changes. The order of log lines from different readers MAY change.
- **FR-013**: No cataloger gains an error in this slice. A failure these readers log and skip today is logged and skipped as before; any that drops a whole reader's results without the document saying so is listed for #1483, not fixed here.
- **FR-014**: No new dependency is added.

### Key Entities

- **Walk-time entries**: entries a reader produces while the tree is walked, as opposed to afterwards.
- **Carried value**: a value a reader produces for a later phase (spec 1693's internal fact).
- **Reader configuration**: scan-wide settings a reader takes (a size cap, a distribution override, the distribution version).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-000**: The measurement of FR-001 to FR-004 and the baselines are committed before the first production change.
- **SC-001**: Every baseline document is byte-identical after the change, and each baseline's set of warnings is unchanged.
- **SC-002**: The format goldens and all 87 corpus goldens are unchanged, from a corpus run on the branch whose scanned commit is verified.
- **SC-003**: 29 readers run through the interface; 2 remain by hand (maven, go_binary), and they are named.
- **SC-004**: None of the five has a caller outside the interface, and the dispatcher's hand-carried output holds only the catalog and maven's and go_binary's fields.
- **SC-005**: Three scans of one tree are identical.
- **SC-006**: Each mutation named under Testing is caught by at least one test.
- **SC-007**: Scan time on the largest Go corpus target is within run-to-run variation of the base commit (median of three runs each), since golang now runs at a different point.

## Testing

- The baselines as tests, in the pattern of `cataloger_inputs.rs`; `waybill-fixture-*` names only; no network.
- A control per baseline that the reader under test contributed, and that the rows fed by golang's signals are present.
- Three scans of one tree identical.
- The reachability test updated to 29, with the hand-carried field count and the rule that these readers name no flag-set environment variable.
- Mutations: each reader's entries not reaching the output (five); each of golang's signals not reaching its consumer; the Pants Go paths not reaching enrichment; the size cap, the distribution override and the distribution version not reaching rpm_file.

## Assumptions

- golang's signals travel as one internal fact that `read_all` takes and distributes as it does today; splitting them into document facts is a later slice.
- The distribution version is worked out once per scan, as today, and reaches rpm_file through the context; how the context comes to hold a value `read_all` computes is a plan decision.
- How walk-time entries are handed to the interface (reader state, or the walk's per-reader output) is a plan decision; FR-007 fixes the outcome.
- Go subprocesses the golang reader starts (`go mod graph` and others) run at a different point of the scan than today. They read the tree and the Go caches, not other readers' results (FR-001 confirms).
- maven and go_binary are slice 3b; the binary tier, the file tier and archives are slice 3c.
