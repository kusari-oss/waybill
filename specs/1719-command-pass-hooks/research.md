# Spec 1719 research

Each item: what was read at `d94b93ab`, the decision, and the alternatives rejected. Line numbers are `cli/scan_cmd.rs` at `d94b93ab` unless stated.

## R1. The group, re-derived

**Read:** lines 5456–6219, from the end of the closure match to `classify_orphans_pre_emit`, then 6219–6365 (document-scope values rendered from the final state; unchanged). Every step is synchronous; the only external process is the security declarations' `nix` call.

**Decision:** 24 passes and 2 fixed points, in base order. Each "Writes" column is what a later pass, or the code after the list, reads.

| # | Pass | Today's step | Reads | Writes | Outcome |
|---|---|---|---|---|---|
| | `Point(ClosureJoin)` | end of the closure match (5455) | | | |
| 1 | `root-contents-verdict` | `closure_root_contents_verdict` (5472) | `NixClosure`, `ClosureContents`, `ClosureConfig` | | **fatal** |
| 2 | `fill-missing-cpes` | `fill_missing_cpes` (5501) | `Components` | `Components` | |
| 3 | `cpe-map` | `apply_cpe_map` (5506), when `--cpe-map` | `Components`, `CpeMap` | `Components` | |
| 4 | `root-cpes` | `apply_root_cpes` (5509) | `Components`, `RootConfig`, `ScanTarget` | `Components`, `SubjectCpes` | **fatal** |
| 5 | `closure-cpe-sources` | `record_closure_cpe_sources` (5518) | `Components` | `Components` | |
| 6 | `scope-seeds` | `select_root`, `component_root_seeds`, `ecosystems_with_root` (5591–5617) | `Components`, `RootConfig`, `ScanTarget` | `Selection`, `Seeds`, `EcosystemsWithRoot` | |
| 7 | `withdraw-compiler-supplied-scope` | 5639 | `Components`, `Relationships`, `BootLibraries` | `Components`, `Relationships` | |
| 8 | `propagation-seeds` | `added_seeds`, `anchor_seeds`, the two `owner_census` events (5647–5687) | `Components`, `Seeds`, `Selection`, `Root`, `AnchorSeedCandidates`, `SubmoduleAnchors` | `AddedSeeds`, `AnchorSeeds` | |
| 9 | `propagate-scope` | `propagate_non_runtime_scope_seeded` (5688) | `Components`, `Relationships`, `Seeds`, `AddedSeeds`, `AnchorSeeds`, `EcosystemsWithRoot`, `BootLibraries` | `Components`, `PropagationSummary` | |
| 10 | `edge-scope-types` | `apply_lifecycle_scope_to_edges` (5741) | `Components`, `Relationships` | `Relationships` | |
| 11 | `role-scope` | runtime evidence (5771), `assign_role_scope` (5784) | `Components`, `Relationships`, `NixClosure`, `ClosurePackageSetAvailable`, `BootLibraries` | `Components`, `RoleScopeSummary`, `ClosureScopeMethod` | |
| 12 | `withdraw-runtime-contradicted-scope` | 5796 | `Components`, `Relationships` | `Components`, `Relationships` | |
| 13 | `retier` | `closure_resolved_tier::retier` and its INFO (5804) | `Components` | `Components` | |
| 14 | `boot-library-edges` | `boot_library_edges::apply` and its INFO (5821), closure only | `Components`, `Relationships`, `NixClosure`, `ClosureCompilers` | `Components`, `Relationships` | |
| 15 | `bootstrap-boot-scope` | `bootstrap_boot_scope::apply` and its INFO (5843), closure only | `Components`, `NixClosure`, `ClosureCompilers` | `Components` | |
| 16 | `absent-edge-types` | `type_artifact_absent_edges` (5854) | `Components`, `Relationships` | `Relationships` | |
| 17 | `nixpkgs-declarations` | the security declarations (5917–5983) | `Components`, `NixClosure`, `ClosureIfd`, `ClosureConfig`, `Root` | `Components`, `SecuritySummary` | |
| | `Point(ResolvedPhase)` | 5985 | | | |
| 18 | `resolved-phase` | `run_resolved` and its merge (5993–6021) | `Components`, `ResolvedContext`, `BinaryTestInputsSkipped` | `Components`, `Relationships`, `Failures`, `FileInventoryStats` | **fatal** |
| 19 | `ci-scope` | `ci_scope::apply` (6041) | `Components`, `Root` | `Components` | |
| 20 | `test-scope` | `test_scope::apply` (6042) | `Components`, `Relationships`, `TestScopeInputs`, `Root` | `Components`, `TestScopeCoverage` | |
| 21 | `inherit-nested-scope` | 6045 | `Components` | `Components` | |
| 22 | `tier-filter` | `apply_tier_filter`, second call (6113) | `Components`, `Relationships`, `TierConfig` | `Components`, `Relationships` | |
| 23 | `exclude-scope-filter` | `apply_exclude_scope_filter` (6116) | `Components`, `Relationships`, `ExcludeScope` | `Components`, `Relationships` | |
| 24 | `orphan-reasons` | the root override (6182) and `classify_orphans_pre_emit` (6211) | `Components`, `Relationships`, `RootConfig`, `SubjectCpes`, `ScanTarget` | `Components`, `RootOverride` | |

