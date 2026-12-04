# Baseline and results (spec 1689, FR-002)

**Base commit:** `main` `5afd75d26661fc630a862bdfeb2ae3a1507901ee` (v0.20.0). **Date:** 2026-12-04. **Machine:** one macOS arm64 development machine, same session for before and after.

## `read_all` callers at the base commit

`grep -rn 'read_all(' waybill-cli/src waybill-cli/tests`: 2 production (`scan_fs/mod.rs`, `report/mod.rs`) and 4 test calls in `scan_fs/package_db/mod.rs`. All six now build a `CatalogContext`.

## Format goldens (SC-001)

- **After the migration:** `./scripts/regen-goldens.sh`, then `git status --short waybill-cli/tests/fixtures` listed only the new `cataloger_malformed/` directory. No golden changed.
- **In the gate:** the golden regression tests compare against the committed files and passed (below).

## Malformed manifests (US1 scenario 3)

`waybill-cli/tests/cataloger_byte_identity.rs` writes a tree of unreadable manifests for five slice readers (gem, composer, dart, nuget, elixir) and scans it. Its expected output, `waybill-cli/tests/fixtures/cataloger_malformed/{doc.cdx.json,warnings.txt}`, was written by that test **at the base commit, before any production change** (`WAYBILL_UPDATE_CATALOGER_BASELINE=1`): the masked CycloneDX document without `metadata.tools`, and the sorted `WARN` lines with the root path replaced. The saved warnings include the composer, dart and elixir readers' own. After the migration the test passes against those files unchanged.

The same file's `three_scans_of_one_tree_are_identical` (SC-007) has a control: the document must hold `pkg:gem`, `pkg:composer`, `pkg:pub`, `pkg:nuget` and `pkg:hex` components, so the five readers demonstrably ran.

## Gate

`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`, default features: `GATE_RESULT=pass`, `Summary [ 153.756s] 9874 tests run: 9874 passed (1 slow), 56 skipped`. (v0.20.0's gate ran 9,850; this feature adds 24.)

The first gate run failed at clippy, before any test ran: a doc comment split by the new function, and a needless lifetime in a test helper. Both were fixed and the gate re-run from the start.
