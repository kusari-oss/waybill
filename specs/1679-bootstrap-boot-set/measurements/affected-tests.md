# Spec 1679 T002: tests that scan a closure with a bootstrap GHC

Recorded before any code change (`7cc994c4`). For each file: its tests, and the assertions that pin an exact set or count (`assert_eq!` on a `len()`, a set, or a literal count). T010 reconciles any that change after T008, each with an explanation.

## `waybill-cli/tests/bootstrap_only_reach.rs`

Tests: m1672_a_build_only_the_bootstrap_compiler_built_is_not_statically_linked m1672_a_package_the_project_compiler_also_built_is_unchanged 

```
```

## `waybill-cli/tests/bootstrap_boot_scope.rs`

Tests: the_fixture_holds_both_compilers_boot_libraries bootstrap_boot_libraries_are_excluded_in_cyclonedx bootstrap_boot_libraries_are_build_typed_in_spdx23 bootstrap_boot_libraries_are_build_scoped_in_spdx3 project_boot_libraries_are_unscoped_in_every_format without_the_closure_no_boot_library_is_marked the_edge_set_is_the_same_in_every_format 

```
```

## `waybill-cli/tests/boot_library_edges.rs`

Tests: base_depends_on_ghc_prim_in_every_format every_boot_library_carries_c245 an_edge_reaches_the_version_its_release_ships a_present_store_output_changes_nothing without_the_closure_nothing_changes boot_library_edges_are_complete edges_into_excluded_members_are_build_dependencies_in_spdx23 added_purls_match_the_measurement no_added_boot_library_is_an_orphan added_libraries_have_their_peers_shape m1720_unread_contents_are_a_completeness_reason 

```
238:    assert_eq!(compilers, BTreeSet::from(["ghc-9.10.3", "ghc-binary-9.8.4"]), "{boots:?}");
```

## `waybill-cli/tests/closure_resolved_tier.rs`

Tests: p2_evaluated_package_is_build_whatever_c214_says p3_unevaluated_repository_package_is_not_lifted r1_the_graph_does_not_hang_off_design t1_tier_design_only_excludes_the_retiered_components b1_declared_boot_library_is_build s1678_closure_wins_over_eval s1678_closure_wins_over_stack b2_synthesised_boot_library_stays_build b3_unresolved_component_stays_design b4_bootstrap_boot_library_stays_build 

```
137:    assert_eq!(hits.len(), 1, "{purl}: {hits:#?}");
251:    assert_eq!(design_reachable, 1, "{:?}", components(cdx).iter().filter(|c| is_design(c)).map(|c| &c["purl"]).collect::<Vec<_>>());
```

## `waybill-cli/tests/compiler_advisory_identity.rs`

Tests: c249_names_every_compiler_in_all_formats c249_compilers_match_c219 each_compiler_keeps_its_own_version no_ghc_no_c249 non_closure_scan_has_no_c249 component_identities_unchanged 

```
```

## `waybill-cli/tests/ghc_boot_libraries_db.rs`

Tests: ghc_boot_libraries_match_every_available_package_db a_disagreement_is_reported only_a_ghc_store_path_names_a_release 

```
40:        assert_eq!(f.len(), 5, "malformed table line {line:?}");
208:    assert_eq!(disagreements("0.0.1", &db(&[(a, "1.1"), (b, "2.0")]), &rows).len(), 1);
209:    assert_eq!(disagreements("0.0.1", &db(&[(a, "1.0")]), &rows).len(), 1);
210:    assert_eq!(disagreements("0.0.1", &db(&[(a, "1.0"), (b, "2.0"), (win, "3.0")]), &rows).len(), 1);
```

## `waybill-cli/tests/nix_closure_boot_versions.rs`

Tests: design_tier_base_takes_the_project_compilers_version bootstrap_member_edge_points_at_its_own_compilers_base a_library_both_compilers_ship_identically_is_one_component win32_is_never_versioned_on_linux a_member_built_by_both_compilers_depends_on_both_versions no_versionless_twin_remains closure_only_scan_versions_boot_libraries os_string_is_not_compiler_supplied_on_966 the_scope_exemption_uses_the_exact_set without_a_closure_the_union_rule_still_applies an_unknown_compiler_changes_nothing_and_says_so c219_names_both_compilers_and_the_table_date no_c219_without_a_closure no_c219_on_a_closure_without_haskell c219_present_on_a_closure_only_scan 

```
140:    assert_eq!(found.len(), 1, "exactly one {purl}; document holds {:?}", purls(cdx));
305:    assert_eq!(stm.len(), 1, "one stm: {stm:?}");
317:    assert_eq!(win32.len(), 1, "{win32:?}");
401:    assert_eq!(os.len(), 1, "{os:?}");
408:    assert_eq!(process.len(), 1, "{process:?}");
438:    assert_eq!(os.len(), 1, "{os:?}");
448:    assert_eq!(base.len(), 1);
460:    assert_eq!(base.len(), 1, "{base:?}");
481:    assert_eq!(v["compilers"].as_object().unwrap().len(), 2);
485:    assert_eq!(v["schema"], 1);
```

