# Feature Specification: Document-scope facts in the cataloger output, and three more readers on the interface

**Feature Branch**: `1690-catalog-document-facts`
**Created**: 2026-12-04
**Status**: Draft
**Input**: #1834, #1483 (slice 2a). Related: #1833, #1545. Builds on spec 1689.

## Context

**Where spec 1689 left things.** Readers have one interface, and 15 of them run through it. A cataloger returns entries, resolved components with relationships, and path claims. It cannot return a fact about the whole document, so a reader that produces one cannot move onto the interface.

**What a document-scope fact is.** Something a reader learned that the emitted document states once, not per component: how many dependency entries it could not read, which resolution tier it used, how many submodules it found. Each becomes a document-scope row of the format-mapping catalog.

**How such a fact travels today** (read from the code at `main` after spec 1689, 2026-12-04):

1. The reader returns it beside its entries, or writes it into a shared diagnostics structure it is handed.
2. It is copied through three structures of named fields on the way to the emitters, one field per fact in each.
3. Each of the three emitters reads its own named field and renders the row.
4. When a scan of an archive's contents is merged into its parent scan, a rule chosen per field combines the two values.

A new document fact therefore means a new field in each structure, a line in the merge, and code in each emitter.

**The readers considered for this slice**, and what each produces besides entries:

| Reader | Side output | Read after the reader by | Merge rule today |
|---|---|---|---|
| haskell | a parse summary | the three emitters; project discovery (its list of root member directories); and a later step that amends it with the manifests of dropped packages | parent only |
| pants_jvm | its part of a resolve summary, merged with the pants reader's part | the three emitters | parent only |
| gradle | a scan summary, written into the shared diagnostics | the three emitters | parent only |
| git_submodule | coverage counts, and the submodule directories | coverage: the three emitters. Directories: the cmake reader and three later passes | coverage: counts are added |

gradle also reads five `WAYBILL_GRADLE_*` variables and `WAYBILL_OFFLINE`, which the scan command sets from flags.

**git_submodule is not in the slice** (decided at planning, under assumption A1). Its second side output, the submodule directories, is an input to the cmake reader, which reads it inside the same pass, and to three later passes. Carrying an input from one cataloger to another is the "declared inputs" mechanism of slice 2c, where cmake moves too. Moving git_submodule now would need either a side door around the interface or that mechanism built early. The slice is therefore **haskell, pants_jvm and gradle**. The add-counts combining rule, which only git_submodule's coverage would have used among these, is still declared and tested with a synthetic fact.

**Two things the code shows that shape the scope:**
- **Not every side output is only a document fact.** The submodule directories are an input to other code. The haskell summary is read by project discovery and amended after the reader has finished.
- **The emitters read typed values.** Each fact is a structure with named members, and each emitter has code written against it.

**This feature** lets a cataloger return document-scope facts, moves haskell, pants_jvm and gradle onto the interface, and gives gradle its knobs through the context. The remaining slice-2 readers (cargo, npm, cmake, git_submodule, pip, installed_lib) need error recording or inputs from other catalogers and are later slices.

## Clarifications

### Session 2026-12-04

- Q: How far does the new channel reach in this feature? → A: To the readers' result only. From there each fact is copied into the named field that carries it today; the steps between, the archive merge and the emitters are unchanged.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Every document is what it was (Priority: P1)

An operator scans a tree that exercises these readers. Every document, in all three formats, is byte-for-byte what the previous build produced, including each reader's document-scope row.

**Why this priority**: this is a restructuring; any observable change is a defect.

**Independent Test**: regenerate every golden, and scan one fixture per reader whose document carries that reader's row; compare with what the base commit produced.

**Acceptance Scenarios**:

