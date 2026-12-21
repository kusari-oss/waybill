# waybill perf numbers

Generated from `docs/perf/baseline.json` captured at:

- **waybill commit**: `07be8bf26d5c540f01c7e3b05a4b9639aa411f25`
- **fixtures pin**: `891f63429480554cd2fedd48de8e5c0bdd6ba943`
- **runner**: `Linux runnervmee2he 7.0.0-1024-azure x86_64` (noise class: `Reference`)
- **compiler**: `rustc 1.98.1 (48a229cea 2026-09-01)`
- **duration**: 51s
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
| `default` | 50 | 2792 | 52134 | 33 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 50 | 3024 | 52134 | 33 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash-plus-triple-format` | 50 | 2748 | 282984 | 33 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 50 | 2808 | 282984 | 33 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `cargo-workspace-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 3572 | 89516 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 50 | 2752 | 89516 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash-plus-triple-format` | 50 | 2788 | 439154 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 50 | 3120 | 439154 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `cmake-project-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2808 | 136476 | 75 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 100 | 2780 | 136476 | 75 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash-plus-triple-format` | 100 | 6092 | 731588 | 75 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 100 | 2768 | 731588 | 75 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `conan-project-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 2728 | 82980 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 50 | 2792 | 82980 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash-plus-triple-format` | 50 | 2808 | 405484 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 50 | 2776 | 405484 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `debian-slim`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 1104 | 134016 | 1169321 | 158 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 1103 | 133832 | 1778969 | 922 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 1153 | 133800 | 3468524 | 158 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `gem-bundler-small`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 5872 | 59682 | 35 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 50 | 2772 | 59682 | 35 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash-plus-triple-format` | 50 | 2760 | 310323 | 35 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 50 | 2776 | 310323 | 35 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `go-module-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2732 | 103023 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 101 | 2752 | 103023 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash-plus-triple-format` | 100 | 2512 | 523736 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 100 | 2560 | 523736 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `gradle-multi-project-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2772 | 134816 | 46 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 100 | 2772 | 134816 | 46 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash-plus-triple-format` | 100 | 2784 | 634689 | 46 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 100 | 2808 | 634689 | 46 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `linux-binaries-50`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 3164 | 145004 | 61 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 100 | 2816 | 145004 | 61 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `maven-multi-module-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 100 | 2824 | 127386 | 52 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 100 | 3108 | 127386 | 52 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash-plus-triple-format` | 100 | 2988 | 623742 | 52 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 100 | 3068 | 623742 | 52 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `npm-monorepo-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 5828 | 102101 | 44 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 50 | 2760 | 102101 | 44 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash-plus-triple-format` | 50 | 2824 | 487187 | 44 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 50 | 2772 | 487187 | 44 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `nuget-solution-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 2760 | 85671 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 50 | 2848 | 85671 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash-plus-triple-format` | 50 | 2940 | 412201 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 50 | 2824 | 412201 | 41 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `pip-poetry-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 2800 | 87023 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 50 | 5840 | 87023 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash-plus-triple-format` | 50 | 5744 | 419083 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 50 | 2796 | 419083 | 36 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

## `vcpkg-project-medium`

| mode | median wall-clock (ms) | peak RSS (KB) | output bytes | components | exit | fixture-sha | waybill-sha |
|---|---:|---:|---:|---:|---|---|---|
| `default` | 50 | 2996 | 128421 | 79 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash` | 50 | 3788 | 128421 | 79 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `no-deep-hash-plus-triple-format` | 100 | 2760 | 705569 | 79 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |
| `triple-format` | 100 | 2780 | 705569 | 79 | success | `891f63429480554cd2fedd48de8e5c0bdd6ba943` | `07be8bf26d5c540f01c7e3b05a4b9639aa411f25` |

---

_Baseline captured at 2026-12-21T19:18:37.772154206+00:00 (51s) on `Linux runnervmee2he 7.0.0-1024-azure x86_64` (Reference). Regenerate this
page after each `docs/perf/baseline.json` refresh via
`cargo run -p xtask -- bench-docs`. To refresh the baseline
itself see [refreshing-the-baseline.md](refreshing-the-baseline.md)
— it must come from a reference-class CI runner, not a local
machine._
