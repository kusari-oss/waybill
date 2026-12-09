# Mutations (T018)

`mutate.py` applies each mutation as an exact replacement, runs the spec 1710 tests plus the two existing tests it changed (45 tests), and restores each file with a copy checked byte-identical. Control (unmutated): 45 passed.

| Mutation | Result | Killed by |
|---|---|---|
| configs not read | killed | 6 (config baselines, assertions, classify unit test) |
| variable fixed to `_IMPORT_PREFIX` | killed | 5 |
| a foreign-variable location resolved | killed | 4, including `installed_lib_targets::us2_nothing_is_attributed_without_certainty` |
| no versionless package made | killed | 11 |
| a version taken from the neighbouring record | killed | 8 |
| versionless owner beats versioned | killed | unit `s1710_owner_table` only |
| two versionless owners give an edge | killed | 3 |
| static libraries' regions not read | killed | 4 |
| debug sections read | killed | 3 |
| bundled trees not emitted for static libraries | killed | 2 |

**10 written, 10 killed.** No mutation was predicted equivalent.

**"Versionless owner beats versioned"** is killed only by the unit test. Guard 3 means a scan never makes a versionless package co-own a file a versioned record already names, so no whole-scan fixture can show the difference. The unit test pins the owner table directly. It was written before this run for exactly that reason.
