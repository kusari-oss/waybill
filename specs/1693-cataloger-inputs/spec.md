# Feature Specification: A cataloger can read what an earlier cataloger produced, and git_submodule, cmake, pip and installed_lib run through the interface

**Feature Branch**: `1693-cataloger-inputs`
**Created**: 2026-12-05
**Status**: Draft
**Input**: #1483 (slice 2c). Related: #1545. Builds on specs 1689, 1690 and 1692.

## Context

**Where specs 1689, 1690 and 1692 left things.** Readers have one interface and 20 of them run through it. A cataloger returns entries, resolved components with relationships, path claims and document-scope facts, and an error with a kind and a reason. Each cataloger is finalized independently: none can see what another produced.

**The four readers of this slice today** (read from the code at `main`, `03af5fe5`, 2026-12-05):

| Reader | Takes from another reader | Returns |
|---|---|---|
| git_submodule | nothing | entries; coverage counts (row C222); the set of submodule directories |
| cmake | git_submodule's directory set | entries; declared-download counts (C229); a fetch-coverage record that the dispatcher keeps editing after every reader's entries are in |
| pip | nothing | entries |
| installed_lib | nothing | parsed install records, which are not entries: they are resolved later, after the binary scan |

**The input to this spec said each of the four needs something another reader produced. That is true of cmake only.** One edge exists between readers at the point they are finalized: git_submodule's directories go to cmake. The other three are still off the interface for different reasons:

- pip takes only scan-wide inputs and returns only entries. Nothing found in the code explains why it was left out of spec 1689's list; the measurement (FR-001) must say whether something does.
- installed_lib returns a kind of output the interface has no place for: records consumed by a later phase of the scan, outside the dispatcher.
- git_submodule's directory set is read by cmake and also at four places later in the scan, after the dispatcher has returned.
- cmake's fetch-coverage record is completed by a merge step in the dispatcher that runs after all readers.

**Not the last slice.** After this one, seven readers are still registered by hand: ipk_file, rpm_file, maven, pants_go, golang, yocto and go_binary. "24 on the interface" is this slice's count, not the end of #1483.

**This feature** lets a cataloger read a value an earlier cataloger produced, gives the interface a way to carry a value to a later phase of the scan, and moves the four readers onto it. No document changes.

## Clarifications

### Session 2026-12-05

