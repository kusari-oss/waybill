# Predictions (T005), written before the suite ran on the branch

Census over the 434 committed CycloneDX documents (`waybill-cli/tests/fixtures`):

| Fix | Candidates | Predicted |
|---|---|---|
| #2149: a file-tier component sorting before a main-module root | 0 found, but the trigger need not be emitted: in `archive-two` the file-tier `Gemfile` component exists when completeness runs and is absent from the document. So the population is **unknown** | where it occurs, only orphan reasons and C105's orphan count change |
| #1867: a placeholder root with ≥ 2 main modules | 24. With the new rule (each main module's one `waybill:workspace-member` directory; the unique one equal to their common prefix), none of the 24 gets a root. The one apparent match, `root_when_reader_lost/g-lcp-lost`, is two Go modules, already picked by the old rule and then withdrawn by spec 1695 | **no document changes** |
| #1585: a git submodule component beside a main-module root | 0 | **no document changes** |

Tests: `root_selector` unit tests unchanged; the annotation-key tests may need the new internal key (`waybill:root-in-submodule`) registered where they list internal keys' constants. Corpus and quality: unchanged (both scan with `--root-name`, which overrides every inferring rule).
