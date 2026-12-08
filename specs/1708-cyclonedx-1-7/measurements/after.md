# After

## T008: nothing changes for anyone who does not ask (US2)

**Prediction** (tasks.md T008, written before the code): no committed file under `waybill-cli/tests/fixtures/` changes, only the two new schemas are added.

**Measured** after T002–T006:
- `cdx_regression`, `spdx_regression`, `spdx3_regression` and the CycloneDX unit tests: 209 tests pass.
- `git status --short -- waybill-cli/tests/fixtures` lists only `schemas/cryptography-defs.schema.json` and `schemas/cyclonedx-1.7.json`, both new.

**Held.**

## T007: 1.7 on request (US1)

`tests/cyclonedx_1_7.rs`, 6 tests, all passing:
- **The 11 format trees:** each 1.7 document validates against the vendored 1.7 schema, each 1.6 document still validates against 1.6, and the two documents are equal apart from `specVersion` and the random `serialNumber`, with the pinned timestamp equal. SPDX 2.3 and SPDX 3 are equal across the two runs.
- **Control:** three documents broken on purpose are rejected by the 1.7 validator.
- **The environment variable** gives the same document as the flag; the flag wins when both are set.
- **`1.5`, `1.8`, `latest`** are refused, with a message naming `1.6` and `1.7`, and no document is written.
- **`--split`:** every CycloneDX document is 1.7 and valid. The tree has two crates, so two documents; the test fails on fewer than two.
- **`sbom generate`:** 1.6 by default, 1.7 when asked, and valid.

**Found while implementing:** `trace run` also writes CycloneDX, through `GenerateArgs` (`cli/run.rs`). It gets the same flag and passes it on, so that every writer honours the setting (FR-004). The spec's writer table listed only `sbom scan` and `sbom generate`.