1. **Given** the format goldens and the public-corpus goldens committed at the base commit, **When** each is regenerated, **Then** every file is byte-identical.
2. **Given**, for each of the three readers, a tree whose document carries its row at the base commit, **When** it is scanned with the new build, **Then** the document equals the one saved at the base commit, in all three formats.
3. **Given** a tree holding an archive whose contents exercise one of these readers, **When** it is scanned, **Then** the merged document equals the base commit's: all three facts are the parent's.
4. **Given** a tree of malformed inputs for these readers, **When** it is scanned, **Then** the document and the set of warnings equal the base commit's.

---

### User Story 2 - A cataloger can state a fact about the document (Priority: P1)

A contributor's cataloger learns something about the whole scan. It returns the fact with its other results. The fact reaches the scan's result, and when two scans are merged it is combined by the rule declared for it.

**Why this priority**: it is what #1834 asks for at the cataloger boundary, and what the later slices and an external cataloger need.

**Independent Test**: a synthetic cataloger returns a fact in a test; it reaches the result, and two results merge by its rule.

**Acceptance Scenarios**:

1. **Given** a synthetic `waybill-fixture-*` cataloger that returns a fact, **When** the readers run, **Then** the fact is in the result with the value it returned and the identifier of the cataloger that produced it.
2. **Given** two catalogers that return the same fact, **When** the readers run, **Then** the two values are combined by that fact's declared rule.
3. **Given** a fact whose identifier is not declared, **When** a cataloger returns it, **Then** nothing of that cataloger reaches the result, one warning names it, and the other catalogers' results are unchanged; and **Given** a built-in declaration missing from the declared list, **Then** a test fails.
4. **Given** a cataloger that fails, **When** the readers run, **Then** none of its facts are in the result.

---

### User Story 3 - gradle's options reach it through the context (Priority: P2; implemented before User Story 1, whose gradle migration needs it)

An operator passes the gradle flags. gradle behaves as it did. Inside waybill the options are fields of the context, not variables the scan command sets for the reader to read back.

**Measured at the base commit:** a `WAYBILL_GRADLE_*` variable set by hand has no effect. The scan command writes all five on every run, from the flags or their defaults, so they are an internal channel and not an operator interface. That stays true.

**Why this priority**: it is gradle's share of #1833, and the interface forbids a cataloger reading a flag-set variable.

**Independent Test**: each gradle option given by flag has the effect it has at the base commit, and the same variable set by hand still has none.

**Acceptance Scenarios**:

1. **Given** each gradle flag, **When** a scan runs, **Then** gradle's behaviour and the document equal the base commit's.
2. **Given** the corresponding variable set by hand and no flag, **When** a scan runs, **Then** it has no effect, as today: the document and gradle's behaviour equal a scan with no option.
3. **Given** the gradle reader's source, **When** it is searched, **Then** it reads none of the variables the scan command sets from a flag.

---

### Edge Cases

- **A side output that is also an input.** The submodule directories are one, which is why git_submodule waits for slice 2c. None of the three readers here has one.
- **A fact that is read or changed after the reader.** The haskell summary is read by project discovery and amended later. Whatever carries it must let those two steps work unchanged.
- **Two producers of one fact.** The pants reader is not on the interface and still contributes its part of the resolve summary; the two parts combine as today.
- **A reader that produces no fact** (nothing of its kind in the tree): no row, as today.
- **Order.** The three readers keep their registration and output positions, as spec 1689's readers did. They finalize with the other catalogers, so the order of log lines from different readers may change; their content and level may not (spec 1689, Edge Cases).
- **A cataloger error.** Unchanged from spec 1689: no built-in cataloger returns one. gradle can run a subprocess; a failed subprocess is handled inside the reader as it is today.
- **Hand-set variables.** A hand-set `WAYBILL_GRADLE_*` has no effect today and still has none. `WAYBILL_OFFLINE` is read where the context is built, by the same test as today, so whatever a hand-set value does today it still does.

## Requirements *(mandatory)*

### Functional Requirements

**Measured before code**

