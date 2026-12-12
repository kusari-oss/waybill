# The group at the base (T001)

`waybill-cli/src/cli/scan_cmd.rs` at `d94b93ab`, lines 5456–6365. Research R1's table holds: 24 passes, 2 points, in that order. Each step below names what it becomes.

## Steps

| Lines | Step | Becomes |
|---|---|---|
| 5456–5466 | `warn_if_root_heuristic_outranked` (logs; `--nix-closure`, not offline) | stays inline, before the list |
| 5468–5479 | `closure_root_contents_verdict` → `anyhow::bail!` | `root-contents-verdict` (fatal) |
| 5501 | `fill_missing_cpes` | `fill-missing-cpes` |
| 5506–5508 | `apply_cpe_map`, when `cpe_map` is `Some` | `cpe-map` |
| 5509–5515 | `apply_root_cpes(...)?`, returns `synthetic_subject_cpes` | `root-cpes` (fatal) |
| 5518 | `record_closure_cpe_sources` | `closure-cpe-sources` |
| 5529 | `let mut scope_exemption_json = None` | summary (C202), after the list |
| 5591–5617 | root override for seeds, `select_root`, `component_root_seeds`, `ecosystems_with_root` | `scope-seeds` |
| 5629–5635 | `boot_libraries` from `nixpkgs_haskell_summary` and `stack_applied.boot_names` | START (`BootLibraries`), derived before the list |
| 5639 | `withdraw_compiler_supplied_scope` | `withdraw-compiler-supplied-scope` |
| 5647–5687 | `added_seeds`, `anchor_seeds`, the `anchor_seed` and `dev_only_main_module` DEBUG events | `propagation-seeds` |
| 5688–5697 | `propagate_non_runtime_scope_seeded` | `propagate-scope` |
| 5727–5734 | `scope_exemption_json` when `boot_libraries` is non-empty | summary (C202) |
| 5741 | `apply_lifecycle_scope_to_edges` | `edge-scope-types` |
| 5771–5789 | runtime evidence; `closure_scope_method = scope_method`; `assign_role_scope` | `role-scope` |
| 5796 | `withdraw_scope_runtime_evidence_contradicts` | `withdraw-runtime-contradicted-scope` |
| 5804–5811 | `retier` and its INFO | `retier` |
| 5821–5837 | `boot_library_edges::apply` (closure only) and its INFO | `boot-library-edges` |
| 5843–5848 | `bootstrap_boot_scope::apply` (closure only) and its INFO | `bootstrap-boot-scope` |
| 5854 | `type_artifact_absent_edges` | `absent-edge-types` |
| 5858–5876 | the scope method's doc-only and lib-links counts; INFO `artifact-presence classification` | summary |
| 5881–5898 | `patches::attribute`, `NixClosureSummary::build`, INFO `patch attribution` | summary |
| 5917–5983 | security declarations (`declarations::run`, `annotate_prose`) | `nixpkgs-declarations` |
| 5993–6021 | `run_resolved(...)?` and the merge | `resolved-phase` (fatal), after `Point(ResolvedPhase)` |
| 6025 | `lost_reader_status` | summary (the exit status) |
| 6033–6047 | `ci_scope::apply`, `test_scope::apply` (→ coverage), `inherit_nested_scope` | `ci-scope`, `test-scope`, `inherit-nested-scope` |
| 6053–6060 | collisions summary | summary |
| 6113 | `apply_tier_filter`, second call | `tier-filter` |
| 6116 | `apply_exclude_scope_filter` | `exclude-scope-filter` |
| 6121–6123 | `count_emitted` (C184) | summary |
| 6143–6164 | INFO `source-provenance references emitted` | summary |
| 6182–6219 | root override; `classify_orphans_pre_emit` | `orphan-reasons` (writes `RootOverride`) |
| 6222–6365 | document-scope values rendered | unchanged, after the list |

## Corrections to the plan

1. **`ScanArgs` is not `Clone`** (`#[derive(Args, Debug)]`), and `ExclusionSet` is not either (`#[derive(Debug, Default)]`). So the state cannot hold copies of them.
   - **The root flags** move into a `RootConfig` (`root_name`, `root_version`, `root_purl_type`, `no_root_purl`, `root_purl`, `root_cpe`) built once.
   - **`apply_root_cpes`** takes `&RootConfig` instead of `&ScanArgs`. It reads only those six fields, and it has one caller (5509), so its logic is unchanged.
   - **`ExclusionSet`** is moved into the state. It is not used after the group, so it is not returned.
2. **Values the code after the group uses**, which `finish()` returns:
   - `components`, `relationships`, `nix_closure`, `closure_contents`, `closure_compilers`;
   - the failure list, `binary_test_inputs_skipped`, `file_tier_options`;
   - `scan_target_coord`, `target_name`, `scan_target_kind`.

   **Moved in and not returned** (unused after): `closure_package_set_available`, `closure_ifd`, `cpe_map`, `anchor_seed_candidates`, `submodule_anchors`, `deselected`, `exclude_set`, `test_scope_inputs`, `exclude_scope`.

   **Not moved:** `nixpkgs_haskell_summary` (only `BootLibraries` is derived from it), `divergence_records` (read only by a summary), `flags` (`Copy`), `offline`.

