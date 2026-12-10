# Baselines and results (spec 1713)

## US1 (T007–T014)

This spec's baselines were regenerated after US1 and compared with the base copies saved at T006.

**Changed, as predicted.** 21 files: `doc_text` (plain, `.concluded`, `.bsi`), `doc_ids`, `doc_unmatched`, `doc_prefix` and `doc_already`, three formats each. Every value matches `predictions.md`:
- **`doc_text`:** `waybill-fixture-a` has `LicenseRef-<A>`, `LicenseRef-<N>` (its `LICENSE` and `NOTICE`, path order). `-b` has `LicenseRef-<B>`. `-e` has a's `LICENSE` reference (identical bytes). C264 `{"attached":3,"unattributed":[]}`.
- **Texts:** CycloneDX licence `text`, SPDX 2.3 `extractedText` and SPDX 3 `simplelicensing_licenseText` all equal the files' bytes; no placeholder.
- **`doc_ids`:** `MIT` (header), `Apache-2.0` (DEP-5), and a `LicenseRef-` for the invalid header.
- **`doc_unmatched`:** the 5 predicted entries with their reasons.
- **`doc_prefix`:** `waybill-fixture-z@2.0.0` (inside `lib/sysdeps`) gets the licence; the Python twin outside does not; `waybill-fixture-c` matches by letter case only.
- **`doc_already`:** `MIT` kept, reported `already-licensed`.
- **`.concluded`:** declared licences copied to concluded (the existing `--conclude-licenses` behaviour); CycloneDX's concluded entries carry no `url` or `text`.
- **`.bsi`:** nothing concluded.

**Byte-identical, as predicted:** `doc_dpkg` (both `copyright` files are dpkg's, one through the symlinked directory), `brew_forms`, `therock_root`, `therock_root.named`, `therock_nested` and `no_inputs`. US2 and US3 were not yet implemented here.

**Parity.** `sbom parity-check` gives `pass` for C263 and C264 on `doc_text` and `doc_ids`, and for C264 on `doc_unmatched` (`s1713_us1_*`).

**Schema.** The `doc_*` outputs validate against CycloneDX 1.6 and 1.7 (vendored validators) and pass `spdx3-validate` 0.0.5, which ran: no skip marker printed.

**Found while building.**
- The shared walker dispatches on base names only, so the cataloger's patterns are base-name patterns. `collect` checks the path.
- The walker skips directories named `vendor`, so the fixture prefix is `lib/sysdeps` (the SDK's is `lib/rocm_sysdeps`).
- `licence_files` is a cataloger of the scan (`SCAN_CATALOGERS`, before the binary tier), not a package reader: it emits no entries and covers no ecosystem.
  - So the pinned registry tests changed: 45 catalogers, the scan list +2, and `licence_files` named among the claim readers when an OS reader is deselected (`cataloger_selection.rs`).
  - Spec 1703's `measurements/tags.tsv` gained its row (`read`).
