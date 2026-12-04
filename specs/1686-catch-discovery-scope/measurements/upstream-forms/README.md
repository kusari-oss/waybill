# Upstream CMake's discovery scripts (spec 1686, T002, FR-001b)

**Generated:** 2026-12-04, locally, by configuring `CMakeLists.txt` (here) with CMake 4.5.1 (Homebrew), `-G "Unix Makefiles"`. Configuring and generating were enough; nothing was built or run. The working-directory prefix is masked as `<WORK>`.

**Inputs:**
- `catch_discover_tests(waybill_fixture_catch DISCOVERY_MODE PRE_TEST)`, with Catch2's `extras/Catch.cmake` and `extras/CatchAddTests.cmake` at tag `v3.8.1`, fetched from `raw.githubusercontent.com/catchorg/Catch2/v3.8.1/extras/` (sha256 `5ca8ca21…fb324b` and `e2d50250…67bf3d`). They are not committed.
- `gtest_discover_tests(waybill_fixture_gtest DISCOVERY_MODE PRE_TEST)`, from CMake's own `GoogleTest` module.

| Generated script | Names its executable as | Matches FR-002? |
|---|---|---|
| `waybill_fixture_catch-b12d07c_include.cmake` | `TEST_EXECUTABLE [==[<WORK>/build/waybill_fixture_catch]==]`: an **absolute build-tree path** in a bracket argument | **No.** No `file(REAL_PATH …)` derivation, and the name is absolute. |
| `waybill_fixture_gtest_74785a0e_include.cmake` | it doesn't: it `include()`s a separate `<…>_discovery.cmake`, where `TEST_EXECUTABLE` lives | **No.** No `TEST_EXECUTABLE`, no derivation. |

## Findings

**Neither upstream form can match.** An installed copy of either names a build-tree path that doesn't exist in the scanned tree, so the rule stays a rule for one measured form, HIP's (spec Assumptions).

**HIP's scripts are Catch2's template, edited.** They share Catch2's `-b12d07c` script-name suffix and its whole `catch_discover_tests_impl(…)` body. HIP added the three-command derivation and replaced the absolute paths with `${EXE_PATH}` and `${CTEST_CURRENT_DIR}`. Its comment, "File has been updated by hip-tests/catch folder for portability", says the same.

**Two consequences for the rule (research R3):**
- Requiring `TEST_EXECUTABLE` inside `catch_discover_tests_impl` matches both Catch2 forms.
- Rejecting absolute and bracket-quoted names keeps upstream's form `unresolved`. That's correct: those paths point into a build tree.
