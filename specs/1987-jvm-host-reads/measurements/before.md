# Before the change (T001, T004), 2026-12-21

**Base binary:** main `07be8bf26` (`waybill 0.22.1-dev`), kept as `<scratch>/m1987/waybill-base`. Main's head is `32aabe999`, which changes only bench docs (`docs/perf/`); `git diff --stat 07be8bf26 32aabe999 -- waybill-cli` is empty. `check.py`'s `BASE` is `32aabe999`.

## The probes (base outputs in `<scratch>/m1987/base/{g,e}`)

```text
empty	components=[pkg:generic/waybill-fixture-app pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0]	cache-freshness=[]	C104=partial | transitive-edges-unresolvable: maven
warm	components=[pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0 pkg:maven/org.waybill.fixture.ext/waybill-fixture-leaf@1.0.0]	cache-freshness=[fresh]	C104=complete
tree-with-jar	components=[waybill-fixture-child@1.0.0 waybill-fixture-dep@1.0.0]	dep-edges=[waybill-fixture-child@1.0.0]	dep-claim=complete
tree-pom-no-jar	components=[waybill-fixture-child@1.0.0 waybill-fixture-dep@1.0.0]	dep-edges=[]	dep-claim=unknown
host-no-flag	components=[waybill-fixture-dep@1.0.0]	dep-edges=[]	dep-claim=unknown
host-flag	components=[waybill-fixture-dep@1.0.0]	dep-edges=[]	dep-claim=unknown
```

These match `specify-time.md`.

## Real trees with a synthetic cache (`synthetic-cache.sh`)

Quality-corpus clones at their pins: solr `28c1bc1f9394`, bitwarden `d817f6b4bf7c`. The cache holds one POM per exact `pkg:maven` Gradle component of the empty-`HOME` scan (solr 778, bitwarden 190), each with one synthetic leaf.

| Tree | Empty `HOME` | Warm `HOME` | Whole-document difference |
|---|---|---|---|
| solr | 1242 components, 1523 edges, C104 `partial` | the same | C147: `cache:missing-tool,static:no-source-files` → `cache:cache-miss,static:no-source-files` |
| bitwarden | 343 components, 150 edges, C104 `partial` | the same | the same C147 change |

`check.py --subset` reports 0 missing and 0 added for both trees.

- **No component or edge changes:** the cache tier seeds from its own `static_parser::extract_direct_coords`, which matches none of the coordinates the static tier emits for these trees, so it falls back (`cache-miss`).
- **The host still leaks in, through C147:** an absent cache records `missing-tool`, a present one `cache-miss`.
- **Consequence for the plan:** with the gate off, the cache tier records `operator-opt-out`, as the subprocess tier does without `--gradle-resolve`, which C147 omits. `missing-tool` would be false on a host that has a cache.
- **Predicted:** C147 loses its `cache:*` entry on every default Gradle scan. That covers the 13 committed fixtures carrying `cache:missing-tool` (`catalog_facts/{gradle,gradle_options/none,malformed,merged-archive}.cdx.json` and the nine `document_facts/split/*` documents), and the solr and bitwarden documents.
- **Under the opt-in** (research R2), the augmentation seeds from the static tier's own components, so this synthetic cache will hit.

## CI's Gradle scans (research R7)

- **No matching run to compare:** the last quality run with artifacts (50856643748) measured a subset with no Gradle target, scanning `eb3b971`. The last full nightly (50722996477) is at `383eecb`, three specs back.
- **Local measurement:** the harness with main's binary gives solr 1163 pkgs / 1523 edges / depth 8 and bitwarden 339 / 151 / 6, both `partial`. `git diff eb3b971 07be8bf -- waybill-cli/src` is empty.
- **Moved to T030:** compare T028's quality dispatch on this branch with the local harness at the same commit. Equal Gradle metrics show CI's runner read no Gradle cache. Done: `quality-bench.md`, "CI on the branch": equal, so no cache was read.

## Committed fixtures citing the cache tier or a Maven walk

- **`waybill:gradle-subproject-tier` `cache` or `waybill:cache-freshness`:** only in test sources, `tests/gradle_ladder.rs` and `tests/gradle_projects_merge.rs`. No committed document.
- **`waybill:source-type` `transitive`:** 6 public-corpus goldens (haskell and nix; not Maven). No committed Maven fixture document has a walked coordinate.
