# Verifying a change: `make verify-local` and `make verify-pr`

Every spec ran the same checks in the same order, by hand. The scripts here run them unattended and report once, in `target/verify/summary.txt` and `target/verify-pr/summary.txt`, one line per step (`PASS`, `FAIL` or `DIFFERS`). The spec is `specs/2014-verify-automation/`. A spec still writes its own probe, its predictions and its `mutations.py`. These scripts only run what every spec runs.

## The order is linear

Each step runs on a tree that nothing after it will change:

1. Implement, write the record as the work lands, and commit it all: `tasks.md` ticked, `after.md`, the mutations file. They hold the spec's own work and measurements only. A script's results never go in a committed file, because a file committed after a check is a head that check never saw.
2. `make verify-local` on that commit, mutations included. A failure is answered by a fix and a commit, and the run starts again here.
3. Open the PR. CI runs on its head.
4. `make verify-pr`: on that head, the dry-run review, beside the corpus and quality runs and the PR's checks. The PR body gets both scripts' lines; it is not a commit.
5. Land: `swansong pr review`, then `swansong pr land`.

A review that runs before the mutations, or before the record is written, reads a tree that is going to change. Its findings are about work in progress, and every later commit needs a new round. That cost spec 2017 three rounds. The scripts enforce the order: `verify-pr` refuses a head that `verify-local` didn't pass, and starts the review only after that check, so the review reads the tree as it will land.

## Before the PR: `make verify-local [BASE=<ref>]`

0. The target directory and the disk. If `target/` is over 40 GB or the disk over 85% full (`WAYBILL_TARGET_MAX_GB`, `WAYBILL_DISK_MAX_PCT`), `cargo clean` runs first, and the summary says `CLEANED` with the sizes. A large `target/` slows every build and test, and a full disk breaks them: on 2026-12-26 it reached 129 GB, with the disk at 99%. The step costs a full rebuild when it cleans, and nothing otherwise.
0b. The static checks, before any build, in seconds: homoglyphs, the walker audit, held temp paths, and test hygiene (`scripts/check-test-hygiene.py`: no repeated scan, host path or silent environment skip in an integration test beyond `waybill-cli/tests/test-hygiene.allowlist`; spec 2022). CI runs them too. The gate (step 3) does not run them again while the tree keeps the fingerprint taken when they passed (`scripts/verify/tree-fingerprint.sh`: HEAD, the changed paths and the uncommitted diff), and its log says so; `pre-pr.sh` run any other way runs them. They take 22 to 24 s on this machine, which the gate spent a second time.
   Then the doc-impact report (`scripts/verify/doc-impact.py`, `target/verify/doc-impact.txt`), in under 4 s. It lists each document line, under its section heading, that names something the branch changes: a changed file (path, basename or stem, so `make verify-local` counts for `scripts/verify-local.sh`), an environment variable, workflow input or CLI flag a changed line adds or drops, a workflow input whose definition the branch edits, or a name the branch removed from all code (`gone`). Lines the branch already edits are left out, and so is history: `specs/`, `CHANGELOG.md`, `docs/development/spec-notes.md`, `docs/audits/`, `docs/design/`, `docs/research/`, `docs/migration/`, `.claude/`, `.specify/templates/`, and any path containing `/fixtures/` (`HISTORY` in the script). It also notes a code change with no `spec-notes.md` entry, and a change to a file a spec governs (the verify scripts and `pre-pr.sh`: this spec) without an edit to that spec. Nothing it lists fails the run, and only an error running it stops it; read each listed section before the first push. On #2230's first commit it listed 43 lines in 13 documents, among them the three stale passages the review then found one round at a time, and both notes.
1. Build HEAD's binary, and the merge base's in a worktree. The base builds in `target/verify-base`, kept so its builds stay warm, unless step 0 cleaned `target/`: then it rebuilds from scratch like everything else.
2. The spec's mutations (`specs/<branch>/measurements/mutations/mutations.py`, the branch name with or without its number), run by `scripts/verify/mutate.py`, before the gate: each runs only its own tests, so a surviving mutation is found without the gate first (spec 2022). They run alone, since they and the corpus diff both build `target/debug`. Afterwards the tree must be what it was before.
3. The gate: `scripts/gate.sh` with both `--expect` signals, over `scripts/pre-pr.sh`. Then the integration tests' scan budget (`scripts/verify/scan-budget.py`): a test that ran waybill more than 6 times in the gate fails unless `waybill-cli/tests/scan-budget.tsv` allows it, with a reason. The count comes from the gate's debug waybill (`record_invocation`, `target/invocation-count/`). A test's time is not its budget: it varies up to 4.4× between identical runs.
4. The local corpus diff (`scripts/corpus-diff-local.sh`).
5. The committed fixtures, whole documents, base against head (`scripts/verify/fixture-diff.py`).
6. The quality corpus, whole documents, base against head (`scripts/verify/quality-diff.sh`).
7. The quality bands with HEAD's binary (`xtask quality`, gated).

Each summary line ends with the step's duration in seconds.

A failure in steps 0b to 3 stops the run: a failing check, test or budget, or a surviving mutation, is answered by a commit. Steps 4 to 7 always run, and 5 and 6 run beside 4. A difference in steps 4 to 6 is reported as `DIFFERS`, not as a failure: whether it was predicted is the spec's question. The bands are a failure. A target this host could not measure is `UNMEASURED`, also a failure of the run, since the bands were not all checked. CI's quality run measures every target from a fresh clone.

## On the PR's head: `make verify-pr PR=<n>`

1. The checkout must be the PR's head, with no uncommitted change. `target/verify/summary.txt` must be `verify-local`'s on that same head, with every step `PASS` or `DIFFERS` and a mutations step. Bands this host couldn't measure (`UNMEASURED`) are accepted, because step 2's quality run measures every target.
2. One corpus regeneration run and one quality run, dispatched with `-f branch=` and no `--ref`, so main's copy of each workflow runs, watched to the end at one poll a minute. The corpus run skips the three heavy nix-closure targets unless `WAYBILL_NIX_CLOSURES=always` is set, for a branch that changes the Nix or Haskell readers or their goldens; otherwise the next nightly run on main checks them.
3. `scripts/corpus-regen-matches.sh <run>`, and the quality run's `scanned commit:` line, each against the head.
4. The PR's checks, once none is pending.
5. The dry-run review, `swansong pr review <n> --no-push`, which needs no touch. It starts once step 1 passed, runs beside steps 2 to 4, and is read after them. Nothing in steps 2 to 4 changes the head it reads. A step that fails still fails the run, and the summary gives the review's result with it, so one round answers both. It used to start after step 4: on #2233 that put its 230 s after the last check.

`target/verify-pr/pr-lines.md` holds the measured lines for the PR body, each quoting its tool's output. Goldens the regeneration run changed are not installed by the script. `corpus-regen-matches.sh` fails until they are (`refreshing-corpus-goldens.md`), and then the run is repeated.

## One spec's mutations: `make mutate SPEC=<spec dir> [IDS="…"]`

`mutations.py` defines `M`, a list of `(id, file, old, new, nextest args)`. Each `old` must occur exactly once in its file. Results are appended to `target/mutate/<spec>/results.tsv`. The file is reverted by copying the saved one back, never with `git checkout`.
