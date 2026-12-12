# Feature Specification: Cataloger pass hooks, part 3b-2: the closure join

**Feature Branch**: `1721-closure-join-passes`
**Created**: 2026-12-12
**Status**: Draft
**Input**: #1483 item 5, part 3b-2. Builds on:
- spec 1720 (part 3b-1): the 24 passes before the join in `PreJoinState`, async passes, and fatal errors that carry a cause;
- spec 1719 (part 3a): the 24 passes after the join;
- spec 1718, clarification 1: a cataloger's output enters at one pass, which alone declares it;
- spec 1717: `Pass::inputs()` and the missing-input rule;
- spec 1701: the closure read as a cataloger; a degraded closure records C190 only.

## Context

After specs 1719 and 1720, one stretch of `cli/scan_cmd.rs::execute` still runs cross-reader steps by name: the Nix closure join, between the two pass lists (lines 4462–4759 at `7aa8cc3`). After this part nothing in a scan calls a cross-reader step by name, and #1483 item 5 is done.

**Measured at `7aa8cc3`:**

1. **The join.**
   - **Held-over values:** the ecosystem-identity record, the contents summary, and whether the package set was available (4477–4487).
   - **The degradation WARN.** When the closure was requested but not produced (`Some(Err(_))`), one WARN.
   - **The join proper,** when the closure resolved, in this order:
     - the closure's components emitted and merged into the scan's; the scan-target kind becomes `NixClosure` on a path scan;
     - the package set and the boot set, both cache-only;
     - Hackage identity reclassification;
     - the design/build twin merge, which also adjusts C174 in the nixpkgs-haskell summary;
     - the closure's ecosystem identity;
     - the closure contents and their edges;
     - backport identities, with the endpoint renames they need, and the backport census;
     - the closure's dependency edges.
   - **The root-heuristic warning** that was deferred to after a closure (4734): logs only, under `--nix-closure` and online.
   - **The boot-library set** part 3a's state starts from.
