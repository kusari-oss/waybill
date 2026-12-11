# Spec 1718 quickstart

All commands run from the repository root, with no `+toolchain`.

## The new tests

```sh
cargo nextest run -p waybill --test joined_entry_passes --test cataloger_reachability --color never
cargo nextest run -p waybill --lib joined_entry_passes catalog:: --color never
```

To regenerate `tests/joined_entry_passes.rs`'s baselines: `WAYBILL_UPDATE_JOINED_ENTRY_PASSES=1`. Do this only at the base commit, or for a change that was predicted.

## The measurements

```sh
python3 -I -B specs/1718-entries-pass-hooks/measurements/swaps.py        # 12 adjacent swaps, one suite each
python3 -I -B specs/1718-entries-pass-hooks/measurements/order_deps.py   # splice → append; archives before contain-listed
python3 -I -B specs/1718-entries-pass-hooks/measurements/mutate.py       # SC-005
bash specs/1718-entries-pass-hooks/measurements/timing.sh <scratch> <release-dir> <out>  # SC-006, alternating rounds
```

Each script restores what it edits by copy and checks it byte for byte. Never `git checkout` a file under test. Nothing else may build while a suite or a timing round runs.

## The gate

```sh
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```

The corpus runs through `public-corpus.yml`, dispatched on the branch. Its result goes in the PR description, never in a commit.
