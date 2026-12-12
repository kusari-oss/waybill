# Feature Specification: Cataloger pass hooks, part 3b-1: the scan command's passes before the closure join

**Feature Branch**: `1720-pre-join-pass-hooks`
**Created**: 2026-12-12
**Status**: Draft
**Input**: #1483 item 5, part 3b. Builds on spec 1719 (part 3a: the scan command's passes after the closure join at `Place::Command`, and `PassErrorKind::{Recoverable, Fatal}`), spec 1718 (clarification 1: a cataloger's output enters at one pass, which alone declares it; `CatalogerStatus::KeptOut`), spec 1717 (`Pass::inputs()`), spec 1704 (the `Pass` interface) and spec 1701 (the closure read as a cataloger; closure degradations are C190 only). The closure join itself is spec 1721 (part 3b-2).

## Context

Part 3a left one stretch of `cli/scan_cmd.rs::execute` that still calls cross-reader steps by name: from `scan_fs::scan` returning (line 4127 at `9620aa56`) to the construction of `CommandState` (5481). This part moves the steps before the closure join. Spec 1721 moves the join; after both, nothing in a scan calls a cross-reader step by name, and #1483 item 5 is done.

**Measured at `9620aa56`:**

1. **Two groups.** Before the closure join, 4202–4950; the closure join itself, 5224–5452.
   - **Before the join:**
     - `root_selector::mark_uncontained`;
     - `warn_if_root_heuristic_outranked` (logs);
     - deps.dev licence enrichment (initial);
     - ClearlyDefined enrichment;
     - deps.dev graph enrichment;
     - `deduplicate` and `canonicalize_source_files_by_purl`;
     - deps.dev licence enrichment again (post-graph, only when the graph added components);
     - `reconcile_design_source_tiers`;
     - the first `--tier` filter;
     - `--pkg-alias` and `--bind-to-source`;
     - identifiers and user metadata;
     - `--supplement-cdx`'s merge;
     - the root-anchor install;
     - the layer-digest and workspace-member tags;
     - `--project-discovery`'s scope filter;
     - `--conclude-licenses`;
     - `ClosureCompilers::from_closure`;
     - `stack_compiler::apply`;
     - the nixpkgs-haskell pass (`nhp::enrich`).
   - **The join (spec 1721; stays inline here):** the closure's components emitted and merged; Hackage identity reclassification; the design/build twin merge; the closure's ecosystem identity and contents passes; backport identities; the closure's dependency edges.
2. **Six `await` sites, all network-bound,** four before the join (this spec) and two in it (spec 1721):
   - deps.dev licences, initial (4307) and post-graph (4431);
   - ClearlyDefined (4329);
   - the deps.dev graph (4361);
   - the closure's ecosystem identity (5373) and contents (5388), both through deps.dev.

   Each runs only when its source is enabled: deps.dev by default, ClearlyDefined opt-in (`--clearly-defined`). Under `--offline` none makes a request. deps.dev serves only what its disk cache holds (it counts the rest as `unqueried_offline`); ClearlyDefined and the graph enrichment return at once (corrected at T001, `measurements/awaits.md`). `Pass::run` is synchronous.
3. **The runtime.** `main` runs on `#[tokio::main]`. The nixpkgs-haskell pass is synchronous, but already blocks inside the async `execute`: blocking HTTP, and `nix` under `--nix-eval`. Milestone 055 rejected `block_in_place` plus `block_on` from a synchronous chain, because it needs a multi-threaded runtime context, which complicates testing (`golang/go_mod_graph.rs:76–80`).
4. **Eight sites, in five steps, can end the scan,** each with an operator-facing error:
   - `--pkg-alias` (4477);
   - `--bind-to-source` (4502);
   - the user metadata (4619, 4624, 4637);
   - `--supplement-cdx`'s load (4681) and merge (4688);
   - `--nix-eval-system` (4926).

   **Four of them carry a cause chain:** `--bind-to-source` and both `--supplement-cdx` steps (`with_context`), and `--metadata-file`, whose `anyhow!(e)` keeps the I/O error as its source. Each prints an error followed by a `Caused by:` section (corrected at T001, from three; `measurements/steps.md`). A fatal `PassError` (spec 1719) carries a message only, so it cannot reproduce that section.
