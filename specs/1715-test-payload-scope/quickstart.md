# Quickstart: spec 1715

## Run this spec's tests

```sh
cargo nextest run -p waybill --color never -E 'binary(test_payload_scope) | test(/s1715/)'
```

To regenerate the baselines after a deliberate change:

```sh
WAYBILL_UPDATE_TEST_PAYLOAD_SCOPE=1 cargo nextest run -p waybill --color never -E 'binary(test_payload_scope)'
```

## Reproduce the SDK predictions

1. Scan the SDK at the base, then export the probe's inputs:
   ```sh
   jq -r --arg want all     -f specs/1715-test-payload-scope/measurements/inputs.jq base/waybill.cdx.json | sort -u > all.txt
   jq -r --arg want test    -f specs/1715-test-payload-scope/measurements/inputs.jq base/waybill.cdx.json | sort -u > test.txt
   jq -r --arg want runtime -f specs/1715-test-payload-scope/measurements/inputs.jq base/waybill.cdx.json | sort -u > runtime.txt
   ```
2. Run the probe twice, once per namer list:
   ```sh
   S1715_ROOT=<sdk> S1715_ALL=all.txt S1715_PROGRAMS=test.txt S1715_OUT=probe-test.tsv \
     cargo nextest run -p waybill --color never --run-ignored only -E 'test(/s1715_probe/)'
   ```
   Then again with `S1715_PROGRAMS=runtime.txt S1715_OUT=probe-runtime.tsv`.
3. Predict:
   ```sh
   python3 -I -B specs/1715-test-payload-scope/measurements/predict_reach.py probe-test.tsv probe-runtime.tsv all.txt predicted.tsv
   ```

## Read the result in a document

```sh
# What each new rule scoped, and what was left:
jq -r '.metadata.properties[]|select(.name=="waybill:test-scope-coverage").value|fromjson|{scoped, "not-named", "kept-runtime"}' waybill.cdx.json
# The components, by rule:
jq -r 'def props: ((.properties//[])|map({(.name):.value})|add)//{}; def walk_c: .components[]? | (., walk_c);
  [walk_c|props["waybill:lifecycle-scope-derivation"]|select(.=="named-by-test" or .=="installed-example-directory" or .=="named-by-example")]|group_by(.)|map({(.[0]):length})|add' waybill.cdx.json
```
