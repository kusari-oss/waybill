# Existing tests and committed goldens (T017)

## Predictions (written before the full suite)

**Searched:**
- the tests that assert C225 `no-package-version` (`installed_lib_targets.rs` only);
- the tests and fixtures that write a `*Config.cmake` deriving a prefix from `${CMAKE_CURRENT_LIST_FILE}` (`installed_record_scope.rs` only, and only `_IMPORT_PREFIX` exported-targets files);
- the cached corpus checkouts (none).

| Test | Prediction |
|---|---|
| `installed_lib_targets::us2_nothing_is_attributed_without_certainty` | **fails.** It asserts C225 `exported-targets` as an exact object. `waybill-fixture-c` has a version file with a computed version (`${V}`), so guard 1 applies: no versionless package, and the object gains `"version-file-present": 1`. `no-package-version` stays 1. Disposition: add the key to the expectation. |
| `installed_lib_targets::the_same_name_rule_stays_within_its_prefix` | passes: guard 2 (`waybill-fixture-x@1.0` under another prefix); `no-package-version` stays 1 |
| `installed_record_scope::i11_test_package_keeps_spec_1533_scope` | passes: the test package has a version file |
| `installed_record_scope` and the others with `consumer-config.cmake` | pass: such configs derive nothing and are filtered before anything counts |
| static-library tests from spec 1709 (`shipped_binaries_complete.rs`) | pass: their `ar` members are not valid ELF, so the region is empty |
| ipk and package `ar` tests | pass: not static libraries |
| format goldens | unchanged: no static library, no versionless CMake package |
| corpus goldens (CI only) | unchanged: no cached target holds an `ar` file (spec 1709 R2) or a self-deriving config. `image-postgres16`'s CMake files are OS-owned. |

## Measured (`cargo nextest run --workspace --no-fail-fast`)

`10459 tests run: 10457 passed (1 slow), 2 failed, 58 skipped`.

| Test | | Disposition |
|---|---|---|
| `installed_lib_targets::us2_nothing_is_attributed_without_certainty` | failed, **as predicted** | `"version-file-present": 1` added to its exact expectation, with a comment citing research R1 |
| unit `installed_lib::tests::classify_name_selects_kind_and_stem` | failed, **not predicted** | It asserted `FooConfig.cmake` is not wanted by the walker, which this spec changes. The search above covered integration tests and fixtures but not unit tests. Moved to the wanted list, with `foo-config.cmake`; `FooConfig.cmake.in` stays unwanted. |

Everything else predicted to pass passed, including `the_same_name_rule_stays_within_its_prefix`, `i11_test_package_keeps_spec_1533_scope`, spec 1709's static-library tests and the format goldens. Corpus goldens are checked by the corpus run (T021).

## Corpus run (T021)

`public-corpus.yml`, run 48207727931, `regen_goldens=true`. The scanned commit is `3afc27c2`, the PR head. All 28 targets were regenerated: "None — every regenerated golden is byte-identical to the committed one", as predicted.
