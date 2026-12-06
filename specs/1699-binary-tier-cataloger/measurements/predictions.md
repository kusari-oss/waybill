# Predictions (FR-012), written before any source change

The binary tier's cataloger identifier is `binary`.

## Byte-identical

Every baseline of this spec except `lost-claimer` and `lost-claimer-no-binary`: documents, warnings, exit status, and the `repo report` output. That includes `lost-claimer-no-binary-scan-all`: under `--no-binary-scan=all` the tier is not registered, as go_binary is not, and an unregistered cataloger is not recorded. Every other test's baselines and the 87 corpus goldens, except those listed next.

## Changed, in exactly two values per document

The 33 documents listed in `baseline.md`:

1. `waybill:cataloger-failures` gains one entry, `{"cataloger":"binary","input":"<lost reader>","reason":"input-unavailable"}`. The row sorts by cataloger, so it comes first.
2. `waybill:graph-completeness-reason`: the list after `cataloger-input-unavailable:` gains `binary` at its head (`binary, go_binary, maven`; under `--no-binary-scan=go`, `binary, maven`).

Predicted unchanged in those documents: the verdict (`unknown` already), every composition and its SPDX equivalents (the tier covers no ecosystem, so it lowers none), every component and edge, the warnings and the exit status.

Not predicted with certainty: how an empty `covers()` is treated by the code that reads ecosystems from the lost-reader list. If a composition does change, it is a mismatch, recorded below before anything is edited.

## No whole-tier loss

`losses.md` found none that this spec records, so no other document changes.

## Timing

The branch's median on each tree is inside the base's range in `timing.md`.

## Mismatches

(Recorded here after the code, before any file is edited to fit.)
