# Real trees, before and after (T029, SC-005)

2026-12-19, macOS (arm64). Base: main `37f369eb0`. Head: this branch's
working tree. The same trees, `--offline`, a fresh `HOME` per scan, CycloneDX.
powsybl-core was also scanned online, each binary with its own fresh `HOME`,
to count the deps.dev lookups.

| Tree | Revision |
|---|---|
| powsybl/powsybl-core | `c2a3c5e0ca8624cef9b7bd8bd0bfdf0356411397` (shallow clone) |
| opfab/operatorfabric-core | `b5f90681ffe14124b87d0f5e35852ffee1b7934e` (shallow clone) |
| pantsbuild/example-django | the corpus fork `kusari-sandbox/example-django` at `7da716ffb9af72c9ab5d10d43c221ae7d6469ad9` |
| StackStorm/st2 | `d7293fed0f214e5f9599c2a81646503449ddce96` (shallow clone) |
| waybill-test-fixtures `benchmark/source-tier/conan-project-medium` | `891f63429480554cd2fedd48de8e5c0bdd6ba943` |

## Results

| Tree | Measure | Base | Head | Target met |
|---|---|---|---|---|
| powsybl-core | Maven purls containing `${` | 113 of 185 | 0 of 185 | yes |
| powsybl-core | deps.dev keys naming `${` (online; keys read from the run's deps.dev cache, which stores each key in full) | 79 of 99 | 0 of 99 | yes |
| powsybl-core | C341 `maven-placeholder-unresolved` | — | 0 (every placeholder expanded) | — |
| powsybl-core | orphaned components (C105) | 59 | 5 | — |
| operatorfabric-core | Maven components | 1 | 42 | yes |
| operatorfabric-core | C341 Gradle records, `declarations-unread` | 0, absent | 0, absent | yes |
| example-django | names emitted both versioned and versionless | 12 | 0 | yes |
| st2 | names emitted both versioned and versionless | 59 | 5, each explained below | yes |
| st2 | git packages as `pkg:generic` | 4 | 0 | yes |
| conan-project-medium | conan components, citing `conan.lock` | 35, 0 | 38, 38 | yes |

Component totals (base → head): powsybl-core 191 → 191, operatorfabric-core
1632 → 1673, example-django 47 → 35, st2 351 → 293, conan-project-medium 39 → 42.

## operatorfabric-core: read plus unread against a hand count

Every line of its 22 `build.gradle` files that starts with a configuration name
(116), split into arguments: 4 are configuration blocks or `.exclude` calls, 13
are `project(…)` dependencies, and 111 are external declaration arguments
naming 42 distinct coordinates. The document has 42 Maven components and no
unread declaration: 37 `ext` map entries, 1 quoted literal with a version, and
4 quoted `g:a` literals with no version (Spring Boot's plugin manages it), each
versionless with its unresolved reason.

The 4 versionless ones were found by this count. The parser had skipped a
coordinate without a version silently, on main and on the branch, which FR-014
does not allow. A `g:a` coordinate names a package, so it is now emitted
versionless, design tier, with the static reader's existing reason, as the
Maven reader emits a `<dependency>` without `<version>`. An empty group or
artifact, and a string with no `:`, is recorded as `gradle-notation-unread`.

Orphans rose 506 → 547, the 41 new components: the static tier emits components
without edges ("US3 emits COMPONENTS ONLY", `static_parser.rs`). The one literal
read on main had no edge either. Recorded as a follow-up, not changed here.

## st2: the five names still emitted both ways

| Name | Versionless from | Locked in | Why not reconciled |
|---|---|---|---|
| `importlib-metadata` | `requirements-pants.txt`, `requirements.txt`, `st2client/requirements.txt` | `st2.lock`, `twine.lock` | direct in two resolves (st2, twine) |
| `requests` | `requirements-pants.txt`, `contrib/examples/requirements.txt`, `pants-plugins/release/requirements.txt`, a test fixture | `st2.lock`; `pants-plugins.lock`, `twine.lock` | direct in two resolves (st2, pants-plugins) |
| `dnspython` | `requirements.txt`, `st2common/requirements.txt` | `st2.lock` | no resolve has it as a direct requirement |
| `referencing` | `requirements.txt`, `contrib/runners/orquesta_runner/requirements.txt` | `st2.lock` | no resolve has it as a direct requirement |
| `isort` | `test-requirements.txt` | `pylint.lock` | no resolve has it as a direct requirement |

The root `BUILD`'s `python_requirements` reads `requirements-pants.txt`. st2's
`requirements.txt` files are generated for pip installs ("Don't edit this
file. It's generated automatically!"), and `test-requirements.txt` is not a
Pants requirements source. `dnspython`, `referencing` and `isort` are not in
any resolve's `generated_with_requirements`, so they are transitive pins there,
and reconciling them would claim a requirement the resolve does not have.

## Residuals recorded as follow-ups

- powsybl-core still has 89 `@unknown` Maven purls: the version-only
  placeholder copy (research M2), unchanged by design (A1).
- Static-tier Gradle components have no edge from their project (above).
