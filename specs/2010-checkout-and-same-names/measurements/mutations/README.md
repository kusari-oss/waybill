# Spec 2010: mutations (T013)

`python3 run.py <out dir> [ID ...]` applies each mutation in `mutations.py`, runs the spec's tests, and appends a verdict to `<out dir>/results.tsv`. The tests run are `--lib --bins --test it`, filtered to `checkout_and_same_names`, `repository_document`, `cataloger_inputs` and `component_passes`'s `pants_go` baselines. Decision points only. `results.tsv` keeps every run, in order.

**First run (20):** 15 KILLED, 5 SURVIVED.
- **R5, the remote's credentials kept:** the test's remote was a GitHub URL, which `download_location` rebuilds from host, owner and repository, dropping userinfo anyway. A test now uses a remote on a host that is not a forge, whose URL is kept as given. KILLED on the rerun.
- **F2, the fold's dependency union:** no test had a second project with dependencies through a path where only the fold unions them. A test now gives two same-named Gemfiles a lock each, which gem's dedup folds. KILLED on the rerun.
- **C4, a lock entry taken for a manifest:** no test had a second manifest after one that augmented a lock entry. A test now gives two same-named crates a `Cargo.toml` and `Cargo.lock` each. KILLED on the rerun.
- **N2 and C1, npm's and cargo's main-module dedups:** **not reached by any shape tried**, including two npm projects with a `package-lock.json` each (a test added for it). Each reader's own merge branch takes every same-PURL main module before its dedup runs, so the fold there is defensive. *Inference: from reading the readers' push sites, not a proof.*

**Result:** 18 of 20 KILLED; N2 and C1 SURVIVED, named in the PR.
