# Mutations (T019, SC-005)

`mutate.py`, spec 1723's runner. Each mutation is an exact-string edit; every anchor occurs once.

**The subset:**
- the binary's and libraries' unit tests (`waybill-common`'s included);
- the format goldens;
- the suites named for CMake, installed libraries, library identity, `--tier`, the mapping doc, lifecycles, `sbom edit`, TheRock, test scope, Bazel and the binary ownership specs.

A mutation that survives the subset runs once more against the whole workspace. Files are restored by copy and checked byte for byte.

**Scope:** new logic only, per the maintainer's guidance:
- the refusal;
- the annotation-map check;
- the category methods and mappings;
- `--tier`;
- the catalog test in both directions;
- the setter guard;
- conversions whose shape changed: prefix checks that became variant lists, and a sort key.

One-for-one type changes, already pinned by tests and committed documents, are not mutated.

## Results

**20 mutations, 20 killed.** `s2` survived run 1, got a test, and was killed in run 2.

- **Run 1** (`mutate-run1.txt`): the restored tree passed 7,428 of 7,428.
- **Run 2** (`mutate-run2.txt`): the restored tree passed 7,429 of 7,429.

| Id | Mutation | Failing tests | Killed by |
|---|---|---|---|
| f1 | `FromStr` accepts unknown text as the first value | 6 | both refusal tests, the mechanism tests, the two `sbom edit` text-form tests for unknown tiers |
| f2 | one value's text changed (C16 `high` → `hi`) | 2 | the catalog test; the component round trip |
| m1 | `extra_annotations` without the check | 1 | `s1954_an_unknown_source_mechanism_is_refused` |
| m2 | a non-string mechanism passes | 1 | the same |
| m3 | a custom key is refused | 1 | `s1954_a_custom_annotation_key_is_kept` |
| c1 | `is_binary`: cargo-auditable moved out | 2 | `s1954_the_binary_evidence_kinds`; `s1648_each_kind_has_its_decided_technique` |
| c2 | `is_archive_file`: ipk-file moved out | 2 | `t032_dispatcher_dedup_installed_db_wins_over_archive_file`, `t032b_…` |
| c3 | `binary_kind_technique`: dynamic-linkage given manifest analysis | 2 | `s1648_a_record_absorbs_the_newly_binary_kinds`; `s1648_each_kind_has_its_decided_technique` |
| c4 | `cdx_phase`: deployed → post-build | 31 | the vocab test, lifecycle tests, 4 CycloneDX format goldens, 7 ownership-spec baselines |
| c5 | `spdx3_sbom_type`: build → none | 3 | the vocab test; two lifecycle tests |
| c6 | `sbom edit`'s text form loses `runtime` | 1 | `tier_to_spdx3_sbomtype_iri_returns_correct_iri_for_each_tier` |
| t1 | `--tier=source-and-binary` also keeps analyzed | 1 | `apply_tier_filter_source_and_binary_keeps_source_only` (pins #1982's behaviour) |
| k1 | a value added to a type alone | 1 | `s1954_each_vocabulary_equals_its_catalog_row` |
| k2 | a value removed from a row alone | 1 | the same |
| g1 | a reader writes the key raw (Bazel) | 1 | `s1954_production_writes_the_mechanism_only_through_its_setter` |
| s1 | compile candidates: externalproject ranked with fetchcontent | 1 | `compile_candidates_follow_the_rule_kind` |
| s2 | fetch attach: plain `cmake-fetchcontent` not a declaration | survived run 1; 1 in run 2 | `s1954_the_cmake_declarations_are_these_six`, added |
| s3 | CMake fetches: externalproject not a fetch | 1 | `cmake_fetch_wrappers::w23_a_wrapped_fallback_merges_into_the_submodule` |
| s4 | test scope: a package config not an installed library | 2 | two `llvm_runtime_ownership` cases |
| s5 | library identity: the record mechanism unfiltered | 1 | `s1645_what_is_not_a_finding` |

## The survivor

- **s2.** `is_cmake_declaration` used a prefix check, `cmake-fetchcontent*`, so the plain `cmake-fetchcontent` that a build tree records (spec 1653) counted. The conversion kept it in the variant list, but no test reached it. `s1954_the_cmake_declarations_are_these_six` now checks every `SourceMechanism`: exactly six are declarations, and a component with no mechanism is not.
