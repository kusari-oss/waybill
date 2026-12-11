# Spec 1718 T017: mutations (SC-005)

**Script:** `measurements/mutate.py`. Each mutation is an exact-string edit, restored by copy and checked byte for byte. Each was run against the targeted subset; a survivor would have been rerun on the whole workspace. The whole run (27 mutations and a restored-tree check) took about 13 minutes. Spec 1717's 10, each on the whole workspace, took about 32.

**Result: 27 of 27 killed** on the subset; none needed the whole-workspace rerun. The restored tree passed 6,585 of 6,585. The order mutations are in `order_deps.md`.

| ID | Mutation | Caught by (selection) |
|---|---|---|
| k1 | `KeptOut` reads as `Lost` | the kept-out dispatcher tests, the `--no-binary-scan` baselines (11 tests) |
| k2 | `finalize_all` never gives `KeptOut` | the same family (9) |
| k3 | registry gate removed for the binary tier | the `--no-binary-scan=all` baselines (10) |
| k4 | registry gate removed for `go_binary` | the `--no-binary-scan=go` baselines (6) |
| d1 | `binary-join` declares nothing | recording and declaration tests, the deselection and lost-reader baselines (19) |
| d2 | `installed-lib-resolve` declares nothing | the declaration and recording tests, `s1703…`, `installed.deselect-installed-lib` |
| d3 | `licence-attach` declares nothing | as d1 (19) |
| d4 | `owned-binaries` also declares the binary tier | the declaration test and every scan that records `binary` (19) |
| p1 | `binary-join`'s point anchor removed | `s1718_the_point_binds…`, `s1718_three_passes_declare…` |
| s1 | C228 computed from no findings | bundled-tree baselines (9) |
| s2 | default installed tree in the test-scope inputs | this spec's trees, `listed_binary_ownership` listed-twice, `rocm_versions_graph` nested |

**Each pass made a no-op** (analyze finding C1: is every pass exercised by a committed tree?). All 13 were caught, each by a document or behaviour test, not only by the unit tests:

| Pass | Failures | Caught by (selection) |
|---|---|---|
| `binary-join` | 166 | every scan with a binary |
| `installed-lib-resolve` | 76 | installed-library suites |
| `library-identity` | 10 | `library_identity`, `merged_binary_evidence` |
| `library-fingerprints` | 2 | `bundled_fingerprints` US2 |
| `file-package-owners` | 32 | containment and ownership suites |
| `therock-join` | 10 | `rocm_versions_graph` |
| `join-bundled` | 2 | `rocm_versions_graph` bundled tree, US4 |
| `owned-binaries` | 1 | `binary_tier_cataloger` `python-record-owned` |
| `vendored-owners` | 5 | `listed_binary_ownership` US3, this spec's tree |
| `therock-sysdeps-owners` | 4 | `listed_binary_ownership` US4, `rocm_versions_graph` US2 |
| `contain-listed` | 41 | containment suites |
| `licence-attach` | 16 | `installed_tree_licences`, this spec's trees |
| `archive-entries` | 17 | archive suites, this spec's archive tree |

**Thin margins:** `owned-binaries` (1 test), and `library-fingerprints` and `join-bundled` (2 each), are each exercised by a single committed tree. Exercised, but nothing redundant guards them.
