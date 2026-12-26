# Verifying a change: `make verify-local` and `make verify-pr`

Every spec ran the same checks in the same order, by hand. The scripts here run them unattended and report once, in `target/verify/summary.txt` and `target/verify-pr/summary.txt`, one line per step (`PASS`, `FAIL` or `DIFFERS`). The spec is `specs/2014-verify-automation/`. A spec still writes its own probe, its predictions and its `mutations.py`. These scripts only run what every spec runs.

## Before the PR: `make verify-local [BASE=<ref>]`

1. Build HEAD's binary, and the merge base's in a worktree. The base builds in `target/verify-base`, kept so its builds stay warm.
2. Run the tests near the change: each changed test file's module, and each test whose name holds a changed source file's stem. `PASS` only when the Summary names at least one passed test; a filter that matched none is `EMPTY`.
3. The gate: `scripts/gate.sh` with both `--expect` signals, over `scripts/pre-pr.sh`.
4. The local corpus diff (`scripts/corpus-diff-local.sh`).
5. The committed fixtures, whole documents, base against head (`scripts/verify/fixture-diff.py`).
6. The quality corpus, whole documents, base against head (`scripts/verify/quality-diff.sh`).
7. The quality bands with HEAD's binary (`xtask quality`, gated).

A failure in step 2 or 3 stops the run. Steps 4 to 7 always run, and 5 and 6 run beside 4. A difference in steps 4 to 6 is reported as `DIFFERS`, not as a failure: whether it was predicted is the spec's question. The bands are a failure. A target this host could not measure is `UNMEASURED`, also a failure of the run, since the bands were not all checked. CI's quality run measures every target from a fresh clone.

## On the PR's head: `make verify-pr PR=<n>`

1. The checkout must be the PR's head, with no uncommitted change.
2. A dry-run review: `swansong pr review <n> --no-push`, which needs no touch.
3. The spec's mutations (`specs/<branch>/measurements/mutations/mutations.py`), run by `scripts/verify/mutate.py`. A survivor stops the run, because its new test is a commit, and a corpus run is evidence only for the head it scanned.
4. One corpus regeneration run and one quality run, dispatched with `-f branch=` and no `--ref`, so main's copy of each workflow runs, watched to the end at one poll a minute.
5. `scripts/corpus-regen-matches.sh <run>`, and the quality run's `scanned commit:` line, each against the head.
6. The PR's checks, once none is pending.

`target/verify-pr/pr-lines.md` holds the measured lines for the PR body, each quoting its tool's output. Goldens the regeneration run changed are not installed by the script. `corpus-regen-matches.sh` fails until they are (`refreshing-corpus-goldens.md`), and then the run is repeated.

## One spec's mutations: `make mutate SPEC=<spec dir> [IDS="…"]`

`mutations.py` defines `M`, a list of `(id, file, old, new, nextest args)`. Each `old` must occur exactly once in its file. Results are appended to `target/mutate/<spec>/results.tsv`. The file is reverted by copying the saved one back, never with `git checkout`.
