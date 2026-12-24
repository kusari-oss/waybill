# Baselines and census (T001–T004)

Base `675047c` (#2167's head: main `f026642` plus the one-binary test layout, no production code changed), debug, macOS arm64, 2026-12-24.

- **T001, suite on the base:** #2167's gate, `Summary [ 173.361s] 11655 tests run: 11655 passed, 63 skipped`. CI on `675047c` (run 51516766703): every job green.
- **T002:** `specify-time.md` is the probe on the base binary.
- **T003, census:** 434 committed CycloneDX documents (`git ls-files` under `waybill-cli/tests/fixtures`). The candidates per fix are in `predictions.md`. The #2149 population can't be counted from documents (`research.md` R1).
- **T004, tests in the path:** the `root_selector` unit tests (LCP, candidates); `root_when_reader_lost` (spec 1695's lost-reader cases, which `pick_by_lcp` reaches); the registries `s1955_the_internal_filter_reads_the_list` (internal keys) and `s1717_the_built_in_list_is_admitted_in_its_order` (passes).
