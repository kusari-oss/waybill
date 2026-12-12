# Data model: Cataloger pass hooks, part 3b-1

## `PreJoinState` (new, `cli/pre_join_passes.rs`)

`PassState` with `PLACE = Place::Command`, `ASYNC = true`, `INPUTS = []`, `Saved = ()` (no pass is `may_fail`).

**Filled before the list** (its `START`):

| Field | Resource | From |
|---|---|---|
| `components`, `relationships` | Components, Relationships (reused) | the scan result |
| `failures` | Failures (reused) | the scan result's `cataloger_failures` |
| `root_path`, `scan_mode` | Root, ScanMode (reused) | `execute` |
| `scan_target_coord`, `target_name`, `scan_target_kind` | ScanTarget (reused) | `execute` |
| `root_config` | RootConfig (reused, spec 1719) | the root flags |
| `closure` | ClosureConfig (reused, spec 1719) | `--nix-closure` etc. |
| `offline` | Offline (new) | `--offline` |
| `enrichment: EnrichmentInputs` | Enrichment (new) | see below |
| `tier` | TierConfig (reused) | `--tier` |
| `alias_flags` | AliasFlags (new) | `--pkg-alias` values; the pass still reads `WAYBILL_PKG_ALIAS` itself, as `build_pkg_alias_map` does |
| `bind: BindConfig` | BindConfig (new) | `--bind-to-source`, and whether `--image` was given |
| `identifier_inputs` | IdentifierInputs (new) | `--image`, the registry digest, `--keep-credentials-in-identifiers`, the manual identifiers (precomputed, R2) |
| `extracted_image: Option<ExtractedImage>` | ExtractedImage (new) | moved in; taken back after the list (R4) |
| `metadata_inputs` | MetadataInputs (new) | `--creator`, `--annotator`, `--annotation-comment`, `--metadata-comment`, `--scan-target-name`, `--metadata-file` |
| `supplement_path` | SupplementPath (new) | `--supplement-cdx` |
| `declared_root_anchors`, `non_runtime_declared_anchors` | RootAnchors (reused) | the scan result |
| `project_discovery` | ProjectDiscoveryConfig (new) | `--project-discovery` |
| `haskell_parse_summary` | HaskellParseSummary (new) | the scan result; amended by pass 18 |
| `conclude_licenses` | ConcludeLicenses (new) | `--conclude-licenses` |
| `nix_eval_flags` | NixEvalFlags (new) | `--nix-allow-ifd`, `--nix-eval`, `--nix-eval-system`, `--nix-eval-timeout-secs`, the IFD policy |
| `nixpkgs: NixpkgsConfig` | NixpkgsConfig (new) | `--nixpkgs-timeout-secs`, `--no-nixpkgs-haskell`, `--no-nixpkgs-haskell-closure` |
| `exclude_set` | Exclusions (new) | moved in; taken back (R4) |
| `nix_closure`, `closure_system` | NixClosure (reused), ClosureSystem (new) | the closure read's destructure |

**`EnrichmentInputs`** holds:
- the `EnrichConfig` from `resolve_enrich_sources`;
- the deps.dev client and source, both built before the list as today and taken back after it (the join and later code use them);
- `include_declared`;
- `clearly_defined: fn(bool) -> ClearlyDefinedSource`, which is `ClearlyDefinedSource::new` in production. A unit test points it at a mock with `CdDiskCache::disabled()`, so it touches no cache directory (R6). That needs `ClearlyDefinedSource::with_parts` to become `pub(crate)`.

**Network passes** also carry `switches: &'static [Switch]` (contract), which is data for the pass and is not a resource.

**Written by passes:**

| Field | Resource | Pass |
|---|---|---|
| `enrichment_outcome: { degraded: Option<String>, skips: LinkMappingSkips }` | EnrichmentOutcome | 3, 7 |
| `graph_added: usize` | GraphAdded | 5 |
| `pkg_alias_map` | PkgAliasMap | 10 |
| `bind_source: Option<SourceSbomContext>` | BindSource | 11 |
| `identifiers` | Identifiers | 12 |
| `user_metadata: Option<UserMetadata>` | UserMetadata | 13 |
| `supplement_guard: Option<InstalledSupplementGuard>` | SupplementGuard | 14 |
| `reader_anchor_guard: Option<ReaderAnchorGuard>` | ReaderAnchorGuard | 15 |
| `anchor_seed_candidates`, `submodule_anchors` | AnchorSeedCandidates, SubmoduleAnchors (reused) | 15 |
| `project_discovery_outcome: (mode, dropped)` | ProjectDiscovery | 18 |
| `nix_eval_config: Option<TierConfig>` | NixEvalConfig | 20 |
| `closure_compilers` | ClosureCompilers (reused) | 21 |
| `stack_applied` | StackApplied | 22 |
| `nixpkgs_haskell_summary` | NixpkgsHaskellSummary | 23 |

`user_metadata` is an `Option` only because the state exists before pass 13 runs. It is always `Some` after the list (or the scan has ended), and `execute` takes it with `expect` naming the pass.

**New `Resource` variants (28):** Offline, Enrichment, EnrichmentOutcome, GraphAdded, AliasFlags, BindConfig, PkgAliasMap, BindSource, IdentifierInputs, ExtractedImage, Identifiers, MetadataInputs, UserMetadata, SupplementPath, SupplementGuard, ReaderAnchorGuard, ProjectDiscoveryConfig, ProjectDiscovery, HaskellParseSummary, ConcludeLicenses, NixEvalFlags, NixEvalConfig, NixpkgsConfig, Exclusions, ClosureSystem, StackApplied, NixpkgsHaskellSummary, and LayerPaths if pass 16 is better served by the map alone than by the image (settled at T006; otherwise 27).

## Interface changes (`scan_fs/catalog/passes.rs`)

| Item | Change |
|---|---|
| `PassState` | `const ASYNC: bool = false;` |
| `Pass` | `fn is_async(&self) -> bool { false }`; `fn run_async<'a>(&'a self, state: &'a mut S) -> PassFuture<'a>`, whose default is a ready future of `run` |
| `PassFuture<'a>` | `Pin<Box<dyn Future<Output = Result<(), PassError>> + 'a>>` |
| `AdmissionError` | `AsyncPassAtSyncPlace { pass }` |
| `run_passes_async` | new; `run_passes`' bookkeeping, moved into shared helpers |
| `PassError` | `original: Option<anyhow::Error>`; `fatal_from(anyhow::Error)`; `into_anyhow(self)`; no `Clone`; `PartialEq` by hand (kind, message) |

## The list (`PRE_JOIN_PASSES`)

The 24 passes of research R1, in that order, then `Step::Point(FixedPoint::ClosureJoin)`.

## Validation rules

- **`admit`:**
  - the list is admitted, in exactly the listed order (unit test);
  - an async pass in a state with `ASYNC = false` is refused (unit test);
  - every pass id is unique across all five lists (unit test).
- **`run_passes_async`:**
  - a fatal error stops the list and records nothing;
  - `into_anyhow` returns the original error with its chain (unit tests, with `run_passes` behaviour as the control).
- **After the list:**
  - `execute` takes back `extracted_image`, `exclude_set`, the deps.dev client and source, and both guards;
  - it holds the guards until it returns;
  - it computes `non_closure_compilers`;
  - it runs the closure join inline, then part 3a's list.
