# Spec 1717 quickstart

## See #1889, before and after

```sh
cargo build --release -p waybill
B=target/release/waybill
for sel in "" "--catalogers=-pants_go"; do
  $B --offline sbom scan --path waybill-cli/tests/fixtures/pants_go $sel \
     --format cyclonedx-json --output /tmp/pg.cdx.json
  echo "${sel:-default}: $(jq '[..|objects|select(.name=="waybill:pants-target")]|length' /tmp/pg.cdx.json) annotations"
  jq -r '.metadata.properties[]|select(.name=="waybill:cataloger-failures").value' /tmp/pg.cdx.json
done
```

| Run | Base commit | This branch |
|---|---|---|
| default | 13 | 13 |
| `--catalogers=-pants_go` | 13, and C255 has only `pants_go`'s `deselected` entry | 0, and C255 also has the pass's `input-deselected` entry |

## Add a component pass

1. Implement `Pass<ComponentPassState>` in the module that owns the logic: `id`, `reads`, `writes`, `inputs` if it reads a cataloger's output, and `run`.
2. Add it to `component_passes::COMPONENT_PASSES` at the place its data flow needs. Admission refuses a read nothing before it provides.
3. Do not call it from `scan_path_with`. The reachability test fails if you do.

## The probe (FR-007)

```sh
RUST_LOG=waybill::pants_go::enrich=debug $B --offline sbom scan --path <tree> ... 2>&1 | grep pants_go::enrich
```

At the base commit plus the probe, one event per scan names `source` (`cataloger` or `fallback`), `found` and `elapsed`. Its results are in `measurements/fallback-walk.md`.
