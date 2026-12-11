# waybill perf numbers

Generated from `docs/perf/baseline.json` captured at:

- **waybill commit**: `38180b53971809d0d763c4075aed9d8a288593d3`
- **fixtures pin**: `891f63429480554cd2fedd48de8e5c0bdd6ba943`
- **runner**: `Linux runnervm5g69j 7.0.0-1020-azure x86_64` (noise class: `Reference`)
- **compiler**: `rustc 1.98.1 (48a229cea 2026-09-01)`
- **duration**: 63s
- **schema version**: 1

## Reference architecture

Numbers below reflect the Linux x86_64 GitHub-hosted-runner
class per waybill spec 669 Assumption 1. Cross-host projections
are deferred to a future milestone; use these numbers as an
upper-bound reference on quieter hardware and expect drift on
macOS runners (m094 noise-class = `Noisy`).

## `bazel-monorepo-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 2640 | 51295 | 33 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 50 | 2656 | 51295 | 33 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash-plus-triple-format` | 50 | 2800 | 266874 | 33 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 50 | 10044 | 266874 | 33 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `cargo-workspace-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 2584 | 89231 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 50 | 2824 | 89231 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash-plus-triple-format` | 50 | 2636 | 438564 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 50 | 2804 | 438564 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `cmake-project-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2560 | 135804 | 75 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `fingerprints-corpus` | 0 | 0 | 0 | 0 | corpus-unreachable | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 100 | 2552 | 135804 | 75 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash-plus-triple-format` | 100 | 3068 | 730029 | 75 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 100 | 2716 | 730029 | 75 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `conan-project-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 2812 | 62425 | 38 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `fingerprints-corpus` | 0 | 0 | 0 | 0 | corpus-unreachable | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 50 | 2716 | 62425 | 38 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash-plus-triple-format` | 50 | 2552 | 351425 | 38 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 50 | 2828 | 351425 | 38 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `debian-slim`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 1453 | 124744 | 1168641 | 158 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 1453 | 124876 | 1778289 | 922 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 1503 | 124904 | 3466957 | 158 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `gem-bundler-small`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2812 | 58708 | 35 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 100 | 2520 | 58708 | 35 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash-plus-triple-format` | 100 | 2540 | 308462 | 35 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 100 | 2640 | 308462 | 35 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `go-module-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2780 | 102351 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 100 | 2712 | 102351 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash-plus-triple-format` | 100 | 2596 | 522177 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 100 | 4772 | 522177 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `gradle-multi-project-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 150 | 25424 | 142798 | 47 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 150 | 25400 | 142798 | 47 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash-plus-triple-format` | 150 | 25368 | 661867 | 47 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 150 | 25416 | 661867 | 47 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `linux-binaries-50`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2616 | 144488 | 61 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `fingerprints-corpus` | 0 | 0 | 0 | 0 | corpus-unreachable | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 100 | 2532 | 144488 | 61 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `maven-multi-module-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 150 | 23544 | 123837 | 53 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 150 | 23616 | 123837 | 53 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash-plus-triple-format` | 150 | 23616 | 593996 | 53 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 150 | 23608 | 593996 | 53 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `npm-monorepo-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 2520 | 102206 | 45 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 50 | 2628 | 102206 | 45 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash-plus-triple-format` | 50 | 2560 | 486405 | 45 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 50 | 2632 | 486405 | 45 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `nuget-solution-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 2540 | 84999 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 50 | 2696 | 84999 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash-plus-triple-format` | 100 | 2604 | 410642 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 100 | 2640 | 410642 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `pip-poetry-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 2560 | 86293 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 50 | 2800 | 86293 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash-plus-triple-format` | 50 | 2648 | 409683 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 50 | 2592 | 409683 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

## `vcpkg-project-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2792 | 126100 | 79 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `fingerprints-corpus` | 0 | 0 | 0 | 0 | corpus-unreachable | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash` | 100 | 2528 | 126100 | 79 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `no-deep-hash-plus-triple-format` | 100 | 2620 | 687405 | 79 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |
| `triple-format` | 100 | 2500 | 687405 | 79 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `38180b53971809d0d763c4075aed9d8a288593d3` |

---

_Baseline captured at 2026-12-11T00:29:07.208310391+00:00 (63s) on `Linux runnervm5g69j 7.0.0-1020-azure x86_64` (Reference). Regenerate this
page after each `docs/perf/baseline.json` refresh via
`cargo run -p xtask -- bench-docs`. To refresh the baseline
itself see [refreshing-the-baseline.md](refreshing-the-baseline.md)
— it must come from a reference-class CI runner, not a local
machine._