## Evidence for the summaries that move (R8)

- **C202 and the scope method's counts:** `PropagationSummary`, `RoleScopeSummary` and `ClosureScopeMethod` are written only by `propagate-scope` and `role-scope`. No later step names them.
- **The closure summary:** `NixClosureSummary::build(classified, &patched)` reads the closure read's result and its patches, not `components`.
- **The source-provenance line:** it counts `external_references`. `waybill-cli/src/generate/orphan_reason.rs` names `external_references` once, at line 967, inside its `#[cfg(test)]` module (which starts at line 915). So `orphan-reasons` leaves them alone (`orphan-external-refs.txt`).
- **The exit status:** `cataloger_failures` is written only by the resolved-phase merge (6015) between 6025 and the end of the group.

## The three fatal steps (R3)

- **`closure_root_contents_verdict`** returns `Err(String)`, used as `anyhow::bail!(message)`. The messages, with `{FLAG}` = `--nix-closure-require-root-contents`:
  - `{FLAG}: the closure was not recorded ({reason}), so its root's contents could not be read`
  - `{FLAG}: no closure was taken, so there is no root to read`
  - `{FLAG}: {why}. Its built output must be present in the nix store; build or fetch it first. Nothing was written.`

  The non-strict branches log WARNs; those stay inside the pass.
- **`apply_root_cpes`** errors only through `anyhow!` (`--root-cpe: the selected subject is not in the component set`) and `bail!` (`--root-cpe: this scan has no named subject to give a CPE to. Name it with --root-name (and --root-version) or --root-purl`). No `context`, so no chain.
- **The file tier's `finalize`** (`file_tier/mod.rs` 440–520) returns only `Ok`, so `run_resolved`'s `?` cannot fire from a scan.

## Sites to update (T006)

- **`PassError`:** 25 mentions (`passerror-sites.txt`), in `catalog/passes.rs` (8), `component_passes.rs` (3), `joined_entry_passes.rs` (3) and `package_db/entry_passes.rs` (11). Most are `-> Result<(), PassError>` signatures, which stay. The three struct constructions are `passes.rs:470`, `:734` and `entry_passes.rs:370`.
- **`run_passes(`:** 14 calls (`run-passes-sites.txt`): 3 in production (`package_db/mod.rs:2285`, `scan_fs/mod.rs:839` and `:1678`), the rest in tests.

## Which committed suite exercises each pass (R9; T015's targeted subsets)

| Pass | Suites |
|---|---|
| `root-contents-verdict` | `nix_closure_cataloger`, `closure_binary_contents` |
| `fill-missing-cpes`, `closure-cpe-sources` | `closure_component_cpes`, `closure_declared_cpe`, `closure_secondary_cpe` |
| `cpe-map`, `root-cpes` | `operator_cpe`, `subject_cpe` |
| `scope-seeds`, `propagation-seeds`, `propagate-scope`, `withdraw-compiler-supplied-scope` | `propagation_seeds`, `scope_propagation_ecosystems`, `scope_exemption_record`, `haskell_suppression_scope_m938` |
| `edge-scope-types` | `scope_propagation_ecosystems`, `closure_edges` |
| `role-scope`, `withdraw-runtime-contradicted-scope` | `closure_role_scope`, `closure_runtime_scope` |
| `retier` | `closure_resolved_tier` |
| `boot-library-edges` | `boot_library_edges`, `whole_boot_set` |
| `bootstrap-boot-scope`, `absent-edge-types` | `bootstrap_boot_scope`, `bootstrap_only_reach` |
| `nixpkgs-declarations` | `nixpkgs_declarations` |
| `resolved-phase` | `file_tier_archive_catalogers`, `file_tier_orphan_emit` |
| `ci-scope` | `scan_dot_directory_manifests` |
| `test-scope`, `inherit-nested-scope` | `installed_test_scope`, `test_payload_scope`, `framework_library_scope` |
| `tier-filter` | `closure_tier_filter`, `tier_filter_flag` |
| `exclude-scope-filter` | `closure_role_scope`, `tier_filter_flag` |
| `orphan-reasons` | `orphan_explanations`, `orphan_reason_expand` |

Plus `command_passes` (T002) for all of them. T015 confirms each claim: making the pass a no-op must fail its subset.

## T002's choices, measured at the base

The `filters-with-file-tier` tree (npm runtime and dev packages, a design-tier PyPI requirement, `tools/run.sh`), scanned with `--exclude-scope dev --file-inventory orphan`:

| `--tier` | Components |
|---|---|
| `all` | app, `run`, PyPI `py`, `run.sh` |
| `source-only` | app, `run` |
| `design-only` | PyPI `py` |
| `source-and-binary` | app, `run` |
| no filters | app, `dev`, `run`, PyPI `py`, `run.sh` |

**Every value but `all` removes `run.sh`,** so T002's "a file-tier component survives" cannot hold for any value. INFO shows the two calls: the first `--tier` call drops 1 (`py`), and the second drops 2 (the file tier's). The case uses `source-only`.
