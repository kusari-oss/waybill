# Predictions (written before any change under `waybill-cli/src`)

## Documents

**Byte-identical**:
- every baseline in `tests/fixtures/file_tier_archive_catalogers/` (22 scanned trees, three formats, warnings, status; the `repo report` and invalid-flag baselines);
- `tar-members.repo-report.txt`;
- the format goldens;
- the 39 committed documents with file-tier components and the 19 with C252 (`baseline.md`);
- every corpus golden.

Reasons:
- The file tier sees the same components at each site, with the same settings.
- The descent opens the same archives with the same budget, and scans each member through `scan_path` with the same two differences.
- No loss path gains a record (`losses.md`: the one unrecorded whole loss, an unreadable scan root, is not either tier's and is left alone).

## Changes that are not in a document

1. **D4: one more INFO line per opened archive** when the file inventory is on: "file-tier walker complete" from the member's run. It is not a warning, so every `*.warnings.txt` is unchanged.
2. **D5: an invalid flag pair fails before the scan.** Same text, same status:
   - error `Error: --file-inventory-source-shapes is only meaningful when --file-inventory=source-tree (got: --file-inventory="orphan"). See specs/671-file-tier-cpython/contracts/source_shape_restriction.md.`
   - status 1
   - no document
   
   The 21 INFO lines the base prints before it are gone. `invalid-flag-pair.stderr.txt` holds only non-log lines, so it is unchanged. The test adds one assertion: no line containing "shared walker completed" before the error.
3. **An unknown `--file-inventory` value** fails before the scan, with its existing text (`--file-inventory expects one of: off, orphan, full, source-tree (got: …)`) and status 1.

## Timing

Each branch median is within the base range in `timing.md`.

## Root containment (research R5)

No built-in resolved-phase cataloger fails or returns a main module. The rule is exercised only by synthetic catalogers in unit tests, so no document changes on its account.
