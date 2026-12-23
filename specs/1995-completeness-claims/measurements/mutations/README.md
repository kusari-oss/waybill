# Mutations (T023)

Spec 1994's runner (`run.py`), 10 decision points (`mutations.py`), each reverted with a copy. `results.tsv` is the run in order: F5 (a relationship's target not counted as an edge) survived the first run, since no test had a file-tier component as an edge's target; `s1995_unattached_file_components` gained that case and the rerun killed it. Final: 10 of 10 killed.
