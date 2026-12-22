# Quality corpus and bench, base against head (T025), 2026-12-21

## Quality corpus

The local harness (`cargo run -p xtask -- quality --no-gate`) ran every target, with the base binary (`07be8bf`) and the head's. Local sbomqs is v2.1.1 against the corpus's v2.0.6, the same for both runs.

**17 targets measured, 1 unmeasurable in both runs:** `cmake-nlohmann-json`'s local clone fails to fetch (`remote origin already exists`), a cache problem on this machine.

| Target | What differs (wall time excluded) | Why |
|---|---|---|
| gradle-apache-solr | `sbom_bytes` 3,743,405 → 3,743,386 (−19) | C147 `cache:missing-tool,static:no-source-files` → `static:no-source-files` (`after.md`) |
| gradle-bitwarden-android | `sbom_bytes` 670,648 → 670,629 (−19) | the same |
| python-pytorch | `sbom_bytes` 731,981 → 731,876 (−105) | **not predicted.** Its Android Gradle tree gave C147 `cache:missing-tool`, which is now absent. A scan of its clone with both binaries, compared whole with `check.py --pair`, differs in nothing else |
| the other 14 | nothing | — |

- **Bands:** pkgs, edges, depth, files, graph completeness and sbomqs are unchanged on every target, so no band moves.
- **My miss:** I predicted the two Gradle targets but not pytorch, which also holds a Gradle project.

## Bench

`benchmark/source-tier` at the fixture pin `891f634`, scanned as the bench's default mode does (`--offline`, deep hash on, CycloneDX, an empty `HOME`). The base's bytes equal spec 1986's head and the refreshed baseline (for example `gradle-multi-project-medium` 134,816, `maven-multi-module-medium` 127,386).

| Fixture | Base bytes | Head bytes | Delta |
|---|---|---|---|
| gradle-multi-project-medium | 134,816 | 134,797 | −19 (C147) |
| the other 11 | — | identical | 0 |

No row is near the bench's 25% threshold.

## CI on the branch (T030, research R7)

Both dispatched on `ba435e7` (the PR's commit).

- **Quality corpus** (run 50922884261): on the 17 targets measured in both, every metric equals the local head run's, sbomqs excluded (CI's v2.0.6 against local v2.1.1). `cmake-nlohmann-json` is measured in CI and unmeasurable locally (the fetch problem above). No band violation.
- **Bench** (run 50922891390), against the baseline (main `07be8bf`, run 50877443393): of 53 fixture × mode rows, only `gradle-multi-project-medium`'s four differ, in output bytes alone: 134,816 → 134,797 (−19) in one format and 634,689 → 634,632 (−57, 19 per format) in three. Components 46 → 46. No regression at 25%.
- **R7:** CI's baseline bytes for that fixture (134,816) equal the local cold-`HOME` base, and the branch's delta equals the local prediction. CI's runner therefore read no Gradle cache, on main or on the branch.
