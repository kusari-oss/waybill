# Research: Cataloger pass hooks, part 3b-1

Read from `9620aa56`. All line numbers are in `waybill-cli/src/cli/scan_cmd.rs` unless a file is named.

## R1. The group, and what becomes a pass

**The group** runs from the destructure of `scan_fs::scan`'s result (4161) to the closure join's `match &nix_closure` (5210).

**Passes.** A step becomes a pass if it edits the component or relationship list, writes a value a later step reads, or reads operator input (FR-001, FR-004). The list keeps base order; ids are unique across every list (research R8).

| # | Pass | Lines | Kind | Reads | Writes |
|---|---|---|---|---|---|
| 1 | `mark-uncontained` | 4202 | sync | Components, Failures, Root, ScanMode | Components |
| 2 | `root-heuristic-warning` | 4252–4260 | sync, log only | Components, ScanTarget, RootConfig, ClosureConfig, Offline | — |
| 3 | `deps-dev-licences` | 4303–4319 | async | Components, Enrichment, Offline | Components, EnrichmentOutcome |
| 4 | `clearly-defined` | 4327–4340 | async | Components, Enrichment, Offline | Components |
| 5 | `deps-dev-graph` | 4352–4371 | async | Components, Relationships, Enrichment, Offline | Components, Relationships, GraphAdded |
| 6 | `enriched-dedup` | 4385–4400 | sync | Components | Components |
| 7 | `deps-dev-licences-post-graph` | 4428–4445 | async | Components, Enrichment, GraphAdded, EnrichmentOutcome | Components, EnrichmentOutcome |
| 8 | `enriched-design-source-reconcile` | 4451–4454 | sync | Components, Relationships | Components, Relationships |
| 9 | `early-tier-filter` | 4471 | sync | Components, Relationships, TierConfig | Components, Relationships |
| 10 | `pkg-alias` | 4477–4491 | sync, fatal | AliasFlags, BindConfig | PkgAliasMap |
| 11 | `bind-to-source` | 4498–4538 | sync, fatal with cause | Components, PkgAliasMap, BindConfig | Components, BindSource |
| 12 | `identifiers` | 4583–4605 | sync | IdentifierInputs, ExtractedImage, Root | Identifiers |
| 13 | `user-metadata` | 4615–4666 | sync, fatal | MetadataInputs, RootConfig | UserMetadata |
| 14 | `supplement` | 4680–4705 | sync, fatal with cause | Components, Relationships, SupplementPath | Components, Relationships, SupplementGuard |
| 15 | `reader-root-anchors` | 4717–4754 | sync | Components, Relationships, RootAnchors | ReaderAnchorGuard, AnchorSeedCandidates, SubmoduleAnchors |
| 16 | `layer-digest` | 4762–4765 | sync | Components, ExtractedImage | Components |
| 17 | `workspace-member` | 4777–4781 | sync | Components, Root, ScanMode | Components |
| 18 | `project-discovery` | 4799–4875 | sync | Components, Relationships, Root, ProjectDiscoveryConfig, HaskellParseSummary | Components, Relationships, ProjectDiscovery, HaskellParseSummary |
| 19 | `conclude-licenses` | 4882–4889 | sync | Components, ConcludeLicenses | Components |
| 20 | `nix-eval-config` | 4911–4932 | sync, fatal | NixEvalFlags, Offline | NixEvalConfig |
| 21 | `closure-compilers` | 4949–4966 | sync | NixClosure, ClosureSystem | ClosureCompilers |
| 22 | `stack-compiler` | 4972–4996 | sync | Components, Relationships, NixClosure, Root, Exclusions, NixpkgsConfig, Offline | Components, Relationships, StackApplied |
| 23 | `nixpkgs-haskell` | 4997–5022 | sync, blocking (HTTP, `nix` under `--nix-eval`) | Components, Root, Exclusions, NixpkgsConfig, NixEvalConfig, ClosureCompilers, Offline | Components, NixpkgsHaskellSummary |
| 24 | `nixpkgs-haskell-edges` | 5038–5182 | sync | Components, Relationships, NixpkgsHaskellSummary | Relationships |

**Pass 2 must be a pass.** `warn_if_root_heuristic_outranked` reads the root selection, which skips main modules that pass 1 marks (spec 1695). It also reads the components before enrichment changes them. Only a pass at this position keeps both its condition and its output (spec Assumptions; FR-011). It reads only the root flags, which spec 1719's `RootConfig` already holds. The second call (5456), after the join, is spec 1721's.

