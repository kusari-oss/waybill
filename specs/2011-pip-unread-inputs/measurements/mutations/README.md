# Spec 2011: mutations (T013)

`python3 run.py <out dir> [ID ...]` applies each mutation in `mutations.py`, runs the spec's tests, and appends a verdict to `<out dir>/results.tsv`. The tests run are `--lib --bins --test it`, filtered to the pip unit tests, `pip_unread_inputs`, `scan_dot_directory_manifests`, `truthful_identities` and `ci_scope`. Decision points only. `results.tsv` keeps every run, in order.

**First run (23):** 22 KILLED, 1 SURVIVED.
- **I2, the lexical outside-the-root check removed:** an existing target outside the root is still refused by the canonical check after it, so no test failed. The lexical check decides only a target outside the root that does not exist. Without it, such a target was recorded as a missing file (C255) under a path outside the scan root. A test now includes `-r ../gone.txt`, expected as C341 `path-outside-scan-root` with no C255. KILLED on the rerun.

**Result:** 23 of 23 KILLED.