- Q: What happens to a consumer whose producer was lost? → A: It runs and is told the input is unavailable (distinct from empty). Its output is kept; the document records that it ran without that input, and the ecosystems it covers are `unknown`.
- Q: How is the run order decided? → A: Catalogers run in list order. One listed before its producer is a registration failure, recorded in the document. No sorting; it can be added when an outside cataloger (#1545) needs it.
- Q: Does the document name the producer whose input was missing? → A: Yes. The C255 entry has reason `input-unavailable` and an optional `input` field naming the producer cataloger, present only on these entries.

### Session 2026-12-05 (plan)

- A consumer names the producer it reads from (research R1), so two catalogers producing the same value cannot be expressed. The duplicate-producer requirement and its test are removed.
- A consumer that ran without an input gets its own graph-completeness reason code, `cataloger-input-unavailable`, not `cataloger-failed`: its results are in the document (research R5). Completeness is `unknown` either way.
- An input has three states for the consumer: present, not produced (the producer ran and returned nothing for it), unavailable.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A cataloger reads another cataloger's result through the interface (Priority: P1)

A maintainer writing a cataloger that needs another cataloger's result (as cmake needs the submodule directories) declares that need, and receives the value when the cataloger is finalized. The maintainer does not edit the dispatcher.

**Why this priority**: it is the one thing the interface cannot do that a shipped reader needs, and #1545 (catalogers supplied from outside the tree) cannot have readers wired by hand.

**Independent Test**: two synthetic catalogers, the producer listed first and the consumer declaring its value as an input; scan; the consumer's output shows the value it received.

**Acceptance Scenarios**:

1. **Given** a producer listed before its consumer, **When** a scan runs, **Then** the consumer receives the producer's value.
2. **Given** a consumer whose named producer is not registered, **When** the scan starts, **Then** the consumer is not run, the loss is recorded in the document as spec 1692's `registration-failed`, and every other cataloger runs.
3. **Given** a consumer listed before its producer, **When** the scan starts, **Then** the consumer is not run and is recorded as `registration-failed`; the producer and every other cataloger run.
4. **Given** two catalogers that each declare the other's output as an input, **When** the scan starts, **Then** the one listed first is recorded as `registration-failed` and does not run; the second then runs without the first's input, as User Story 2 defines.
5. **Given** a producer that found nothing (no `.gitmodules` in the tree), **When** the consumer runs, **Then** it receives the empty value and behaves as it does today.

---

### User Story 2 - A consumer whose producer was lost says so (Priority: P1)

Someone reading a document wants to know when a reader ran without an input it normally has, because its results may differ from what a healthy scan would give.

**Why this priority**: Principle X. A cmake reader that ran without the submodule directories can attribute vendored code differently, and a document that does not say so reads as a normal one.

**Independent Test**: a synthetic producer that returns a recoverable error and a synthetic consumer; read the three documents.

**Acceptance Scenarios**:

1. **Given** a producer recorded as lost (spec 1692), **When** its consumer is reached, **Then** the consumer runs and is told the input is unavailable, its output is kept, and all three documents record that it ran without that input and mark the ecosystems it covers `unknown`.
2. **Given** a producer that succeeded with an empty value, **When** its consumer runs, **Then** the consumer is told the input is present and empty, and nothing about inputs appears in the documents.
3. **Given** a consumer that cannot work without the input, **When** it is told the input is unavailable, **Then** it may return its own error, which is handled as spec 1692 defines.

---

### User Story 3 - The four readers run through the interface, and every document is what it was (Priority: P1)

A user scanning any tree gets the document they got before this change, byte for byte.

**Why this priority**: this is a restructuring; any observable change is a defect.

**Independent Test**: regenerate every golden; scan the baseline trees saved at the base commit; compare.

**Acceptance Scenarios**:

1. **Given** the baseline trees, **When** scanned after the change, **Then** every document and warning is byte-identical to the saved baseline.
2. **Given** the format goldens and the 87 corpus goldens, **When** regenerated on the branch, **Then** none changes.
3. **Given** the source tree, **When** searched, **Then** none of the four readers has a caller outside the interface, and the dispatcher's hand-carried output has lost their fields.

---

### Edge Cases

- A cataloger declares an input it also produces.
- A chain of three catalogers (A feeds B, B feeds C), listed in order; and listed in reverse, where C and B are each registration failures and A runs.
- A consumer's producer is pinned at a later output position than the consumer: the order entries are written in is separate from list order and must not change (git_submodule runs before cmake today and its entries are written after cmake's).
- A producer returns a fatal error: the scan ends as spec 1692 defines; no consumer runs.
- A value needed by a later phase of the scan (the submodule directories, the install records) when its cataloger was lost: the later phase receives the empty value. **Known limit**: the producer's loss is recorded, but the later passes that read the value (vendored marking, search pairing, declared-requirements ownership, install-record resolution) are not catalogers and are not recorded as having run without it. No built-in can reach this today (git_submodule returns no error and no built-in registration can fail); it is noted on #1483 for the slice that moves those passes.
- A chain A → B → C where A is lost: B runs without A's input and its value still reaches C; C is recorded as well (naming B), because the value it received was produced without an input.
- cmake's fetch-coverage record is edited by the dispatcher's merge after cmake has returned; the edited value, not the returned one, reaches the document.
- A scan opened inside an archive (spec 1683): inputs do not cross from the outer scan to the inner one or back.

## Requirements *(mandatory)*

### Functional Requirements

**Measured before code**

- **FR-001**: For each of the four readers, the measurement MUST list every value it takes that another reader produced and every place its output is consumed between its finalization and the emitters, with file and line, and state every edge between readers. It MUST also say why pip was not moved in spec 1689, or that no reason was found.
- **FR-002**: Baselines MUST be saved at the base commit, before any production change: the three documents and the warnings for a tree that exercises all four readers (a CMake project with a submodule it vendors, a Python project, an installed library record), and for the same tree without the submodule.
- **FR-003**: The measurement MUST state what each of the four does today when its input is absent, and what cmake does today when `git` fails or is not installed, with the document that results.

**Inputs between catalogers**

