# Predictions (T005), written before any source change

Written 2026-12-23, from main `ce8275e`/`4bef438` (the base binary `$S/batch3/waybill-main`), the census in `baselines.md` (T003, T004) and the clarify decisions.

## Where a change can reach

- **Partial losses (US1):** only an input that loses something. No committed fixture holds a non-empty `rpmdb.sqlite-wal`, a Homebrew receipt that is not JSON, or a pacman `desc` that is not UTF-8. The one committed `Chart.lock` (`dependency_claims/flat-chart-lock`) parses. The committed inputs that reach a partial loss are **the render fallbacks**, because an absent `helm` is `render-failed`.
- **Partly read manifests (US2):** no committed document has one. The `haskell_hpack/defaults` fixture is scanned only by tests that assert C104 is not `complete`, or that two scans are equal, and both still hold.
- **Flags (US3):** only the tests that pass them.
- **Scan ambiguity (US4):** no committed document mentions it.

## The suite

| Story | Test | Predicted change | Resolution |
|---|---|---|---|
| US1 | `last_four_readers::a_partial_helm_loss_is_not_recorded` | fails: an unreadable `Chart.lock` and an unreadable subchart are now C255 `unreadable-entry` records | asserts the records (and keeps its component assertions); renamed for what it now states |
| US1 | `last_four_readers::a_helm_chart_rendered_without_helm_is_unchanged` (golden `helm-chart-render.*`) | fails: a `render-failed` record, C104 `partial` and `cataloger-input-partial: helm` in C105, and the root's composition no longer `complete` | golden regenerated, each line checked against `contracts/wire.md` |
| US1 | `helm_reader::m203_us2_1/2/3` (fallbacks: missing binary, non-zero exit, timeout) | pass: they assert the unrendered read and the WARN, not the absence of C255 | — |
| US1 | brew, alpm, rpm and helm unit tests that call the read functions directly | compile errors where a return type gains the losses | adapted to the new return types |
| US3 | `scan_cmd::apply_tier_filter_source_and_binary_keeps_source_only` | fails: `analyzed` is kept | asserts the new rule, renamed |
| US3 | `tier_filter_flag::tier_source_and_binary_keeps_source_only_when_no_binary` | passes (no binary in its tree) | gains a binary |
| US3 | `scan_split_basic::split_on_single_package_falls_back_to_one_sbom`, `split_modes::us1_directory_mode_zero_boundaries_falls_back`, `project_discovery_scope::compose_with_split_directory_yields_single_sbom` | pass: none asserts where the document went (the last runs in its output directory) | each asserts the document is in `--output-dir` |
| US3 | `last_four_readers::the_legacy_rpmdb_flag_warns_and_changes_nothing`, `the_help_says_the_legacy_rpmdb_flag_has_no_effect`, `a_command_that_does_not_scan_does_not_warn_about_the_flag` | fail | the flag errors; the variable warns; the help does not list it |
| US3 | the other tests that pass `--split` with several projects (`cdx_compositions`, `cyclonedx_1_7`, `split_manifest_schema`, …) | unchanged: they split | — |
| US4 | `scan_yocto_sysroot` (absence on a clean tree) | unchanged | — |

**Every other test:** unchanged (the passing names in `tests-base.txt` minus the rows above).

## Committed documents

Only `last_four_readers/helm-chart-render.{cdx,spdx,spdx3}.json`, as above. Its `.warnings.txt` keeps its fallback warning.

## Corpus, quality, bench

**None change.** No corpus golden holds an affected shape (`specify-time.md`), and the harness passes none of the flags. No quality target, and none of the 14 bench fixtures, holds a brew, alpm, opkg, helm or rpm component, a partly read manifest or a C255 record, and none logs a partial-loss warning (`research.md` R7).

## Result (T013, T017, T022, T025)

Full suite with all four stories: `Summary [ 166.112s] 12024 tests run: 12023 passed, 1 failed, 63 skipped`. The base's passing names that are gone are the renamed tests in the table above, and one failure.

**Predicted and seen:** the two helm tests (`a_partial_helm_loss_is_not_recorded`, now `a_partial_helm_loss_is_recorded_as_partial`; the `helm-chart-render` golden); the tier unit test and `tier_filter_flag` (renamed, the latter with a binary); the three legacy-flag tests (replaced); the `helm_reader` m203 fallbacks pass unchanged.

**Golden `helm-chart-render`:** the CycloneDX root's composition goes from `complete` to `incomplete`, C255 gains the `render-failed` record and C105 `cataloger-input-partial: helm`. In both SPDX documents the E1 `compositions` annotation is removed: it is written only while CycloneDX has a `complete` record, and the root's was the only one (spec 1677's rule). Predicted in substance (the root's claim), not the E1 consequence.

**Missed:** `pants_namespace_split::a_genuinely_single_resolve_repository_still_falls_back`. It counted every `*.cdx.json` in `--output-dir` as a split document, and the fallback's one SBOM now lands there. T004's census looked for the three tests R5 named, not for every `--split` fallback (26 test files pass `--split`; this was the only other one that asserts on the output directory's contents). Updated to expect exactly `waybill.cdx.json` and no manifest. It was also the second writer of the stray `waybill-cli/waybill.cdx.json`; after the change a suite run leaves neither file (checked after this run).
