# Quality corpus and bench on the branch (T024, 2026-12-20)

## Quality corpus

`gh workflow run quality-corpus.yml --ref 1983-gradle-projects-merge -f branch=1983-gradle-projects-merge`,
the full corpus, run 50692028219 at `45c203cb`: one violation, the predicted
one (`real-trees.md`).

```
gradle-apache-solr           1065ms    6.68   1163     79   1523      8    no  partial
gradle-bitwarden-android      621ms    6.61    339      6    151      6    no  partial
VIOLATIONS (1)
  gradle-apache-solr  edges  expected 1233..1509, observed 1523
```

No other target's band moved, so the merge rules (R7) and the Maven optional
rank moved no other ecosystem's counts. The same 1523 was measured locally.
`gradle-apache-solr`'s edges band is re-authored in
`xtask/corpus/quality-corpus.toml` to 1371..1675 (1523 ± 10%, as the old
range was 1371 ± 10%), with the attribution. The harness, gated, then passes
both Gradle targets locally with the head binary.

## Bench

`gh workflow run bench.yml --ref 1983-gradle-projects-merge`, run 50692030483
at `45c203cb`, all 53 fixture-mode rows. Against `docs/perf/baseline.json`
(`743cc95`), only the four `gradle-multi-project-medium` rows change output
bytes, as `real-trees.md` predicted:

| Mode | Baseline bytes | Run bytes | Change |
|---|---|---|---|
| `default`, `no-deep-hash` | 142,285 | 134,649 | −7,636 (−5.4%) |
| `triple-format`, `no-deep-hash-plus-triple-format` | 662,241 | 614,769 | −47,472 (−7.2%) |

Component counts are unchanged (46), and the run's regression diff reports
none. Its one "improvement" is debian-slim's wall clock (1,453 → 1,052 ms),
which this spec does not touch: a faster runner.

**Baseline:** the four Gradle rows are replaced with the run's rows (each row
records its own commit, now `45c203cb`), and `numbers.md` regenerated
(`cargo run -p xtask -- bench-docs`). The rest of the file is kept. Taking the
whole run file, as #2096 did, would also have lowered debian-slim's wall-clock
baseline to 1,052 ms. That is above the comparison's 200 ms noise floor
(`xtask/src/bench/compare.rs`), so a later run at the old speed would read as
a 38% regression. The Gradle rows' wall clock and RSS are under the floors
(200 ms, 51,200 KB), so their single-run values cannot trip the comparison.
`cargo nextest run -p xtask`: 277 passed.