- **FR-004**: A cataloger MUST be able to declare the values it reads from other catalogers, and MUST receive each when it is finalized.
- **FR-005**: Catalogers MUST be finalized in list order. A cataloger listed before the producer of one of its declared inputs MUST be a registration failure; the dispatcher MUST NOT reorder. The order in which entries are written is separate and MUST NOT change. A test MUST build the production list and fail if any built-in is a registration failure.
- **FR-006**: A declared input whose named producer is not registered MUST be a registration failure, recorded as spec 1692 records one. Only the catalogers involved are lost.
- **FR-007**: A cataloger MUST NOT be able to read a value it did not declare.
- **FR-008**: When a producer is recorded as lost, each consumer MUST still run and MUST be told the input is unavailable, which it can tell apart from a present, empty value. Its output MUST be kept. The document MUST record, in all three formats, which cataloger ran without which producer's input, and the ecosystems the consumer covers MUST be `unknown` (spec 1692's failure state), since its results may differ from a healthy scan's. Graph completeness MUST be `unknown` with reason code `cataloger-input-unavailable: <catalogers>`; the consumer MUST NOT be listed under `cataloger-failed` unless it also returned an error. A consumer of a cataloger that itself ran without an input receives that cataloger's value and MUST be recorded the same way, naming it.
- **FR-008a**: The record MUST be an entry in spec 1692's row (C255): `{"cataloger": <consumer>, "input": <producer>, "reason": "input-unavailable"}` (keys in the row's sorted order). `input-unavailable` joins the closed set of reasons and is not a known gap. The `input` field appears only on these entries; every other entry keeps its shape, and the row's sort order gains `input` as its last key. A consumer missing two inputs has one entry per input.
- **FR-009**: A value a cataloger produces for a later phase of the scan (outside the dispatcher) MUST reach that phase through the interface, not through a field added to the dispatcher for that reader.

**The four readers**

- **FR-010**: git_submodule, cmake, pip and installed_lib MUST implement the interface. Their fields MUST leave the dispatcher's hand-carried output. None MUST have a caller outside the interface.
- **FR-011**: Each MUST keep the position its entries have in the output today.
- **FR-012**: Each MUST declare the ecosystems it covers, as spec 1692 requires of every built-in.
- **FR-013**: Rows C222, C229 and the cmake coverage rows MUST carry the values they carry today, including after the dispatcher's merge step. The baseline tree MUST make each of them present, and MUST show a visible contribution from each of the four readers; a baseline that lacks one is not a control.

**Unchanged**

- **FR-014**: No flag, environment variable or existing log line changes.
- **FR-015**: No new dependency is added.

### Key Entities

- **Declared input**: a named, typed value one cataloger produces and another declares it reads.
- **Finalization order**: the order catalogers are run in, which is list order; distinct from output order.
- **Carried value**: a value a cataloger produces for a phase of the scan after the dispatcher.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-000**: The measurement of FR-001 to FR-003 is committed before the first production change.
- **SC-001**: Every document and warning in the saved baselines is byte-identical after the change.
- **SC-002**: The format goldens and all 87 corpus goldens are unchanged, from a corpus run on the branch whose scanned commit is verified.
- **SC-003**: 24 readers run through the interface; 7 remain registered by hand, and they are named.
- **SC-004**: None of the four has a caller outside the interface, and the dispatcher's hand-carried output has fewer fields by the number the four held (8 today: 1 for pip, 3 for git_submodule, 1 for installed_lib, 3 for cmake).
- **SC-005**: A synthetic consumer listed after its producer receives the value; a consumer listed before its producer and a missing producer are each recorded in the scan's failure list, which spec 1692's tests already show reaches all three formats; a lost producer's `input-unavailable` record is shown in all three formats directly; a control scan records nothing.
- **SC-006**: Three scans of one tree are identical.
- **SC-007**: Each mutation named under Testing is caught by at least one test.

## Testing

- The baselines as tests, in the pattern of `cataloger_byte_identity.rs` and `cataloger_errors.rs`; `waybill-fixture-*` names only.
- Synthetic catalogers for: producer first, consumer first, a three-link chain in order and reversed, a missing producer, a mutual pair, a self-input, a lost producer (output kept, record present, ecosystems `unknown`), an empty value (no record).
- A test that output order is unchanged when finalization order differs from it, and one that the production list has no registration failure.
- The reachability test updated to 24, with every built-in still declaring what it covers.
- Mutations: the listed-before-producer check, the value reaching its consumer (pass the empty value), the missing-producer check, the unavailable/empty distinction, and the lost-producer record.

## Assumptions

- **Decisions left for clarify, with the default taken here:**
  1. *How inputs are named and typed.* Decided at plan (research R1 to R3): spec 1690's fact channel, with a fact that never reaches a document declared internal.
  2. *A consumer whose producer was lost.* Decided: see Clarifications.
  3. *How much ordering machinery.* Decided: see Clarifications.
- A git_submodule failure is not a cataloger error today (it returns coverage counts); FR-003 confirms this, and this slice does not turn it into one.
- cmake's post-merge edits stay in the dispatcher in this slice; only how the record gets there changes.
- The seven readers left by hand are later slices of #1483.