- **FR-001**: Before any code changes, for each of the three readers (and git_submodule, to record why it is out) every side output MUST be recorded: its type; every place it is read or changed between the reader and the emitters; the catalog row or rows it becomes; the rule the archive merge applies to it; and whether it is a document fact only, an input to other code, or both.
- **FR-002**: Before any code changes, gradle's options MUST be recorded: each variable, where the scan command sets it, where the reader reads it, and what a hand-set value does today.
- **FR-003**: Before any code changes, the baseline MUST be recorded: the goldens' identity; for each reader a document carrying its row (an existing golden, named, or a synthetic `waybill-fixture-*` tree scanned at the base commit); a merged-archive document for each fact; and a malformed-input document with its warnings.

**Document facts in the output**

- **FR-004**: A cataloger MUST be able to return document-scope facts with its other results. Adding this kind MUST change no cataloger that spec 1689 moved.
- **FR-005**: Every fact MUST have a declared identifier and a declared rule for combining two values of it. The rule says what happens when two catalogers produce the same fact in one scan. In this feature no fact has two producing catalogers in production (the pants reader is not on the interface, and its part of the resolve summary is merged with pants_jvm's by `read_all` as today), so only synthetic catalogers exercise a rule across producers. The rules the archive merge uses today (keep the parent's; add counts) MUST be expressible, and each migrated fact's declaration MUST name the one the archive merge applies to it, so a later feature can move that merge onto the channel without deciding the rule again. The archive merge itself is unchanged here (FR-009).
- **FR-006**: A fact with no declared identifier MUST NOT reach the result. Two things ensure it: a test fails when a built-in fact's declaration is missing from the list of declared facts, so that cannot ship; and at scan time an output carrying an undeclared fact is discarded whole, with one warning naming the cataloger and the identifier, as a failed cataloger's is.
- **FR-007**: Each fact in the result MUST carry the identifier of the cataloger that produced it. Like spec 1689's stamp, this is not emitted.
- **FR-008**: A fact's value MUST be serialisable, so that #1485's per-cataloger document can hold it. Nothing is serialised by this feature.
- **FR-009**: In this feature the channel reaches the readers' result and no further. From there each migrated fact is copied into the named, typed field that carries it today, so the steps between the readers and the emitters, the archive merge and the three emitters are unchanged. Emitters reading facts from the channel (how a fact maps to a catalog row in each format) is a follow-up on #1834.

**The three readers**

