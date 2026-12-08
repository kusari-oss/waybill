# Quickstart

## Wildcard pins

```sh
d=$(mktemp -d)
printf 'waybill-fixture-a==3.13.*\nwaybill-fixture-c==2.0\n' > "$d/requirements.txt"
waybill --offline sbom scan --path "$d" --format cyclonedx-json --output "$d/out.json"
jq -r '.components[] | "\(.name) \(.version // "")"' "$d/out.json"
```

Before: `waybill-fixture-a 3.13.*`. After: `waybill-fixture-a` with no version. `waybill-fixture-c 2.0` in both.

## Package notes

The integration test `waybill-cli/tests/wildcard_pins_note_os.rs` builds an ELF file with a `.note.package` (owner `FDO`, type `0xcafe1a7e`) for each row of `contracts/document.md`, and scans it with and without an `os-release`. Run:

```sh
cargo nextest run -p waybill --test wildcard_pins_note_os
```

Update its baselines with `WAYBILL_UPDATE_WILDCARD_PINS_NOTE_OS=1`. The baselines were saved at the base commit, so their diff shows exactly what changed.
