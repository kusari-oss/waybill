# Spec 2009: mutations (T012)

`python3 run.py <out dir> [ID ...]` applies each mutation in `mutations.py`, runs the spec's tests, and appends a verdict to `<out dir>/results.tsv`. The tests run are `--lib --bins --test it`, filtered to `last_reader_losses`, scala's unit tests, `losses::` and the `attach` unit tests. Decision points only: one per recorded site, plus scala's two `declared_in` assignments (S3, S4) and opkg's absent `Package:` (O2). `results.tsv` keeps every run, in order.

**First run (9):** 8 KILLED. **C1 survived,** `cmake.rs` 376, the package-search pass's own read failure. The test's file, `cmake/vendor/waybill-fixture.cmake`, is also read by the fetch pass, which records the same file. Measured: the walker skips only below `cmake/vendor/`. The test now uses `cmake/vendor/x/waybill-fixture.cmake`, which only 376 reads, and the rerun KILLED it.

**Result:** 9 of 9 KILLED.
