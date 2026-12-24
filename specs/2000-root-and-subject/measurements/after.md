# After (T011, T012)

Branch `2000-root-and-subject`, debug, macOS arm64, 2026-12-24.

## Probe on the head, verbatim

```text
== archive-two (exit 0) root=pkg:generic/waybill-fixture-a@1.0.0 heuristic={"confidence":0.7,"heuristic":"ecosystem-priority"}
  graph-completeness=partial
  graph-completeness-reason=orphaned-components-detected: 2 component(s) not reachable from root; transitive-edges-unresolvable: generic; file-components-unattached: 1; declarations-unread: 2 gem
  orphan pkg:generic/waybill-fixture-a-1.0.0.tar.gz?file-sha256=1d9762076b74128a79f4d3c821fe4c6a5c80d39bfca1daaf941c35f49404c171: unowned-archive
  orphan pkg:generic/waybill-fixture-b-2.0.0.tar.gz?file-sha256=1d9762076b74128a79f4d3c821fe4c6a5c80d39bfca1daaf941c35f49404c171: unowned-archive
== lost (exit 0) root=lost@0.0.0 heuristic={"confidence":0.3,"heuristic":"synthetic-placeholder"}
  graph-completeness=partial
  graph-completeness-reason=cataloger-input-unsupported: npm
== lost-control (exit 0) root=lost-control@0.0.0 heuristic={"confidence":0.3,"heuristic":"synthetic-placeholder"}
  graph-completeness=complete
== tool (exit 0) root=pkg:npm/waybill-fixture-tool@1.0.0 heuristic=-
  graph-completeness=complete
== submodule (exit 0) root=pkg:pypi/waybill-fixture-x@2.0.0 heuristic=-
  graph-completeness=complete
== lcp (exit 0) root=pkg:golang/example.com/waybill-fixture-top@v0.0.0-unknown heuristic={"confidence":0.95,"heuristic":"repo-root-main-module"}
  graph-completeness=complete
== lcp-npm (exit 0) root=pkg:golang/example.com/waybill-fixture-top@v0.0.0-unknown heuristic={"confidence":0.95,"heuristic":"repo-root-main-module"}
  graph-completeness=complete
```

Against `specify-time.md`, only `archive-two` changes: 2 orphans, `b` now `unowned-archive`. The probe's `submodule` tree has no git repository, so no submodule is declared and it doesn't change. The real-gitlink tree and the nested LCP tree are in `tests/root_and_subject.rs`.

## Suite against the predictions (T005)

First full run: `11655 tests run: 11653 passed (1 slow), 2 failed`. Both failures are hand-kept registries, as `predictions.md` anticipated for the key:
- `s1955_the_internal_filter_reads_the_list` lists every internal key, so `waybill:root-in-submodule` was added;
- `s1717_the_built_in_list_is_admitted_in_its_order` lists every component pass, so `pass:mark-in-submodule` was added.

No committed document or golden changed, as predicted.

## Implementation notes

- The first `mark_in_submodule` read `waybill:workspace-member`, which isn't stamped yet when the component passes run, so it marked nothing (the gitlink tree's root stayed the vendored project). It now uses spec 1695's `own_directory`.

## Gate (T016)

`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh` on this layer over #2167's `8cd9bd5`: `GATE_RESULT=pass`, `Summary [ 166.243s] 11659 tests run: 11659 passed, 63 skipped`.

With the SPDX 3 validator required (`WAYBILL_REQUIRE_SPDX3_VALIDATOR=1 ./scripts/pre-pr.sh`, CONTRIBUTING.md; `spdx3-validate` 0.0.5 in `.venv/spdx3-validate`) on `65ec1e7`: `GATE_RESULT=pass`, `Summary [ 176.259s] 11660 tests run: 11660 passed, 63 skipped`. The validator was installed for the run above as well; the variable makes its absence a failure.
