# Branch against `main`

`./fixture.sh target/debug/waybill branch`. Every difference in
`diff <(LC_ALL=C sort main/summary.tsv) <(LC_ALL=C sort branch/summary.tsv)`:

| tree | change | explanation |
|---|---|---|
| (a) `.cabal` | + `QuickCheck`, + `text` edges in all three formats | #1686 fixed: 4 components, 4 edges |
| (b) hpack | + `QuickCheck`, + `Text` edges in all three formats | the same 4 edges as (a) (FR-007) |
| maven | + `app → Lib@1.0.0` in all three formats | the `group:artifact` key no longer folds `Lib` into `lib` |
| maven, SPDX 3 | − `Lib@1.0.0 → NoAssertionElement`, − `lib@2.0.0 → NoAssertionElement` | on `main`, the orphaned `Lib` left the maven graph without a complete claim, so both leaves were unknown and got the `noAssertion` marker (`v3_relationships.rs`, "Unknown leaves"). With the edge, neither is unknown. |

(c), (d1), (d2), npm and go are byte-identical: the negative control and FR-006 hold.

`generate/cross_ecosystem_edges` (T010) still delegates to `normalize_dep_name`, so its
candidate key for an Exact ecosystem is now the name as written. The same folded fallback has been added
there, in `scan_fs/mod.rs`, so a candidate that matched only by folding still matches. Its tests
pass unchanged.

The corpus census on `main` finds 0 case-only pairs in 28 targets, so the goldens are expected to stay
unchanged. T011's regeneration confirms this.

## Corpus regeneration (T011)

Run 46158845339 (`public-corpus.yml`, `regen_goldens=true`) produced 87 files. Of these, 86 are byte-identical to
the committed goldens. One differs: `hpack-hs-temporal-sdk/spdx-3.json`. Its only difference is 6 added lines:
the #1738 stray `Organization "Microsoft"` element, which is excluded. No golden is committed. `corpus.sh` on the
regenerated set (`branch/corpus.tsv`) finds 0 case-only pairs, the same as `main`.
