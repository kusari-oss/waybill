# Mutations (spec 1691)

`python3 -I -B mutate.py <out>`: one place mutated, the named tests run, the file restored with `cp` and confirmed with `cmp`. A mutation that does not compile, or for which no test ran, stops the script. **13 of 13 caught.**

The first run reported `no_committed_fixture_states_the_builds_version` failing for M3, M4, M11 and M12 as well. That was not those mutations: a failing golden test writes its output beside the golden as `*.actual.json` (ignored by git), M2's run left 33 of them stating the real version, and the sweep read them as fixtures. The sweep now skips `*.actual.json`; M4, M11 and M13 were re-run from a clean tree and their rows below are from that run. M3 and M12's sweep failure in the first run has the same cause; their other failures stand.

| Mutation | Caught by |
|---|---|
| M1 the gate honours the switch in a release build (`choose`) | `version::tests::only_a_debug_build_with_the_switch_states_the_placeholder` |
| M2 `stated()` ignores the switch | 11 `cdx_regression`; `version_placeholder::with_the_switch_…` |
| M3 CycloneDX metadata reads `VERSION` | 11 `cdx_regression`; `with_the_switch_…` |
| M4 `sbom edit` reads `CARGO_PKG_VERSION` | `one_build_states_one_version` |
| M5 `-dev` appended to the released version | 4 of `version_development`, including the ordering test and this build's own `--version` |
| M6 a clean exact tag is ignored | `the_tag_at_head_decides_only_when_the_tree_is_clean`, `a_stable_tag_that_disagrees_…` |
| M7 `spdx_regression` loses the placeholder | 11 `spdx_regression` |
| M8 the changelog check accepts a heading twice | `release_gates::unreleased_has_each_heading_once` (its control) |
| M9 a disagreeing stable tag is accepted | `a_stable_tag_that_disagrees_with_the_manifest_is_an_error_naming_both` |
| M10 a dirty tree still takes the tag | `the_tag_at_head_decides_only_when_the_tree_is_clean` |
| M11 the report reads `CARGO_PKG_VERSION` | `one_build_states_one_version` |
| M12 the SPDX emitters read `VERSION` | 11 `spdx3_regression`; `with_the_switch_…` |
| M13 the fixture sweep ignores the `waybill-<v>` form | `no_committed_fixture_states_the_builds_version` (its ≥34 control), `the_sweep_tells_the_tool_from_a_dependency_…` |

