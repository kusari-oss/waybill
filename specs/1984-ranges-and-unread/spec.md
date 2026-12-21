# Feature Specification: A declared version requirement is never a package URL's version, and a declaration waybill cannot read is recorded and counted (#2091, #2090, #2093)

**Feature Branch**: `1984-ranges-and-unread`
**Created**: 2026-12-21
**Status**: Draft
**Input**: User description: eleven readers put a range or dynamic version in the package URL when no lockfile pins the dependency; conan drops two kinds of declaration with no record; pip's unread requirements are recorded but not counted, so a document says `complete` while listing them (#2091, #2090, #2093). Measured on main `383eecb` with synthetic fixtures.

## Measured starting point (main `383eecb`, 2026-12-21, `--offline`, an empty `HOME`, `--include-declared-deps`)

Each case was run on current `main` before this spec was written, one synthetic tree per ecosystem with no lockfile (probe `ranges-probe.sh`). Re-derive at plan time.

**A range or dynamic version in the package URL (#2091, widened):** 22 components from eleven readers.

| Reader (file) | Declared | Emitted |
|---|---|---|
| cocoapods (`Podfile`) | `'~> 1.2'`, `'>= 2.0'` | `@~>_1.2`, `@>=_2.0` |
| composer (`composer.json`) | `^1.2`, `>=2.0 <3.0`, `1.*` | `@^1.2`, `@>=2.0_<3.0`, `@1.*` |
| hex (`mix.exs`) | `~> 1.2`, `>= 2.0.0 and < 3.0.0` | `@~>_1.2`, `@>=_2.0.0_and_<_3.0.0` |
| hex (`rebar.config`) | `~> 1.2` | `@~>_1.2` |
| maven (`pom.xml`) | `[1.0,2.0)` | `@[1.0,2.0)` |
| gradle static (`build.gradle`) | `[1.0,2.0)`, `1.+`, `latest.release` | as written (`1.+` as `@1.%2B`) |
| gradle Kotlin DSL (`build.gradle.kts`) | `[1.0,2.0)`, `1.+` | as written |
| sbt (`build.sbt`) | `[1.0,2.0)`, `1.+` | as written |
| helm (`Chart.yaml`) | `^1.2.0` | `@^1.2.0` |
| nuget (`.csproj`) | `[1.0,2.0)`, `1.*` | as written |
| pub (`pubspec.yaml`) | `^1.2.0`, `>=2.0.0 <3.0.0`, `any` | as written |

Controls, on the same trees and others:
- **The target shape, today:** npm, pip, haskell and `conanfile.txt` give a versionless package URL, the requirement as written in `waybill:requirement-ranges`, and C151 (`waybill:unresolved-reason`).
- **Exact versions:** in each of the eleven readers, `1.4.0` is `@1.4.0`. Composer, cocoapods, hex, pub and sbt also put it in `waybill:requirement-ranges`; maven, gradle, helm and nuget do not. npm, unchanged here, makes even an exact `1.4.0` versionless.
- **Tier and C151 of the range components:** composer, cocoapods, hex, pub, Gradle (both DSLs), sbt and helm give them design tier with the reader's own C151 ("no matching entry in composer.lock", "declared in build.sbt; no coursier-resolved lockfile"). Maven's and NuGet's are source tier with no C151, as their exact versions are.
- **With a lockfile:** composer with `composer.lock`, pub with `pubspec.lock`, and Gradle with `gradle.lockfile` give only the locked versions. Only the no-lockfile case is wrong.
- **The public corpus:** none of the 11,944 package URLs in the 28 committed CycloneDX goldens has a range version. A search for range characters matched 72, all real versions containing `+`: Debian revisions (`13.8+deb13u6`) and semver build metadata (`0.4.83+curl-8.15.0`). `+` alone does not mark a dynamic version.

**Declarations dropped with no record (#2090, conan):**

| Input | Today |
|---|---|
| `conanfile.txt`: `[requires] waybill-fixture-a/1.0.0`, `waybill-fixture-range/[>=1.0 <2]`; `[test_requires] waybill-fixture-t/2.0.0` | `a`, and the range versionless with `waybill:requirement-ranges`. `t` is missing. |
| `conanfile.py`: `requires = ["waybill-fixture-a/1.0.0", "waybill-fixture-r/[>=1.0 <2]"]` | Only `a`. |

Neither drop adds a C341 record or a `declarations-unread` count.

**Unread but not counted (#2093, pip; measured here, the issue was an inference):**

| Input | Today |
|---|---|
| `requirements.txt`: `waybill-fixture-exact==1.4.0`, `./notaproject` (a directory with only a README), `https://example.invalid/downloads/waybill-fixture-thing.html` | C341 holds `path-not-a-project` and `url-not-a-distribution`; C104 is `complete`, with no `declarations-unread`. |

The cause is that `UnnamedReason::unread_reader` (`identity_records.rs`) returns no reader for pip's three reasons (`path-not-a-project`, `path-outside-scan-root`, `url-not-a-distribution`; spec 1981, research R6), while Gradle's, Maven's and conan's count. No committed public-corpus golden holds one of pip's reasons.

**Exact forms (found at analyze, `measurements/exactforms-probe.sh`):** every explicitly exact form carries its operator into the version: composer `@=1.4.0` and `@==1.4.0`, cocoapods `@=_1.4.0`, hex `@==_1.4.0`, Maven and NuGet `@[1.4.0]`, Gradle `@1.4.0!!`. A real exact version that does not start with a digit, Maven `r09`, is `@r09` today, which is right.

**Placeholder versions (found at plan time, `measurements/noversion-probe.sh`):** a dependency declared with no version (an SDK, path or git dependency, or no constraint) gets the literal version `unspecified` in three readers. cocoapods gives `@unspecified` with `waybill:requirement-ranges` `[""]`; pub gives `@unspecified` with `["unspecified"]`; hex `path:`/`github:` dependencies give `pkg:generic/<name>@unspecified`. In dart-lang/http (`3dff6d3`), 67 of 89 versioned pub components carry a range version and 8 carry `unspecified`, in the default mode (`measurements/before.md`, M3).

**Found while measuring, out of scope (#2077):** a `Gemfile` without `Gemfile.lock`, a `Cargo.toml` without `Cargo.lock`, and a `Package.swift` without `Package.resolved` (the last with a warning) give none of their declarations, and add no record.

## Clarifications

### Session 2026-12-21 (specify)

The input's questions have informed defaults, recorded under Assumptions (A1 to A8) for `/speckit-clarify` to confirm or change. A1 (what is an exact version) decides which declarations change, so clarify should take it first.

### Session 2026-12-21 (clarify)

- Q: What counts as an exact version? → A: A plain version, and each ecosystem's explicitly exact form (`=1.4.0`, `==1.4.0`, `[1.4.0]`, Gradle's `1.4.0!!` and `strictly`). NuGet's bare version (a documented minimum) and Maven's (a soft requirement) stay exact, as today (A1).
- Q: Which of pip's unread requirements count against completeness? → A: All three (`path-not-a-project`, `url-not-a-distribution`, `path-outside-scan-root`), under `pip`. Every C341 reason counts for every reader (A5, A6).
- Q: Do dynamic versions and branch constraints take the range shape? → A: Yes, all of them: Gradle and sbt `1.+`, Gradle `latest.*`, composer `*` and `1.*`, NuGet `1.*`, pub `any`, and composer branch constraints (`dev-main`, `1.x-dev`) are versionless, kept as written in `waybill:requirement-ranges`, with C151. A lockfile still gives its pinned value (A2).
- Q: Should every reader agree on recording an exact version in `waybill:requirement-ranges`? → A: No; each reader keeps what it does today, out of scope (A3).
- Q: What C151 and tier does a range component carry? → A: A reader that already gives C151 keeps its own string (composer, cocoapods, hex, pub, Gradle, sbt and helm already say no lock pinned the dependency). A Maven or NuGet range, which today is source tier with no C151, becomes design tier with a new reader string naming the range (for example "version range in pom.xml; no version resolved"). Exact versions keep their tier (A4).

### Session 2026-12-21 (plan)

- **Placeholders are in scope:** a version nobody declared (`unspecified`) is the same false identity as a range, so a dependency declared with no version is versionless, and `waybill:requirement-ranges` holds nothing for it (FR-012; research R4).
- **conan's `test_requires` class attribute:** `conanfile.py`'s `test_requires = [...]` is not read either (measured), so FR-006 covers it with `[test_requires]` (research R5).
- **pip counts in `compositions[]` as pypi** (research R6).
- **Out of scope, found while measuring helm** (to file if wanted):
  - a dependency with no `version` makes the helm cataloger fail, dropping the chart;
  - a scan from a charts repository's root reads no chart's dependencies;
  - scanning `kube-prometheus-stack` directly gives `pkg:generic/__PLACEHOLDER_…__` components.

### Session 2026-12-21 (analyze)

- **Operators are not part of a version (I1, measured):** an explicitly exact form gives the version without its operator (`[1.4.0]`, `=1.4.0`, `== 1.4.0`, `1.4.0!!` → `1.4.0`). Today each carries the operator (FR-004).
- **"Not exact" is decided by range syntax, not by the version's shape (I2, measured):** a version that does not start with a digit, such as Maven's `r09`, stays exact. Maven's `RELEASE` and `LATEST` meta-versions are dynamic (A2).
- **Edge cases settled (I5):**
  - a helm partial version (`1.2`) is a range, which T005 verifies against Masterminds/semver (at T005 the README did not settle it; decided on other grounds, research R1);
  - a composer stability flag on an exact version (`1.0.0@dev`) is exact, `1.0.0`;
  - a composer `||` alternative is a range.

### Session 2026-12-21 (implement)

- **Maven's `@unknown` is a placeholder too (FR-012, measured):** a `pom.xml` dependency with no version and none managed gave `pkg:maven/…@unknown`, with `[""]` recorded as its requirement. It is now versionless, with no empty requirement. Neither the corpus nor the committed fixtures hold a Maven `@unknown` (the corpus's two `@unknown` are bazel `WORKSPACE` components, which this spec does not touch).
- **Declarations of one package now share a package URL (found at T023 on dart-lang/http):** two projects declaring one package with different ranges had two URLs; versionless, they have one. Six readers (composer, cocoapods, pub, `mix.exs`, `rebar.config`, sbt) dropped a design-tier declaration whose URL they had already seen, so only the first project's requirement and file survived (27 pub declarations on dart-lang/http: 106 components on main, 79 before the fix, the same names). Maven merged the files but kept the first range only. The readers now push every declaration, claim no URL for it, and leave the merge to the deduplicator, which unions requirements and files (#936); Maven's own merge unions ranges. A path dependency on a sibling project with no version shares that project's URL; an intermediate fix that still claimed the URL dropped the project itself (`http_client_conformance_tests`). Measured after the fix: no (package, requirement), (package, file) or (package, role) pair of main's dart-lang/http output is lost. The same holds for a lockless project's exact declaration of a package another project's lockfile lists: main dropped it; it now merges with the locked component, citing both files, with no C151 (measured, base against head). Tests `us1_two_declarations_keep_both_requirements_and_files`, `us1_a_path_dependency_does_not_hide_the_project_it_names` and `us1_a_lockless_declaration_of_a_locked_package_cites_its_file`.
- **Maven's transitive walk seeded with a range:** the walk took each direct dependency's declared version as a coordinate, and with `--include-declared-deps` emitted an unwalkable seed as a source-tier `transitive` entry, `@[1.0,2.0)` and `@RELEASE`. Only an exact version now seeds the walk (`[1.4.0]` seeds `1.4.0`).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A declared range is not a package's version (Priority: P1)

A vulnerability scanner matches each component's package URL against advisories. When a project declares `^1.2` or `[1.0,2.0)` and nothing pins it, the SBOM must say which package is required and what range was asked for, without claiming a version nobody built.

**Why this priority**: a range in the version is a false identity. It matches advisories for a release that does not exist, or none, and every one of the eleven readers does it today.

**Independent Test**: scan one tree per reader with each table row's declarations and no lockfile. No package URL carries a range or dynamic version.

**Acceptance Scenarios**:

1. **Given** a declaration of a range (each row of the table), **When** scanned with no lockfile, **Then** the component's package URL has no version, `waybill:requirement-ranges` holds the requirement as written, and C151 says why there is no version.
2. **Given** a dynamic version (`1.+`, `latest.release`, `1.*`, `*`, `any`) or a composer branch constraint (`dev-main`), **When** scanned, **Then** the same shape as a range (A2).
3. **Given** an exact version (`1.4.0`, `r09`, and the explicitly exact forms of A1), **When** scanned, **Then** the package URL's version is that version, without any exact operator. A plain version is unchanged from today; today an exact form carries its operator (`@[1.4.0]`, `@=1.4.0`).
4. **Given** the same declarations with the ecosystem's lockfile, **When** scanned, **Then** the locked versions, as today.
5. **Given** a real version containing `+` (`1.2.3+build.5`, a Debian revision), **When** scanned, **Then** it stays the version.

---

### User Story 2 - conan reads the declarations it skipped (Priority: P2)

An engineer scanning a conan project expects every declared requirement in the SBOM, test ones included, or a record of the ones waybill could not read.

**Why this priority**: today two kinds of declaration vanish without a trace, so a count of what a project declares is short by an amount nobody can see.

**Independent Test**: scan the two #2090 inputs. Every declared requirement is a component.

**Acceptance Scenarios**:

1. **Given** `[test_requires] waybill-fixture-t/2.0.0` in `conanfile.txt`, **When** scanned, **Then** `waybill-fixture-t@2.0.0` is a component with test scope, as `self.test_requires()` gives in `conanfile.py`.
2. **Given** `"waybill-fixture-r/[>=1.0 <2]"` in a `conanfile.py` `requires` list, **When** scanned, **Then** `waybill-fixture-r` is a component, versionless, with `[>=1.0 <2]` in `waybill:requirement-ranges`, as `conanfile.txt` gives it.

---

### User Story 3 - A requirement waybill cannot name lowers graph completeness (Priority: P2)

A consumer reads C104 (`waybill:graph-completeness`) to decide whether to trust the document's dependency list. A document that lists requirements it could not name in C341 must not say `complete`.

**Why this priority**: the two properties contradict each other today, for pip alone among the readers that record C341.

**Independent Test**: scan the #2093 input. C104 is not `complete`, and C105 counts the two records.

**Acceptance Scenarios**:

1. **Given** the #2093 `requirements.txt`, **When** scanned, **Then** C105 includes `declarations-unread: 2 pip`, C104 is `partial`, and CycloneDX `compositions[]` does not claim pypi complete, as for Gradle, Maven and conan records (spec 1981).
2. **Given** a requirement whose path is outside the scan root, **When** scanned, **Then** it is counted too (A5).

---

### Edge Cases

- **Exact forms:** `=1.4.0` (composer, cocoapods), `==1.4.0` (pip), `[1.4.0]` (Maven, NuGet) and Gradle's `1.4.0!!` or `strictly` are exact (A1).
- **NuGet's bare version** is documented as a minimum (`>= 1.4.0`) that NuGet resolves to the lowest available; Maven's bare version is a soft requirement. Both stay exact (A1).
- **`+` inside a version** (semver build metadata, Debian revisions) is part of the version; only a `+` in place of a version segment (`1.+`, `+`) is dynamic.
- **A version that does not start with a digit** (Maven `r09`) is exact: "not exact" is decided by range syntax, wildcards, dynamic keywords and branches, never by the version's shape.
- **Helm's partial version** (`1.2`) is not exact. A chart's version is a full SemVer 2 version, so `@1.2` names no chart version as written; versionless, with `1.2` kept as the requirement, is true however Helm's constraint library reads it. That library's reading was not checked: its README does not settle a partial constraint, and running it was declined (research R1, T005).
- **Composer:** `1.0.0@dev` (a stability flag on an exact version) is exact, `1.0.0`; `^1.0 || ^2.0` is a range.
- **A composer branch constraint** (`dev-main`, `1.x-dev`) names a moving branch, not a version: the same shape as a range (A2). With `composer.lock`, the lock's value is unchanged.
- **Maven and NuGet exact versions** stay source tier with no C151, as today; only their range components become design tier (A4).
- **A Maven property** (`${dep.version}`) is resolved first, and the resolved value is judged; an unresolved one keeps today's handling (spec 1981).
- **The same package** declared with a range in one manifest and an exact version in another: two declarations, as for npm today. The merge rules are unchanged.
- **A range a lockfile pins:** unchanged; the locked version is the component's.

## Requirements *(mandatory)*

### Functional Requirements

**Ranges and dynamic versions (#2091)**

- **FR-001**: For each of the eleven readers in the measured table, a declared requirement that is not an exact version (A1) MUST give a package URL with no version.
- **FR-002**: Such a component MUST carry the requirement as written in `waybill:requirement-ranges`, design tier, and C151 saying why it has no version, as npm, pip and haskell components do. A reader with its own C151 string keeps it; Maven and NuGet, whose range components have none today, MUST give one naming the range (A4).
- **FR-003**: A dynamic version or a composer branch constraint (A2) MUST be handled as a range.
- **FR-004**: An exact version (A1) MUST be the package URL's version, with any exact operator removed (`[1.4.0]`, `=1.4.0`, `== 1.4.0`, `1.4.0!!` → `1.4.0`). A `+` inside a version MUST NOT make it dynamic, and a version that does not start with a digit (`r09`) MUST stay exact.
- **FR-005**: With a lockfile that pins the dependency, the output MUST be unchanged.
- **FR-012**: A dependency declared with no version (an SDK, path or git dependency, or no constraint) MUST NOT be given a placeholder version (`unspecified`), and `waybill:requirement-ranges` MUST NOT hold a requirement nobody wrote (`""`, `unspecified`).

**conan (#2090)**

- **FR-006**: A `[test_requires]` entry in `conanfile.txt`, and a `test_requires = [...]` class attribute in `conanfile.py`, MUST give components with test scope (A7).
- **FR-007**: A range containing a space in a `conanfile.py` `requires` list MUST be read as `conanfile.txt` reads it (A8).

**Counting what was not read (#2093)**

- **FR-008**: Every C341 record MUST count in C105's `declarations-unread` under its reader, pip's three reasons included (A5, A6).
- **FR-009**: A document with a counted record MUST NOT claim the record's ecosystem complete, in C104 or in CycloneDX `compositions[]`.

**All**

- **FR-010**: No new field, property or value. `waybill:requirement-ranges`, C151, C341 and `declarations-unread` exist; `pip` joins the readers `declarations-unread` names.
- **FR-011**: Every committed document, corpus golden, quality-corpus band and bench number that changes MUST be predicted before the change, from the base binary's output against the head's.

### Key Entities

- **Declared requirement:** what a manifest says about a dependency's version: an exact version, a range, or a dynamic version.
- **Exact version:** a requirement satisfied by one version only (A1).
- **Range / dynamic version:** any other requirement. It names no version, so the package URL carries none.
- **Unread declaration (C341):** a declaration waybill saw and could not name, with its file and a reason.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In the probe's eleven trees, no package URL carries a range or dynamic version. Today 22 do. Each of the 22 is versionless, with its requirement and C151.
- **SC-002**: Every plain exact control (`1.4.0`, `r09`) and every lockfile control gives the same package URL as today, and each of the seven explicitly exact forms in `exactforms-probe.sh` gives `@1.4.0` (today each carries its operator).
- **SC-003**: The public corpus goldens are unchanged, including the 72 package URLs whose versions contain `+`.
- **SC-004**: In the #2090 inputs, every declared requirement is a component: 3 of 3 in `conanfile.txt` (2 today) and 2 of 2 in `conanfile.py` (1 today), and a `test_requires` attribute's requirement too.
- **SC-005**: In the #2093 input, C105 includes `declarations-unread: 2 pip` and C104 is `partial`. Today C104 is `complete`.
- **SC-006**: Every committed document, corpus golden, quality-corpus band and bench number that changes was predicted before the change, and the masked diff shows no unpredicted change.
- **SC-007**: No package URL in the no-version probe or in dart-lang/http carries `unspecified`. Today 8 of dart-lang/http's do, and every cocoapods, pub and hex placeholder case does.

## Assumptions

Defaults for the input's questions, for clarify to confirm or change:

- **A1 (exact versions, confirmed in clarify):** exact is a plain version (`1.4.0`) and each ecosystem's explicitly exact form: `=1.4.0`, `==1.4.0`, `[1.4.0]`, Gradle's `1.4.0!!` and `strictly`. NuGet's bare version (a documented minimum) and Maven's (a soft requirement) stay exact, as today: both resolve to that version when it exists, and calling them ranges would strip the version from nearly every NuGet and Maven declaration.
- **A2 (dynamic versions and branches, confirmed in clarify):** Gradle `1.+` and `latest.*`, Maven's `RELEASE` and `LATEST`, sbt `1.+`, composer `*` and `1.*`, NuGet `1.*`, pub `any`, and composer branch constraints (`dev-main`, `1.x-dev`) are handled as ranges: versionless, kept as written in `waybill:requirement-ranges`, with C151.
- **A3 (exact versions in `waybill:requirement-ranges`, confirmed in clarify):** left as each reader has it today. Making it uniform changes documents for no consumer-visible gain, and can be its own issue.
- **A4 (C151's text and tier, confirmed in clarify):** a reader that already gives a range component C151 keeps its own string (composer, cocoapods, hex, pub, Gradle in both DSLs, sbt, helm). Maven and NuGet range components, source tier with no C151 today, become design tier with a new reader string naming the range (for example "version range in pom.xml; no version resolved"), so C151's contract (present iff design tier) holds. Exact versions keep their tier. C151 is display-only.
- **A5 (pip's reasons, confirmed in clarify):** all three count. `path-outside-scan-root` counts too: completeness describes the document, which lacks a dependency the project declares, whatever the reason.
- **A6 (one rule, confirmed in clarify):** every C341 reason counts under its reader. After this spec no reason is excluded, so C104/C105 and C341 agree for every reader.
- **A7 (conan sections):** `[test_requires]` is test scope, as `self.test_requires()` is. It is the only requirement section `conanfile.txt` has that waybill skips (`requires`, `tool_requires` and `build_requires` are read).
- **A8 (conan list tokens):** a quoted list element is one requirement, spaces included, read with `conanfile.txt`'s rule for a range.

Other assumptions:
- Zero new Cargo dependencies.
- New fixtures use synthetic `waybill-fixture-*` names.
- The public corpus is predicted unchanged. The quality corpus and the bench may move where they hold one of the eleven manifests without a lockfile; any that moves is re-authored with its measurement in the same change.

## Out of Scope

- resolving a range to a version, offline or through deps.dev;
- reading manifests that give nothing today: `Gemfile`, `Cargo.toml` and `Package.swift` without their lockfiles (#2077);
- changes to lockfile readers;
- pip's source-tier C151 on an unnamed VCS line (#2103);
- making exact versions in `waybill:requirement-ranges` uniform across readers (A3).
