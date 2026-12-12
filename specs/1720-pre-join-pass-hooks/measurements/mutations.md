# Mutations (T018, SC-006)

`mutate.py` ran 38 mutations, each against the targeted subset: the binary's unit tests, the format goldens, and the suites T001 found per pass (`sites/`). A mutation that survives the subset is run once more against the whole workspace. The files are restored by copy and checked byte for byte after each. The first run's full output is `mutate-run1.txt`.

**Result: 38 of 38 killed**, after one mutation was corrected (e1, below). The restored tree passed the subset each time (7,043 tests, then 7,044 after e1's rerun).

| Group | Mutations | Killed by |
|---|---|---|
| Cause chains dropped (c1–c4) | 4 | `s1720_each_fatal_pass_ends_with_the_base_error` and `s1720_the_eight_scan_ending_sites`; c4 also `supplement_cdx_integration` |
| Alias conflict made recoverable (f1) | 1 | the debug assertion, via the two above and `s1720_nothing_runs_after_a_fatal_pass` |
| Fatal no longer stops a list (f2, the shared `settle`) | 1 | 18 tests across both command lists and the existing scan-ending suites |
| Anchors removed (a1–a4) | 4 | `s1720_each_anchor_holds`, which lists each pass out of place (research R8: in the built-in list alone an anchor reorders nothing) |
| `before: [ClosureJoin]` removed from `nixpkgs-haskell-edges` (b1) | 1 | `s1720_the_last_haskell_pass_precedes_the_join` |
| Guard dropped inside its pass (g1, g2) | 2 | `s1720_the_guards_live_in_the_state`, plus 11 supplement tests (g1) and 3 git-submodule and requirements tests (g2) |
| Extracted image dropped after the list (e1, corrected) | 1 | `s1720_an_image_scan_bound_to_its_source`, `pkg_alias_binding_us1::no_alias_scan_is_byte_identical_to_pre_feature_golden` |
| Each pass a no-op | 24 | every one, from 1 test (`deps-dev-licences-post-graph`, the mock-server test) to 645 (`user-metadata`, whose absence panics the take-back) |

## e1, corrected

The first run's e1 replaced `extracted_image: _extracted` with `extracted_image: _` in the take-back pattern. It survived the subset and the whole workspace (11,135 tests). That was not a gap in the tests: a `_` field pattern does not move the field out, so the image stayed in the partly moved state and was dropped when `execute` returned, exactly as before. The mutation was equivalent.

The corrected e1 binds the image and drops it right after the list. Two committed tests kill it. Before finding the cause, a test was written for it (an `--image` scan whose file tier must read the rootfs after the list). It was also killed, but it added nothing the two did not already cover, so it was removed rather than committed.

## Weakest coverage

`deps-dev-licences-post-graph` is killed by one test, the mock-server defaults test. Every committed scan disables deps.dev or runs offline, so the binary-level suites cannot see any of the four network passes (T001). The mock-server tests are their only coverage.
