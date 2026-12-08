# Feature Specification: Cross-reader passes as declared hooks of the cataloger interface

**Feature Branch**: `1704-cataloger-pass-hooks`
**Created**: 2026-12-07
**Status**: Draft
**Input**: #1483 item 5. Builds on #1483 slices 1 to 3d (specs 1689 to 1701) and spec 1703 (#1484, operator selection).

## Context

Every part of a scan that **finds** components is now a cataloger behind one interface. What **edits** their results still runs by hand, in three function bodies:
- the central reader function: 35 takes of entries by identifier, 16 copies of facts into named fields, and three groups of cross-reader passes (`specs/1697-last-four-readers/measurements/read-all-steps.md`);
- the scan's outer function: 20 steps (`specs/1699-binary-tier-cataloger/measurements/scan-path-steps.md`);
- the scan command: 26 steps (`specs/1701-nix-tiers-catalogers/measurements/execute-steps.md`).

A **pass** is a step that edits components or entries several catalogers produced, for example the Go filters, the CMake merge, the scope propagation or `pants_go::enrich`.

**Today a pass's ordering is implied by where it is called.** Nothing says what it reads, what it writes, or what must run before it. So:
- adding a pass means finding the right line in a long function;
- moving a call can silently change a document;
- a pass that meets missing input does whatever its code happens to do, with no record of it.

Spec 1703 adds a new case: a cataloger the operator deselected leaves some passes without their input.

Spec 1701 found two **fixed points** that any ordering must respect, not reorder:
- the closure's join, after the Haskell pass;
- the resolved phase, after scope propagation and before the CI- and test-scope passes.

## User Scenarios & Testing *(mandatory)*

