# Spec 1716 T018: mutations

**Script:** `measurements/mutate.py`. Each mutation is one or more exact-string edits to `waybill-cli/src/scan_fs/test_scope.rs`, and each anchor occurs once. The script runs this spec's tests (`test(/test_scope::/) | binary(framework_library_scope)`), restores the file by copy and checks it byte for byte. A mutation counts as killed when nextest reports at least one failed test.

**Result:** 10 of 10 killed. The restored tree passes 53 of 53.

| ID | Mutation | Killed by |
|---|---|---|
| a | the beside check removed | `s1716_not_beside`, `s1716_copies`, `s1716_us1_owned_not_beside_copies_and_plain_libraries_are_unchanged`, `s1716_beside_means_beside_a_test_scoped_program`, `s1716_copies_sharing_a_purl_are_scoped_together` |
| b | the owner check removed | `s1716_owned`, `s1716_us1_owned_not_beside_copies_and_plain_libraries_are_unchanged`, `s1716_an_owned_or_os_owned_library_is_not_a_candidate` |
| c | `is_target` removed | `s1716_a_truncated_path_list_is_not_a_candidate` |
| c2 | `is_target` and the OS-owned check both removed | the same, and `s1716_an_owned_or_os_owned_library_is_not_a_candidate` |
| d | programs allowed | `s1716_the_step_never_takes_a_program` |
| e | the runner-evidence check removed | `s1716_no_inputs`, `s1716_us1_owned_not_beside_copies_and_plain_libraries_are_unchanged`, `s1716_programs_and_libraries_without_evidence_are_never_candidates` |
| f | `hold_fixpoint` skipped | `s1716_runtime_link`, `s1716_runtime_name`, `s1716_us1_runtime_evidence_holds_the_runner_library`, `s1716_copies_sharing_a_purl_are_scoped_together`, `s1716_runtime_evidence_holds_a_framework_library` |
| g | Development instead of Test | 7 tests, including `s1716_us1_and_us2_the_rdctst_shape` |
| h | the C226 key always emitted | 12 tests, including spec 1715's `s1715_c226_is_unchanged_without_a_naming_rule` |
| i | the rule left out of `scoped_by_this_feature` | 6 tests, including `s1716_us1_and_us2_the_rdctst_shape` |

## What the first runs found

**Run 1 had (d) survive and (f) fail to compile.**
- **(d):** in `apply`, spec 1706's per-component rule runs first. It scopes every runner-carrying program that no OS package owns, and this step skips anything already scoped. So through `apply`, the step's own "libraries only" check cannot be observed today. The check stays, because the rule's contract should not depend on step order, and `s1716_the_step_never_takes_a_program` now calls the step directly, with a positive control.
- **(f):** the replacement map had no element type. A build failure is not a kill. The mutation now names the type.

**Run 2 had (c) removing two checks at once.** It was killed only by the OS-owned test, while T018 names `is_target` alone. `is_target` is false for a truncated path list, a path outside the scan root, or an OS-owned file. So the explicit OS-owned check only gives the debug event its `os-owned` label (a mutation of that check alone changes nothing but the label, and no test reads events). `s1716_a_truncated_path_list_is_not_a_candidate` covers the case only `is_target` catches, and (c) now mutates `is_target` alone.
