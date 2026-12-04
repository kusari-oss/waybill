# Feature Specification: One interface for readers, and the first readers moved onto it

**Feature Branch**: `1689-cataloger-trait`
**Created**: 2026-12-04
**Status**: Draft
**Input**: #1483 (slice 1), #1833. Tracker: #1545. Inventory: the 2026-12-04 comments on #1545 and #1483.

## Context

**There is no reader interface today.** A scan finds packages through 40 reader modules. One function, `read_all`, takes 9 positional arguments and calls each reader by name. 31 readers are on the shared walker's registry (milestone 664); each has its own finalize argument list, and their results come back through one structure with 38 fields, one or more per reader.

**What that costs:**
- Adding a reader means editing the dispatch function and the shared result structure, and choosing an argument list.
- No two readers answer "what did you find?" in the same shape, so nothing can treat readers uniformly: not operator selection (#1484), not a serialised per-reader document (#1485), not an external cataloger (#453, #1836).
- Half the readers (20 of 40) return something besides a list of package entries: path claims, summaries, a root override, deferred records.

**Inventory (2026-12-04, counted from the code at `main` after v0.20.0):**

| Fact | Count |
|---|---|
| Reader modules | 40 |
| On the shared-walker registry | 31 |
| Registry readers that finalize inside the walker pass | 24 |
| Of those, readers expected to return only entries | about 15 (to be confirmed, FR-001) |
| Readers with a side channel beyond entries | 20 |
| Positional arguments to `read_all` | 9 |
| Fields in the walker pass's result structure | 38 |

**This feature is the first slice.** It defines the interface and the output type for every kind of producer the inventory found, and moves onto it only the readers that need nothing but entries. Readers with side channels, the OS package readers and the non-reader producers (binary tier, file tier, archives) follow in later slices.

**Vocabulary.** A *cataloger* is anything that contributes components to a scan. A *reader* is a cataloger that reads package manifests, lockfiles or databases. Every reader in this slice is a cataloger; the word reader is kept where the existing code uses it.

## Clarifications

### Session 2026-12-04

- Q: How much of the output type does this slice define? → A: Entries, resolved components with relationships, and path claims now. Document facts and diagnostics are deferred, each recorded as a follow-up with the issue that adds it, and the type must be built so that adding them changes no existing cataloger.
- Q: What happens when a cataloger in this slice returns an error? → A: A warning naming the cataloger is logged, its output is discarded, and the scan continues.
- Q: Does each result remember which cataloger produced it? → A: Per output. The dispatcher stamps each cataloger's output with its identifier; the identifier is kept inside `read_all` and is not emitted.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A scan produces exactly the document it produced before (Priority: P1)

An operator scans a tree with the new build. Every document, in all three formats, is byte-for-byte what the previous build produced for the same tree and flags.

**Why this priority**: this is a restructuring. Any observable change is a defect, and #1483 makes byte-identical output a condition of landing.

**Independent Test**: regenerate every golden with the new build and compare with the committed files.

**Acceptance Scenarios**:

1. **Given** the format goldens and the public-corpus goldens committed at the base commit, **When** each is regenerated with the new build, **Then** every file is byte-identical.
2. **Given** a tree that exercises several migrated readers at once, **When** it is scanned three times, **Then** the three documents are identical once the serial number and timestamp are masked.
3. **Given** a tree of malformed manifests for migrated readers, scanned at the base commit with its document and warnings saved (FR-002), **When** it is scanned with the new build, **Then** the scan's outcome, the document and the set of warnings (content and level, order aside) equal the saved ones.

---

### User Story 2 - A new reader of the simple kind needs only itself and one registration (Priority: P1)

A contributor adds a reader that discovers files through the shared walker and returns package entries. They write the reader and add one registration line. They do not edit the dispatch function, the walker pass's result structure, or any other reader.

**Why this priority**: this is what the interface is for. If adding a reader still needs edits in three places, the slice has not delivered it.

**Independent Test**: a synthetic reader defined in a test is registered through the interface and its entries reach the scan's output, with no production file changed.

**Acceptance Scenarios**:

1. **Given** a synthetic `waybill-fixture-*` cataloger defined in a test and a tree holding a file it recognises, **When** the readers are run with it registered, **Then** its entries are in the output, after the built-in readers' entries, in the order it returned them.
2. **Given** the same cataloger, **When** it returns an error, **Then** one warning names it, none of its results are in the output, the other catalogers' results are unchanged, and the scan succeeds.

---

### User Story 3 - Every migrated reader is reachable only through the interface (Priority: P2)

A maintainer changing dispatch (for selection in #1484, or to record which cataloger produced a component) changes one place and knows every migrated reader is covered.

**Why this priority**: a reader that can still be called directly is a reader the next slices and #1484 will miss.

**Independent Test**: a check fails when a migrated reader's finalize is called from anywhere but its interface implementation.

**Acceptance Scenarios**:

1. **Given** the migrated readers, **When** the code is searched for calls to their finalize functions, **Then** the only callers are their own interface implementations and their own tests.
2. **Given** the dispatch function, **When** its parameters are listed, **Then** there is one: the context.

---

### Edge Cases

- **A reader not in the slice.** It is called as it is today, with values taken from the context. Its behaviour and position in the order do not change.
- **Order.** Where entries from different readers reach the output in an order a later pass depends on (dedup keeps the first of equal-confidence duplicates), that order is preserved exactly. FR-001 records where it is load-bearing.
- **A reader whose walker registration fails, or whose callback panics.** Today every registry reader then yields nothing and the scan continues. That stays the case.
- **Finalize order.** Today each reader finalizes at its own point in the walker pass, interleaved with readers outside the slice. The migrated readers now finalize together, in their existing relative order. The order entries reach the output does not change (FR-013). The order of log lines from different readers may; their content and level may not. FR-001 records, per reader, whether its finalize logs or touches state another reader reads; one that touches shared state is out of the slice.
- **A reader that finds nothing.** It returns an empty output; nothing is recorded and nothing fails.
- **A reader that accepts a parameter and ignores it.** The inventory found readers that take `include_dev` or the exclusion set and do not use them. They receive the context and still do not use it; this feature does not make them start.
- **Environment variables.** A variable an operator sets by hand keeps its effect. Variables the scan command sets on the operator's behalf remain for readers outside the slice.
- **The exclusion set and its thread-local annotation.** Unchanged; #1834 covers thread-locals.
- **Feature-gated builds.** The interface compiles and behaves the same with `ebpf-tracing` on and off.

## Requirements *(mandatory)*

### Functional Requirements

**Measured before code**

- **FR-001**: Before any code changes, the slice MUST be confirmed and recorded: of the 24 registry readers that finalize inside the walker pass, each is listed as in or out, with its finalize signature, the parameters it uses, the environment variables it reads, what it does on an error, and whether the position of its entries in the output is load-bearing. A reader is in the slice only if its sole output is entries and its sole inputs are the walker's findings and values the context holds.
- **FR-002**: Before any code changes, the baseline MUST be recorded: the committed goldens' identity at the base commit, scan time on the bench fixtures, and the document and warnings from scanning a tree of malformed `waybill-fixture-*` manifests for at least five slice readers.

**The context**

- **FR-003**: There MUST be one context value, built once per scan, holding everything `read_all`'s parameters hold today: the root, whether development dependencies are included, whether the legacy rpm database is read, the scan mode, whether declared dependencies are included, the scan target's name, the exclusion set and the binary-scan mode.
- **FR-004**: `read_all` MUST take the context in place of its positional parameters. The parameter that is unused today is dropped.
- **FR-005**: No reader in this slice may read an environment variable that the scan command sets from a flag. A reader FR-001 finds doing so is out of the slice, and its knob becomes a context field when that reader moves (#1833's remainder). The context therefore gains no field from an environment variable in this feature.

**The output type**

- **FR-006**: There MUST be one output type that every cataloger returns. In this feature it carries three kinds of result, each of which already exists as a concrete type in the code:
  - package entries, with dependencies as names to be resolved later (exercised by every migrated reader);
  - resolved components and relationships, for producers that build them directly (carried, not yet produced by a migrated reader);
  - path and inode claims (carried, not yet produced by a migrated reader).
- **FR-007**: The two kinds the type does not carry yet MUST be recorded as follow-ups (see Follow-ups), each with the issue that adds it: document-scope facts (#1834) and diagnostics (#1483 slice 2, with the error policy for readers that log and continue).
- **FR-008**: Nothing in the output type may be specific to one reader or one ecosystem.
- **FR-008a**: Adding a kind to the output type later MUST need no edit to any existing cataloger. A cataloger states only the kinds it produces; every kind it does not mention is empty. A test MUST show this: a kind added in a test build leaves every migrated reader's source unchanged.
- **FR-008b**: The two kinds carried but not produced in this slice MUST each be exercised by the synthetic cataloger (US2), so their path from a cataloger to `read_all`'s result is tested before slice 2 depends on it.

**The interface**

- **FR-009**: There MUST be one interface a cataloger implements, giving: a stable identifier; its walker registration (the file and directory patterns and callbacks readers declare today); and one finalize step that takes the context and what the walker found for it, and returns the output type or an error.
- **FR-010**: There MUST be one error type for the finalize step, naming the cataloger. The policy for this slice: when a cataloger returns an error, the scan logs one warning naming the cataloger and the error, discards everything that cataloger returned, and continues. The document is produced without that cataloger's results.
- **FR-010a**: No migrated reader may return an error where it does not fail today. FR-001 records each reader's behaviour on unreadable input; a reader that logs and skips a file keeps doing that inside its own finalize, with the same log level and text. A reader FR-001 finds to be fatal today is not in the slice.
- **FR-010b**: The warning is the only record of a cataloger error in this feature. A record in the document is a follow-up (diagnostics, #1483 slice 2), as is a cataloger whose error must stop the scan (cargo's, today).
- **FR-010c**: Until a cataloger error is recorded in the emitted document (the diagnostics follow-up), no built-in cataloger may return one: a document that silently lacks a reader's results would break the constitution's Principle X (transparency). In this feature only test catalogers construct the error type, and a check MUST fail if a reader module does.
- **FR-011**: A cataloger's identifier MUST be unique among registered catalogers, and registering two with one identifier MUST fail in a test, not at scan time in the field. A test MUST build the full production registry (every existing registration plus every built-in cataloger) and assert that it builds.

**Dispatch**

- **FR-012**: The migrated readers MUST be run from one ordered list through the interface. The walker pass's result structure loses the fields that belonged to them.
- **FR-012a**: The dispatcher MUST stamp each cataloger's output with that cataloger's identifier. A cataloger does not set it and cannot change it. The identifier is available wherever `read_all` handles a cataloger's output (the error warning, FR-010, uses it) and MUST NOT reach an emitted document, a log line that exists today, or the entry type.
- **FR-013**: The order in which entries reach `read_all`'s output MUST be unchanged, for migrated and unmigrated readers alike.
- **FR-014**: Each migrated reader MUST be reachable only through its interface implementation (its own tests excepted), and a check MUST fail otherwise.
- **FR-015**: Adding a reader of this slice's kind MUST need no edit to `read_all` or to the walker pass's result structure, beyond one registration line.

**Unchanged**

- **FR-016**: Emitted documents MUST be byte-identical for every scan, in all three formats.
- **FR-017**: No flag or environment variable may be added, removed or changed, and no log line emitted today may change in content or level. The one new log line is FR-010's warning, which no built-in cataloger can trigger (FR-010c). The relative order of log lines from different readers may change (see Edge Cases).
- **FR-018**: Readers outside the slice, every pass that runs after `read_all`, and the walker's own behaviour (what it visits, in what order, with how many threads) MUST be unchanged.
- **FR-019**: There MUST be no operator selection of catalogers (#1484), no serialised output (#1485) and no external input (#1836) in this feature.
- **FR-020**: No new dependency may be added.
- **FR-021**: Scan time on the bench fixtures MUST stay within the bench harness's noise budget of the FR-002 baseline.

### Key Entities

- **Cataloger**: a contributor of components to a scan. Has an identifier, a walker registration, and a finalize step.
- **Catalog context**: the scan-wide inputs a cataloger may read. Built once per scan; read-only to catalogers.
- **Catalog output**: what one cataloger found: entries, resolved components with relationships, and path claims. Document facts and diagnostics are follow-ups.
- **Catalog error**: why a cataloger could not finish, with enough to apply the error policy and to name the cataloger.
- **Slice record**: the FR-001 table. The source of truth for which readers moved, and for the behaviour each must keep.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every format golden regenerated with the new build is byte-identical to the committed file (0 differing).
- **SC-002**: Every public-corpus golden regenerated in CI at the branch head is byte-identical to the committed file (0 of 87 differing), and the run reports the branch head as the scanned commit.
- **SC-003**: `read_all` has exactly one parameter.
- **SC-004**: Every reader the slice record lists as in is run through the interface, and none is called any other way (0 direct callers outside its own tests).
- **SC-005**: A synthetic cataloger is added in a test with no production file edited, and its entries reach the output.
- **SC-006**: The walker pass's result structure has fewer fields than the 38 it has today, by at least the number the migrated readers owned.
- **SC-007**: Three scans of one tree give identical documents once serial number and timestamp are masked.
- **SC-008**: Median scan time on each bench fixture is within the harness's noise budget of the baseline.
- **SC-009**: Every existing test passes unchanged, apart from call sites that pass the context where they passed positional arguments.
- **SC-010**: Every follow-up in the Follow-ups table is recorded on the issue it names.

## Follow-ups

Not done here, by decision. Each is recorded on its issue, and the tracker #1545 lists them.

| Follow-up | Where | What this feature leaves ready for it |
|---|---|---|
| Document-scope facts in the output type | #1834 | FR-008a: a new kind needs no edit to existing catalogers |
| Diagnostics in the output type: a cataloger error recorded in the document, not only logged | #1483 slice 2 | FR-010's error type names the cataloger; FR-001 records each reader's behaviour today |
| A cataloger whose error must stop the scan (cargo's, today) | #1483 slice 2 | One place applies the policy (FR-010), so a second outcome is one change |
| Readers with side channels (haskell, pip, cargo, gradle, npm, pants_jvm, git_submodule, installed_lib, cmake) | #1483 slice 2 | Claims and resolved components are already carried and tested (FR-008b) |
| OS package readers and the non-reader producers (binary tier, file tier, archives) | #1483 slice 3 | The same two kinds |
| What a cataloger needs from earlier catalogers (claims; cmake needs the submodule reader) | #1483 slice 2 | The ordered dispatch list (FR-012) |
| Environment-variable knobs of readers outside the slice | #1833 | The context exists; a knob becomes a field when its reader moves |
| Operator selection | #1484 | Stable, unique cataloger identifiers (FR-009, FR-011) |
| The producing cataloger carried per entry through dedup and merges, and recorded in the document | #1485, #453 | Each output is already stamped with its cataloger (FR-012a) |
| A serialised output | #1485, after #1835 | One output type; nothing reader-specific in it (FR-008) |

## Testing

- **A synthetic cataloger** (`waybill-fixture-*`) registered through the interface in a test: its entries reach the output in order (US2), its error meets the policy, and it also returns a resolved component with a relationship and a path claim, each of which reaches `read_all`'s result (FR-008b).
- **Extensibility** (FR-008a): a test-only build of the output type with one more kind compiles and passes with no migrated reader edited.
- **Each migrated reader's existing tests** pass unchanged; where one called finalize with positional arguments, it now builds a context.
- **A reachability check** that fails if a migrated reader's finalize has a caller outside its interface implementation and tests (FR-014). It carries a control: it must fail when such a call is introduced.
- **Identifier uniqueness** (FR-011): registering a duplicate fails, and the full production registry builds.
- **Unreadable input** (US1 scenario 3): the malformed-manifest tree gives the document and warnings saved at the base commit.
- **No built-in error** (FR-010c): a check fails if a reader module constructs the error type.
- **Stamping** (FR-012a): the synthetic cataloger's output carries its identifier, and a cataloger cannot supply another's.
- **Mutation tests**:
  - the dispatch order: swapping two catalogers in the list must fail a test;
  - the error policy: making a cataloger error fatal must fail a test, and so must keeping a failed cataloger's partial results;
  - the context: dropping one field's value (for example `include_dev`) must fail a test of a reader that uses it.
- **Goldens**: format goldens locally with the regeneration variables unset (they must pass as committed); corpus goldens only through the `public-corpus.yml` dispatch at the branch head.
- **Bench**: the harness's median-of-5 on its fixtures, before and after.
- `assert_parity` wherever a test builds a document.

## Assumptions

- **A1. The slice is about 15 readers:** erlang, scala, kotlin_dsl, gem, nuget, pants_shell, cocoapods, composer, dart, nix, elixir, swift, vcpkg, conan and bazel. This is read from the inventory, not yet confirmed in the code; FR-001 decides. A reader FR-001 finds to have a side channel, a typed error or an input the context lacks moves to a later slice, and the feature proceeds with the rest. If FR-001 removes more than 5 readers, work stops and the slice is re-planned.
- **A2. Out of this slice:** haskell, pip, cargo, gradle, npm, pants_jvm, git_submodule, installed_lib and cmake (a side channel or a typed error each); the readers whose paths the walker only hands back (maven, golang, yocto, the Go binary reader, pants_go); the two that push entries during the walk (ipk and rpm files); and the 9 readers not on the registry.
- **A3. The output type carries the three kinds whose shapes already exist in the code** (clarified 2026-12-04). Document facts and diagnostics have open design questions of their own and are follow-ups; FR-008a keeps adding them from touching the readers moved here.
- **A4. #1833 is partly delivered here.** The context replaces `read_all`'s parameters. Most environment-variable knobs belong to readers outside the slice (gradle, cargo, golang, cmake, helm) and move with them.
- **A5. The interface is internal.** It is not a public API, makes no stability promise, and may change in the next slices. An external contract starts with #1485.
- **A6. The existing resolver traits used by the trace pipeline are unrelated** and are left alone.
- **A7. The bench harness's noise budget** (milestone 669) is the standard for "no slower"; this feature sets no number of its own.
