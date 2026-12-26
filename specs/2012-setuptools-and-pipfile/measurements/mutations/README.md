# Spec 2012: mutations (T013)

`python3 run.py <out dir> [ID ...]` applies each mutation in `mutations.py`, runs the spec's tests, and appends a verdict to `<out dir>/results.tsv`. The tests run are `--lib --bins --test it`, filtered to the pip unit tests, `setuptools_and_pipfile`, `passed_over_inputs`, the `passed_over` unit tests and `unresolved_reason_universal`. Decision points only. `results.tsv` keeps every run, in order.

**First run (17):** 13 KILLED, 4 SURVIVED.
- **S1, a setup.py that imports nothing is read:** the walker's own filter keeps such a directory from being a project root. The reader's check matters when another marker makes it one. A test now puts a `requirements.txt` beside it. KILLED.
- **P3, `[requires]` read as packages:** the test's name helper only matched `waybill-fixture-*` names, so it could not see a `python_version` component. The test now checks every package URL. KILLED.
- **L1, `Pipfile.lock` packages not attached to the project:** no test had a project beside a `Pipfile.lock`. A test now has one. KILLED.
- **S2, a tool-only `setup.cfg` taken for a manifest:** **equivalent.** Such a file has no field this reader reads, so the table built from it has no name and no dependencies, and nothing is emitted either way. *Inference, from the code (`manifest_doc`, `meta_from_cfg`).*

A first rerun was not valid. The new L1 test failed on the unmutated code too, because the project is the document's subject (`metadata.component`) and not among `components`. Its KILLED rows are kept in `results.tsv`; the second rerun, with the test fixed and passing, is the result.

**Result:** 16 of 17 KILLED; S2 equivalent.