2. **Network.** Two steps are async, both awaiting `DepsDevSource::confirm`: the batched, spawned deps.dev fetch the enrichments use (spec 1720 R3). They use deps.dev only when its licence source is enabled and the scan is online. Identity reclassification asks Hackage on a thread of its own (blocking HTTP); it is off under `--offline` and `--no-hackage-lookup`, and `WAYBILL_HACKAGE_URL` redirects it.
3. **Nothing in the join can end the scan.** Its one `?` is inside an `Option` closure. It starts no subprocess, and installs no thread-local state.
4. **The closure read's status never leaves the scan.** `scan_path_with` resolves the read's result, but the status the dispatcher recorded for `nix_closure` is dropped (`scan_fs/mod.rs:1726–1733`). And a deselected scan-wide cataloger has no status at all: `finalize_unwalked` records its C255 `deselected` entry and drops it before `finalize_all`, which is where statuses are recorded (`catalog/dispatch.rs:470–479`, research R2). No pass can tell today whether the closure was produced, deselected or lost.
5. **The closure is read before the join too.** Three passes before the join read it as a starting resource (spec 1720): `closure-compilers`, `stack-compiler` (whose condition is the closure's outcome) and `nixpkgs-haskell`, through the compilers. None declares an input.

## Clarifications

### Session 2026-12-12

- Q: Which list holds the closure join's passes (FR-001)? → A: The pre-join list, which is already async. The join's passes go after `nixpkgs-haskell-edges` in `PreJoinState`, and `Point(ClosureJoin)` moves after them. `execute` runs two lists, deriving only the boot-library set between them. Spec 1720's `before: [ClosureJoin]` anchors on the Haskell passes become data flow; plan decides whether they stay.
- Q: Which pass declares `nix_closure` as its input (FR-002)? → A: `pass:closure-compilers`, the first reader. On a deselected closure, C255 records `{"cataloger":"pass:closure-compilers","input":"nix_closure","reason":"input-deselected"}`. The later readers (`stack-compiler` and the join's passes) read the closure as a starting resource, as today.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The closure join is declared, and #1483 item 5 is complete (Priority: P1)

A maintainer, and later a plugin author, reads the closure join as declared passes, with what each reads and writes and the fixed points around it. `execute` calls no cross-reader step by name.

**Why this priority**: it is the feature, and it completes item 5.

**Independent Test**: every committed baseline tree, the format goldens and the corpus targets are scanned at the base commit and on this branch. Documents are byte-identical apart from C255 entries predicted per file. The reachability search finds the base's join calls in its control, and none on this branch.

**Acceptance Scenarios**:

1. **Given** any scan, **When** it runs on this branch, **Then** its documents are byte-identical to the base commit's, apart from predicted C255 entries.
2. **Given** a `--nix-closure` scan against the stub `nix`, **When** it runs, **Then** the stub's call log is identical, in order, and the closure's components, identities, contents and edges are identical.
3. **Given** the five nix-closure corpus targets, **When** the corpus runs, **Then** their goldens are unchanged.

---

### User Story 2 - What happened to the closure is said where it is used (Priority: P1)

An operator who deselects the closure read with `--catalogers=-nix_closure` while asking for `--nix-closure` sees that the passes needing it ran without it, recorded as for any other cataloger input (spec 1717). An operator who did not ask for the closure, or whose closure degraded, sees what they see today.

**Why this priority**: it is the one place this part changes a document, and it is the reason the declaration exists.

**Independent Test**: a stub-`nix` scan with `--nix-closure --catalogers=-nix_closure` gains exactly the predicted C255 entry. A scan without `--nix-closure`, and one whose closure degrades, are byte-identical to the base.

**Acceptance Scenarios**:

1. **Given** `--nix-closure --catalogers=-nix_closure`, **When** the scan runs, **Then** C255 gains one entry, `{"cataloger":"pass:closure-compilers","input":"nix_closure","reason":"input-deselected"}`, and nothing else in the document changes.
2. **Given** no `--nix-closure`, **When** the scan runs, **Then** nothing is recorded: the read runs, has nothing to read, and its status is `Ran`.
3. **Given** `--nix-closure` and a closure that degrades, **When** the scan runs, **Then** only C190 records it, as today.

---

### User Story 3 - Network lookups behave as they do today (Priority: P2)

An operator scanning with `--nix-closure` online gets the same Hackage and deps.dev lookups, under the same switches, as today.

**Why this priority**: the join's three network steps move, and a change in what they ask is visible.

**Independent Test**: Hackage against a `WAYBILL_HACKAGE_URL` mock at the binary level; deps.dev confirmation in process against a mock (spec 1720 R6). Each asks exactly when the base conditions say.

**Acceptance Scenarios**:

1. **Given** a Hackage mock, **When** a closure scan runs online without `--no-hackage-lookup`, **Then** the requests are the base's; **Given** `--offline` or `--no-hackage-lookup`, **Then** none.
2. **Given** a deps.dev mock, **When** the ecosystem-identity and contents passes run with deps.dev enabled and online, **Then** each confirms what the base did; disabled or offline, neither asks.

---

### Edge Cases

- **No closure requested.** The read runs and returns nothing; the join does nothing, and nothing is recorded.
- **A degraded closure.** The degradation WARN runs as today; C190 only.
- **A closure whose root is a path scan's.** The scan-target kind changes to `NixClosure` exactly when it does today; the post-join root warning and part 3a's passes read the new kind.
- **Log lines.** INFO, WARN and DEBUG lines keep their text, payload, condition and target (`waybill::cli::scan_cmd` for moved lines); compared as sorted multisets.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The join's steps MUST run as declared passes, in their base order, appended to spec 1720's pre-join list (`PreJoinState`), after `nixpkgs-haskell-edges`, and admitted by spec 1704's `admit`. `Point(ClosureJoin)` moves after them, so it marks the join's end, where part 3a's list starts. The deferred root-heuristic warning becomes a log-only pass, the last before the point. `execute` runs the two lists with nothing by name between them; the boot-library set part 3a starts from is derived from values taken back.
- **FR-002**: `nix_closure` MUST be declared as an input at exactly one pass (spec 1718 clarification 1): `pass:closure-compilers`, the first reader, so the missing input is recorded before any pass uses the closure. The later readers (`stack-compiler`, the join's passes) read the closure as a starting resource and declare nothing. `PreJoinState::INPUTS` becomes `[nix_closure]`.
- **FR-003**: The closure read's dispatch status MUST reach that pass's state, so that `run_passes`' missing-input rule (spec 1717) applies.
  - Deselected: `input-deselected` is recorded.
  - Lost: `input-unavailable` is recorded.
  - Not requested (no `--nix-closure`): the read still runs and finds nothing to read, so its status is `Ran` and nothing is recorded (research R2). A status of `KeptOut` would record nothing too.
  - Produced, including a degraded closure: `Ran`, and nothing is recorded (C190 stays the only record of a degradation).
- **FR-004**: Every C255/C105 change MUST be predicted per file before the code changes. Expected: on scans with `--nix-closure` and `--catalogers=-nix_closure`, one C255 entry, `{"cataloger":"pass:closure-compilers","input":"nix_closure","reason":"input-deselected"}`, and no C105 change (as for spec 1717's `pants_go`).
- **FR-005**: The two async join steps MUST run as async passes (spec 1720's interface). The three network steps (Hackage reclassification, ecosystem identity, contents) MUST make the same requests under the same conditions, and each MUST declare its switches (spec 1720 FR-003a):
  - Hackage: `--offline` and `--no-hackage-lookup`;
  - deps.dev confirmation: `--offline`, `--no-deps-dev`, `--no-deps-dev-license` and `--enrich-sources`, as plan confirms from the code.
- **FR-006**: The values the join hands on, MUST be declared resources and taken back for part 3a's list. That covers the components and relationships, the scan-target kind, the closure's contents, ecosystem identity and package-set availability, the nixpkgs-haskell summary's C174 adjustment, and the boot-library set. Summaries of the final state are computed after the lists (spec 1718 clarification 2).
- **FR-007**: `execute` MUST call no join step by name. `tests/cataloger_reachability.rs` MUST check this, with the base commit's call lines as the control. Tests that expect the join's calls inline (specs 1701 and 1720) follow them; which ones is predicted.
- **FR-008**: Order MUST be established by reading the code, not by an adjacent-swap sweep (agreed 2026-12-11). Each real dependency is recorded as data flow, or as an anchor with its reason.
- **FR-009**: No join pass is `may_fail` and none can end the scan (Context item 3), unless the code shows otherwise at plan.
- **FR-010**: Every INFO, WARN and DEBUG line keeps its text, payload, condition and target. Under `--nix-closure`, the stub `nix`'s call log is identical, in order.
- **FR-011**: Baselines MUST be saved at the base commit, before any code change, for what committed suites do not pin byte for byte; the committed suites that pin each step are named at plan. Synthetic `waybill-fixture-*` trees only. Network steps run against mocks, never the live services.
- **FR-012**: Zero new Cargo dependencies.

### Key Entities

- **Closure-join state** (`PreJoinState`, extended): the component and relationship lists, the classified closure and its status, the scan-target kind, the nixpkgs-haskell summary, the closure compilers, the deps.dev source and the enrichment switches, the Hackage switches, and the values handed on to part 3a's list. Each is a declared resource.
- **The declaring pass**: `pass:closure-compilers`, the one pass whose `inputs()` names `nix_closure` (FR-002).
- **The closure read's status**: what the dispatcher decided for `nix_closure`, carried out of the scan (FR-003).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The reachability search finds every join call in `execute` at the base commit (its count recorded), and none on this branch.
- **SC-002**: Every committed baseline, the format goldens and the corpus goldens (the five nix-closure targets included) are byte-identical, apart from the C255 entries predicted per file.
- **SC-003**: Every `--nix-closure` baseline's stub `nix` call log is identical, in order.
- **SC-004**: The Hackage lookups at the binary level, and the deps.dev confirmations in process, are made exactly under the base conditions; under `--offline`, none.
- **SC-005**: Each moved pass made a no-op, one at a time, fails at least one test in a targeted subset. Any survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test.
- **SC-006**: Scan time on a stub `--nix-closure` scan, and on the ROCm SDK (where the join does nothing), is within noise of the base: 3 rounds, alternating order, and a second set with the order reversed if the first differs.

## Assumptions

- The inventory is re-derived at plan time from `7aa8cc3`; this spec's line numbers are a starting point.
- The join's network steps stay as they are: the Hackage lookup synchronous (blocking, on its own thread), the two deps.dev confirmations async.
- The deferred root-heuristic warning keeps its condition (`--nix-closure` and online) and output.
- Out of scope:
  - the emitter side of #1834;
  - removing the redundant `source-files-union` run;
  - choosing passes by name (#1484 part 2);
  - merging the two command lists into one state (clarification 1 chose the pre-join list).
