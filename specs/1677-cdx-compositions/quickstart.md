# Quickstart: check compositions on a fixture

```sh
cargo build -p waybill
W=$(mktemp -d)
mkdir -p "$W/py" && cat > "$W/py/pyproject.toml" <<'T'
[project]
name = "waybill-fixture-py"
version = "0.1.0"
dependencies = ["waybill-fixture-a>=1", "waybill-fixture-b"]
T
target/debug/waybill sbom scan --path "$W/py" --offline --output "$W/py.cdx.json"
jq -c '.compositions[] | {aggregate, a: (.assemblies // [] | length), d: (.dependencies // [] | length)}' "$W/py.cdx.json"
jq -r '.metadata.properties[] | select(.name=="waybill:graph-completeness-reason") | .value' "$W/py.cdx.json"
```

- **Before**: `{"aggregate":"complete","a":3,"d":0}` for pypi beside `transitive-edges-unresolvable: pypi`.
- **After**: pypi `assemblies` is `unknown` and there is no `complete` record over the design-tier components.

The corpus invariant I15 runs with the other invariants in the corpus harness (`waybill-cli/tests/corpus_harness_195/invariants/`, catalog `docs/reference/sbom-invariants.md`). Those tests are `#[ignore]`d locally and run on the `public-corpus.yml` dispatch.

Run the probe (US1):

```sh
python3 -I -B specs/1677-cdx-compositions/measurements/compositions.py waybill-cli/tests/fixtures/public_corpus > specs/1677-cdx-compositions/measurements/compositions.json
```