## `waybill-cli/tests/whole_boot_set.rs`

Tests: m1674_a_shipping_project_compiler_brings_its_whole_set m1674_a_compiler_outside_the_runtime_closure_adds_nothing m1674_a_closure_without_the_compiler_member_is_unchanged 

```
```

## `waybill-cli/src/resolve/boot_library_edges.rs` (unit tests)

`joined()` puts `ghc-binary-9.8.4` in `seen`, so its users also run the new step:

```
604:    fn joined() -> ClosureCompilers {
631:    fn m1674_a_shipping_project_compiler_brings_its_whole_set() {
632:        let (c, s) = run(member(None, Some(ScopeEvidence::RuntimeClosure)), &joined());
656:        let (_, s) = run(member(None, Some(ScopeEvidence::ReachabilityWalk)), &joined());
661:    fn m1674_a_compiler_outside_the_artifact_adds_nothing() {
662:        let (c, s) = run(member(Some(ArtifactPresence::NotInArtifact), Some(ScopeEvidence::RuntimeClosure)), &joined());
670:    fn m1674_role_only_evidence_adds_nothing() {
672:            let (_, s) = run(member(None, e), &joined());
680:    fn m1674_a_component_merely_named_ghc_selects_nothing() {
681:        let mut cc = joined();
```

## T004 and T007 controls (before T008)

- `s1679_a_bootstrap_compiler_brings_its_whole_set` (unit) failed, as it should: `missing: ["pkg:hackage/Cabal-syntax@3.10.3.0", "pkg:hackage/Cabal@3.10.3.0", …]`. The four "adds nothing" unit tests passed. They are controls, and their teeth come from the T009 mutations.
- `s1679_the_bootstrap_set_is_build_only_in_all_formats` (end to end, `nix_closure_boot_versions`) failed, as it should: `pkg:hackage/Cabal@3.10.3.0 is added: {}`.
- Before T008, that fixture's `--nix-closure` scan holds exactly two `ghc-binary-9.8.4` components: `base@4.19.2.0` and `ghc-prim@0.11.0`. Measured by dumping the scan with `WAYBILL_1671_DUMP`. They are the test's `BOOTSTRAP_BEFORE_1679`.

## T010: reconciliation after T008

After T008, the full suite ran 9632 tests: 9628 passed and 4 failed. Each failure was checked against the predicted change: the bootstrap compiler's absent libraries are added under its label, plus the edges and counts those additions imply. Each assertion was then updated to the new exact value, not loosened.

| test | before | after T008 | explanation | new assertion |
|---|---|---|---|---|
| `resolve::boot_library_edges::tests::m1674_a_shipping_project_compiler_brings_its_whole_set` | asserted 9.8.4's `Cabal@3.10.3.0` is absent | present | `joined()` puts `ghc-binary-9.8.4` in `seen`, so the step adds its set | exactly one `Cabal@3.10.3.0`, labelled `ghc-binary-9.8.4`, no scope evidence (it is not spec 1674's `compiler-output-present`) |
| `boot_library_edges::added_purls_match_the_measurement` (spec 1655) | the libraries spec 1655 added | those plus 27 more | the 27 are 9.8.4's 37 linux libraries minus the 10 the fixture holds: 2 present before spec 1655 (`base@4.19.2.0`, `stm@2.5.3.1`) and 8 spec 1655 adds (`array`, `directory`, `ghc-bignum`, `ghc-prim@0.11.0`, `mtl`, `pretty`, `rts`, `time`). Computed from the two tables and the test's constants | spec 1655's set is unchanged once the 27 (`SPEC_1679_ADDED`) are excluded, and each of the 27 is present under `ghc-binary-9.8.4` |
| `nix_closure_boot_versions::bootstrap_member_edge_points_at_its_own_compilers_base` | only `waybill-fixture-boottool` depends on `base@4.19.2.0` | boottool plus 26 others | the 26 are added `ghc-binary-9.8.4` libraries whose table dependencies include `base` (FR-004: each is itself build-only) | boottool and exactly 26 others, each labelled `ghc-binary-9.8.4` |
| `compiler_advisory_identity::component_identities_unchanged` | baseline plus C249 and spec 1671's C203 | 26 extra components | the 26 are derived independently from 9.2.4's 35 linux libraries minus the 9 the baseline holds, each `ghc-binary-9.2.4` / `bootstrap-compiler` / tier `build` | the extras are pinned to 26, each checked for label, C203 and tier, then added to the expected value. A changed present component would still fail the equality |

After these updates the suite ran 9632 tests: 9632 passed, 56 skipped.

## T011: without `--nix-closure`

`bootstrap_boot_scope::without_the_closure_no_boot_library_is_marked` scans the same fixture without the closure tier, and passed unchanged after T008. The step is closure-only by its call site in `cli/scan_cmd.rs` (`matches!(nix_closure, Some(Ok(_)))`). The unit test `s1679_without_a_bootstrap_compiler_nothing_is_added` covers a closure with no bootstrap compiler.