5. **Three steps install thread-local state the emitters read,** held by guards until emission ends:
   - the `--exclude-path` annotation (milestone 113), installed right after the scan from the operator's exclusion set;
   - the supplement's provenance and services (`ACTIVE_PROVENANCE`, `ACTIVE_SERVICES`);
   - the reader root anchors (`READER_ROOT_ANCHORS`).

   None edits a list. The first reads only configuration; it stays in `execute`, before the lists (plan, research R7).
6. **The closure read before the join.** Three steps before the join read the closure read's result: `ClosureCompilers::from_closure`, the Stack compiler pass (which runs only when the closure did not succeed), and the nixpkgs-haskell pass. As spec 1719's passes did, they read it as a starting resource and declare no cataloger input. Which pass declares `nix_closure` is spec 1721's, together with the C255 entry it would record. That entry appears only on a deselection: without `--nix-closure` the read is kept out by a flag and nothing is recorded (spec 1718), and a degraded closure records C190 only (spec 1701).

## Clarifications

### Session 2026-12-12

- Q: How do the six network-bound steps run (FR-003)? → A: As async passes, at the command place only: a pass there may be async, and the list runs through an async variant of `run_passes`. The three synchronous places are untouched. Every network pass stays switchable as today; ClearlyDefined, which is slow, stays off unless `--clearly-defined` or `--enrich-sources` turns it on (#930).
- Q: Are passes selectable by name in this spec? → A: No. Existing flags only; each network pass declares the flags that enable it (FR-003a). Choosing passes by name is left to #1484 part 2.
- Q: Are the steps that read operator input passes, or configuration outside the lists (FR-004)? → A: Passes, at their current positions, so each fails at the same point as today. A fatal pass error can carry the original error with its `Caused by:` chain. The supplement's thread-local guard is returned through the state and held until emission ends. Failing earlier, before the network requests, is a separate change.
- Q: One spec or two? → A: Two. This spec (1720) moves the steps before the closure join and adds the async variant and the fatal outcome with a cause; the join's steps stay inline. Spec 1721 moves the join and declares `nix_closure`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The scan command's steps before the closure join are declared, not called (Priority: P1)

A maintainer, and later a plugin author, reads every cross-reader step before the closure join as a declared pass, with what it reads and writes and the fixed points around it. `execute` calls none of them by name; only the closure join remains, for spec 1721.

**Why this priority**: it is the feature, and it leaves item 5 one spec from done.

**Independent Test**: every committed baseline tree, the format goldens and the corpus targets are scanned at the base commit and on this branch. Every document is byte-identical. The reachability search finds the base's calls in its control, and none on this branch.

**Acceptance Scenarios**:

1. **Given** any scan, **When** it runs on this branch, **Then** its documents are byte-identical to the base commit's.
2. **Given** a `--nix-closure` scan against the stub `nix`, **When** it runs, **Then** the stub's call log is identical, in order.
3. **Given** `--supplement-cdx`, `--bind-to-source`, `--project-discovery`, `--conclude-licenses`, `--tier` or `--nix-eval`, **When** the scan runs, **Then** its documents are byte-identical too.

---

### User Story 2 - Network enrichment and operator input behave as they do today (Priority: P1)

An operator who enriches from deps.dev or ClearlyDefined, or who hands waybill a supplement, a source SBOM, aliases or metadata, gets the same documents, makes the same network requests in the same order, and sees the same errors as today. That includes every `Caused by:` line.

**Why this priority**: these are the steps most exposed to the outside: network services and operator files. A change in what they request or how they fail is visible.

**Independent Test**: the network passes run in process against mock servers, and each asks exactly when the base conditions say (SC-004; the binary cannot be pointed at a mock, research R6). Offline and disabled scans are byte-identical at the binary level, as are the documents and the error output. For each scan-ending case, the base and branch release binaries print the same stderr (cause chain included), exit with the same status and write nothing.

**Acceptance Scenarios**:

1. **Given** deps.dev and ClearlyDefined mock servers, **When** the network passes run, **Then** each makes requests exactly when the base code did (source enabled; for the post-graph pass, only when the graph pass added components), and the requests are those its base lines make for the same components.
2. **Given** `--offline`, **When** the scan runs, **Then** no request is made, and what deps.dev's disk cache serves is the same as today. **Given** an enrichment's opt-out flag (or ClearlyDefined not opted in), **When** the scan runs, **Then** that step makes no request, as today.
3. **Given** an unreadable or invalid `--supplement-cdx` file, or `--bind-to-source` SBOM, **When** the scan runs, **Then** it prints the base commit's error with its `Caused by:` section, exits with the same status and writes no document.

---

### Edge Cases

- **The closure join.** Its steps stay inline in `execute`, unchanged, between the pre-join list and part 3a's list.
- **`--nix-closure` with `--catalogers=-nix_closure`.** Documents identical to the base commit's: no pass in this spec declares the closure as an input.
- **A degraded closure.** Records C190 only, as today.
- **`--offline`.** No network request is made. deps.dev still serves from its disk cache; ClearlyDefined and the graph enrichment return at once. Nothing is recorded as failed.
- **A step that installs thread-local state.** The emitters must still find it on the thread that emits, for as long as emission runs.
- **Log lines.** INFO, WARN and DEBUG lines keep their text, payloads and conditions; compared as sorted multisets (spec 1718's method).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The steps before the closure join that edit the component or relationship lists, or write a value a later step reads, MUST run as declared passes, in their base order, from lists admitted by spec 1704's `admit`. They run in `PreJoinState` at `Place::Command`, in a list ending at `FixedPoint::ClosureJoin` (plan, research R4). Part 3a's list stays where it is, starting at that point.
- **FR-002**: The closure join's steps MUST stay inline in `execute`, unchanged, between the pre-join list and part 3a's list; spec 1721 moves them. No pass in this spec declares `nix_closure` as an input: the pre-join passes that read the closure read take it as a starting resource, as spec 1719's did. No C255/C105 change is predicted; any found is investigated before the work goes on.
- **FR-003**: The four network-bound steps before the join MUST run as async passes at the command place, through an async variant of `run_passes`, with no new crates. The synchronous places (`Entries`, `JoinedEntries`, `Components`) and their passes are unchanged. Each step MUST make the same requests under the same conditions, compared as a set within the step (its requests are concurrent, so they have no order), and the steps MUST run in the same order. Each MUST make none under `--offline` (serving from its caches as today); and MUST make none when its source is not enabled. Before the interface changes, what each step awaits is measured and recorded, so the async variant is shown to be needed. The variant MUST also be able to run spec 1721's two network steps.
- **FR-003a**: Every network pass MUST stay switchable by the operator exactly as today: `--offline`, `--clearly-defined` / `--no-clearly-defined` (ClearlyDefined off by default since #930), `--no-deps-dev`, `--no-deps-dev-license`, `--no-deps-dev-graph` and `--enrich-sources`. Each pass declares the switches that change what it does, and, for each, whether it **skips** the pass or only **stops its requests**. `--offline` stops requests: deps.dev still serves what its disk cache holds, and ClearlyDefined and the graph pass return at once. Every other listed switch skips the pass. A skipped pass makes no request and records nothing in C255; its existing "skipped" INFO line is unchanged.
- **FR-004**: The steps that read operator input MUST become passes at their current positions, including those that only load or validate: `--pkg-alias`, `--bind-to-source` (load and attach), identifiers and user metadata, `--supplement-cdx` (load, merge and install), and `--conclude-licenses`. Their effect on the documents is unchanged. They are not moved earlier: a bad input still fails after the enrichment requests, as today.
- **FR-005**: Every place that can end the scan (Context item 4) MUST end it as today: the same stderr, **including any `Caused by:` section**, where stderr is compared in two parts. The lines that are not log lines (the error, its chain, and any `warning:` lines) are compared exactly. Log lines carry timestamps, so they are compared as a sorted multiset without them (FR-011). It must also end with the same exit status, no document written, and at the same point relative to every observable effect, network requests included. A step that becomes a pass and can end the scan MUST do so through a fatal pass outcome that carries the original error, so `execute` returns it with its full rendered form, cause chain included. Spec 1719's message-only `PassError` is extended for this, and its existing fatal passes render as before.
- **FR-006**: State the emitters read from thread-local storage (Context item 5) MUST be installed on the thread that emits, and held until emission ends, as today. A pass that installs it writes its guard into the state, and `execute` takes the guard out after the list and holds it until emission ends. A step that installs such state is not moved to a different thread. The scan runs in `main`'s own future (only the `--timeout` watchdog is spawned), so its awaits resume on the thread that installed the state; async passes MUST be awaited in that future, never spawned.
- **FR-007**: The values the passes hand to each other MUST be declared resources, written by one pass and read by later ones. Summaries of the final state are computed after the lists (spec 1718 clarification 2).
- **FR-008**: `execute` MUST call no moved pass by name. `tests/cataloger_reachability.rs` MUST check this, with the base commit's call lines copied in as the control.
- **FR-009**: Order MUST be established by reading the code, not by an adjacent-swap sweep (agreed 2026-12-11). Each real dependency is recorded as data flow, or as an anchor with its reason.
- **FR-010**: Whether any step other than FR-005's can fail and continue MUST be determined from the code, and declared `may_fail` only if it can.
- **FR-011**: Every INFO, WARN and DEBUG line keeps its text, payload and condition. Under `--nix-closure`, the stub `nix`'s call log is identical, in order.
- **FR-012**: Baselines MUST be saved at the base commit, before any code changes, for what committed suites do not pin byte for byte. That includes the scan-ending cases with cause chains, and a closure scan with `--catalogers=-nix_closure`. The committed suites that already pin each step are named at plan. Synthetic `waybill-fixture-*` trees only; network steps run against local mock servers in process (research R6), never the live services.
- **FR-013**: Zero new Cargo dependencies.

### Key Entities

- **Pre-join state**: the component and relationship lists, the enrichment clients and their configuration, the operator inputs the passes read, the closure read's result, and the values handed between passes. Each is a declared resource.
- **Network-bound step**: an async pass at the command place that awaits an external service (deps.dev or ClearlyDefined). It declares the switches that enable it and makes no request offline (FR-003, FR-003a).
- **Operator-input step**: a step that reads a file or flag the operator supplied and may refuse it (FR-004, FR-005).
- **Thread-local installer**: a step that sets state the emitters read, held by a guard until emission ends (FR-006).
- **Fatal pass outcome with cause**: a fatal pass error that renders as the original error did, cause chain included (FR-005).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The reachability search finds every moved call in `execute` at the base commit (its count recorded) and 0 on this branch.
- **SC-002**: Every committed baseline, the format goldens and the corpus goldens are byte-identical.
- **SC-003**: For each scan-ending case, the base and branch release binaries print identical non-log stderr, cause chains included, and the same log lines as a sorted multiset (FR-005), exit with the same status, and write no document. Each has a control case that writes its documents.
- **SC-004**: For each network pass, a mock-server test shows its requests: made exactly under the base conditions, compared as a set within the pass (its requests are concurrent, so they have no order), and the passes in base order. Under `--offline`, none are made. The binary cannot be pointed at a deps.dev or ClearlyDefined mock, and this spec adds no option to do so, so this is checked in process; at the binary level, offline and disabled scans are byte-identical (research R6).
- **SC-005**: The stub `nix` call log of every `--nix-closure` baseline is identical, in order.
- **SC-006**: Making each moved pass a no-op, one at a time, fails at least one test in a targeted subset of suites. Any survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test.
- **SC-007**: Scan time on the ROCm SDK, and on one `--nix-closure` stub scan, is within noise of the base commit: 3 rounds, alternating order.

## Assumptions

- The inventory is re-derived at plan time from `9620aa56`; this spec's line numbers are a starting point.
- `warn_if_root_heuristic_outranked` only logs. It stays where it is, or moves with the closure join, as decided at plan. Its output is unchanged.
- The closure join is spec 1721 (part 3b-2): it moves the join's steps, decides which pass declares `nix_closure`, and predicts the deselection entry per file.
- Out of scope: removing the redundant `source-files-union` run; the emitter side of #1834; and choosing passes by name (`--catalogers` terms or a new option), which is #1484 part 2's. No new operator option is added here.