**Pass 24 bundles 5038–5182.** These lines are the endpoint renames, the closure edges, the optional-mark report and the completion INFO line. All four read only the nixpkgs-haskell summary and the lists, and run back to back.

**Pass 12 runs a subprocess.** `auto_detect_repo_identifier` runs `git` on path scans, so it stays at its position as a pass rather than moving into configuration.

**Decision:** 24 passes.

## R2. What stays in `execute`

These are configuration, summaries of the scan's own result, or constants. None edits a list or reads a value a pass writes.

- **Before the list:**
  - the result's destructure;
  - `archives_not_opened` and `licence_coverage.wire()` (summaries of the scan result);
  - the `--exclude-path` guard (R7);
  - the two "scan complete" INFO lines;
  - `resolve_enrich_sources`, the `--no-deps-dev` migration INFO line, and the deps.dev client and source;
  - `assemble_manual_identifiers` (pure: no I/O, cannot fail);
  - `TraceIntegrity` (a constant);
  - the closure read's destructure (4939; an unpacking, no effect).
- **After the list:** `non_closure_compilers` (5026). It reads two values passes wrote (the nixpkgs-haskell summary's project compiler and the Stack outcomes); pass 24 changes neither (spec 1718 clarification 2).

**Moving a log line earlier.** The `--no-deps-dev` INFO line (4277) and the "scan complete" lines already run before every pass. The `--nix-allow-ifd` INFO line (4911) is part of pass 20, so it is not moved. No log line changes position relative to another.

## R3. Async passes (clarification 1, FR-003)

**Measured by reading:**
- deps.dev licences: `depsdev_source::enrich_components` awaits a `tokio::task::JoinSet` of spawned batch requests (`fetch_results`, `depsdev_source.rs:472–475`).
- ClearlyDefined: `clearly_defined_source::enrich_components` awaits `bulk_fetch` and `per_coordinate_fetch`, each a `JoinSet` of spawned requests (`clearly_defined_source.rs:275–361`).
- deps.dev graph: `enrich_dep_graph` awaits a `JoinSet` of spawned graph requests (`deps_dev_graph.rs:143–148`).

All three spawn on the runtime and await concurrently. A synchronous pass would need `block_in_place` plus `block_on`, which needs a multi-threaded runtime and panics under the current-thread runtime the `#[tokio::test]` suites use. That is milestone 055's reason (`golang/go_mod_graph.rs:76–80`). The async variant is needed.

**Design:**
- `Pass` gains two defaulted methods: `is_async()`, which is `false`, and `run_async()`, whose default is a ready future of `run`. Async passes override both.
- `PassState` gains `const ASYNC: bool = false`. `admit` refuses an async pass in a state that is not async (`AdmissionError::AsyncPassAtSyncPlace`).
- `run_passes_async` runs every pass through `run_async`, with `run_passes`' bookkeeping in shared helpers: inputs recorded, the save before a `may_fail` pass, and the recoverable/fatal split. Both functions therefore record and stop alike.
- An async pass's own `run` returns a fatal error naming the misuse. It cannot be reached, because admission refuses the pass anywhere `run` would be called; a unit test pins both.

Nothing about the 18 existing pass implementations, `Step`, or the four existing lists changes.

**No `Send` bound.** `PassFuture<'a>` is `Pin<Box<dyn Future<Output = Result<(), PassError>> + 'a>>`. The scan command's future is awaited directly: `sbom_cmd` → `scan_cmd::execute`, inside `main`'s `#[tokio::main]` `block_on`. Only the `--timeout` watchdog is spawned (`main.rs:419`). A `Send` bound would add a constraint nothing needs.

**Alternatives rejected:**
- An `AsyncPass` trait with its own `Step` variant: it duplicates the declarations or needs trait upcasting in `admit`, and it still needs an unreachable sync `run`.
- A supertrait split of `Pass`: it touches all 18 implementations, against FR-003's "synchronous places unchanged".
- Blocking on the runtime: see above.

## R4. The place and the state

`PreJoinState` (new, `cli/pre_join_passes.rs`) has `PLACE = Place::Command` and `ASYNC = true`. Its list ends with `Step::Point(FixedPoint::ClosureJoin)`, the point part 3a's list starts with. `ClosureJoin.place()` is already `Command`, so the passes that must precede the join can say so (R8). No new `Place` variant is needed. `every_fixed_point_belongs_to_one_place` is unchanged.

**The join stays inline**, between `run_passes_async(pre-join)` and part 3a's `run_passes` (FR-002). Spec 1721 moves it. There, the first pass that reads the closure read (`closure-compilers`, in this list) is where `nix_closure` would be declared; this list's state is where that input will be carried.

**Values are moved in and taken back,** as in spec 1719: no borrowing, because `Step` requires `'static` states. Two need care:
- **`ExtractedImage`** owns the extracted image's `TempDir`. Dropping it deletes the rootfs the resolved phase later reads. The state takes it (passes 12 and 16 read it) and `execute` takes it back after the list, holding it to the end as today. On a fatal error the state is dropped and the directory removed, which is what today's early return does.
- **`ExclusionSet`** is not `Clone`. It is moved in and taken back; part 3a's list reads it.

## R5. A fatal outcome that carries its cause (clarification 3, FR-005)

**What changes in `PassError`:**
- It gains `original: Option<anyhow::Error>` and a constructor `PassError::fatal_from(error: anyhow::Error)`. The constructor sets `kind = Fatal`, `message = error.to_string()` (the top line), and keeps the error.
- `PassError::into_anyhow(self) -> anyhow::Error` returns `original` unchanged when present, and otherwise `anyhow::Error::new(self)`. The second case is exactly what `?` produces today for spec 1719's message-only errors, so their rendering is unchanged.
- `#[derive(Clone)]` is dropped (nothing clones a `PassError`, measured). `PartialEq` is implemented by hand over kind and message, because `assert_eq!(run_passes(..), Ok(()))` (`passes.rs:824`) needs it.

**Every scan-ending site in the group uses `fatal_from`** with exactly the error its `?` produces today: the `with_context` chains for `--bind-to-source` and both `--supplement-cdx` steps, and the `anyhow!` and `bail!` errors elsewhere. (*Amended at T001:* `--metadata-file`'s `anyhow!(e)` keeps the I/O error as its source, so four sites carry a chain, not three.) `execute` returns `into_anyhow()`, and `main` prints it as before. The rendered output, `Error: <top>` then `Caused by:` and the chain, is the same, at the same point.

| Site | Lines | Today | Pass |
|---|---|---|---|
| alias map conflict | 4477 | `build_pkg_alias_map(&args)?` | 10 |
| source SBOM load | 4502–4509 | `with_context(..)?` | 11 |
| annotator interleaving | 4619 | `bail!(diag)` | 13 |
| metadata file | 4624 | `anyhow!(e)?` | 13 |
| metadata merge | 4637 | `anyhow!(e)?` | 13 |
| supplement load | 4681–4686 | `with_context(..)?` | 14 |
| supplement merge | 4688–4695 | `with_context(..)?` | 14 |
| `--nix-eval-system` | 4926 | `anyhow!(..)?` | 20 |

**Alternative rejected:** a `#[source]` on `PassError`. anyhow would then print the pass's message and then the original chain one level deeper. That is a different rendering.

## R6. Checking the network passes (SC-004)

**The binary cannot be pointed at a mock.** The deps.dev and ClearlyDefined clients have fixed base URLs. `with_base_url` exists only for in-process use (`deps_dev_client.rs:137`, `clearly_defined_client.rs:46`). The one URL variable the binary reads is `WAYBILL_HACKAGE_URL`. Adding one would be new operator surface, which clarification 2 rules out.

**So, three checks:**
1. **In process.** Unit tests in `cli/pre_join_passes.rs` run the admitted list's four network passes against `wiremock` servers; `wiremock` is already a dev-dependency.
   - Cases: each source enabled and disabled; `--offline`; and a graph that adds components against one that adds none (pass 7 runs only on the first).
   - Requests are compared as a set within a pass, because they are concurrent. The passes are compared in order.
   - The state carries how the ClearlyDefined source is built, so a test can point it at a mock. Production builds it where and when it does today: inside pass 4, only when enabled. Today it is built only then, and `CdDiskCache::open` touches the cache directory, so building it earlier would be a change.
2. **The moved bodies.** For each network pass, `measurements/moves.md` records that its body is the base lines with `args.x` and locals replaced by state fields, and nothing else.
3. **The binary.** Offline and disabled scans stay byte-identical in every committed suite, nearly all of which pass `--offline` or `--no-deps-dev --no-clearly-defined`. So do their log lines.

## R7. The three thread-local installs (FR-006)

| Install | Lines | Stays in `execute` or a pass | Guard |
|---|---|---|---|
| `--exclude-path` annotation | 4215–4221 | `execute`, before the list: configuration only, edits nothing | bound in `execute` as today |
| supplement provenance and services | 4698 | pass 14 | written to `SupplementGuard`, taken back, held to the end |
| reader root anchors | 4750 | pass 15 | written to `ReaderAnchorGuard`, taken back, held to the end |

**Why the guards work from inside the state.** The emitters read the thread-locals on the thread that emits. Every await in `execute` resumes on `main`'s thread, because the future runs in `block_on`, not on a worker (R3). Each guard is held until `execute` returns, as today.

**On a fatal error,** the state is dropped and the guards clear their cells, as today's early return does.

## R8. Order (FR-009)

**The admitted order equals the list.** `admit` is a stable topological sort that always takes the earliest-listed ready step. An edge only ever runs from an earlier pass to a later one: a read of an earlier write, or an `after` naming an earlier pass. So the base order is the admitted order. The anchors below state real constraints; they don't reorder anything.

| Constraint | Expressed as | Reason |
|---|---|---|
| 1 → 2 | data (Components) | the warning's root selection skips the marked |
| 3 → 4 → 5 → 6 → 7 → 8 → 9 | data (Components, Relationships, GraphAdded) | each reads what the last wrote |
| 10, 13, 14, 20 after the network passes and each other | `after` anchors: 10 after 7, 13 after 11, 14 after 13, 20 after 14 | FR-005: a bad input fails after the same requests as today, and of two bad inputs the same one is reported (*amended at T014*: the first draft anchored only three, each to the pass before it; `measurements/order.md`) |
| 11, 14 after 7 | data (Components) | — |
| 21–24 before `ClosureJoin` | `before: [ClosureJoin]` | the join, which cannot declare reads, reads what each writes (spec 1701). *Amended at T014:* `nix-eval-config` had one too and lost it; the join reads nothing it writes |
| 22 before 23 | data (Components) | spec 1678 FR-002: a Stack-versioned boot library is no longer enrichable |
| 23 before 24 | data (NixpkgsHaskellSummary) | — |

**Ids** avoid the four already used elsewhere (`deduplicate`, `design-source-reconcile`, `root-anchors`, `tier-filter`). A new unit test checks that every pass id is unique across all lists, because C255 names a pass by id alone.

## R9. Predictions (FR-002, SC-002)

- **Documents:** byte-identical everywhere. No pass declares a cataloger input, and none is `may_fail`, so no C255 or C105 entry can appear.
- **`--nix-closure --catalogers=-nix_closure`:** identical to the base commit's.
- **Log lines:** same text, payload and condition. No log line moves relative to another (R2).
- **stderr on the eight scan-ending sites:** identical, including `Caused by:`.
- **Test changes:**
  - the spec 1719 reachability test that follows `run_passes` (`cataloger_reachability.rs:635`), if its needle changes;
  - any test that builds or compares a `PassError` (compile-level only; R5).

  Listed in `measurements/predictions.md` before the code changes.

## R10. Tests and baselines (FR-012)

**A new suite, `tests/pre_join_passes.rs`,** with baselines saved at `9620aa56` before any production change (`WAYBILL_UPDATE_PRE_JOIN_PASSES`). Each case scans once.
- **The eight scan-ending sites:** each records the stderr lines that are not log lines (the error and its chain), the status, and the files written.
- **One control:** every operator input valid at once. It uses `--supplement-cdx`, `--bind-to-source` on a path scan (its WARN), `--pkg-alias`, `--creator`, `--metadata-file`, `--conclude-licenses`, `--project-discovery=root-only` and `--tier`. It records three formats and the group's INFO and WARN lines as a sorted multiset.
- **Two closure cases,** against the stub `nix` (the `tests/common/nix_stub.rs` helper): `--nix-closure --catalogers=-nix_closure`, and `--nix-eval`. Each records three formats and the call log in order.

**The committed suites that already pin each pass** are named per pass in `measurements/steps.md` at T001. The ones known now:
- `supplement_cdx_integration.rs` (14);
- `pkg_alias_binding_us1.rs` and `binding_emission.rs` (10, 11);
- `identifiers_manual.rs` (12);
- `sbom_user_metadata.rs` (13);
- `project_discovery_scope.rs` (18);
- `conclude_licenses.rs` (19);
- `tier_filter_flag.rs` (9);
- `nix_eval_tier.rs` (20, 23);
- the Stack suites (22);
- `workspace_visibility.rs` (17);
- the Nix closure suites (21, 23, 24).

**`scan_ending.sh`** (spec 1719's harness, adapted) compares the base and branch release binaries on the eight sites and their control.

**Mutations (SC-006)** run on those suites and the new unit tests only.

## R11. Timing (SC-007)

The moves add owned moves of configuration values and no per-component work. The async variant adds one boxed future per pass, 24 per scan. No change is predicted. The measurement is the ROCm SDK and one stub `--nix-closure` scan, in 3 alternating rounds, using spec 1719's `timing.sh` adapted.
