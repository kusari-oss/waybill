# Spec 1679 T009: mutations of `add_bootstrap_sets`

Each mutation edited `waybill-cli/src/resolve/boot_library_edges.rs`. After each run the file was restored with `cp` from a saved copy and `touch`ed, and `cmp` confirmed it byte-identical. Each run covered the 7 `s1679` tests (6 unit, 1 end to end). Before mutating, all 7 passed.

| mutation | change | tests that fail |
|---|---|---|
| M1 | the step returns 0 first (adds nothing) | `s1679_a_bootstrap_compiler_brings_its_whole_set`, `s1679_the_bootstrap_set_is_build_only_in_all_formats` |
| M2 | no `held` check (purls a component holds are added again) | `s1679_a_held_purl_is_not_duplicated_or_changed`, `s1679_the_bootstrap_set_is_build_only_in_all_formats` |
| M3 | no `bootstrap` filter (any non-project compiler gets its set) | `s1679_a_non_bootstrap_compiler_is_not_given_its_set` |
| M4 | no project exclusion (a bootstrap release that is the project's compiler gets its set) | `s1679_a_bootstrap_release_that_is_the_project_compiler_is_not_bootstrap` |

M3 had no catching test when tasks were written (analysis U3): every test's only non-bootstrap compiler was the project's, which M4's check already excludes. `s1679_a_non_bootstrap_compiler_is_not_given_its_set` was added for it.
