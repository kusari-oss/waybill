# Before: main `383eecb` (2026-12-21)

All runs offline with an empty `HOME`. Binary: `cargo build -p waybill --bin waybill` at `383eecb` (kept as the base for every head comparison).

## M1. Ranges in the package URL (`ranges-probe.sh`, `--include-declared-deps`, no lockfile)

22 components from eleven readers carry a range or dynamic version:

| Reader | Package URLs |
|---|---|
| cocoapods | `WaybillFixtureLib@~>_1.2`, `WaybillFixtureOther@>=_2.0` |
| composer | `lib@^1.2`, `other@>=2.0_<3.0`, `star@1.*` |
| hex (`mix.exs`) | `waybill_fixture_lib@~>_1.2`, `waybill_fixture_other@>=_2.0.0_and_<_3.0.0` |
| hex (`rebar.config`) | `waybill_fixture_lib@~>_1.2` |
| maven (`pom.xml`) | `waybill-fixture-range@[1.0,2.0)` (source tier, no C151) |
| gradle static | `waybill-fixture-range@[1.0,2.0)`, `waybill-fixture-dyn@1.%2B`, `waybill-fixture-latest@latest.release` |
| gradle Kotlin DSL | `waybill-fixture-range@[1.0,2.0)`, `waybill-fixture-dyn@1.%2B` |
| sbt | `waybill-fixture-range_2.13@[1.0,2.0)`, `waybill-fixture-dyn_2.13@1.+` |
| helm | `waybill-fixture-lib@^1.2.0` |
| nuget | `Waybill.Fixture.Range@[1.0,2.0)`, `Waybill.Fixture.Float@1.*` (source tier, no C151) |
| pub | `waybill_fixture_lib@^1.2.0`, `waybill_fixture_other@>=2.0.0_<3.0.0`, `waybill_fixture_any@any` |

Controls:
- every `1.4.0` is `@1.4.0` (composer, cocoapods, hex, pub and sbt also record `["1.4.0"]` in `waybill:requirement-ranges`; maven, gradle, helm and nuget record nothing);
- npm, pip, haskell and `conanfile.txt` give ranges the target shape (versionless, `waybill:requirement-ranges`, C151). npm also makes an exact `1.4.0` versionless, unlike every other reader; npm is not changed here;
- with a lockfile (composer, pub, Gradle `gradle.lockfile`) only the locked versions appear.

C151 on the range components today: composer "no matching entry in composer.lock", cocoapods "… Podfile.lock", hex "… mix.lock" / "… rebar.lock", pub "… pubspec.lock", gradle static "declared in build.gradle; US2 cache reader had no matching seed", Kotlin DSL "Kotlin DSL buildscript declaration; --include-declared-deps enables emission", sbt "declared in build.sbt; no coursier-resolved lockfile", helm "unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable". All design tier. Maven and nuget: source tier, no C151.

## M2. Placeholder versions (`noversion-probe.sh`, found at plan time)

A dependency declared with no version (an SDK, a path or git dependency, or no constraint):

| Reader | Today |
|---|---|
| cocoapods (`pod 'X'`, `:path`, `:git`) | `@unspecified`, `waybill:requirement-ranges` `[""]` |
| hex (`mix.exs` `path:`, `github:`) | `pkg:generic/<name>@unspecified` (the git one with `vcs_url`), no ranges |
| pub (`sdk:`, `path:`, `git:`, bare) | `@unspecified`, `waybill:requirement-ranges` `["unspecified"]` |
| nuget (`<PackageReference>` with no `Version`) | versionless (correct) |
| helm (dependency with no `version`) | the cataloger fails: no component at all, the chart included (a warning in the log; out of scope) |

## M3. Real trees

