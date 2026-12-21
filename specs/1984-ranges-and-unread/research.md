# Research: ranges, placeholders and unread declarations (spec 1984)

Measurements are in `measurements/before.md` (M1–M5), from `measurements/ranges-probe.sh` and `noversion-probe.sh` on main `383eecb`.

## R1. One exact-version test, per ecosystem grammar

- **Decision:** a new module, `waybill-cli/src/scan_fs/package_db/version_requirement.rs`, with `exact(grammar, raw) -> Option<String>`. It returns the version when `raw` names one version (A1), with any exact operator removed, and `None` for a range, a dynamic version, a branch constraint or a placeholder. Each reader calls it where it now writes the declared string into the package URL.
- **"Not exact" is decided by range syntax, never by a version's shape** (analyze I2). A requirement is exact unless, after its grammar's exact operator is removed:
  - it is empty or `unspecified`;
  - it contains whitespace or one of `^ ~ < > = * | , ( ) [ ]`;
  - a dot-separated segment is `x`, `X`, `*` or `+`;
  - or it is a dynamic keyword or a branch (per grammar, below).

  So `1.2.3+build.5` and `13.8+deb13u6` are exact (M4: the corpus's 72 `+` versions), as is Maven's `r09` (M6, `@r09` today). `1.+` and `+` are not. The first design required a leading digit and would have made `r09` versionless.
- **Exact forms, per grammar (A1):**

  | Grammar | Readers | Exact besides a plain version | Never exact |
  |---|---|---|---|
  | composer | composer | `=v`, `==v`; a stability flag is dropped (`1.0.0@dev` → `1.0.0`) | `dev-*`, `*-dev` (branches, A2); `\|\|` alternatives |
  | cocoapods | cocoapods | `= v` | |
  | hex | `mix.exs`, `rebar.config` | `== v` | |
  | maven | pom, Gradle (both DSLs), sbt | `[v]`; Gradle `v!!` | `latest.*`, `RELEASE`, `LATEST` (A2) |
  | nuget | `.csproj` | `[v]`; a bare version is exact (A1) | |
  | pub | pub | | `any`, an empty constraint |
  | helm | helm | `=v` | a version with fewer than three numeric parts (`1.2`), which Helm's constraint library reads as `1.2.x` |

- **Helm's partial version, checked at implement time (T005):** Masterminds/semver's README (read 2026-12-21) settles a full version: "`=`: equal (aliased to no operator)", so `1.2.3` is exact. It does not say how a partial constraint such as `1.2` reads: its wildcard section covers only an explicit `x`, `X` or `*`, and its tilde section only `~1.2`.
  - A probe running the library itself was not run: the session's permission rules declined fetching and running the module.
  - **Decision:** `1.2` is not exact, whatever the library makes of it. A chart's version is a full SemVer 2 version, so `@1.2` names no chart version as written. Versionless, with `1.2` kept in `waybill:requirement-ranges`, is true under either reading.
- **Rationale:** the defect is one rule applied eleven times. One function, with a test table per grammar, is cheaper to test and to mutate than eleven inline checks. Conan's `unpinned` (spec 1981) stays as it is: its `[`-prefix test is already its exact rule.
- **Alternatives:**
  - A trait per reader: more code for the same table.
  - Reusing pip's `pinned_version_from`: it parses PEP 440, a different grammar.

## R2. Where each reader writes the version

| Reader | Function (file) | Today | Change |
|---|---|---|---|
| composer | `emit_design_tier_components` (`composer.rs`) | `@{sanitize(constraint)}` | `exact(composer)`: versionless when `None` |
| cocoapods | `emit_design_tier_components` (`cocoapods.rs`) | `@{sanitized}` | the same, cocoapods |
| pub | `emit_design_tier_components` (`dart.rs`) | `@{constraint}` | the same, pub |
| hex (`mix.exs`) | `elixir.rs`, the manifest's design-tier path | `@{constraint}` | the same, hex |
| hex (`rebar.config`) | `erlang.rs`, the manifest's design-tier path | `@{constraint}` | the same, hex |
| sbt | `build_design_tier_component` (`scala.rs`) | `@{dep.version}` | the same, maven |
| Gradle static | `build_entry_with` (`gradle/static_parser.rs`) | the coordinate's version | the same, maven |
| Gradle Kotlin DSL | `resolve_and_emit` (`kotlin_dsl/build_script.rs`) | the coordinate's version | the same, maven |
| helm | `build_helm_entry` / `build_helm_purl` (`helm.rs`) | `@{version}` | the same, helm |
| Maven | the dependency's version match (`maven.rs`, `MavenVersion::Resolved`) | source tier, `@{range}` | a resolved value that is no exact version takes the design-tier branch (R3) |
| NuGet | the `<PackageReference>` loop (`nuget/mod.rs`), inline `Version=` | source tier, `@{range}` | a range joins the existing versionless design-tier path (#653), with R3's C151 |

Each versionless entry: `version` empty, `requirement_ranges = [raw as written]`, design tier, and the reader's C151 (R3). Its package URL is built without a version, as conan's `unpinned` and npm's design tier build it.

## R3. C151 and tier (A4)

- **Readers with a C151 today keep it:** composer, cocoapods, pub, hex, sbt, both Gradle DSLs and helm already give range components design tier and a C151 (M1).
- **Maven:** a range takes the existing unresolved branch (design tier, `requirement_ranges = [raw]`) with a new string, `version range in pom.xml; no version resolved`.
- **NuGet:** the same, with `version range in <file name>; no packages.lock.json pins it`.
- **Exact versions keep their tier.** C151 stays present iff the tier is design (C151's contract row).

## R4. Placeholders (found at plan time, M2)

- **Decision:** a dependency declared with no version is versionless, and `waybill:requirement-ranges` holds nothing, since no requirement was written. This covers:
  - cocoapods `pod 'X'` and its `:path`/`:git` forms (today `@unspecified`, `[""]`);
  - pub `sdk:`, `path:`, `git:` and bare (today `@unspecified`, `["unspecified"]`);
  - hex `path:`/`github:` (today `pkg:generic/<name>@unspecified`; the git form keeps its `vcs_url`).

  Each keeps its C151 where it has one.
- **Rationale:**
  - `unspecified` is a version nobody declared: the same false identity as a range (FR-001's rule; A2).
  - `[""]` and `["unspecified"]` are requirements nobody wrote.
  - dart-lang/http holds 8 such components (M3).
- **Not changed:** NuGet's `<PackageReference>` with no `Version` is already versionless.

## R5. conan (#2090)

- **`[test_requires]` in `conanfile.txt`:** a section the reader does not know (`parse_conanfile_txt`'s `Section` match). Decision: a `TestRequires` section with test scope, as `self.test_requires()` is read today.
- **`conanfile.py` list attributes:**
  - `assign_re` matches `requires|tool_requires|build_requires = [...]` with a body of `[^\]]*`, so a range's own `]` ends the list early. `token_re` also stops at whitespace.
  - Found at plan time: a `test_requires = [...]` class attribute is not matched at all. Measured: only `a` comes out of `requires = ["…a/1.0.0"]` plus `test_requires = ["…t/2.0.0"]`.
  - Decision: read the list body to its closing `]` outside quotes. Each quoted element is one requirement, spaces included (A8), read with `parse_dep_token`, so a `[…]` version is a range as in `conanfile.txt`. `test_requires` gets test scope.

## R6. pip's reasons count (#2093, A5, A6)

- **Decision:**
  - `UnnamedReason::unread_reader` returns `Some("pip")` for `path-not-a-project`, `path-outside-scan-root` and `url-not-a-distribution`, so every reason now has a reader.
  - `compositions.rs::unread_reader_ecosystem` maps `pip` to `pypi`, as it maps `gradle` to `maven`, so `compositions[]` stops claiming pypi complete.
  - The unit test `spec1981_only_gradle_maven_and_conan_records_are_counted` becomes the opposite assertion.
- **Rationale:** one rule, C104/C105 and C341 agree for every reader (clarify, A5 and A6).

## R7. What reads a versionless component

npm, pip, haskell, conan and NuGet (#653) already emit versionless design-tier components, so CPE, deps.dev, licence, edge and merge code already handles them.
- **Nothing new is needed:** deps.dev and CPE skip or wildcard a missing version as they do for those readers.
- **Merges:** two declarations of one package, one with a range and one exact (in different manifests), stay two components, because their package URLs differ, as with npm today.
- **To measure at implement time:** the suite census (every byte-compared baseline) and the real trees.

## Measurements to run during implementation

- **M6:** the two probes on the head, with every row of M1 and M2 checked.
- **M7:** the real trees (M3) on the head: dart-lang/http, cpp-mongo's composer range, and the lockfile controls.
- **M8:** the full test suite as the baseline census, then `check.py`-style masking for each changed baseline.
- **M9:** `scripts/corpus-diff-local.sh` (predicted: no golden differs); `quality-corpus.yml` and `bench.yml` dispatched on the branch (predicted: `cpp-mongo` changes one package URL, and the bench is unchanged).