**Not mutation-tested by an automated test:** `stated()` passing `cfg!(debug_assertions)` (a test binary is always a debug build; the release workflow's smoke step and the local release-build run in `experiment.md` cover it), and the build script's git queries (the hand checks in `experiment.md`).

## Raw output

```
== M1 the gate honours the switch in a release build
   tests run=1; Summary [   0.016s] 1 test run: 0 passed, 1 failed, 9499 skipped
   FAILED: waybill::bin/waybill version::tests::only_a_debug_build_with_the_switch_states_the_placeholder
== M2 stated() ignores the switch
   tests run=16; Summary [   6.930s] 5 tests run: 4 passed, 1 failed, 0 skipped | Summary [   0.146s] 11 tests run: 0 passed, 11 failed, 0 skipped
   FAILED: waybill::cdx_regression cdx_regression_apk
   FAILED: waybill::cdx_regression cdx_regression_bazel
   FAILED: waybill::cdx_regression cdx_regression_cargo
   FAILED: waybill::cdx_regression cdx_regression_cmake
   FAILED: waybill::cdx_regression cdx_regression_deb
   FAILED: waybill::cdx_regression cdx_regression_gem
   FAILED: waybill::cdx_regression cdx_regression_golang
   FAILED: waybill::cdx_regression cdx_regression_maven
   FAILED: waybill::cdx_regression cdx_regression_npm
   FAILED: waybill::cdx_regression cdx_regression_pip
   FAILED: waybill::cdx_regression cdx_regression_rpm
   FAILED: waybill::version_placeholder with_the_switch_a_debug_build_states_the_placeholder_and_never_the_real_version
== M3 the CycloneDX metadata builder reads VERSION again
   tests run=16; Summary [   6.895s] 5 tests run: 3 passed, 2 failed, 0 skipped | Summary [   0.148s] 11 tests run: 0 passed, 11 failed, 0 skipped
   FAILED: waybill::cdx_regression cdx_regression_apk
   FAILED: waybill::cdx_regression cdx_regression_bazel
   FAILED: waybill::cdx_regression cdx_regression_cargo
   FAILED: waybill::cdx_regression cdx_regression_cmake
   FAILED: waybill::cdx_regression cdx_regression_deb
   FAILED: waybill::cdx_regression cdx_regression_gem
   FAILED: waybill::cdx_regression cdx_regression_golang
   FAILED: waybill::cdx_regression cdx_regression_maven
   FAILED: waybill::cdx_regression cdx_regression_npm
   FAILED: waybill::cdx_regression cdx_regression_pip
   FAILED: waybill::cdx_regression cdx_regression_rpm
   FAILED: waybill::version_placeholder no_committed_fixture_states_the_builds_version
   FAILED: waybill::version_placeholder with_the_switch_a_debug_build_states_the_placeholder_and_never_the_real_version
== M4 sbom edit reads CARGO_PKG_VERSION again
   tests run=5; Summary [   6.910s] 5 tests run: 3 passed, 2 failed, 0 skipped
   FAILED: waybill::version_placeholder no_committed_fixture_states_the_builds_version
   FAILED: waybill::version_placeholder one_build_states_one_version
== M5 -dev is appended to the released version
   tests run=6; Summary [   0.053s] 6 tests run: 2 passed, 4 failed, 0 skipped
   FAILED: waybill::version_development a_development_build_is_the_next_patch_with_dev
   FAILED: waybill::version_development a_development_build_orders_after_the_release_and_before_the_next
   FAILED: waybill::version_development the_tag_at_head_decides_only_when_the_tree_is_clean
   FAILED: waybill::version_development this_build_reports_what_the_rule_says_for_this_checkout
== M6 a clean exact tag is ignored
   tests run=6; Summary [   0.051s] 6 tests run: 4 passed, 2 failed, 0 skipped
   FAILED: waybill::version_development a_stable_tag_that_disagrees_with_the_manifest_is_an_error_naming_both
   FAILED: waybill::version_development the_tag_at_head_decides_only_when_the_tree_is_clean
== M7 one golden harness loses the placeholder
   tests run=11; Summary [   0.148s] 11 tests run: 0 passed, 11 failed, 0 skipped
   FAILED: waybill::spdx_regression apk_byte_identity
   FAILED: waybill::spdx_regression bazel_byte_identity
   FAILED: waybill::spdx_regression cargo_byte_identity
   FAILED: waybill::spdx_regression cmake_byte_identity
   FAILED: waybill::spdx_regression deb_byte_identity
   FAILED: waybill::spdx_regression gem_byte_identity
   FAILED: waybill::spdx_regression golang_byte_identity
   FAILED: waybill::spdx_regression maven_byte_identity
   FAILED: waybill::spdx_regression npm_byte_identity
   FAILED: waybill::spdx_regression pip_byte_identity
   FAILED: waybill::spdx_regression rpm_byte_identity
== M8 the changelog check accepts a heading twice
   tests run=32; Summary [   1.993s] 32 tests run: 31 passed, 1 failed, 0 skipped
   FAILED: waybill::release_gates unreleased_has_each_heading_once
== M9 a stable tag that disagrees with the manifest is accepted
   tests run=6; Summary [   0.051s] 6 tests run: 5 passed, 1 failed, 0 skipped
   FAILED: waybill::version_development a_stable_tag_that_disagrees_with_the_manifest_is_an_error_naming_both
== M10 a dirty tree still takes the tag
   tests run=6; Summary [   0.052s] 6 tests run: 5 passed, 1 failed, 0 skipped
   FAILED: waybill::version_development the_tag_at_head_decides_only_when_the_tree_is_clean
== M11 the report reads CARGO_PKG_VERSION again
   tests run=5; Summary [   6.938s] 5 tests run: 3 passed, 2 failed, 0 skipped
   FAILED: waybill::version_placeholder no_committed_fixture_states_the_builds_version
   FAILED: waybill::version_placeholder one_build_states_one_version
== M12 the SPDX emitters' version reads VERSION again
   tests run=16; Summary [   6.919s] 5 tests run: 3 passed, 2 failed, 0 skipped | Summary [   0.148s] 11 tests run: 0 passed, 11 failed, 0 skipped
   FAILED: waybill::spdx3_regression apk_byte_identity
   FAILED: waybill::spdx3_regression bazel_byte_identity
   FAILED: waybill::spdx3_regression cargo_byte_identity
   FAILED: waybill::spdx3_regression cmake_byte_identity
   FAILED: waybill::spdx3_regression deb_byte_identity
   FAILED: waybill::spdx3_regression gem_byte_identity
   FAILED: waybill::spdx3_regression golang_byte_identity
   FAILED: waybill::spdx3_regression maven_byte_identity
   FAILED: waybill::spdx3_regression npm_byte_identity
   FAILED: waybill::spdx3_regression pip_byte_identity
   FAILED: waybill::spdx3_regression rpm_byte_identity
   FAILED: waybill::version_placeholder no_committed_fixture_states_the_builds_version
   FAILED: waybill::version_placeholder with_the_switch_a_debug_build_states_the_placeholder_and_never_the_real_version
== M13 the fixture sweep does not look for the tool's version
   tests run=5; Summary [   5.950s] 5 tests run: 3 passed, 2 failed, 0 skipped
   FAILED: waybill::version_placeholder no_committed_fixture_states_the_builds_version
   FAILED: waybill::version_placeholder the_sweep_tells_the_tool_from_a_dependency_at_the_same_version
--- re-run of M4, M11, M13 after the sweep fix ---
== M4 sbom edit reads CARGO_PKG_VERSION again
   tests run=5; Summary [   6.828s] 5 tests run: 4 passed, 1 failed, 0 skipped
   FAILED: waybill::version_placeholder one_build_states_one_version
== M11 the report reads CARGO_PKG_VERSION again
   tests run=5; Summary [   6.838s] 5 tests run: 4 passed, 1 failed, 0 skipped
   FAILED: waybill::version_placeholder one_build_states_one_version
== M13 the fixture sweep does not look for the tool's version
   tests run=5; Summary [   5.919s] 5 tests run: 3 passed, 2 failed, 0 skipped
   FAILED: waybill::version_placeholder no_committed_fixture_states_the_builds_version
   FAILED: waybill::version_placeholder the_sweep_tells_the_tool_from_a_dependency_at_the_same_version
```
