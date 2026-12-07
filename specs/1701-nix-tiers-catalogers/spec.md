# Feature Specification: The Nix evaluation and closure tiers run through the cataloger interface

*Narrowed at plan to the closure read (FR-016; see Assumptions).*

**Feature Branch**: `1701-nix-tiers-catalogers`
**Created**: 2026-12-06
**Status**: Draft
**Input**: #1483 slice 3d. Related: #1484, #1864. Builds on specs 1034, 1035, 1283, 1689, 1692, 1693, 1699, 1700.

## Context

**Where the plugin work stands.** A cataloger is a part of a scan that finds things, behind one interface. Since spec 1700, every package reader, the binary tier and the file tier run through it, and the archive descent is part of the scan's one entry point.

**What is left.** The Nix tiers are called by hand from the scan command:
- the **evaluation**: `--nix-eval`, which evaluates a flake's package set to learn the versions a Nix build uses;
- the **closure**: `--nix-closure`, which reads the derivation closure of what the flake builds and reports its members.

Together they are about 1,050 lines of the scan command: steps 15 to 20 of `specs/1700-file-tier-archive-catalogers/measurements/execute-steps.md`.

**Why this is harder than earlier slices.** In that span, finding components is interleaved with passes over what the scan already holds:
- **Finding**: `closure::admission`, `preflight`, `resolve`, `attach_licenses`, `closure::emit::components` and `closure::graph::relationships`, plus the `--nix-eval` evaluation.
- **Passes**:
  - `nhp::enrich` (Haskell versions from nixpkgs) and the overlay pins;
  - `closure_identity::reclassify` and `twin_merge`;
  - `stack_compiler` and the CPE passes;
  - the propagation of non-runtime scope and `closure_role_scope`;
  - `boot_library_edges`, `bootstrap_boot_scope` and `closure::patches`.

The passes have an order that earlier specs measured and depend on (for example spec 1672's bootstrap edge merge, spec 1671's scope by compiler role).

**Read at `main`, `f61f95c1`, before writing this.** The points below are re-measured by FR-001 to FR-006; none of them is a result yet.

**The span's inputs:**
- `--nix-eval`, `--nix-eval-system` and `--nix-eval-timeout-secs`;
- `--nix-closure`, `--nix-closure-attr`, `--nix-closure-timeout-secs` and `--nix-closure-require-root-contents`;
- `--nix-allow-ifd` and `--offline`;
- the host's `nix`, and the per-revision nixpkgs cache.

**How a tier that cannot run says so.** Three document rows name the reason:
- C173 `waybill:nixpkgs-haskell-degraded`;
- C180 `waybill:nix-eval-degraded`;
- C190 `waybill:nix-closure-degraded`.

A lost reader says so in C255 `waybill:cataloger-failures`. How the two kinds of record relate is not settled.

**The rows the span writes** include C169, C201, C203, C217, C219, C247 and C249, and the closure summary rows (C184, C204, C210, C211, C213, C214, C216 and others).

**Tests.** The closure tests run a stub `nix` (`tests/common/nix_stub.rs`), so no real Nix is needed in CI. The corpus has closure targets (`nix-closure-*`) whose goldens are Linux-only.

**The standing assumption**, stated by the maintainer for the plugin work: documents change only where a defect is fixed deliberately, and each change is predicted before the code.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A Nix scan gives the document it gave before (Priority: P1)

Someone scans a Nix flake with or without `--nix-eval` and `--nix-closure`. Every document, warning and exit status is what it was before this change.

**Why this priority**: the closure tier produces most of a Nix project's components and its whole dependency graph. If this does not hold, nothing else in the spec matters.

**Independent Test**: scan each baseline tree at the base commit and on the branch, and compare the three formats, the warning set and the exit status byte for byte.

**Acceptance Scenarios**:

1. **Given** a flake scanned through the stub `nix`, **When** it is scanned with neither flag, `--nix-eval` alone, `--nix-closure` alone, and both, **Then** the documents are byte-identical to the base commit's.
2. **Given** the same flake, **When** it is scanned with import-from-derivation allowed and refused, **Then** the documents, including C217, are byte-identical.
3. **Given** each degradation the measurement finds (no `nix`, a timeout, IFD refused, an evaluation error, a tree with no flake, `--offline`), **When** it is reached, **Then** the documents, including C173, C180 and C190, are byte-identical, unless FR-012 records it and predicts the change.
4. **Given** the corpus closure targets, **When** their goldens are regenerated on the branch, **Then** every one is unchanged.

---

### User Story 2 - The finding steps and the passes are separated (Priority: P2)

