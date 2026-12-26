# Spec 2013: mutations (T010)

`python3 run.py <out dir> [ID ...]` applies each mutation in `mutations.py`, runs the spec's tests, and appends a verdict to `<out dir>/results.tsv`. The tests run are `--lib --bins --test it`, filtered to `silent_reader_gaps`, `last_four_readers`, `declared_document_rows`, and every test named `helm`, `nuget`, `bazel` or `maven_install`. Decision points only. `results.tsv` keeps every run, in order.

**First run (25):** 22 KILLED, 3 SURVIVED.
- **H2, a chart's `charts/` directory read again as repository charts.** Below the depth cap, that reads the same charts twice, and the deduplicator merges them. It shows past the cap (12 levels): the chart beyond it is read. A test now builds 14 levels. KILLED.
- **H7, the extraction mode keeps the first chart's.** It shows only with `--helm-render` and charts that render differently, and no test had that. A test now puts a fake `helm` on `PATH` that renders `a` and fails `b`. KILLED.
- **X5, `sources` jars as components.** They fold into the artifact whenever the lock also lists its plain jar. A test now has an artifact with only a `sources` jar. KILLED.

The H7 test failed on the unmutated code at first: the fake `helm` matched `*b`, and the chart's path arrives as `…/b/`. It was fixed before the rerun.

**Result:** 25 of 25 KILLED.
