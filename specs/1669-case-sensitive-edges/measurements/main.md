# Measurements on `main` (070531bc)

`./fixture.sh target/debug/waybill main` → `main/summary.tsv`; `./corpus.sh <goldens> main` → `main/corpus.tsv`.
The three formats agree on every component and every package-to-package edge in every tree below. The
`-> None` rows in spdx3 come from `summarize.py`: relationship targets that are not packages. They are
the same on both builds.

| tree | components (excluding base, main module) | main-module edges | note |
|---|---|---|---|
| (a) `.cabal` QuickCheck/quickcheck/Text/text | 4 | 2: `quickcheck`, `Text` | #1686 reproduced |
| (b) hpack, same names | 4 | 2: `QuickCheck`, `Text` | a different pair from (a) |
| (c) QuickCheck, Text | 2 | 2 | negative control |
| (d1) `quickcheck` declared, freeze pins `QuickCheck ==2.0` | 1: `QuickCheck@2.0` | 1 → `QuickCheck@2.0` | fold-only match **exists** in Haskell: the reader suppresses the versionless declaration case-insensitively, and the edge resolves only by folding (U1) |
| (d2) `quickcheck` and `QuickCheck` declared, same freeze | 1: `QuickCheck@2.0` | 1 → `QuickCheck@2.0` | both forms resolve to the pin |
| npm `JSONStream@1.0.0` / `jsonstream@2.0.0` | 2 | 2 | both edges present on `main` (cause not traced; covered by the branch tests) |
| golang `Logrus@v1.0.0` / `logrus@v2.0.0` | 2 | 2 | both edges present on `main` |
| maven `Lib@1.0.0` / `lib@2.0.0` | 2 | 1: `lib@2.0.0` | same defect as Hackage, via the `group:artifact` key |

Corpus: 0 case-only pairs in 28 targets. The census is live: on a scan of a `QuickCheck`/`quickcheck`
fixture it reports 2 rows. The goldens are therefore expected to stay unchanged.

The registry probes are in `probes/` and the decisions in research R2.
