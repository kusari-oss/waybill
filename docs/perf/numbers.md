# waybill perf numbers

Generated from `docs/perf/baseline.json` captured at:

- **waybill commit**: `743cc95664ba02de2920618cecf7fc4d323c6ebe`
- **fixtures pin**: `891f63429480554cd2fedd48de8e5c0bdd6ba943`
- **runner**: `Linux runnervmee2he 7.0.0-1024-azure x86_64` (noise class: `Reference`)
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
| `default` | 100 | 2620 | 51967 | 33 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 100 | 2580 | 51967 | 33 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash-plus-triple-format` | 100 | 2584 | 268433 | 33 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 100 | 2696 | 268433 | 33 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `cargo-workspace-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2660 | 89516 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 100 | 2744 | 89516 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash-plus-triple-format` | 100 | 2528 | 439154 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 100 | 2484 | 439154 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `cmake-project-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2668 | 136476 | 75 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 100 | 2596 | 136476 | 75 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash-plus-triple-format` | 100 | 2788 | 731588 | 75 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 100 | 2792 | 731588 | 75 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `conan-project-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 2480 | 82973 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 50 | 2576 | 82973 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash-plus-triple-format` | 100 | 2544 | 405463 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 100 | 3208 | 405463 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `debian-slim`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 1453 | 133704 | 1169321 | 158 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 1453 | 133396 | 1778969 | 922 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 1453 | 133876 | 3468524 | 158 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `gem-bundler-small`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 3036 | 59682 | 35 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 100 | 2352 | 59682 | 35 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash-plus-triple-format` | 100 | 2600 | 310323 | 35 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 100 | 2720 | 310323 | 35 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `go-module-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 101 | 2560 | 103023 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 100 | 2568 | 103023 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash-plus-triple-format` | 100 | 2776 | 523736 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 100 | 2752 | 523736 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `gradle-multi-project-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 150 | 33992 | 142285 | 46 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 150 | 33988 | 142285 | 46 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash-plus-triple-format` | 150 | 34056 | 662241 | 46 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 150 | 34184 | 662241 | 46 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `linux-binaries-50`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2788 | 145004 | 61 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 100 | 2660 | 145004 | 61 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `maven-multi-module-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 150 | 31980 | 127261 | 52 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 150 | 31920 | 127261 | 52 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash-plus-triple-format` | 150 | 31924 | 604277 | 52 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 150 | 32116 | 604277 | 52 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `npm-monorepo-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 3048 | 102101 | 44 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 50 | 3248 | 102101 | 44 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash-plus-triple-format` | 50 | 2756 | 487187 | 44 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 50 | 2820 | 487187 | 44 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `nuget-solution-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2536 | 85671 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 100 | 2544 | 85671 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash-plus-triple-format` | 100 | 2632 | 412201 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 100 | 2580 | 412201 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `pip-poetry-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 3020 | 87023 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 50 | 3040 | 87023 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash-plus-triple-format` | 50 | 2572 | 419083 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 50 | 3028 | 419083 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

## `vcpkg-project-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 4628 | 128421 | 79 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash` | 100 | 2600 | 128421 | 79 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `no-deep-hash-plus-triple-format` | 100 | 2508 | 705569 | 79 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |
| `triple-format` | 100 | 2396 | 705569 | 79 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `743cc95664ba02de2920618cecf7fc4d323c6ebe` |

---

_Baseline captured at 2026-12-20T15:17:34.154933868+00:00 (63s) on `Linux runnervmee2he 7.0.0-1024-azure x86_64` (Reference). Regenerate this
page after each `docs/perf/baseline.json` refresh via
`cargo run -p xtask -- bench-docs`. To refresh the baseline
itself see [refreshing-the-baseline.md](refreshing-the-baseline.md)
— it must come from a reference-class CI runner, not a local
machine._