| Tree | Commit | Result on main |
|---|---|---|
| dart-lang/http (17 `pubspec.yaml`, no `pubspec.lock`) | `3dff6d3` | 89 versioned pub components: 67 with a range version, 8 `@unspecified`. Default mode (no `--include-declared-deps` needed). |
| elixir-plug/plug (`mix.lock` present) | `d3c95ac` | 9 versioned components, no range: the lockfile control |
| prometheus-community/helm-charts | `79b0dfc` | scanned from the repository root, no chart dependency is read (4 components, none helm); scanned at `charts/kube-prometheus-stack`, its exact dependencies are read, and five `pkg:generic/__PLACEHOLDER_…__` components appear (out of scope) |
| quality corpus `cpp-mongo` (cached checkout) | `41a5752480dd` | one range version: `pkg:composer/google/auth@^v1.3.0` (grpc's `composer.json`, no `composer.lock`) |

## M4. The corpus, the quality corpus and the bench (base binary)

- **Public corpus:** 0 of 11,944 package URLs in the 28 committed CycloneDX goldens (`cdx.json`) has a range version; the 72 range-character matches are real versions with `+`. No golden holds one of pip's three C341 reasons. Predicted unchanged.
- **Quality corpus** (cached checkouts scanned with the harness's flags): `cpp-mongo` has the one range above; `python-flask`, `python-ansible` and `pants-backend-ai` have none and no pip reasons. `maven-guice`, `python-pytorch` and the rest were not cached here; CI's run on the branch checks them.
- **Bench fixtures** (`891f6342`): `nuget-solution-medium`, `maven-multi-module-medium`, `conan-project-medium` and `pip-poetry-medium` have no range version and no pip reason. `conan-project-medium`'s `conanfile.txt` has no `[test_requires]`. Predicted unchanged.

## M5. #2090 and #2093 (from the specify-time probes, unchanged at plan time)

- `conanfile.txt` with `[test_requires] waybill-fixture-t/2.0.0`: no `t`. `conanfile.py` `requires = ["waybill-fixture-a/1.0.0", "waybill-fixture-r/[>=1.0 <2]"]`: only `a`.
- pip: C341 `path-not-a-project` and `url-not-a-distribution` with C104 `complete`.

## M6. Exact forms and a non-digit version (`exactforms-probe.sh`, found at analyze)

| Reader | Declared | Today |
|---|---|---|
| composer | `=1.4.0`, `==1.4.0`, `v1.4.0` | `@=1.4.0`, `@==1.4.0`, `@v1.4.0` |
| cocoapods | `= 1.4.0` | `@=_1.4.0` |
| hex (`mix.exs`) | `== 1.4.0` | `@==_1.4.0` |
| maven (`pom.xml`) | `[1.4.0]` | `@[1.4.0]` |
| maven (`pom.xml`) | `r09` (a real exact version that does not start with a digit) | `@r09` |
| gradle static | `1.4.0!!` | `@1.4.0!!` |
| nuget | `[1.4.0]` | `@[1.4.0]` |

Every explicitly exact form carries its operator into the version: another false identity, fixed by FR-004. `r09` is right today, and must stay `@r09`. In the 28 committed corpus goldens, none of the 95 versioned package URLs in these ecosystems starts with anything but a digit, so the corpus cannot show this case.

## M7. Committed fixtures (T003, `census.sh`)

`census.sh <base binary> <dir>` lists the 123 committed fixture directories (outside `public_corpus/`) that hold one of the eleven manifests without its lockfile, a conanfile or a requirements file, and scans each with the base binary.
- **Result:** 0 package URLs with a range, dynamic or `unspecified` version; 0 documents with one of pip's three C341 reasons.
- **Positive control:** the same script over this spec's own fixtures (`waybill-cli/tests/fixtures/declared_ranges`) reports 42 (40 versions, 2 pip-reason documents).
- **Not scanned:** trees that 40 test sources write in code. The full-suite census at each story's checkpoint covers them.

`check.py --controls`: all 12 controls reported, including three real versions (`0.4.83+curl-8.15.0`, `5.2.37-2+b9`, `r09`) that must not be.