A maintainer reads the Nix part of a scan. The steps that find components sit behind the interface. The passes over what the scan holds stay in one list, in their measured order, so that #1483's later items (passes as hooks) can start from it.

**Why this priority**: this is what the slice is for. Without the separation, moving the finders only moves the same tangle.

**Independent Test**: a committed classification of every step in the span (finding or pass, what it reads, what it writes), checked call by call against the code.

**Acceptance Scenarios**:

1. **Given** the branch, **When** the scan command is searched, **Then** it calls no step the classification marks as finding (joins and passes excepted).
2. **Given** the classification, **When** each pass is compared with the base commit, **Then** its position relative to every other pass is unchanged.

---

### User Story 3 - A Nix tier that cannot run is in the document once (Priority: P3)

Someone scans a flake on a host where the closure or the evaluation cannot run. The document says so, in one place or in two places that agree, never contradicting itself.

**Why this priority**: today the degradation rows say why a tier recorded nothing, and C255 says which cataloger was lost. Once the tiers are catalogers, one loss could be recorded twice, or in two ways that disagree.

**Independent Test**: for each degradation reason, a stub-`nix` tree that reaches it, and a check of what C255 and the degradation row each say.

**Acceptance Scenarios**:

1. **Given** each degradation reason, **When** the tree is scanned, **Then** the measured rule (FR-011) decides which rows record it, and the rows agree.
2. **Given** a degradation that is the operator's choice (`--offline`, IFD refused by default), **When** the tree is scanned, **Then** it is not recorded as a cataloger failure.

---

### User Story 4 - The next slice starts from a list (Priority: P3)

A maintainer starts #1483's remaining items. They start from a committed list of what the scan command still does between the scan returning and the documents being written, updated for this slice.

**Independent Test**: the list exists and is checked against the code.

**Acceptance Scenarios**:

1. **Given** the branch, **When** the list is read, **Then** every step in that stretch is named in order with a class, and every named call exists.

### Edge Cases

