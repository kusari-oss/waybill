# Mutations (T018)

`mutate.py` applies each mutation as exact replacements, runs `binary(shipped_binaries_complete) | test(/s1709_/) | test(/static_lib::/)` (38 tests), and restores each file with a copy checked byte-identical. Control (unmutated): 38 passed.

| Mutation | Result | Killed by |
|---|---|---|
| archives dropped again | killed | 6 tests (baselines, hash/type, edge, nested path, archive copies) |
| archives recognised by name | killed | `package_ar` baseline, `a_package_is_not_a_static_library_whatever_its_name`, thin-archive unit test |
| a listed archive's edge removed | killed | `archives` baseline, `a_listed_static_library_depends_on_its_package` |
| copies not folded | killed | 6 tests |
| copies folded across directories | killed | `differently_named_copies_in_two_directories_stay_separate` (see note) |
| soname route skipped | killed | 7 tests |
| ambiguity counts files, not contents | killed | unit `s1709_soname_index_rows` |
| ambiguous annotation removed | killed | `soname_ambiguous` baseline, the C260 three-format test, a unit test |
| a RUNPATH outside the root followed | **survived** | equivalent, as predicted before the run (below) |

**9 written, 8 killed, 1 equivalent.**

**Note on "copies folded across directories":** the first form changed only `remember`'s key. `fold` then never matched, so nothing folded at all, and the one-directory tests killed it: it was a second "copies not folded", not the mutation named. The rerun changes both keys, and it is killed by the test written for it alone.

**Why the survivor is equivalent:** `resolve_in_tree` looks candidates up in an index of paths under the scan root. A RUNPATH outside the root can therefore never match, whether the root check is there or not, and the soname route never reads RUNPATH. The check saves a lookup; it does not decide an outcome. FR-003 holds by construction, and `soname_build_runpath` shows the resulting behaviour.
