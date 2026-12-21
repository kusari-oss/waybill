# Tasks: A declared version requirement is never a package URL's version, and a declaration waybill cannot read is recorded and counted (spec 1984)

**Input**: `specs/1984-ranges-and-unread/`: spec, plan, research R1–R7, data-model, contracts, quickstart, and measurements (`before.md` M1–M5, `ranges-probe.sh`, `noversion-probe.sh`).
**Tests**: included. Each story's tests come first, and fail before its change.

**Loop** (plan "Iteration and verification"; specs 1982 and 1983's lessons):
- **After each task:** `cargo nextest run -p waybill --no-fail-fast --color never --bins --test declared_ranges <touched test files>`, plus `cargo clippy --workspace --all-targets`. Use `--bins`, not `--lib`: `waybill-cli`'s unit tests are in its binary.
- **After each story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building. It is also the census of byte-compared baselines. Regenerate each failing baseline, explain it with `check.py`, then `git restore` it until T027.
- **Predictions:** from the base binary's output against the head's, not a hand-written census.
- **Before the PR:** `scripts/corpus-diff-local.sh`.
- **The gate:** once, at the end.

Revert any experiment with `cp` (new mtime), never `git checkout` or `cp -p`. Never pipe a check through `head`. Rebuild `target/debug/waybill` (`cargo build -p waybill --bin waybill`) before scanning with it: `--bins` builds only the unit-test binary.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Keep main's binary (`383eecb`) as `<scratch>/m1984/waybill-base` and record its commit in `specs/1984-ranges-and-unread/measurements/before.md`. It is already built and used for M1–M5. With it, offline and with a fresh `HOME`, save these documents in `<scratch>/m1984/base/` for T023:
  - dart-lang/http (`<scratch>/m1984/trees/http`, `3dff6d3`);
  - elixir-plug/plug (`d3c95ac`, the lockfile control);
  - the quality corpus's `cpp-mongo` (`~/.cache/waybill/quality-corpus/cpp-mongo`), with the harness's flags (`--root-name cpp-mongo --root-version <short sha>`, and an empty `HOME`/`GOMODCACHE`/`GOPATH`);
  - both probes' output directories.
- [X] T002 [P] Create `waybill-cli/tests/declared_ranges.rs` and `waybill-cli/tests/fixtures/declared_ranges/`, with synthetic `waybill-fixture-*` names.
  - **From `measurements/ranges-probe.sh`:** one directory per reader: `composer/`, `cocoapods/`, `pub/`, `mix/`, `rebar/`, `maven/`, `gradle/`, `gradle-kts/`, `sbt/`, `helm/`, `nuget/`. Each holds its range, dynamic and exact (`1.4.0`) declarations. Add:
    - composer `"waybill-fixture/branch": "dev-main"`, `"waybill-fixture/eq": "=1.4.0"`, `"waybill-fixture/eqeq": "==1.4.0"`, `"waybill-fixture/flag": "1.0.0@dev"` and `"waybill-fixture/alt": "^1.0 || ^2.0"`;
    - cocoapods `'= 1.4.0'`, hex `"== 1.4.0"`;
    - Maven `[1.4.0]`, `r09` and `RELEASE`; Gradle `…:1.4.0!!`; NuGet `[1.4.0]` (the `exactforms-probe.sh` cases, analyze I1/I2);
    - helm `1.2` (a partial version);
    - pub `waybill_fixture_build: 1.2.3+build.5` (a `+` version that stays exact).
  - **Lockfile controls:** `composer-lock/` (`composer.json` and `composer.lock`), `pub-lock/` and `gradle-lock/`, the plan-time trees in `<scratch>/m1984/withlock/`. Add `mix-lock/` (`mix.exs` with `~> 1.2`, and a `mix.lock` pinning `1.4.2`) and `cocoapods-lock/` (`Podfile` with `~> 1.2`, and a `Podfile.lock` pinning `1.4.2`), each written in the reader's own lock format; take the format from the reader's existing tests (analyze I4).
  - **From `measurements/noversion-probe.sh`:** `placeholder-pub/`, `placeholder-cocoapods/`, `placeholder-mix/`, `placeholder-nuget/`.
  - **conan:** `conan-txt/` (`[requires]` with `a/1.0.0` and `range/[>=1.0 <2]`; `[test_requires] t/2.0.0`) and `conan-py/` (`requires = ["a/1.0.0", "r/[>=1.0 <2]"]`, `test_requires = ["t/2.0.0"]`).
  - **pip:** `pip-unread/` (`requirements.txt`: `waybill-fixture-exact==1.4.0`, `./notaproject`, an `https://example.invalid/…/thing.html` URL; `notaproject/README`) and `pip-outside/` (a `requirements.txt` naming `../outside-the-root`).
  - **Helpers,** as `tests/gradle_projects_merge.rs` has: `scan(name, extra_args)` in all three formats, with `--include-declared-deps` by default; `components`, `by_purl`, `one`, `prop`, `doc_prop`, `ranges(c)`, `tier(c)`, `c151(c)`, `same_identities_in_all_formats`.
- [X] T003 [P] Predictions for committed documents (research M8):
  - List every committed fixture directory under `waybill-cli/tests/fixtures/` holding one of the eleven manifests (`composer.json`, `Podfile`, `pubspec.yaml`, `mix.exs`, `rebar.config`, `pom.xml`, `build.gradle`, `build.gradle.kts`, `build.sbt`, `Chart.yaml`, `*.csproj`) without its lockfile, or a `conanfile.*`, or a `requirements*.txt`.
  - Grep the test sources for code-written trees with those names (`write(… "composer.json"`, and so on).
  - Scan each committed tree with the base binary, and list the package URLs with a range, dynamic or `unspecified` version, and the documents with pip reasons in C341. That list is the prediction.
  - Copy spec 1983's `measurements/check.py` to `specs/1984-ranges-and-unread/measurements/check.py`, with `BASE = "383eecb"`. The predicted files' changed components are masked by package URL (versionless and versioned spellings both). A positive check fails on any package URL whose version has a range character, `+` as a segment, or `unspecified`. Controls: another component's purl, a removed component, an added edge, and the positive check on the base.
  - Save the census as `specs/1984-ranges-and-unread/measurements/census.sh`.

## Phase 2: Foundational (blocks US1)

- [X] T004 Unit tests (red first) in `waybill-cli/src/scan_fs/package_db/version_requirement.rs`, one table per grammar (research R1):
  - **Exact,** with what `exact` returns:
    - `1.4.0`, `v1.4.0` (composer), `=1.4.0`/`==1.4.0` (composer), `= 1.4.0` (cocoapods), `== 1.4.0` (hex);
    - `[1.4.0]` → `1.4.0` (maven, nuget), `1.4.0!!` → `1.4.0` (maven);
    - `1.2.3+build.5`, `13.8+deb13u6`, `1.0.0-beta.1`, `1.0.0.Final`;
    - Maven `r09` (a real exact version with no leading digit);
    - composer `1.0.0@dev` → `1.0.0`;
    - NuGet's and Maven's bare `1.4.0`.
  - **Not exact:**
    - `^1.2`, `~1.2`, `~> 1.2`, `>= 2.0`, `>=2.0 <3.0`, `>= 2.0.0 and < 3.0.0`, `[1.0,2.0)`, `(,2.0]`;
    - `1.+`, `+`, `latest.release`, `latest.integration`, Maven `RELEASE` and `LATEST`;
    - composer `^1.0 || ^2.0`;
    - `1.*`, `*`, `1.x`, `any`, `dev-main`, `1.x-dev`;
    - `""`, `unspecified`;
    - helm `1.2`.
- [X] T005 Create `waybill-cli/src/scan_fs/package_db/version_requirement.rs` (`pub(crate) enum Grammar`, `pub(crate) fn exact(grammar, raw) -> Option<String>`) and declare it in `package_db/mod.rs`.
  - Before writing helm's partial-version rule, read Masterminds/semver's README on partial versions, and record the quote in `research.md` R1. If `1.2` is exact there, change the T004 row and R1.
  - T004 passes.

  **Checkpoint:** subset plus clippy.

---

## Phase 3: User Story 1 — a declared range is not a package's version (P1) 🎯 MVP

**Goal**: FR-001–FR-005, FR-012. **Independent test**: the `declared_ranges` reader trees, the placeholder trees, and the lockfile controls.

- [X] T006 [US1] Tests (red first) in `waybill-cli/tests/declared_ranges.rs`:
  - **(a) every reader tree:** each range, dynamic or branch declaration is a versionless package URL, `waybill:requirement-ranges` the requirement as written, design tier, with C151;
  - **(b) exact declarations:** a plain version keeps it, as today (`@1.4.0`, `@r09`, `@1.2.3%2Bbuild.5`). Every explicitly exact form gives `@1.4.0`: `=1.4.0`, `==1.4.0`, cocoapods `= 1.4.0`, hex `== 1.4.0`, `[1.4.0]`, `1.4.0!!`, and composer `1.0.0@dev` → `@1.0.0`;
  - **(c) Maven and NuGet:** their range components carry C151 `version range in pom.xml; no version resolved` and `version range in WaybillFixtureApp.csproj; no packages.lock.json pins it` (the project file's name); exact ones stay source tier with no C151;
  - **(d) the five lockfile controls** (composer, pub, Gradle, hex, cocoapods) give only the locked versions, as on main;
  - **(e) placeholders:** no package URL holds `unspecified`; cocoapods and pub placeholders have no `waybill:requirement-ranges`; hex `path:`/`github:` are `pkg:generic/<name>` (the git one keeps `vcs_url`);
  - **(f)** `same_identities_in_all_formats` for every tree.
- [X] T007 [P] [US1] composer, `emit_design_tier_components` (`waybill-cli/src/scan_fs/package_db/composer.rs`): `exact(Composer, constraint)`; when `None`, a package URL with no version and an empty `version`. Keep `requirement_ranges = [constraint]` and the C151.
- [X] T008 [P] [US1] cocoapods, `emit_design_tier_components` (`cocoapods.rs`): the same, `Grammar::CocoaPods`. A declaration with no constraint (`None`) has no version and an empty `requirement_ranges` (R4), not `[""]`.
- [X] T009 [P] [US1] pub, `emit_design_tier_components` (`dart.rs`): the same, `Grammar::Pub`. `unspecified` (an `sdk:`, `path:` or `git:` dependency, or a bare one) has no version and an empty `requirement_ranges`.
- [X] T010 [P] [US1] hex `mix.exs` (`elixir.rs`): the manifest's design-tier path uses `Grammar::Hex`. The `path:`/`github:` placeholders (`format!("pkg:generic/{name}@unspecified")` at `:1009`, and `LockEntry::Path` at `:1222`) have no version.
- [X] T011 [P] [US1] hex `rebar.config` (`erlang.rs`): the same, including the `pkg:generic/{…}@unspecified` placeholders at `:554` and `:589`.
- [X] T012 [P] [US1] sbt, `build_design_tier_component` (`scala.rs`): `Grammar::Maven` on `dep.version`.
- [X] T013 [P] [US1] Gradle static, `build_entry_with` (`gradle/static_parser.rs`): `Grammar::Maven`. `1.4.0!!` gives `1.4.0`. Keep the C151 and add `requirement_ranges = [raw]` for a range.
- [X] T014 [P] [US1] Gradle Kotlin DSL, `resolve_and_emit` (`kotlin_dsl/build_script.rs`): the same.
- [X] T015 [P] [US1] helm, `build_helm_entry`/`build_helm_purl` (`helm.rs`): `Grammar::Helm` on the dependency's `version`.
- [X] T016 [US1] Maven (`maven.rs`, the `MavenVersion::Resolved(v)` arm in the dependency builder): a resolved value that `exact(Maven, …)` rejects takes the unresolved branch (design tier, `requirement_ranges = [raw]`), with C151 `version range in pom.xml; no version resolved` (R3). `[1.4.0]` gives `1.4.0`, source tier.
- [X] T017 [US1] NuGet (`nuget/mod.rs`, the `<PackageReference>` loop's inline `Version=`): a value `exact(Nuget, …)` rejects joins the versionless design-tier path (#653), with `requirement_ranges = [raw]` and C151 `version range in <project file name>; no packages.lock.json pins it`. `[1.4.0]` gives `1.4.0`.

  **Story checkpoint:** the full suite. Explain every changed baseline with `check.py`, then add it to the predictions, or fix the cause.

---

## Phase 4: User Story 2 — conan reads the declarations it skipped (P2)

**Goal**: FR-006, FR-007. **Independent test**: `conan-txt`, `conan-py`.

- [X] T018 [US2] Tests (red first) in `waybill-cli/tests/declared_ranges.rs`:
  - `conan-txt`: `a@1.0.0`, `pkg:conan/waybill-fixture-range` (versionless, ranges `["[>=1.0 <2]"]`) and `t@2.0.0` with test scope;
  - `conan-py`: `a@1.0.0`, `pkg:conan/waybill-fixture-r` (versionless, ranges `["[>=1.0 <2]"]`) and `t@2.0.0` with test scope;
  - unit tests in `conan.rs` for the list reader: a quoted element with a space, a `]` inside an element, and single quotes.
- [X] T019 [US2] In `waybill-cli/src/scan_fs/package_db/conan.rs`:
  - `parse_conanfile_txt` gets a `[test_requires]` section with `LifecycleScope::Test`;
  - `parse_conanfile_py`'s `assign_re` matches `requires|tool_requires|build_requires|test_requires = [`, and reads the body to the `]` that closes it outside quotes;
  - each quoted element is one requirement (A8), read with `parse_dep_token`. `test_requires` is `LifecycleScope::Test`.

  T018 passes. **Story checkpoint:** the full suite. (Run once with US3's, both stories being a few lines each.)

---

## Phase 5: User Story 3 — a requirement waybill cannot name lowers graph completeness (P2)

**Goal**: FR-008, FR-009. **Independent test**: `pip-unread`, `pip-outside`.

- [X] T020 [US3] Tests (red first):
  - in `waybill-cli/tests/declared_ranges.rs`: `pip-unread` gives C105 `declarations-unread: 2 pip`, C104 `partial`, and no CycloneDX composition claims `pypi` complete. `pip-outside` counts its `path-outside-scan-root` record. Both in all three formats;
  - in `identity_records.rs`: `spec1981_only_gradle_maven_and_conan_records_are_counted` becomes `spec1984_every_reason_is_counted` (pip's three under `pip`).
- [X] T021 [US3] `UnnamedReason::unread_reader` (`waybill-cli/src/scan_fs/package_db/identity_records.rs`) returns `Some("pip")` for `PathNotAProject`, `PathOutsideScanRoot` and `UrlNotADistribution`. `unread_reader_ecosystem` (`waybill-cli/src/generate/cyclonedx/compositions.rs`) maps `pip` to `pypi`. T020 passes.

  **Story checkpoint:** the full suite.

---

## Phase 6: Polish, verification and the PR

- [X] T022 [P] Docs:
  - `docs/ecosystems.md`: each of the eleven readers' sections (a range, dynamic version, branch or missing version gives a versionless component, with the requirement in `waybill:requirement-ranges`), conan's `[test_requires]` and list reading, and pip's counted records;
  - `docs/reference/sbom-format-mapping.md`: C151's two new strings, `declarations-unread`'s `pip`, and `waybill:requirement-ranges`'s new readers;
  - `CHANGELOG.md`;
  - spec 1984's note at the top of `docs/development/spec-notes.md`'s "Recent Changes".
- [X] T023 Head against base (research M6, M7). Record in `specs/1984-ranges-and-unread/measurements/after.md`:
  - all three probes with the head binary (`ranges-probe.sh`, `noversion-probe.sh`, `exactforms-probe.sh`): every M1, M2 and M6 row as the spec requires; the plain exact and lockfile controls unchanged;
  - T001's trees with the head: dart-lang/http (0 range or `unspecified` versions, from 67 and 8), plug (unchanged), and cpp-mongo (`pkg:composer/google/auth` versionless with `["^v1.3.0"]`; everything else unchanged).

  Any number that misses its prediction is a finding, explained before the PR.
- [X] T024 Regenerate the committed baselines the suite census found, each with its own test binary's update variable (as specs 1982 and 1983 did).
  - **Check:** `git status` lists only predicted files.
  - **Verify:** `check.py` and `--controls`. Rerun T003's census: no range, dynamic or `unspecified` version remains in a committed document.
- [X] T025 Run `scripts/corpus-diff-local.sh 383eecb`. Predicted: no golden differs. Record the result in `measurements/corpus-local.md`.
- [X] T026 Push the branch.
  - Dispatch `quality-corpus.yml` (full) and `bench.yml` on it. Predicted: `cpp-mongo`'s one package URL changes, and no band moves; the bench is unchanged.
  - Re-author any band that moves, with the measurement. Replace only the bench rows whose output changed.
  - Record both in `measurements/nightly.md`.
- [X] T027 Gate, once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
- [X] T028 Commit (`Assisted-by: Claude:claude-opus-5-5`) and open the PR "Spec 1984: declared ranges, placeholders and unread declarations (#2091, #2090, #2093)". Its body gives the predictions and their verification, and "Closes #2091, #2090, #2093". Dispatch `public-corpus.yml` with `regen_goldens`.
  - **Tell Mike the PR is not ready to land** until T031's final run.
- [X] T029 Mutations, on the plan's decision points, while the regeneration runs (`specs/1984-ranges-and-unread/measurements/mutations/`, spec 1983's runner).
  - Select tests with an `-E` filterset: `test(/spec1984/) | binary_id(waybill::declared_ranges)`, plus each baseline suite T024 touched.
  - First run the filter alone, as a positive control. Revert each mutation with `cp`.
  - Record them in `measurements/mutations.md`, and add a test for any survivor.
- [X] T030 Close-out (before the final run):
  - verify the regenerated goldens (predicted identical), and commit them only if any changed;
  - re-verify each ticked task's claim against the diff, and each SC's evidence;
  - draft follow-ups for Mike, including the three helm findings (spec, plan session);
  - commit the close-out as the branch's last commit.
- [ ] T031 Dispatch the final read-only corpus run, and check its log's scanned commit against the branch head. No commits after it.

---

## Dependencies

- **Setup:** T001–T003 have no dependencies; T002 and T003 run in parallel.
- **Foundational:** T004 → T005, which blocks US1.
- **US1:** T006 → T007–T017. T007–T015 are separate files and run in parallel; T016 and T017 follow, since Maven and NuGet change tier too.
- **US2 and US3:** depend only on Setup, so they can run before or beside US1.
- **Polish:** after all stories, T022 → T031 in order (T022 may start earlier).

## Parallel example (US1)

```text
T007 composer.rs   T008 cocoapods.rs   T009 dart.rs    T010 elixir.rs   T011 erlang.rs
T012 scala.rs      T013 static_parser.rs  T014 build_script.rs   T015 helm.rs
```

## Implementation Strategy

- **MVP = Phase 2 + US1:** no package URL carries a range, a dynamic version or a placeholder. This is the defect that misidentifies packages, in eleven readers and 75 of dart-lang/http's components.
- **Then US2 and US3:** small, independent, each with its own checkpoint.
- **One PR,** with the corpus regeneration predicted to change nothing.
