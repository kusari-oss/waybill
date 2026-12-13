# Predictions (T002), written before any code change

## Documents

None change. Catalog rows are documentation. The internal filter keeps its set (T013 asserts it). The refusal has no production caller: nothing in `waybill-cli/src` or `waybill-cli/tests` deserialises a `ResolvedComponent`; only `waybill-common`'s own tests do (`resolution.rs`). Removing the two dead reads changes nothing, because nothing writes either key.

## Tests that change

- **The reconciler's tests** (`resolve/reconciler.rs`): its helper writes the singular `waybill:source-manifest`; it changes to the plural, and the assertion that the singular is stripped goes with the strip.
- **No other existing test** is predicted to change.

## Parity

Every one of the 60 new component rows is written into a component's annotation map and emitted by the three generic loops (`cyclonedx/builder.rs`, `spdx/annotations.rs`, `spdx/v3_annotations.rs`), so each is `SymmetricEqual` wherever it appears. Two exceptions:
- `waybill:service-endpoints`: SPDX 2.3 only, on supplement service packages; CycloneDX native, SPDX 3 absent (research, "A gap found");
- `waybill:description`: also written in that service form.

No ecosystem golden used by `holistic_parity` carries a supplement, so neither exception can fail parity there. Predicted: the ten `holistic_parity` tests pass with the new rows.