**Stays inline before the list:** `warn_if_root_heuristic_outranked` (5458). It only logs, reads the set as the closure join leaves it, and belongs with the join, which part 3b moves.

**Copied into the state before the list (START), not passes:** `BootLibraries`, the union of the nixpkgs-haskell pass's boot libraries and the Stack pass's boot names (5629). Both inputs are fixed before the closure join; deriving it inside `scope-seeds` would read nothing from the group.

**Alternatives:**
- One pass for the whole scope block (5590–5877), as today's braces suggest. Rejected: FR-001 asks for each step that edits the lists. The block holds ten such steps, with distinct writes, and two of them run only under `--nix-closure`.
- The root override as its own pass. Rejected: only `orphan-reasons` reads it inside the group. Building it there and writing `RootOverride` for the code after the list keeps one writer.

## R2. The place and the state

**Read:** `catalog/passes.rs`. `Place::Command` exists; `FixedPoint::{ClosureJoin, ResolvedPhase}.place()` is `Command` (line 75); no list holds either point. `Step<S: PassState + 'static>`, so a state may not borrow from `execute`.

**Decision:** `CommandState` at `Place::Command`, list `COMMAND_PASSES`, in a new `cli/command_passes.rs`, beside the code it is moved from.
- The values the passes read are **moved into** the state before `run_passes` and **taken back** after, as `JoinedEntryState` does (spec 1718). Operator configuration is copied in as small owned values (`ClosureConfig`, `RootConfig`, `TierConfig`, `ExcludeScope`, `CpeMap`); `ScanArgs` is not held.
- `INPUTS = []` (R5). `Saved = ()`: no pass is `may_fail` (R6).
- The list starts `[Point(ClosureJoin), Pass(root-contents-verdict), …]`. `root-contents-verdict` declares `after: [Point(ClosureJoin)]`; `resolved-phase` declares `after: [Point(ResolvedPhase)]`; `propagate-scope` declares `before: [ResolvedPhase]` (R7).

**Alternative:** keep the passes in `scan_fs/`. Rejected: they read the operator's configuration, which lives in `cli/`, and `scan_fs` must not depend on `ScanArgs`.

## R3. The fatal outcome (clarification 1)

