# Mutations (T017, SC-006)

`mutate.py`, spec 1958's runner. Only new logic is mutated.
- **Subset:** each mutation is built and tested on a build-time subset (`--lib --bins --test plugin_runs --test imported_documents --test example_plugin --test plugin_docs_warning --test cataloger_documents` plus the three format regressions, 7,066 tests).
- **Survivors:** re-run on the whole workspace.
- **Restoring:** files are restored with `cp` and checked with `cmp`.
- **Raw output:** `mutate-run1.txt` (all 25, after the runner fix below) and `mutate-run2.txt` (x2 and x3 after the new tests).

**The runner had a bug, found here.** Its summary pattern accepted only a `(N slow)` note after "passed". This spec's tests leave a stopped plugin's own `sleep` behind, which nextest reports as `(N leaky)`. With that note, a killed mutation read as zero failures, was reported as surviving, and was sent to a whole-workspace rerun.
- **The first attempt** was stopped after seven such misreadings. Every whole-workspace rerun had in fact shown 1 or 2 failures.
- **The interrupted mutation** (c3) was left in `plugin.rs`. It was restored from the runner's backup, which `cmp` showed equal to HEAD.
- **The pattern** now accepts any parenthesised note; it was checked against the four summary shapes seen. Earlier specs' runners never met a leaky summary, so their results stand.

| Id | Mutation | Result |
|---|---|---|
| p1 | a malformed pin is accepted | killed |
| p2 | the pin keeps its case | killed |
| r1 | the named path runs, not the canonical one (`PATH` lookup) | killed |
| r2 | a directory is not refused as one | killed |
| r3 | the pin is not compared | killed |
| c1 | `offline` is not passed on | killed |
| c2 | the root is not passed on | killed |
| c3 | an image scan says `path` | killed |
| x1 | stdin is not written | killed |
| x2 | the limit is not checked while running | **survived run 1**, killed run 2 |
| x3 | the limit is not checked after exit | **survived run 1**, killed run 2 |
| x4 | no deadline while running | killed |
| x5 | no deadline on the output (analyze U1) | killed |
| x6 | a non-zero exit is accepted | killed |
| x7 | stderr is not passed through | killed |
| e1 | no plugin digest in C326 | killed |
| e2 | the WARN line is not shown | killed |
| i1 | C326 drops the `plugin` field | killed |
| i2 | ids not checked across documents | killed |
| s1 | a plugin with `--no-package-db` is not refused | killed |
| s2 | ids not checked after the runs | killed |
| s3 | C256 recorded without the plugins | killed |
| s4 | the dump directory is created before the scan | killed |
| s5 | the dump directory is never created | killed |
| s6 | plugins are not run | killed |

**x2 and x3.** These are the two places the size limit is checked: while the plugin runs, and after it exits. Each survived alone (also on the whole workspace, 11,317 tests). The tests' loud plugin wrote and exited at once, so whichever check ran first caught it.

Each guards a case of its own, and now has a test:
- **x2:** a plugin that passes the limit and keeps running (`printf …; exec sleep 5`) is stopped at once, not at the budget.
- **x3:** a plugin whose output passes the limit only after it exited, from a process it left behind (`(sleep 0.5; printf …) &`), is still refused.

Two more tests were added before the run, to catch mutations the planned list would otherwise have survived: x7 (stderr passed through) and s3 (C256 names the plugin).

**The leaks, then fixed.** After the runs, the plugin unit tests were changed so they leave no process behind:
- the timeout scripts `exec sleep`;
- the held-stdout case waits for the `sleep` it left before it ends.

Reason: the documented gate's `--expect` pattern also allows only `(N slow)`, so a leaky note would fail a green gate. x4 and x5, whose tests changed, were run again (`mutate-run3.txt`): both killed, and the restored tree's summary has no leaky note.

Result: 25 of 25 killed.
