# Spec 2015: mutations

`make mutate SPEC=2015-deno-reader [IDS="…"]` (spec 2014's shared runner, `scripts/verify/mutate.py`) applies each mutation in `mutations.py`, runs the tests it names, and appends a verdict. The tests are `--lib --bins --test it`, filtered to every test named `deno`, `passed_over_inputs`, the `passed_over` unit tests, `repo_report_ecosystems` and `unresolved_reason_universal`. Decision points only. `results.tsv` keeps every run, in order.

**First run (21, inside `make verify-pr` on `1cb802aeb`):** 15 KILLED, 6 SURVIVED. `verify-pr` stopped before any corpus run, as spec 2014's D2 says.
- **L3, a peer suffix kept in the version:** no test had one. A test now does. KILLED.
- **R2, a remote module claiming its dependencies read:** the only remote test also had an esm.sh URL, whose C341 record withholds `generic` anyway. A test now has deno.land modules alone. KILLED.
- **R4, the project not depending on its remote modules:** that project was the subject, which reaches orphans regardless. The new test puts the project below the root, beside a Python project. KILLED.
- **P4, a workspace not depending on its members:** the subject reaches every main module, so the edge showed only for a workspace below the root. A first test at the root still survived; the second puts it below the root. KILLED.
- **D2, a declaration losing its range:** nothing checked C20. A test now does. KILLED.
- **K1, a Deno file under a skipped directory not attributed to Deno:** no test. `passed_over_inputs` now has one. KILLED.

**Result:** 21 of 21 KILLED.
