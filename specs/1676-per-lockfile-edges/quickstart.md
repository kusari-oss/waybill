# Quickstart: verifying lock-scoped edges

## Measure (US1)

```sh
python3 -I -B specs/1676-per-lockfile-edges/measurements/lock_scope.py \
  --goldens waybill-cli/tests/fixtures/public_corpus \
  --target <name> <clone> <golden> [--target ...] \
  > specs/1676-per-lockfile-edges/measurements/lock-scope.json
```

`measurements/lock-scope.md` records the reader survey, the per-target table of conflicting names and wrong edges, the orphan reasons that would change, and the predicted golden churn.

## Fix (US2, US3)

```sh
cargo nextest run -p waybill --color never -E 'test(s1676)'
```

The fixtures, all named `waybill-fixture-*` and scanned with `--offline`:

- **#1761's cargo shape:** two `Cargo.lock` files pinning `waybill-fixture-shared` at 1.0.0 and 2.0.0.
- **#1761's npm shape:** `web/yarn.lock` and `docs/package-lock.json`.
- **A cross-lockfile name:** the declaring lockfile does not hold it, so the fallback resolves it.
- **A single lockfile:** byte-identical to main.
- **Two lockfiles that agree:** byte-identical to main.

Each runs in all three formats with `assert_parity`.

## Gate and goldens

Use the standard gate. Then dispatch `public-corpus.yml` with `regen_goldens=true`, and compare the changed files with the record's prediction.
