# Predictions (FR-013, SC-002)

Written at the base commit, before any production change.

## Committed inputs that reach a Helm failure (SC-002)

Searched for `Chart.yaml`:

- `waybill-cli/tests/fixtures/`: none.
- the fixture cache (`~/.cache/waybill/fixtures/<pin>/`): none.
- the corpus cache, at the root of each cached target (the Helm reader looks only at the scan root): none.

Charts in tests are written at test time (`tests/helm_reader.rs`, this feature's test file). So no committed golden, format or corpus, scans a chart, and none is predicted to change. Tests that write a chart and expect the old behaviour for an unreadable `Chart.yaml`: to be found by the gate; `tests/helm_reader.rs` has none by name (its error test is the `--helm-chart` one, which is unaffected).

## P1. `Chart.yaml` at the scan root does not parse (root named)

| Field | Before | After |
|---|---|---|
| C255 | absent | `{cataloger: helm, reason: unreadable-input, file: Chart.yaml}`, and nothing else |
| `waybill:graph-completeness` | `complete` | `unknown` |
| completeness reason | absent | names `cataloger-failed: helm` and no `cataloger-input-unavailable` |
| completeness of `helm`, `docker`, `oci` | no component, no claim | no `complete` claim; the root's dependency list is not `complete` |
| Helm components | none | none |
| `waybill:image-extraction-completeness` | absent | absent: the reader returned nothing |
| root | the named root | unchanged |
| three formats | | the same C255 value and the same packages |

maven and go_binary are not recorded: the Helm reader claims no file, so it is not an input of theirs.

## P2. `Chart.yaml` is not UTF-8 text

As P1.

## P3. `Chart.yaml` lacks `name`

As P1.

## P4. A gzip tar holding a chart whose `Chart.yaml` does not parse

The inner scan's record reaches the outer document with the file rewritten: `{cataloger: helm, reason: unreadable-input, file: waybill-fixture-inner.tar.gz!/Chart.yaml}`. `unknown`.

## P5. An unparsable `Chart.yaml` and one Go module in `app/` (root not named)

The root is the placeholder with `lost-catalogers: ["helm"]` (spec 1695: a failure could be anywhere). Before: the Go module.

## P6. Not recorded

- `--helm-render` with no `helm` (baseline `helm-chart-render`): no C255; one warning; byte-identical.
- A `Chart.lock` that does not parse, a packaged subchart that cannot be processed: no C255; the chart's components present, as before.
- No `Chart.yaml`: nothing.

## P7. `--include-legacy-rpmdb`

A scan with the flag, or with `WAYBILL_INCLUDE_LEGACY_RPMDB=1`: the same three documents as without it, exit 0, and one more WARN saying the flag has no effect. A command that does not scan: no such warning.

## Result

P1 to P7 hold in every field predicted, in the three formats, on the first run of the tests (`waybill-cli/tests/last_four_readers.rs`, the tests under "User Story 2" and "User Story 4"). The changed documents are saved as `*-after` baselines. No base-commit baseline file was changed.

## Mismatches

None.

## Thin spots

- "A command that does not scan logs no such warning" is tested with `sbom --help` given the flag. The warning is logged in one place, where a scan starts, so the test cannot fail unless the warning moves; it is a guard, not a measurement.
- The mode-000 `Chart.yaml` case (`helm-errors.md` row 4) was run by hand at the base commit and has no test of its own; it raises the same error kind as the not-text case, which does.