**Read:**
- `PassError` is `{ message: String }` (`passes.rs:158`). `run_passes` returns `()`. On an error it asserts `may_fail` in debug builds, restores, logs one WARN, and records `pass-failed`.
- `CatalogError` (`catalog/mod.rs:409`) has `ErrorKind::{Recoverable, Fatal}`. `fatal(reason, source)` stores `source.to_string()` and has no `source()`, so the rendered chain names the refusal once (#748).
- `main` returns `anyhow::Result<ExitCode>` and does not downcast: an error prints as `Error: <Debug>` with exit status 1.
- The three scan-ending messages have no cause chain: the verdict uses `anyhow::bail!(String)`, `apply_root_cpes` uses `anyhow!` and `bail!` (no `context`), and a fatal `CatalogError` has no source.

**Decision:**
- `PassError { kind: PassErrorKind, message }`, `PassErrorKind::{Recoverable, Fatal}`, constructors `PassError::recoverable(message)` and `PassError::fatal(message)`. It derives `thiserror::Error` with `#[error("{message}")]` and no `source`.
- `run_passes` returns `Result<(), PassError>`. A fatal error returns at once: no later pass runs, no restore, no WARN, and nothing in C255. A recoverable one behaves as today.
- **The three callers outside this spec propagate it** through their existing error types:
  - `read_all_with`: `PackageDbError` gains `#[error(transparent)] Pass(#[from] PassError)`;
  - `scan_path_with` (two calls): `?` through `ScanError::PackageDb`.

  No built-in pass at those places returns one, so no document changes; an unhandled `Err` would violate Principle III.
- `execute` applies `?` to `run_passes`. `anyhow` renders `PassError` as its message, which is the same text, status and absence of a chain as today. SC-003 measures it.

**Alternative:** carry an `anyhow::Error` inside `PassError` to keep any chain. Rejected: `PassError` derives `Clone` and `PartialEq` for the existing tests, and none of the three messages has a chain to keep.

## R4. The resolved phase's form (FR-002)

**Read:** `run_resolved(RESOLVED_CATALOGERS, &ctx)` (5993–6021) builds a `CatalogContext` from the root, the exclusion set, the file-tier options, the deselected set and the flags, then merges the output: the walker counters, the failures, the components and relationships. The file tier's `finalize` has no error path (`file_tier/mod.rs` 440–520), so the `?` is reachable only from a synthetic cataloger.

**Decision:** a pass, `resolved-phase`, listed after `Point(ResolvedPhase)`. It builds the context from `ResolvedContext` (owned copies) and returns a fatal `PassError` for a fatal `CatalogError`. Its catalogers' own failures are recorded by the dispatch, as today.

**Why a pass, not a call at the point:** `run_passes` runs one list. A call at the point would split the list in two around it, which clarification 2 rejected for the filters for the same reason.

## R5. Cataloger inputs (FR-008)

**Decision:** no pass in this spec declares a cataloger.
- **The closure read's output** joins at the closure join, which stays hand-called until part 3b. The passes after it read the state's `NixClosure` (spec 1718 clarification 1: only the joining pass declares). Part 3b's join pass will declare `nix_closure`.
- **The file tier** is dispatched *inside* `resolved-phase`. Its status is not known before the pass runs, so declaring it would record nothing. The dispatch records its own failures, unchanged.

**Prediction:** C255 and C105 change on no document (SC-002).

## R6. Can a step fail and continue? (FR-011)

**Read:** of the 24, only the three in R3 return a `Result`. The security declarations catch their own error and log `degrading; the closure is unaffected`, returning `None`.

**Decision:** no pass is `may_fail`; a unit test asserts it. The declarations keep their in-pass degradation.

## R7. Order (FR-010): the constraints, and how each is expressed

Every pass but `root-contents-verdict` reads `Components`, and most write it. So, by spec 1704's rule, the list is the data flow, and an anchor can only express a constraint against a pass that shares no resource. Each constraint the code states:

| Constraint (where the code states it) | Expressed by |
|---|---|
| The verdict runs before any document exists, straight after the closure join (5468) | `after: Point(ClosureJoin)`, first in the list |
| CPE fill after the closure's identity pass; the CPE map and `--root-cpe` last of the CPE sources (5481–5508) | `Components` data flow; the identity pass is before the point |
| The propagation sees the final set, the file tier excluded (5531–5560) | `Components` data flow, and `before: [ResolvedPhase]` |
| `withdraw-compiler-supplied-scope` before the propagation (5636–5638) | `Components` data flow |
| The role pass and the propagation write disjoint fields; order free (5756–5761) | Not anchored (FR-010): both read and write `Components`, so the list's order holds |
| `withdraw-runtime-contradicted-scope` after `role-scope`, before `--exclude-scope` (5790–5795) | `Components` data flow |
| `retier` before the second `--tier` (5800–5803) | `Components` data flow |
| Boot-library edges after the scope passes, before orphan classification (5812–5815) | `Components` and `Relationships` data flow |
| Bootstrap scope before the absent-edge typing (5838–5842) | `Components` data flow |
| The resolved phase after the propagation, before the CI and test scope (5985–5989) | `after: Point(ResolvedPhase)`, and data flow |
| The test scope after the file tier and the propagation, before `--exclude-scope` (6027–6032) | `Components` data flow |
| `inherit-nested-scope` after every pass that scopes a container (6043) | `Components` data flow |
| `--exclude-scope` after the propagation and the file tier, before orphan classification (6062–6105) | `Components` and `Relationships` data flow |
| The two filters commute (6111–6112) | Not anchored; list order |

No adjacent-swap sweep (agreed 2026-12-11). A swap is used only to diagnose a golden diff that looks like an ordering problem.

## R8. The summaries after the list (FR-006), and the log lines that move

| Summary | Today | Reads | Equivalent after the list because |
|---|---|---|---|
| C202 (`scope_exemption_json`) | inside the scope block | `PropagationSummary`, `BootLibraries` | only `propagate-scope` writes the summary |
| the closure scope method's two counts, and the INFO `nix-closure: artifact-presence classification` | end of the scope block | `RoleScopeSummary`, `ClosureScopeMethod` | only `role-scope` writes them |
| the closure summary, with the INFO `nix-closure: patch attribution` | after the scope block | `NixClosure`, `ClosureScopeMethod` | reads no component state |
| the exit status (`lost_reader_status`) | after the resolved phase | `Failures`, with `run_passes`' own entries appended | no pass after `resolved-phase` writes `Failures`, and `run_passes` records nothing here (no input declared, no `may_fail`) |
| the collisions summary | after the test scope | the divergence records | read nothing the group writes |
| C184's emitted counts (`count_emitted`) | after the filters | `Components`, `Relationships` | already after the last pass that adds or drops |
| the INFO `source-provenance references emitted` | after the filters | `Components`' external references | `orphan-reasons` adds annotations, not references (T001 confirms) |

**Three INFO lines move later:** the two closure lines and the source-provenance line. Their text, payload and condition are unchanged. Log lines are compared as sorted multisets, as spec 1718's suite does (`tests/joined_entry_passes.rs:196–203`), so order is not part of the contract. The `owner_census` DEBUG events stay inside `propagation-seeds`, where they are today.

## R9. What already pins each pass, and the new suite (FR-013)

**Committed suites the full gate runs:**
- the verdict: `nix_closure_cataloger` (exact stderr, status and stub `nix` calls) and `closure_binary_contents` (no document written);
- `--root-cpe` and `--cpe-map`: `operator_cpe` (refusals through `refused()`, matched by `contains`);
- `--fail-on-lost-reader`: `post_move_reader_fixes`;
- the scope passes: `propagation_seeds`, `closure_role_scope`, `closure_resolved_tier`, `boot_library_edges`, `bootstrap_boot_scope`;
- the security declarations: `nixpkgs_declarations`;
- the resolved phase: `file_tier_archive_catalogers`, `file_tier_orphan_emit`;
- the CI and test scope: `scan_dot_directory_manifests`, `installed_test_scope`, `test_payload_scope`, `framework_library_scope`;
- the filters: `closure_tier_filter` and 21 `--exclude-scope` files;
- orphan classification: the graph-completeness and orphan-reason suites.

T001 names the test that exercises each of the 24 passes.

**The new suite** (`tests/command_passes.rs`, baselines saved at `d94b93ab`) covers what nothing pins byte for byte:
- the `--root-cpe` refusals' exact stderr and status;
- `--no-nixpkgs-security` under `--nix-closure` with the stub `nix` (no committed test passes it), saving its call log;
- `--tier`, `--exclude-scope` and `--file-inventory` together on one tree;
- *(Dropped at T002:* `--fail-on-lost-reader` with `--split` is pinned by `post_move_reader_fixes::a_split_scan_exits_3_with_the_flag`.*)*

**Not reachable from a scan:** a fatal resolved-phase error. A unit test drives `resolved-phase` with a synthetic resolved-phase cataloger that fails fatally (`catalog/testing.rs` `Behaviour::FailFatal`).