- **Neither flag.** Neither tier runs and nothing is recorded, as today.
- **`--nix-eval` without `--nix-closure`, and the reverse.** Each is a baseline.
- **Closure-only rows on a non-closure scan.** Rows that today appear only on a closure scan must not appear on any other.
- **The root.** A closure scan can name the evaluated package as the document's root (spec 1377). That is a "told subject" root, never withdrawn (spec 1695). The measurement records whether moving the tier changes where that decision is made, and it must not change.
- **The bootstrap compiler.** Its components come from the closure, and the scope passes classify them by compiler role (specs 1671, 1672, 1674, 1679). The passes keep their order.
- **Logs.** The order of log lines from different parts of the scan may change. The set of warnings does not.
- **Partial losses.** A single closure member that cannot be read is partial (#1864). It is listed by FR-003 and not changed.
- **No Nix in the tree.** A scan of a tree with no Nix files runs neither tier and is byte-identical.

## Requirements *(mandatory)*

### Measured first

- **FR-001**: Before any code, list every input of each tier and where each value comes from: flags, `--offline`, the host's `nix`, the per-revision cache, environment variables, and components or facts from earlier steps. Also list every output and every document row it feeds.
- **FR-002**: Before any code, list every step in the span, in order. For each step, give what it reads from the steps before it, what it writes, and its class:
  - **finding**: it finds components or relationships without reading what the scan already holds;
  - **join**: it turns found data into components or edges inside the held set, or finds something by reading the held set (spec 1699's class);
  - **pass**: it works over what the scan holds.

  A step that is partly one and partly another is listed with both parts.
- **FR-003**: Before any code, list every path on which either tier is skipped or its output dropped, in whole or in part. Cover at least: no `nix`, a timeout, IFD refused, a non-flake tree, an evaluation error, `--offline`, and a closure without the root's contents under `--nix-closure-require-root-contents`. For each, give a stub-`nix` tree that reaches it, and what the document and log say today, predicted before checking.
- **FR-004**: Before any code, decide from FR-002 which finding steps become catalogers and in which phase:
  - tree;
  - resolved (spec 1700);
  - a new phase between the tree phase and the scan command's passes, if neither fits.

  Record the reason. No pass may move relative to another pass. If the finding steps cannot be separated from the passes without moving one, the spec is split (FR-016).
- **FR-005**: Before any code, state how the degradation rows (C173, C180, C190) and C255 relate today, for each degradation reason. Then propose one rule that records each loss once, or in rows that agree.
- **FR-006**: Before any code, save baselines at the base commit for every tree of User Story 1 and User Story 3, through the stub `nix`, in three formats, with the warning set and the exit status. Measure scan time on the corpus closure target that the stub can reproduce, at least three runs each, giving minimum, median and maximum. Fixture names are `waybill-fixture-*`.

### Behaviour

- **FR-007**: The scan command MUST NOT call a step FR-002 classifies as **finding**. Each such step is reached through the cataloger interface, in the phase FR-004 decides. Joins and passes stay where they are (FR-008).
- **FR-008**: Every pass keeps its position relative to every other pass. Every pass reads the same values it reads today, and these values reach it through a declared channel: a fact, the resolved set, or a context field.
- **FR-009**: Every input of a cataloger MUST reach it through a declared channel. The Nix flags are read where the context is built, and no environment variable is read for them elsewhere.
- **FR-010**: With nothing lost, every document, warning set and exit status MUST be what it was. This covers FR-006's baselines, the format goldens, the closure test suites' expectations and the corpus goldens.
- **FR-011**: A loss MUST be recorded once, or in rows that agree, by the rule FR-005 proposes:
  - A loss the measurement finds that C255 should carry uses an existing reason where one fits.
  - A degradation that is the operator's choice is not a cataloger failure.
  - Each changed document is predicted in writing before the code.
  - If the rule changes no document, the measurement says so.
- **FR-012**: A test MUST fail if a finding step is called directly from the scan command again. Its control is built from the base commit's calls.
- **FR-013**: Scan time on the timing tree MUST be within the run-to-run spread FR-006 measured, judged within one alternating run if the host's conditions change.
- **FR-014**: What the scan command still does between the scan returning and the documents being written MUST be listed and committed, replacing spec 1700's list.
- **FR-015**: What either tier finds MUST NOT change. No component, relationship, identity or scope is added or removed, except by a change predicted under FR-011.
- **FR-016**: If FR-004 finds that the span cannot move in one PR without changing a document, the spec MUST be narrowed before any code to the part that can (the closure first or the evaluation first), and say what is left and why.
- **FR-017**: No new dependency is added.

## Success Criteria *(mandatory)*

- **SC-001**: Every baseline is byte-identical in three formats, warnings and exit status. The only exceptions are changes predicted in writing first under FR-011.
- **SC-002**: The format goldens and every corpus golden (the closure targets included) are byte-identical after regeneration.
- **SC-003**: The scan command makes zero direct calls to the steps FR-002 classifies as finding, and the test of FR-012 finds the base commit's calls in its control. Joins and passes are not counted.
- **SC-004**: The committed classification names every step of the span, and on the branch every pass is in the same order as at the base commit.
- **SC-005**: For each degradation reason, the document records the loss in exactly the rows the rule names, and those rows agree. A conflict with another part of the document, such as the completeness verdict or the compositions, is found and filed (FR-011). It does not count against this criterion.
- **SC-006**: Three scans of each tree give identical output, and the three formats hold the same packages.
- **SC-007**: Every mutation is caught by a test: each finder's output, each input channel, each pass's input, each recorded loss.
- **SC-008**: There are zero prediction mismatches, or each is explained and the prediction corrected before the gate.
- **SC-009**: The list of FR-014 is committed.
- **SC-010**: Scan time is within the measured spread.

## Assumptions

- "The evaluation" is everything the scan command reaches for `--nix-eval`, including the package-set read the nixpkgs Haskell pass uses. "The closure" is everything it reaches for `--nix-closure`, from admission to the closure's relationships.
- The stub `nix` reproduces every degradation the measurement needs. A path it cannot reproduce is listed with the reason, and covered by a unit test where one can reach it.
- This is one gate and one PR, unless FR-016 narrows it.
- The corpus closure goldens are Linux-only; they are regenerated through the corpus workflow, not locally.
- **Narrowed at plan (FR-016), from reading the span** (research R1 to R5):
  - **The `--nix-eval` evaluation is a pass, not a finder.** It sends the names of the Haskell components in hand to `nix` and replaces their versions. It does not move; its baselines still guard this slice.
  - **Of the closure, only the read moves** (admission, preflight, the `nix` subprocess, licences), as a tree-phase cataloger. Everything that turns the closure into components edits the held set at a fixed point after the Haskell passes. That is emission and merge, identity, twin merge, store contents and the graph, and it stays in the scan command as the closure's join, as spec 1699 kept the binary tier's joins.
  - **The span's finder becomes the closure read; the passes and joins stay.** User Story 2 still holds, with the classification committed.

## Out of Scope

- #1483's later items (shared-type cleanup, the passes as hooks, the registry) and #1484 (operator selection of catalogers).
- #1864 (partial losses), #1879 (an unreadable scan root).
- Any change to what the Nix tiers find, to their flags, to IFD policy, or to the closure's identity and scope rules.
