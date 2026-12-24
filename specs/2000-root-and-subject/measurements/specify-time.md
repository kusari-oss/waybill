# Specify time (2026-12-24)

Base: #2167's head `675047c` (main `f026642` plus the one-binary test layout; no production code differs from main), debug, macOS arm64. `probe.sh` output verbatim.

```text
== archive-two (exit 0) root=pkg:generic/waybill-fixture-a@1.0.0 heuristic={"confidence":0.7,"heuristic":"ecosystem-priority"}
  graph-completeness=partial
  graph-completeness-reason=orphaned-components-detected: 1 component(s) not reachable from root; transitive-edges-unresolvable: generic; file-components-unattached: 1; declarations-unread: 2 gem
  orphan pkg:generic/waybill-fixture-a-1.0.0.tar.gz?file-sha256=1d9762076b74128a79f4d3c821fe4c6a5c80d39bfca1daaf941c35f49404c171: unowned-archive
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
