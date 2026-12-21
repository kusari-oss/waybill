# Quality corpus and bench (T032, 2026-12-21)

## Predictions, measured locally (base `21bf784` against the head)

### Bench

`benchmark/source-tier` at the fixture pin `891f634` (`~/.cache/waybill/fixtures`), scanned as the bench's default mode scans: `--offline`, deep hash on, one CycloneDX file, each with an empty `HOME`. The base's output bytes equal `docs/perf/baseline.json`'s row for every fixture, so the local scan reproduces CI's.

| Fixture | Base bytes | Head bytes | Delta | Components | C104 head |
|---|---|---|---|---|---|
| bazel-monorepo-medium | 51,967 | 52,134 | +0.321% | 33 → 33 | `partial`, `transitive-edges-unresolvable: bazel` (was `complete`) |
| gradle-multi-project-medium | 134,649 | 134,816 | +0.124% | 46 → 46 | `partial`, `… maven` (was `complete`) |
| maven-multi-module-medium | 127,261 | 127,386 | +0.098% | 52 → 52 | `partial`, `… maven` (was `complete`) |
| conan-project-medium | 82,973 | 82,980 | +0.008% | 41 → 41 | `transitive-edges-unresolvable` gains `conan` |
| the other 8 | — | identical | 0 | unchanged | unchanged |

- **Predicted:** no row regresses at the bench's 25% threshold. Component counts are unchanged, and output bytes grow by at most 0.33% in the four rows above, in every mode, since each mode writes the same claims.
- **Not predicted:** wall-clock and RSS. Claims are decided in one pass over the components, so no measurable change is expected; CI's run measures it.

### Quality corpus

Local `sbomqs` (v2.1.1; CI pins v2.0.6, so only a difference compares) over the harness-flag documents of T001 and T029:

| Target | Base | Head |
|---|---|---|
| maven-guice | 6.6590 | 6.6590 |
| python-flask | 7.4850 | 7.4850 |

sbomqs does not score the moved claims. **Predicted:** no band moves. maven-guice's counts (packages, files, edges, depth) are unchanged (`after.md`).
