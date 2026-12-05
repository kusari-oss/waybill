# Baselines (FR-002, SC-000)

Base commit: `03af5fe5`. Written by `waybill-cli/tests/cataloger_inputs.rs` with `WAYBILL_UPDATE_CATALOGER_INPUTS_BASELINE=1` before any file under `waybill-cli/src` changed, then run without the variable: 5 tests run, 5 passed.

## The tree

A git repository built with fixed dates (its commits are the same on every run): a CMake project with one `FetchContent_Declare` by URL, one guarded `FetchContent_Declare` of a repository, and a `file(DOWNLOAD)` list paired with a hash list; `py/requirements.txt`; a pkg-config file under `opt/sdk/lib/pkgconfig/`. With the submodule: `.gitmodules` and a gitlink at `third_party/waybill-fixture-dep` pinned to commit `1111…1111` (40 ones), the repository the guarded fetch names.

## Positive control (FR-013)

`the_tree_with_a_submodule_is_unchanged_and_exercises_all_four_readers` asserts, on the document it compares:

| Reader | Evidence in the baseline |
|---|---|
| git_submodule | `pkg:github/waybill-org/waybill-fixture-dep@1111…`; C222 `pinned: 1` |
| cmake | `pkg:generic/waybill-fixture-fetched@1.0`; C229 `waybill:declared-downloads` (`datasets: 3`); C231 `waybill:cmake-fetch-coverage` with `merged.existing-component: 1`, and `waybill:superseded-declarations` on the submodule's component (the dispatcher's merge ran) |
| pip | `pkg:pypi/waybill-fixture-pylib@1.2.3` |
| installed_lib | `waybill-fixture-a` 1.2.3 (`pkg-config`) |

The first run of the control failed: it looked for C229 under a wrong name. That is the control working; the name was corrected to the one in the document.

Not exercised by the baseline: cmake's own use of the directories (rule 4 of the compile-edge resolver), which needs a build tree. Its control is `cmake_build_tree.rs::an_include_inside_a_submodule_is_an_edge_to_it`.

## PURL types each reader emits (for `covers()`)

| Reader | Types | Source |
|---|---|---|
| pip | `pypi` | baseline; every PURL built in `package_db/pip/` |
| git_submodule | `github`, `gitlab`, `bitbucket`, `codeberg`, `generic` | baseline (`github`); `git_submodule/identity.rs` and `package_db/forge.rs` for the rest |
| cmake | `generic`, `github` | baseline (`generic`); `cmake.rs`, `cmake/fetches.rs` |
| installed_lib | `generic` | baseline |

## Found while saving the baselines

`common::parity::assert_parity` reports gaps on these trees at the base commit, so the baseline tests do not assert parity:

- both trees: A1 PURL and A2 name `cdx 8, spdx23 8, spdx3 5`; A6 hashes `cdx 3, spdx23 3, spdx3 absent`. The count matches the three dataset components.
- without the submodule only: B1 runtime edges `cdx 3, spdx23 3, spdx3 4`; B2 scoped edges `cdx 1, spdx23 absent, spdx3 absent`. The tree's one conditional fetch is the candidate.

Not investigated here; to be checked and filed separately.

## Files

- `git-failing.cdx.json` `56b16ee8f32bce0d7eb1aa623f8a356142c42f5936a7f57c0a2e18026ed04590`
- `git-failing.spdx.json` `fd7f1f95dbf56f8b787c8b7b393175a9cf773b3958f6f2a1a16b1ad379d0996f`
- `git-failing.spdx3.json` `34432234823028c855e4eb115e0c063aeab238bcb9c32ebd8bada8524e356845`
- `git-failing.warnings.txt` `2f2d7a7c5e72a8985e83f0502927d16494032786cc8cd794ccc9640d0cdc6108`
- `git-missing.cdx.json` `56b16ee8f32bce0d7eb1aa623f8a356142c42f5936a7f57c0a2e18026ed04590`
- `git-missing.spdx.json` `fd7f1f95dbf56f8b787c8b7b393175a9cf773b3958f6f2a1a16b1ad379d0996f`
- `git-missing.spdx3.json` `34432234823028c855e4eb115e0c063aeab238bcb9c32ebd8bada8524e356845`
- `git-missing.warnings.txt` `e3f77a17e23fae7e3d1223e1fb8daba6b65f7af844b0ef1ce2de919ad4936fa5`
- `with-submodule.cdx.json` `50143dc575d1fc98b5afcf3ece736c904f090e0120ca181ca4754dc5305ce2fe`
- `with-submodule.spdx.json` `352a0d4dba64e7b9a42b4596db08aba9a93eaae80d072fbab2c258384e937794`
- `with-submodule.spdx3.json` `0f5dd0b7fe2f27787b1e47b0218c664ea2dd063ed4616359099ee6c8bbe775d9`
- `with-submodule.warnings.txt` `01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b`
- `without-submodule.cdx.json` `5ac11b1d6ad76c9c3e170e8634fafcc187e60d99f15f648f6c4b8e2e033dd964`
- `without-submodule.spdx.json` `b31d2e753be5f98722b457adfa272ea9013d76b50e9764fd1d20ea04f41ee8da`
- `without-submodule.spdx3.json` `49b2a14402dc3120377ca2806eed39abbd21f4b54c13d1d2b524413252b94791`
- `without-submodule.warnings.txt` `01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b`
