# Feature Specification: Cataloger pass hooks, part 3a: the scan command's passes after the closure join

**Feature Branch**: `1719-command-pass-hooks`
**Created**: 2026-12-12
**Status**: Draft
**Input**: #1483 item 5, part 3a. Builds on spec 1704 (the `Pass` interface, `Place::Command`, `FixedPoint::{ClosureJoin, ResolvedPhase}`), spec 1717 (component passes, `Pass::inputs()`, one input rule), spec 1718 (entries passes; clarification 1: a cataloger's output enters at one pass; clarification 2: summaries are computed after the list), spec 1700 (the resolved phase) and spec 1701 (the closure read as a cataloger).

## Context

Parts 1, 2a and 2b moved `read_all`'s passes and `scan_fs::scan_path_with`'s two stages onto declared passes. What is still called by name is in `cli/scan_cmd.rs::execute`, between `scan_fs::scan` returning and `ScanArtifacts` being built. That stretch has three groups: the passes before the closure join, the closure join, and the passes after it. Part 3a is the third group. Part 3b, a separate spec, takes the first two, where async network enrichment and the `nix` evaluation are the open questions.

**Measured at `d94b93ab`** (main after #1968):

1. **Where the group is.** `scan_cmd.rs` lines 5456–6219, from the end of the closure match to `classify_orphans_pre_emit`. In order:
   - `warn_if_root_heuristic_outranked` (logs only, under `--nix-closure` and not offline);
   - **`closure_root_contents_verdict`**: ends the scan with an error under `--nix-closure-require-root-contents` (`anyhow::bail!`), before any document exists;
   - `fill_missing_cpes`; `apply_cpe_map` (`--cpe-map`); **`apply_root_cpes`**, which ends the scan with one of two `--root-cpe` errors and returns the subject's CPEs for a synthetic subject; `record_closure_cpe_sources`;
   - the scope block: `select_root` and `component_root_seeds` (derived); the boot-library set (derived from the nixpkgs-haskell and Stack passes); `withdraw_compiler_supplied_scope`; `added_seeds`, `anchor_seeds` (derived) and their `owner_census` debug events; `propagate_non_runtime_scope_seeded`; the scope-exemption record (C202); `apply_lifecycle_scope_to_edges`; the closure's runtime evidence (derived); `assign_role_scope`; `withdraw_scope_runtime_evidence_contradicts`; `closure_resolved_tier::retier`; `boot_library_edges::apply` (closure only); `bootstrap_boot_scope::apply` (closure only); `type_artifact_absent_edges`; the closure scope-method record;
   - the closure summary (`patches::attribute`, `NixClosureSummary::build`), closure only;
   - **the nixpkgs security declarations**: run `nix` (300 s bound) and annotate components (`annotate_prose`), under `--nix-closure` unless `--no-nixpkgs-security`; degrade to a log line on error;
   - **the resolved phase** (`run_resolved`, the file tier): adds components and relationships and extends the failure list; a fatal cataloger error ends the scan (`?`);
   - `lost_reader_status` (the exit status `--fail-on-lost-reader` returns after every document is written);
   - `ci_scope::apply`, `test_scope::apply` (returns C226's coverage), `inherit_nested_scope`;
   - the collisions summary (from the divergence records);
   - `apply_tier_filter` (its second application, #1360) and `apply_exclude_scope_filter`;
   - the closure summary's emitted counts (C184), the source-provenance log line (m776);
   - the root override (configuration), then `classify_orphans_pre_emit`.
2. **Every step is synchronous.** The security declarations start a `nix` process; nothing awaits.
3. **The order is already argued in the code.** Comments state, with measurements where they exist, why: the propagation runs only once the component set is final; the role pass and the propagation write disjoint fields; `retier` precedes the second `--tier`; boot-library edges come after the scope passes and before orphan classification; the bootstrap scope comes before the absent-edge typing; the resolved phase comes after the propagation and before the CI and test scope; `--exclude-scope` comes after the propagation, the file tier and the test scope and before orphan classification; the two filters commute.
4. **What the group reads from catalogers.** The closure read's result (`nix_closure`, held since `scan_fs::scan` returned) feeds the runtime evidence, the boot-library edges, the bootstrap scope, the closure summary and the security declarations. The file tier (`file`) runs at the resolved phase. Everything else reads the component and relationship lists.
5. **Three steps end the scan rather than continue.** `Pass::may_fail` means "record `pass-failed` in C255, restore the pass's writes and continue" (spec 1704), which none of them does.
6. **`FixedPoint::ClosureJoin` and `FixedPoint::ResolvedPhase`** are named and mapped to `Place::Command` (`catalog/passes.rs:75`), but no list holds either.

## Clarifications

### Session 2026-12-12

- Q: The three steps that end the scan (the root-contents verdict, `apply_root_cpes`' two `--root-cpe` errors, a fatal resolved-phase error) cannot use `Pass::may_fail`, which records and continues. Do they get a fatal outcome in the pass interface, stay outside the list as checks at fixed points, or have their checks separated from their edits? → A: **A fatal outcome (A).** `PassError` gains a fatal kind, as `CatalogError` has (spec 1692). A fatal error stops `run_passes`, which returns it, and the scan ends with today's message and exit status. `may_fail` keeps meaning "record `pass-failed`, restore and continue". Every step stays in one list at its position.
- Q: Are the operator filters (the second `--tier` and `--exclude-scope`) passes, or do they stay called inline (the list ending before them, or split around them)? → A: **Passes (A).** They declare the operator's configuration as a resource they read and keep their position in the one list: after the propagation, the resolved phase and the test scope, before orphan classification.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The command's post-join passes are declared, not called (Priority: P1)

A maintainer, and later a plugin author, reads the scan command's work after the closure join as one ordered list of declared passes: what each reads and writes, which catalogers' output it needs, and where the closure join and the resolved phase sit. `execute` calls none of them by name.

**Why this priority**: it is the feature, and part 3b builds on it.

**Independent Test**: every committed baseline tree, the format goldens and the corpus targets are scanned at the base commit and on this branch. Every document is byte-identical except predicted C255/C105 entries. A search of `execute` at the base commit finds the moved steps by name (positive control); on this branch it finds none.

**Acceptance Scenarios**:

1. **Given** any scan, with or without `--nix-closure`, **When** it runs on this branch, **Then** its documents are byte-identical to the base commit's, apart from C255/C105 entries predicted per file before the code changes.
2. **Given** a `--nix-closure` scan against the stub `nix`, **When** it runs, **Then** the stub's call log (which calls, in which order) is identical to the base commit's.
3. **Given** `--tier`, `--exclude-scope`, `--file-inventory`, `--split`, `--no-package-db` or `--no-binary-scan=all`, **When** the scan runs, **Then** its documents are byte-identical too.

---

### User Story 2 - A step that ends the scan ends it as it does today (Priority: P1)

An operator who passes `--nix-closure-require-root-contents` or `--root-cpe`, and whose scan cannot satisfy it, gets the same error message and exit status as today, and no document is written. An operator who passes `--fail-on-lost-reader` gets the same exit status after the documents are written.

**Why this priority**: these are operator-facing contracts. A pass that can only "record and continue" must not quietly weaken one into a warning.

**Independent Test**: for each scan-ending case, the base commit and this branch are run on the same tree. Message, exit status and the output paths' existence are compared. A control case that should not end the scan writes its documents on both.

**Acceptance Scenarios**:

1. **Given** `--nix-closure --nix-closure-require-root-contents` and an unread closure root, **When** the scan runs, **Then** it exits with the base commit's message and status and writes no document.
2. **Given** `--root-cpe` and a scan with no named subject, **When** the scan runs, **Then** the same. (`apply_root_cpes`' other error, a subject outside the component set, is defensive: `select_root` returns only indices into the set, so no scan reaches it. It keeps its message, and no test can drive it from a scan.)
3. **Given** `--fail-on-lost-reader` and a lost reader, **When** the scan runs, **Then** every document is written and the exit status is 3, as today.

---

### Edge Cases

- **No `--nix-closure`.** The closure-only steps (boot-library edges, bootstrap scope, closure summary, security declarations) do nothing, as today. The closure read is kept out by a flag (`FlagState::kept_out_by`), so a pass that declares it reads `NotProduced` and records nothing (spec 1718 US1).
- **A degraded closure** (`Some(Err)`). The closure-only steps behave as with no closure. The degradation is in C190 only, never C255 (spec 1701).
- **`--file-inventory=off`.** The file tier is kept out by its flag. The resolved phase adds nothing, as today.
- **An opened archive member** runs its own resolved phase inside `scan_fs::scan`, against its own components (spec 1700). That run is not part of this group and is unchanged.
- **`--offline` with `--nix-closure`.** The root-heuristic warning is skipped, as today.
- **`--split`.** The split is built after this group from its final state, and is unchanged.
- **Log lines.** INFO, WARN and the `owner_census` DEBUG events keep their text, payloads and conditions.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The group's steps that edit the component or relationship lists, or write a value a later step reads, MUST run as declared passes at `Place::Command`, in their base order, from a list admitted by spec 1704's `admit`. The list MUST start with `Step::Point(FixedPoint::ClosureJoin)`, as the joined-entries list starts with `BinaryJoin`. The closure join stays hand-called before the list until part 3b. A refused built-in list is a programming error, as in parts 1, 2a and 2b.
- **FR-002**: `FixedPoint::ResolvedPhase` MUST be held by the list where `run_resolved` runs today. Whether the resolved phase itself becomes a pass or runs at that point is decided at plan. Either way, the propagation runs before it, and the CI scope, test scope and `--exclude-scope` after it.
- **FR-003**: The three steps that end the scan (the root-contents verdict, `apply_root_cpes`' two errors, a fatal resolved-phase error) MUST end it as today: same message, same exit status, no document written, and at the same point relative to every step that has an observable effect. They do so through a **fatal pass outcome**: `PassError` gains a fatal kind, as `CatalogError` has (spec 1692). A fatal error MUST stop `run_passes` at that pass, run no later pass, record nothing in C255, and be returned to `execute`, which ends the scan with its message. `may_fail` keeps its meaning (record `pass-failed`, restore the pass's writes, continue) and MUST NOT be used for these steps. A pass that returns a recoverable error without declaring `may_fail` remains a programming error (spec 1704). The fatal kind is available at every place, but no pass of parts 1, 2a or 2b uses it.
- **FR-004**: The exit status `--fail-on-lost-reader` returns MUST be computed from the failure list as it stands after the resolved phase, and returned after every document is written, as today (spec 1698).
- **FR-005**: The operator filters (the second `--tier` and `--exclude-scope`) MUST run as passes in the one list. Each declares the operator configuration it reads (`--tier`, `--exclude-scope`) as a resource, and each MUST keep its position: after the propagation, the resolved phase and the test scope, and before orphan classification. Those constraints are declared as reads, writes or anchors with their reasons (FR-010). Orphan classification is a pass too, the list's last.
- **FR-006**: Summaries of the finished state (the scope-exemption record, the closure scope method, the closure summary and its emitted counts, the collisions summary, the source-provenance log line, the exit status) MUST be computed from the group's final state after the list runs, as in spec 1718's clarification 2. A value a later pass reads is a resource, not a summary.
- **FR-007**: The values the passes hand to each other (the root selection and seeds, the boot-library set, the runtime evidence, the role-scope summary, the subject's CPEs for a synthetic subject, the file-inventory counters, the failure list, the test scope's coverage, and the root override that orphan classification builds and the emitters use) MUST be declared resources of the group's state, written by one pass and read by later ones or by the code after the list. Entries `run_passes` itself records go to a list of its own, appended to the failure list after the list runs and before the exit status is computed.
- **FR-008**: Cataloger inputs follow spec 1718's clarification 1: a cataloger's output enters at one pass, which alone declares it. The closure read's output enters at the closure join, which part 3b moves; the file tier's at the resolved phase. Which post-join passes declare an input, if any, is decided at plan by that rule. Every C255/C105 change that follows MUST be predicted per file before the code changes.
- **FR-009**: `execute` MUST call no moved pass by name. `tests/cataloger_reachability.rs` MUST check this, with the base commit's call lines copied in as the control.
- **FR-010**: Order MUST be established by reading the code, not by an adjacent-swap sweep (agreed 2026-12-11). Each real dependency MUST be recorded as a declared read/write or anchor, with its reason: the constraints the code's comments already state (Context item 3) and any found while reading. A pair whose order changes nothing MUST NOT be anchored without a stated reason. Swapping a pair is a diagnostic, used only if a golden diff looks like an ordering problem.
- **FR-011**: Whether any step other than FR-003's can fail MUST be determined from the code. A pass that can fail and continue is declared `may_fail` and records `pass-failed`; one that cannot is not. The security declarations' degradation is a logged outcome inside the pass, not a pass failure, unless the code shows otherwise.
- **FR-012**: Every INFO, WARN and DEBUG line the group emits (the `owner_census` events included) MUST keep its text, payload and the condition it is emitted on. Under `--nix-closure`, the stub `nix`'s call log MUST be identical.
- **FR-013**: Baselines MUST be saved at the base commit, before any code changes, for a new suite covering what committed suites do not pin byte for byte (research R9):
  - the `--root-cpe` refusal's exact stderr and status;
  - `--no-nixpkgs-security` under `--nix-closure`;
  - `--tier` and `--exclude-scope` together with `--file-inventory`;

  *Amended at T002:* `--fail-on-lost-reader` with `--split` was listed here, but `post_move_reader_fixes::a_split_scan_exits_3_with_the_flag` already pins it, so the suite does not repeat it.

  Closure scans use the stub `nix`, with its call log saved. The committed suites that already pin the rest are named in research R9: the verdict's exact output, `--cpe-map`, the CI and test scope, and each pass. Synthetic `waybill-fixture-*` trees only.
- **FR-014**: Zero new Cargo dependencies.

### Key Entities

- **Command-stage state**: the component and relationship lists; the closure read's result; the operator's configuration the passes read (`--tier`, `--exclude-scope`, the root flags as `RootConfig`, the CPE map); the failure list; and the values handed between passes (FR-007). Each is a declared resource.
- **Command pass**: one step that edits the lists or writes a value a later step reads, with its reads, writes, cataloger inputs and anchors.
- **Fatal pass outcome**: a pass error that ends the scan with a message and an exit status before any document is written (FR-003), as distinct from a recoverable one, which `may_fail` records and continues past.
- **Operator filter**: the second `--tier` and `--exclude-scope`, which remove what the operator asked to drop. A pass that reads the operator's configuration (FR-005).
- **Stage summary**: a document field or log line computed from the final state after the passes (FR-006). Not a pass.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The reachability search finds every moved call in `execute` at the base commit (its count recorded) and 0 on this branch.
- **SC-002**: Every committed baseline, the format goldens and the corpus goldens are byte-identical, apart from C255/C105 changes predicted per file before the code changes. With none predicted, there are none.
- **SC-003**: Each scan-ending case (FR-003) gives the base commit's message and exit status and writes no document. Its control case writes its documents. `--fail-on-lost-reader` returns 3 after writing every document. A unit test shows a fatal pass error stops the list (a later pass does not run, C255 gains nothing), with a `may_fail` pass's recoverable error as its control (recorded, restored, the list continues).
- **SC-004**: The stub `nix` call log of every `--nix-closure` baseline is identical to the base commit's.
- **SC-005**: Making each moved pass a no-op, one at a time, fails at least one test in a targeted subset of suites, chosen at plan to cover every pass (spec 1718's method, not the whole workspace per mutation). So does mutating each declared dependency of FR-010. Any survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test.
- **SC-006**: Scan time on the ROCm SDK, and on one `--nix-closure` stub scan, is within noise of the base commit: 3 rounds, alternating order.

## Assumptions

- The inventory is re-derived at plan time from `d94b93ab`; this spec's line numbers are a starting point.
- No step in the group is async (Context item 2), so the `Pass` interface's synchronous `run` suffices. The async questions belong to part 3b.
- The security declarations' `nix` call stays inside its pass. Running an external process from a pass needs no interface change.
- `warn_if_root_heuristic_outranked` and the census debug events only log. They move with the pass whose state they read, or stay inline as summaries, as decided at plan; either way their output is unchanged (FR-012).
- Part 3b (the passes before and inside the closure join, async passes, the `nix` evaluation) and removing the redundant `source-files-union` run are out of scope.
