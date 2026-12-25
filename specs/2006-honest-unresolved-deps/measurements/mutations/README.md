# Spec 2006: mutations (T015)

`python3 run.py <this dir> [ID ...]` applies each mutation in `mutations.py`, runs the spec's tests (`--lib --bins --test it`, filtered to `honest_unresolved_deps`, `dependency_hints`, `pip::extras`, `s2006` and `s1704_dedup_without_the_opkg_reader`) and appends a verdict to `results.tsv`. Decision points only. `results.tsv` keeps every run, in order.

**First run (20):** 18 KILLED. Two SURVIVED:
- **L2, only the first provider gets an edge.** A test gap: in `a_provided_deb_name_is_an_edge_to_each_provider` the second provider also provided the other name, so both edges existed either way. The test now has one provider provide both names, and the rerun KILLED it.
- **L8, a repeated provider edge is kept.** Not a test gap: the edge loop dropped a provider edge that repeated an edge the entry already had, and no document can show it. With and without that code, a tree declaring `cur | virtual, virtual` (`cur` provides `virtual`) gives identical CycloneDX, SPDX 2.3 and SPDX 3, because every emitter collapses repeated edges. The code was removed, and L8 with it.

**Result:** 19 of 19 KILLED.

**Not mutated:** the `.ipk` reader's `Provides:` call (`ipk_file.rs`). It is the opkg call, but no test builds an `.ipk` with `Provides:`.
