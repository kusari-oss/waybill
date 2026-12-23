# Predictions (T005), written before any source change

| Test or document | Predicted |
|---|---|
| `last_four_readers/helm-chart-subcharts.*` and its test | the npm component goes; the packaged subchart's paths become `charts/<file>.tgz!/<dir>/…` (the `<subchart>` mask has nothing left to mask); the directory subchart and both subcharts' images appear; regenerated and checked line by line |
| `last_four_readers` broken-subchart assertions, `truthful_claims` `helm-subchart-bad` | pass (they assert the C255 record, not the npm component); if one asserts the npm component, it changes |
| the other 16 Helm documents | unchanged: no subchart, every template readable |
| every other test | unchanged |

**Corpus, quality, bench:** unchanged (no Helm input).

Also predicted to fail: `last_four_readers.rs` ~519, which asserts that `waybill-fixture-unpacked` (a directory subchart) is **not** in the document ("Measured at the base commit"); it is updated to assert that it is.

## Result (T013)

Full suite with all four stories: `Summary [ 184.552s] 12041 tests run: 12040 passed (1 slow), 1 failed, 63 skipped`, before updating the unpredicted test below.

- **Predicted, seen:** `last_four_readers::a_helm_chart_is_unchanged` (the `helm-chart-subcharts` golden and its "directory subchart not read" assertion).
- **Unpredicted, during regeneration:** removing the npm component left the `.tgz` to the file tier, which emitted it as an unowned file component (`pkg:generic/file-tier?content-sha256=…`). The archive belongs to the subchart component, so the file tier now skips a subchart archive as the binary walker does (`file_tier/walker.rs`), counting it covered, as before. After that the golden's diff is only the decided changes: the npm component and its compositions gone, `waybill-fixture-unpacked` read, the `<subchart>` paths named `charts/waybill-fixture-packed-0.2.0.tgz!/waybill-fixture-packed/…`, and three knock-ons: C105 loses `npm` from `transitive-edges-unresolvable`, the `post-build` lifecycle phase goes with the only `analyzed` component, and the CPE coverage counts move (`unaddressable` 4→5, `with_candidates` 1→0).
- **Unpredicted test:** `archives::handled_archives_are_not_double_reported` asserted that no path contains `!/`, as its proxy for "the archive pass opened neither the subchart nor the ipk". The Helm reader's own naming now uses `!/`; the test keeps its two direct checks and asserts that every `!/` path is the Helm reader's subchart naming. T004 listed `archives.rs` as building a Helm tree but did not read its assertions.
