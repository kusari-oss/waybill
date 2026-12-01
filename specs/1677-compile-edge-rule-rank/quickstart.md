# Quickstart: spec 1677

## Reproduce US1's fixtures

```sh
P=specs/1677-compile-edge-rule-rank/measurements/probe
OUT=$TMPDIR/probe-1677
CONFIGS="fc-wrapper-same fc-wrapper-split ep-case-same ep-case-split" $P/run.sh "$OUT"   # Docker, pinned image; builds use local sources only
CONFIGS="fc-wrapper-same fc-wrapper-split ep-case-same ep-case-split" $P/reduce.sh "$OUT"  # writes waybill-cli/tests/fixtures/cmake_build_tree/c1677-*
```

## Scan one fixture by hand

```sh
cargo build --release
$P/scan-fixture.sh target/release/waybill c1677-fc-wrapper-split $TMPDIR/s
python3 -I -B $P/analyze.py $TMPDIR/s/scan $TMPDIR/s/baseline
```

`analyze.py` prints the CycloneDX dependency edges, dangling targets, C246, and the
components carrying each US name. That's the same report spec 1673's records quote.

## Run the tests

```sh
cargo nextest run -p waybill --test cmake_compile_edges --color never
```

## Variant comparison (US1 AS2)

Apply the R4 lookup as a local patch, `cargo build --release`, and copy the binary
aside. Scan each fixture with both binaries, then diff (CycloneDX ignoring
`serialNumber`). Revert the patch and rebuild clean before committing.

## Gate

```sh
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```
