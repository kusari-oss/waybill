# Quickstart: checking spec 1683

## 1. The fixture control (before and after)

```sh
cargo build --release -p waybill
specs/1683-cmake-conditional-link/measurements/probe/probe.sh \
  target/release/waybill /tmp/p1683-after
```

`measurements/control.md` holds the branch-base result. Expected after the
change (Background table, FR-001): `if-linux`, `if-unix`, `else-of-win32`,
`superbuild`, `option-on` and `unknown-var` give no scope and no C122, with C235
present. `option-off` and `function-body` stay Optional with C122
`cmake-conditional-link`. `none`, `search+link-if-unix` and
`search+link-option-off` are unchanged.

## 2. Census (log-only commit, SC-001)

```sh
RUST_LOG=waybill::cmake_conditions=debug \
  target/release/waybill sbom scan --path <tree> --output /dev/null 2>&1 \
  | grep -E 'kind="?link(-record)?' > census.log
wc -l census.log
```

On TheRock and the quality corpus, dispatch the TheRock SDK fixture
repository's `census-conditions.yml` with `-f waybill_ref=<log-only sha>`. Count
the public corpus by regenerating goldens at that commit and counting C122
`cmake-conditional-link`. Record the results in `measurements/census.md`.

## 3. Tests

```sh
cargo nextest run -p waybill --color never -E 'test(s1683) | test(installed_record_scope) | test(cmake_link)'
```

## 4. Gate

```sh
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```

Default features, no `+toolchain`.