The users are the people who maintain and extend waybill: today its maintainers, and later the authors of out-of-tree catalogers (#453), who will need to know where their output is edited.

### User Story 1 - A pass says what it needs, and the scan orders it (Priority: P1)

A maintainer adds or changes a cross-reader pass. They declare its identifier, what it reads, what it writes and where it runs, and do not edit a central function to place it. The scan runs passes in an order derived from those declarations. A declaration that cannot be satisfied (a cycle, or a pass placed before something it reads) is refused when passes are registered, not discovered in a document.

**Why this priority**: this is the feature. Every later change to the scan's editing steps goes through it.

**Independent Test**: register a set of passes with declared reads and writes, including one that is placed before its input and one pair that forms a cycle. The valid passes run in an order that respects every declaration; each invalid one is refused with a message naming it.

**Acceptance Scenarios**:

1. **Given** passes with declared reads, writes and positions, **When** the scan runs, **Then** each runs after everything it reads and before every fixed point it is declared before.
2. **Given** a pass declared to read what a later pass writes, **When** passes are registered, **Then** registration refuses it with a message naming both.
3. **Given** two passes that each require the other first, **When** passes are registered, **Then** registration refuses the cycle.

---

### User Story 2 - Documents do not change (Priority: P1)

An operator scanning any tree gets the same documents, warnings and exit status before and after the passes move.

**Why this priority**: a refactor that changes output is a regression; the existing order encodes decisions specs 1269, 1616, 1695 and others depended on.

**Independent Test**: the format goldens, the corpus goldens and every existing suite are byte-identical, and baselines saved at the base commit for trees each pass affects compare equal.

**Acceptance Scenarios**:

1. **Given** any committed golden or corpus target, **When** it is scanned after the change, **Then** every document, warning set and exit status is byte-identical.
2. **Given** a tree that exercises each moved pass, **When** it is scanned, **Then** its documents equal the baseline saved before the move.

---

### User Story 3 - A pass that cannot do its work is recorded (Priority: P2)

When a pass's input cataloger was deselected (spec 1703), the pass runs on what it has and adds no record of its own: the deselection is already recorded. When a pass fails, the document records it the way a failed cataloger is recorded, and the pass is never silently skipped.

**Why this priority**: a silent skip produces a document that looks complete and isn't (Principle X). A deselection must not be reported twice or as a failure.

**Independent Test**: deselect each pass's input cataloger, and compare with the same deselected scan saved at the base commit. Comparing with a tree whose files were removed would not work: the file tier reports a deselected reader's manifests as files (spec 1703, P1). Force a pass to fail in a test build, and check the record and the completeness verdict.

**Acceptance Scenarios**:

1. **Given** a pass whose input cataloger was deselected, **When** the scan runs, **Then** the pass runs, the document holds no record beyond the deselection's own, and the documents are byte-identical to the same deselected scan before the pass moved.
2. **Given** a pass that fails, **When** the scan runs, **Then** the failure is recorded in the document, and the completeness verdict reflects it as a failure does.

---

### User Story 4 - The fixed points have names (Priority: P3)

A maintainer can see, and a pass can declare, the scan's fixed points by name: the closure's join, and the resolved phase. They are no longer positions in a function body.

**Independent Test** (this part): each fixed point is named once, belongs to one place, and the order check puts a synthetic pass on the side it declares. The end-to-end check, that a pass declared before the resolved phase runs before the file tier, belongs to part 3, when the scan command's passes move.

**Acceptance Scenarios**:

1. **Given** the fixed points named in the interface, **When** a pass is declared relative to one, **Then** the order puts it on that side, and a fixed point of another place is refused.

### Edge Cases

- **A pass that reads nothing another pass writes** keeps its current relative order with its neighbours. Declarations constrain order; ties are broken by the existing order, so no document changes.
- **A pass that both reads and writes the same set** (most of them edit the component list in place) is ordered by explicit "after" declarations, not inferred from that set.
- **A pass inside an archive member's scan** runs as it does today, for that member's tree.
- **A pass that calls an external program** (the `--nix-eval` evaluation inside the Haskell pass, spec 1701) moves with its pass and keeps its degradation records (C180, C173). It is not also recorded as a failed pass.
- **Copies of a fact into a named field and the takes of entries in order** are not passes. They stay where they are unless the measurement shows that moving them is needed for a pass.
- **The joins** (the binary tier's, the closure's) are not passes. They become fixed points a pass can name.

## Requirements *(mandatory)*

### Measured first

- **FR-001**: Before any change, re-derive the three step lists at the current `main` (spec 1703 added selection since they were written).
- **FR-002**: Before any change, classify every step as a **pass**, a **join**, a **copy**, entry order, or other, with the rule used.
- **FR-003**: Before any change, for every pass, record:
  - what it reads and what it writes;
  - which steps must run before it, predicted from the code;
  - whether that prediction holds, checked by moving the pass in a throwaway build and comparing documents on trees it affects.
- **FR-004**: Before any change, for every pass, record what it does today when the catalogers it reads produced nothing, and when one was deselected (spec 1703). Also record whether it can fail, and what happens then.

### Behaviour

- **FR-005**: A pass MUST declare:
  - an identifier;
  - what it reads: the facts and the component or entry sets;
  - what it writes;
  - where it runs, relative to catalogers, other passes and the named fixed points.

  It MUST have one run function.
- **FR-006**: Pass order MUST be derived from the declarations. Registration MUST refuse a cycle, and a pass ordered before something it reads, with a message naming the passes involved. A built-in set that would be refused MUST fail a unit test. A scan treats admission of the built-in set as an impossible failure (a panic with the message), because the test guarantees it cannot happen.
- **FR-007**: The closure's join and the resolved phase MUST be named fixed points that a pass can declare itself before or after.
- **FR-008**: Passes MUST move onto the interface in slices that each keep every document byte-identical. The first slice is every pass in the central reader function: the Go passes, the installed-database de-duplication and the CMake merge. `pants_go::enrich` runs in the scan's outer function, over resolved components, so it moves with that function in the second slice (FR-011).
- **FR-009**: A pass whose input cataloger was deselected MUST run on what it has and add no record. A pass that fails MUST be recorded, as a failed cataloger is in C255 or in a record of its own, as FR-004's measurement decides. It MUST NOT be skipped without a record.
- **FR-010**: No document, warning set or exit status may change: format goldens, corpus goldens and the existing suites stay byte-identical.
- **FR-011**: If FR-001 to FR-004 show more than one change's worth, the work MUST be split by place before any code, the central reader function first, and the spec MUST say what is left.
- **FR-012**: No new dependency is added.

## Success Criteria *(mandatory)*

- **SC-001**: Every pass the measurement finds in the central reader function is declared on the interface, and that function calls none of them by name. The other two places follow in parts 2 and 3.
- **SC-002**: A cycle and a misordered pass are each refused at registration in 100% of tested cases, with a message naming them.
- **SC-003**: Every committed golden and corpus document is byte-identical, and so are the baselines saved at the base commit for the trees each moved pass affects.
- **SC-004**: For each moved pass, the scan with its input cataloger deselected is byte-identical to the same scan at the base commit.
- **SC-005**: A pass forced to fail is recorded in all three formats, and the verdict reflects it.
- **SC-006**: Every mutation of the ordering, the refusal checks and the failure record is caught by a test.

## Assumptions

- **Copies and entry-order takes stay.** Spec 1690 kept the named fields on purpose. Emitters reading facts directly is #1834's remaining work, not this spec's.
- **Ties keep today's order.** Declarations add constraints only, so no reordering happens where none is declared.
- **Selection inside a pass is out of scope.** A pass is not selectable by operators; only catalogers are (spec 1703).

## Out of Scope

- Making passes selectable or loadable out of tree (#453).
- Changing what any pass does.
- #1484 part 2 (per-target defaults; `--no-binary-scan` as a selection).
- Moving the fact-to-field copies or the entry-order takes, unless FR-003 shows a pass needs it.
- In this part: the passes of the scan's outer function (part 2, starting with `pants_go::enrich` and its re-walk when `pants_go` is deselected) and of the scan command (part 3, around the closure's join and the resolved phase).