- **FR-010**: haskell, pants_jvm and gradle MUST run through the interface, each at the registration position and output position it has today, and MUST be reachable only through it.
- **FR-011**: Each reader's fact MUST reach the emitted document with the value it has today, including after the steps that read or amend it.
- **FR-012**: A reader with a side output that is an input to other code (git_submodule's directories) MUST stay out of this slice and be listed as a follow-up; it is called as it is today.
- **FR-013**: The structure the walker pass returns MUST lose the fields that belonged to these three readers. The named fields from the readers' result onward stay (FR-009).

**gradle's options**

- **FR-014**: Every option the gradle reader takes from a variable the scan command sets MUST become a field of the context. No file of the gradle reader may name those variables; the code that reads them lives with the context.
- **FR-015**: What a hand-set variable does MUST NOT change. For the five `WAYBILL_GRADLE_*` variables that is nothing (the scan command overwrites them on every run); a test MUST show both that the flag has its effect and that the variable alone has none.

**Unchanged**

- **FR-016**: Emitted documents MUST be byte-identical for every scan, in all three formats.
- **FR-017**: No flag or environment variable may be added, removed or changed, and no log line emitted today may change in content or level.
- **FR-018**: The error policy of spec 1689 is unchanged: no built-in cataloger returns an error.
- **FR-019**: No new dependency may be added.

### Key Entities

- **Document fact**: one thing a cataloger states about the whole scan. Has a declared identifier, a value, the cataloger that produced it, and a combining rule.
- **Fact declaration**: the identifier of a fact, the shape of its value and its combining rule. The one place a new fact is registered.
- **Combining rule**: how two values of one fact become one, when two catalogers produce it or two scans are merged.
- **Side-output record**: FR-001's table. The source of truth for which outputs are document facts and which are inputs to other code.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every format golden regenerated with the new build is byte-identical (0 differing).
- **SC-002**: Every public-corpus golden regenerated in CI at the commit holding the code change is byte-identical (0 of 87 differing).
- **SC-003**: For each of the three readers, the document of its fixture equals the base commit's, in all three formats (3 of 3).
- **SC-004**: For each migrated fact, the merged-archive document equals the base commit's.
- **SC-005**: A synthetic cataloger returns a fact in a test and it reaches the result, with no production file edited other than the fact's declaration.
- **SC-006**: The three readers have no caller outside the interface (0 direct callers outside their own tests), and the reachability test lists 18 readers.
- **SC-007**: The gradle reader reads 0 of the variables the scan command sets from a flag.
- **SC-008**: The structure the walker pass returns has fewer fields than before, by the number these three readers owned. The named fields downstream of the readers' result are unchanged (FR-009).
- **SC-009**: Three scans of one tree give identical documents once serial number and timestamp are masked.

## Follow-ups

Not done here, by decision. Each is recorded on its issue.

| Follow-up | Where |
|---|---|
| A cataloger's declared inputs from other catalogers (the submodule directories for cmake; path claims for maven and the Go binary reader) | #1483 slice 2c |
| A cataloger error recorded in the document, and catalogers whose error stops the scan; cargo and npm | #1483 slice 2b |
| git_submodule (its directories are an input to cmake), cmake, pip, installed_lib | #1483 slice 2c |
| Emitters, the archive merge and the steps between read facts from the channel, not from named fields: how a fact maps to a catalog row in each format | #1834 |
| Document facts produced by passes that are not catalogers (graph completeness, compositions) | #1834 |
| The remaining environment-variable options (cargo, golang, cmake, helm, rpm, ipk) | #1833 |

## Testing

- **A synthetic cataloger** (`waybill-fixture-*`) returning a fact: it reaches the result stamped with its cataloger; two producers combine by the rule; an undeclared fact is rejected; a failed cataloger's facts are dropped.
- **Each combining rule**, with two values: parent-only keeps the first; counts add.
- **Per reader**, a fixture whose document carries its row: equal to the base commit's document in all three formats, with `assert_parity`. For haskell, one more: a root `cabal.project` whose `packages:` list leaves a package out, so the summary is amended after the reader and its member directories are read by project discovery (FR-011).
- **Merged scans**: an archive inside a tree, for each migrated fact: the merged document equals the base commit's (the archive merge is unchanged, and this shows it).
- **Malformed inputs** for the three readers: document and warnings equal the base commit's.
- **gradle options**: each by flag (the effect of the base commit) and by hand-set variable alone (no effect), observed through a logging wrapper script.
- **Reachability**: the existing test covers the three new readers and the gradle variables.
- **Mutations**: a combining rule swapped; a fact dropped between the cataloger and the result; each reader's fact not reaching the document; a gradle option not reaching the reader through the context.
- **Goldens**: format goldens locally; corpus goldens through the `public-corpus.yml` dispatch.

## Assumptions

- **A1. The readers and their side outputs are as the Context table says.** It was read from the code for this spec; FR-001 records it in full before any change. A reader FR-001 finds to need something this feature does not provide moves to a later slice.
- **A2. No document changes**, so no catalog row is added, removed or reshaped.
- **A3. The interface stays internal** (spec 1689, A5).
- **A4. gradle's test-only cache variable and the host's own variables** (`GRADLE_USER_HOME`, `HOME`, `PATH`) are not options the scan command sets, and stay as they are.
- **A5. One gate, one PR.**
