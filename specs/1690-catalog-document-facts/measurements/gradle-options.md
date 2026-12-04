# gradle's options (spec 1690, FR-002)

**Read and measured at `main` `e0372ed1` (0.20.1), 2026-12-04, before any change.**

## The variables

| Variable | Set by | Read at | Parsing and default |
|---|---|---|---|
| `WAYBILL_GRADLE_RESOLVE` | `GradleCliFlags::export_env` (`cli/scan_cmd.rs`), from `--gradle-resolve`: `"1"` or `"0"` | `gradle/mod.rs:209` | `env_flag`: `1`, `true`, `yes` (any case) are on; anything else off |
| `WAYBILL_GRADLE_RESOLVE_BUILDSCRIPT` | same, from `--gradle-resolve-buildscript` | `:210` | `env_flag` |
| `WAYBILL_GRADLE_DAEMON` | same, from `--gradle-daemon` | `:211` | `env_flag` |
| `WAYBILL_GRADLE_TIMEOUT_SECS` | same, from `--gradle-timeout-secs` (always written) | `:212` | integer; 300 when absent or unparsable |
| `WAYBILL_GRADLE_EXTRA_CONFIGURATIONS` | same, from `--gradle-extra-configurations`, joined with `,` | `:216` | split on `,`, empty parts dropped |
| `WAYBILL_OFFLINE` | `main.rs`, from `--offline`; `report/mod.rs` sets it itself | `:222` | present means offline |

Not flag-set, and unchanged by this feature: `WAYBILL_TEST_GRADLE_CACHE` (tests), `GRADLE_USER_HOME`, `HOME`, `PATH`.

## A hand-set `WAYBILL_GRADLE_*` variable has no effect

`export_env` writes all five unconditionally on every scan, so a value from the operator's shell is overwritten before the reader runs. None of the five flags declares `env =`.

**Measured** (`waybill-cli/tests/gradle_options_context.rs`, the repository's mock-wrapper fixture with `gradlew` wrapped to log its arguments):

| Run | Wrapper invocations |
|---|---|
| no option | none |
| `--gradle-resolve` | `projects --no-daemon --quiet --offline`; `dependencies --configuration runtimeClasspath --no-daemon --quiet --offline`; the same for `testRuntimeClasspath` |
| `WAYBILL_GRADLE_RESOLVE=1` alone | none; document equal to the no-option run |
| `--gradle-resolve --gradle-daemon` | the two `dependencies` calls without `--no-daemon` (the `projects` probe keeps it) |
| `--gradle-resolve --gradle-extra-configurations waybillFixtureClasspath` | a third `dependencies` call for that configuration |
| `--gradle-resolve --gradle-resolve-buildscript` | the same three calls as `--gradle-resolve`: not observable with this fixture |
| `--gradle-resolve --gradle-timeout-secs 45` | the same three calls: not observable in the arguments |

The spec's first draft assumed a hand-set variable took effect; it was corrected to this (US3 scenario 2, FR-015).

## Consequence for the design

On the scan path the values `catalog::context::gradle_options_from_env()` reads are always the scan command's: `export_env` is called once, at `cli/scan_cmd.rs:3390`. `report/mod.rs` also calls `read_all`; whether `export_env` has always run before it was not checked. Either way nothing changes there: the same parsing reads the same variables at the point the context is built, immediately before the readers run.
