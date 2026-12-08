# T008: committed documents predicted to change

Written before any code.

## Method

Searched every committed test source and fixture under `waybill-cli/` for the adopted evidence: the runner symbols, framework strings and googletest's `main` string of every framework in the table. There are no matches, and only 3 executable fixtures, all `gradlew` scripts.

The corpus inputs:
- **Source repositories:** no committed build output.
- **Images:** their binaries are owned by the image's package database, so FR-014 excludes them.

C226's `scoped` lists every rule with its count, zeros included. The two new rules' keys, and the new `runner-evidence` object, are written **only when some file carried runner evidence**, so a C226 in a tree without it is unchanged.

## Predicted

**No committed format golden, fixture baseline or corpus golden changes.** This spec's own trees (`tests/fixtures/test_runner_evidence/`) are saved at the base and change as their tests describe.
