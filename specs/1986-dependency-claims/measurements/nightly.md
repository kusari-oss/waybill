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

## CI runs on the branch (`a121704d6`)

### Bench (run 50852685689, checked out `a121704d6`)

- **Rows:** 53, all `success`. Regression diff against the baseline `743cc95` at 25%: none.
- **The four predicted rows** have exactly the local head's default-mode bytes, with unchanged component counts:

  | Fixture | Default bytes | Triple-format bytes | Components |
  |---|---|---|---|
  | bazel-monorepo-medium | 52,134 | 282,984 | 33 |
  | gradle-multi-project-medium | 134,816 | 634,689 | 46 |
  | maven-multi-module-medium | 127,386 | 623,742 | 52 |
  | conan-project-medium | 82,980 | 405,484 | 41 |

- **The baseline:** `docs/perf/baseline.json` is left as it is. Each change is under 0.33%, far below the threshold, and its other rows are a run of `743cc95`. Refreshing it from a run of main after landing, as #2096 did for spec 1981, keeps one commit per baseline.

### Quality corpus (run 50852680232; its log's `scanned commit` is `a121704d6`)

- **Bands:** 18 targets, no violations.
- **Against spec 1985's branch run** (50750301371, `693b346b0`), three rows differ, none predicted (the local prediction covered maven-guice and python-flask only):

  | Target | 1985 | Branch | Cause, from the documents (base and head scanned locally with the harness's flags, compared whole) |
  |---|---|---|---|
  | uv-meilisearch-python | self-report `complete` | `partial` | The target's pins are a `Pipfile.lock` (29 pypi components), which lists packages without their dependencies; C105 adds `transitive-edges-unresolvable: pypi`. In scope since clarify Q3. sbomqs unchanged (6.77). |
  | ruby-rails | sbomqs 6.45 | 6.43 | `declarations-unread: gem` degrades rubygems' inventory (spec 1981's rule), so 298 gem claims' `assemblies` go `complete` → `incomplete`. Locally 6.419 → 6.401. |
  | cpp-mongo | sbomqs 6.15 | 6.10 | mozjs's lockless test crate `gluesmith` records 3 `cargo-lock-absent` declarations, its project and the root no longer claim `complete`, and C105 names `bazel` too. Locally 6.153 → 6.107. |

- **A defect found here, fixed after this run:** ruby-rails' C341 held 75 `gem-lock-absent` records.
  - **The false ones:** 12 framework gemspecs' 73 runtime dependencies (`actioncable` … `railties`). The root `Gemfile.lock` lists those gems under `PATH`, at `8.1.3`, but each gemspec's version is a constant (`0.0.0-unknown` to the reader). The rule asked only for a sibling lock, and matching by package URL would still have missed them.
  - **The fix:** a gemspec whose gem any lock in the scan lists by name is resolved by that lock. The regression fixture `dependency_claims/gemspec-in-bundle` has a constant version. It records a false declaration on the pre-fix binaries, including a purl-matching variant, and none on the fix.
  - **ruby-rails now** records only `tools/rail_inspector`'s 2, a gemspec no lock lists. Its local sbomqs is 6.401 before and after the fix, since one unread gemspec degrades rubygems as 75 do.
  - **Committed trees:** the census against the previous head shows only the new fixtures.
