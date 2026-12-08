# Existing tests and committed goldens (T017)

## Predictions (written before running the suites)

**Tests that plant a static-library-shaped `ar` file** (8 bytes, `!<arch>\n`, named `.a`). Each such file is now a static-library component, with a package edge when a record lists it.

| Test | Prediction |
|---|---|
| `installed_lib_targets.rs` (`us1_tree`: `libops.a`, `libwaybill-fixture-e-core.a`) | **passes.** Its assertions check what records list (source files, C18, C225 counts), which this spec does not change. |
| `installed_record_scope.rs` `i09_…` | **passes.** It checks the record's source files and scope. Its byte-identity golden (`ctl-golden`) plants an ELF library only, so it is unchanged. |
| `scan_therock_last_orphans.rs` `l8_the_linking_projects_submodule_owns_the_edge` | **fails.** With `Lib::Present`, `libwaybill-fixture-sdk.a` becomes a component that depends on its record through spec 1705's file-to-package edge, so two components point into the record where the test expects one. Production code already treats such an edge as a file of the package, not a dependent (`cmake_link_attach::depended_on`). The fix is to the test: count edges from components that are not the record's own files. |
| other `scan_therock_last_orphans.rs` tests with `Lib::Present` | pass, unless they also count edges into the record. |

**Tests whose `ar` files are packages** (`ipk_m190_parity.rs`, `ipk_yocto_reader_fixes.rs`, `os_readers_on_trait.rs`, `five_readers.rs`): **unchanged.** Each holds a `debian-binary` member.

**Committed format and corpus goldens: unchanged.**
- No cached corpus target holds an `ar` file (research R2, `probe/count_ar.py`).
- No committed golden has a soname stand-in whose name a shipped file declares as its own `DT_SONAME`, or identical binary copies in one directory. This is checked by running the golden suites, not assumed.

## Measured (`cargo nextest run --workspace --no-fail-fast`)

`10423 tests run: 10417 passed (1 slow), 6 failed, 57 skipped`. **Every prediction above failed in some way:** `l8` passed (its edge count does not include the archive's file-to-package edge), and six tests nobody predicted failed. Each is explained below, and each disposition is either a revert of an unneeded change or a test updated to this spec's rule.

| Test | Cause | Disposition |
|---|---|---|
| unit `object_files_are_dropped_as_build_intermediates`; `scan_binary::object_files_skipped_at_walker` | Both plant an **ELF** named `.a`. The implementation had narrowed v4 Fix 3 to `.o`, which this spec does not need (a real `ar` never reaches that check). | **Reverted the narrowing.** v4 Fix 3 is unchanged. The test `s1709_us2_a_binary_named_dot_a_is_kept` was removed with it. |
| `scan_binary::linkage_evidence_dedups_across_parent_binaries`, `py_suffix_does_not_over_match` | Each plants identical copies of one host binary in one directory as a convenience; they are now folded (US3). Neither test is about copies. | Each copy gets a distinct trailing tag (`copy_tagged`), keeping the paths and the tests' intent. |
| `scan_determinism::d7_same_bytes_different_names_are_two_files` | It pins the pre-1709 rule ("as before this feature"): identical bytes under two names in one directory are two files. FR-006 changes exactly this. | Renamed `d7_same_bytes_different_names_in_one_directory_are_one_file`: one component named by the lexically smaller path. Repeatability and the nested tree are still checked. |
| `binary_symlink_identity::us2_partial_resolution_keeps_the_soname_for_the_rest` | `tool2` needs `libwaybill-fixture-y.so.2` with no RUNPATH, and the y file declares that `DT_SONAME`: #1915's exact case. | Renamed `us2_a_pair_both_routes_miss_resolves_by_dt_soname`: an edge in three formats and no soname component. The case where the stand-in remains is `soname_external`. |

The ipk/package tests, `installed_lib_targets.rs` and `installed_record_scope.rs` (including its byte-identity golden) passed, as predicted. The format goldens passed. Corpus goldens are `#[ignore]`d locally and are checked by the corpus run (T021).

## Corpus run (T021)

`public-corpus.yml`, run 48182822936, `regen_goldens=true`. Scanned commit `e93e8c4d` (the branch's HEAD). All 28 targets regenerated. "None — every regenerated golden is byte-identical to the committed one", as predicted, including the container image `image-postgres16`.
