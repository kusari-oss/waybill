# Quality corpus and bench (T018)

## Quality corpus

`quality-corpus.yml` dispatched on the branch, run 50659932767. Its log's checkout and "scanned commit" are both `9d7e1c8e106335f313b4eea6dd84b03e16e0271a`, the branch head. All 18 targets were measured, and the run says: "No violations. Every measured value is inside its authored range (or unranged)."

`maven-guice`: 48 packages, 9 files, 62 edges, depth 2, `partial`. The bands count packages, files and edges, which this spec does not change for guice (its changes are scopes: `real-trees.md`). No band is re-authored.

## Bench

`maven-multi-module-medium` (waybill-test-fixtures `891f6342`, `benchmark/source-tier/`), scanned as the bench's default mode does (`sbom scan --offline --path … --format cyclonedx-json`), with a fresh `HOME`:

| Binary | Output bytes | Components |
|---|---|---|
| base (`ce6aa7f`) | 127,261 | 52 |
| head | 127,261 | 52 |
| `docs/perf/baseline.json` (CI, `743cc95`) | 127,261 | 52 |

Base and head documents are identical apart from the serial number and timestamp (0 differing lines). The fixture has none of the three shapes (research M2), so no bench baseline number moves.
