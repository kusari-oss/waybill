# Baselines (T001–T004)

Main `90c29ff` (the branch's base), debug build, macOS arm64, 2026-12-23.

- **T001:** main's CI at `90c29ff`: checked at T018. The suite on main's tree: spec 1995's last run before its final commit was on tree `ca45ecda`, which is the tree main `90c29ff` holds (the land reported "landed tree is the checked head's (ca45ecda6d6f)"): `Summary [ 256.420s] 12037 tests run: 12037 passed (1 slow), 63 skipped`; passing names in `tests-base.txt`.
- **T002:** the probe's rows are `specify-time.md` (run on `$B`).
- **T003, census** over `waybill-cli/tests/fixtures/**`:
  - a `pkg:npm` component citing a `charts/*.tgz`, and the `<subchart>` mask of the temporary directory: only `last_four_readers/helm-chart-subcharts.{cdx,spdx,spdx3}.json`;
  - documents with any `pkg:helm` component: 18;
  - corpus goldens and quality targets with a Helm component: none (spec 1994's census); bench fixtures: none holds a `Chart.yaml` (to confirm at T016).
- **T004, tests that build Helm trees in code:** `archives.rs`, `component_names.rs`, `declared_document_rows.rs`, `declared_url_credentials.rs`, `helm_reader.rs`, `last_four_readers.rs`, `post_move_reader_fixes.rs`, `truthful_claims.rs`, `unreadable_scan_root.rs`, `unresolved_reason_universal.rs`. The ones with subcharts: `last_four_readers` (`helm_chart_subcharts_tree`, the broken-subchart cases), `truthful_claims` (`helm-subchart-bad`).
