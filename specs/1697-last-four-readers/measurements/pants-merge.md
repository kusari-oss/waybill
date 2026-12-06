# Does the order of summary parts matter? (FR-003)

`read_all` merges the pants reader's part first and the catalogers' parts after it (`PantsResolveSummary::merge`).

**Read.** `merge` appends each part's declared and discovered names, adds the two counts, then sorts and de-duplicates both name lists. Every step is independent of the order of the parts.

**Run.** In a scratch edit of `package_db/mod.rs` the pants reader's part was moved from first to last. The binary was rebuilt and all seven tests of `tests/last_four_readers.rs` run, including `pants-pex-and-jvm`, whose summary has parts from two producers (`{"declared":["jvm:default","python:default","python:lint"],…,"weak_classification":3}`): 7 of 7 baselines identical. The file was restored with `cp`, checked with `cmp`, and the binary rebuilt.

**Result.** No tree was found where order changes the merged summary, and the code gives no way for one to exist. The cataloger is still listed before the other producer, so the order is unchanged anyway.
