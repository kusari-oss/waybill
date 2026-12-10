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

## US2 (T015–T017)

**`brew_forms`, as predicted:**
- `MIT`; `LGPL-3.0-or-later OR GPL-2.0-or-later`; `MIT AND BSD-3-Clause` (CycloneDX lists the two ids; SPDX keeps the expression); `(GPL-2.0-or-later OR LGPL-3.0-or-later) AND BSD-2-Clause AND (CC0-1.0 OR MIT)`; `GPL-3.0-or-later WITH GCC-exception-3.1`; `HPND-export2-US`.
- No licence for the symbol, the block, the formula with no stanza, and the keg without `.brew`. That last keg's component is byte-identical to the base.
- C264's `homebrew` part: `{"absent":1,"read":9,"unread":[block, symbol]}`.
- C264 passes parity, and CycloneDX 1.7 validates.

**Homebrew host:** `homebrew_host.txt`. The prediction failed on `fontconfig` (see `predictions.md`).

## US3 (T018–T020)

**`therock_root`, as predicted:**
- The root is `pkg:generic/rocm@9.9.0a20260101` (name `rocm`).
- Its `vcs` reference `git+https://github.com/ROCm/TheRock@1111…` appears in CycloneDX `externalReferences`, SPDX 2.3 `externalRefs` (`OTHER`/`vcs`) and SPDX 3 `software_sourceInfo`, with a dependency `rocm` → `therock@1111…`.
- SPDX 2.3 `documentDescribes` and SPDX 3 `rootElement` are `rocm`. TheRock keeps its commit as its version.

**One wording correction, found while checking.** `waybill:root-selection-heuristic` is written only when other main modules competed (`RootSelectionResult::record`, an existing rule). `rocm` is the only main module in `therock_root`, so there is no record there, as at base. FR-013 and the contract were reworded, and `s1713_us3_the_rule_is_recorded_when_main_modules_compete` adds a Cargo crate to the tree and asserts `{"confidence":0.95,"heuristic":"therock-release"}`.

**`therock_root.named`:** the operator's root; `rocm` is a library with `waybill:demoted-from-main-module` and keeps its `vcs` reference and dependency.

**Byte-identical:** `therock_nested`, and spec 1705's `rocm_versions_graph` and `llvm_runtime_ownership` baselines (their manifests are below the scan root).

## Outside this spec (T028): a failed prediction

The full gate failed 18 tests in 6 suites. The new cataloger reads OS claims (FR-010), so it is listed wherever spec 1699 lists the binary tier:
- **C255:** a scan that loses a claiming reader records `{"cataloger":"licence_files","input":"<reader>","reason":"input-unavailable"}`.
- **Graph completeness:** the reason's `cataloger-input-unavailable` list names it.
- **C256:** a scan with `--catalogers` lists it under `ran`.

I predicted no change outside this spec's directory. FR-016 is corrected to state the exception.

Regenerated: 51 files in 19 scans.

| Suite | Scans |
|---|---|
| `binary_tier_cataloger` | `lost-claimer`, `lost-claimer-no-binary`, `lost-claimer-no-binary-scan-all` |
| `cataloger_pass_hooks` | `cmake-deselect-cmake`, `dedup-deselect-ipk_file`, `dedup-deselect-opkg`, `go-deselect-go_binary`, `go-deselect-golang` |
| `os_readers_on_trait` | `berkeley-rpm-after`, `unreadable-apk-after`, `unreadable-dpkg-after`, `unreadable-dpkg-alone-after`, `unreadable-dpkg-no-go-after`, `unreadable-dpkg-project-after`, `unreadable-opkg-after`, `unreadable-rpm-after` |
| format goldens | `rpm` in CycloneDX, SPDX 2.3 and SPDX 3 |

**Checked:** each of the 51 files equals the committed one once `licence_files` is removed from C255 records, from reason lists and from `ran` lists. Two tests' hand-written expectations gain the entry (`os_readers_on_trait::lost`, `binary_tier_cataloger`). The binary tier test also asserts the new record directly.

## Corpus (T022)

Run 48471960487 (regenerating goldens), scanned commit `bd36ec61`. Every production change in this spec is in that commit. Later commits change tests, documents and measurements only. Result:
- 28 of 28 targets pass.
- 84 of 84 goldens unchanged, as predicted.
- `image-postgres16`'s licence files are all dpkg's, so the new reader attaches nothing and writes no C264. Every target names its root, so the TheRock rung is never reached.
