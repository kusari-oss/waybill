# Tasks: A component's identity names a real package, or the document says it could not name one

**Input**: `specs/1978-truthful-identities/` (plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md)

**Tests**: yes. Each story's acceptance scenarios become integration tests in `waybill-cli/tests/truthful_identities.rs`, one module per story, written before the code they test. Each rule gets unit tests beside it.

**Iteration**:
- **Per step:** a build-time subset, `cargo nextest run -p waybill --lib --bins --test truthful_identities …`.
- **The gate** (`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`) is the only full suite.
- **Never** build while a suite runs.
- **Mutations:** revert with `cp`, never `git checkout`.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Build the base binary (main `b0999a0d`) to `<scratch>/m1978/waybill-base` and record its commit. It is the "before" side of every comparison below.
- [X] T002 [P] Create `waybill-cli/tests/truthful_identities.rs` with shared helpers, by copying the shapes `tests/repository_document.rs` uses:
  - `scan(root, extra_args) -> Docs { cdx, spdx23, spdx3 }`, offline, with an empty `HOME`;
  - `component(&cdx, name_or_purl_prefix)`;
  - `doc_property(&cdx, key)`.

  Add empty modules `us1`–`us5`.
- [X] T003 [P] Commit the JavaScript lockfiles under `waybill-cli/tests/fixtures/truthful_identities/{npm,yarn,pnpm,bun}/`, each written by its real tool, by running `specs/1978-truthful-identities/measurements/js_lockfiles_probe.sh`.
  - **Substitute synthetic names** in every file with `sed`: `escape-string-regexp` → `waybill-fixture-gitdep`, `sindresorhus` → `waybill-fixture-org`, `is-number` → `waybill-fixture-registry`. Integrity hashes stay as written.
  - **Keep the probe's output** for each tool as `measurements/js-<tool>-before.txt`.
- [X] T004 [P] Write `specs/1978-truthful-identities/measurements/check.py`, from spec 1973's `check.py`.
  - **Compare:** every committed JSON document under `waybill-cli/tests/fixtures` (regenerated) with its base version (`git show b0999a0d:<path>`).
  - **Mask** only the predicted change (research R9): in `declared_url_credentials/ctl-golden/*`, the `waybill-fixture-cred` component's purl, version, supplier, download location and external references, and the Dart `waybill_fixture_lib` package's purl. Mask them in all three formats, including derived SPDX IDs and the relationships that name them.
  - **`--controls`:** damages a copy three ways (another component's supplier, another component's purl, a removed component), and each must be reported.

## Phase 2: Foundational (blocks the stories that use it)

- [X] T005 Add `waybill-cli/src/scan_fs/registry.rs` with `pub(crate) fn from_public_registry(purl: &Purl, source_type: Option<&str>) -> bool` (contracts/registry-gate.md), and declare it in `waybill-cli/src/scan_fs/mod.rs`.
  - **Wrapper:** make `cargo::source::from_crates_io` (`waybill-cli/src/scan_fs/package_db/cargo/source.rs`) `ecosystem == "cargo" && from_public_registry(..)`. Spec 1971's tests stay unchanged and pass.
  - **Unit tests:** each ecosystem; each of the three qualifiers; each non-registry C1 value. Controls: maven, golang and nuget stay outside the gate.
- [X] T006 Make every registry claim ask the gate:
  - `supplier_from_purl` and `external_refs_from_purl` in `waybill-cli/src/scan_fs/mod.rs` (npm and pypi now, as cargo was);
  - deps.dev key planning in `waybill-cli/src/enrich/depsdev_source.rs` (replace the cargo-only check; C191 `not-queried:source-not-indexed` online only, as spec 1971);
  - `waybill-cli/src/enrich/clearly_defined_coord.rs`.

  Extend the deps.dev mock test that covers spec 1971's cargo case with an npm `vcs_url` and a pypi `download_url` component: neither is requested.
- [X] T007 Add the two document records (contracts/records.md):
  - **The types:** `UnnamedDeclaration { file, declaration, reason }`, with a closed `UnnamedReason` vocabulary, in a new `waybill-cli/src/scan_fs/package_db/unnamed.rs`.
  - **The fact:** an internal `FactDecl` `UNNAMED_DECLARATIONS` (Rule::Combine: concatenate).
  - **The records:** `UNNAMED_DECLARATIONS_DOC` (C341) and `TEMPLATE_MANIFESTS_DOC` (C342) as `DocumentFact`s with `Across::Union` and a `Rebase` writing `<archive>!/<file>`. Insert both in `read_all` (`waybill-cli/src/scan_fs/package_db/mod.rs`), sorted and de-duplicated, absent when empty.
  - **Registration:** `DECLARED_FACTS` and `DECLARED_DOCUMENT_FACTS` in `waybill-cli/src/scan_fs/catalog/facts.rs`, and that file's id-list test.
- [X] T008 Catalog rows C341 `waybill:unnamed-declarations` and C342 `waybill:template-manifests` (scope `document`, SymmetricEqual):
  - in `docs/reference/sbom-format-mapping.md`;
  - with `cdx_anno!`/`spdx23_anno!`/`spdx3_anno!` extractors in `waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs`.

  `s1955_the_component_keys_equal_the_catalog` and the scope tests must pass.

**Checkpoint**: `cargo nextest run -p waybill --lib --bins -E 'test(registry) | test(from_crates_io) | test(facts) | test(catalog)'` passes; no document changes yet.

## Phase 3: User Story 1 — each requirements line names its own package (P1) 🎯 MVP

**Goal**: no `pkg:pypi/unknown`; path, archive and VCS lines named by what they say; none claims PyPI; unnameable lines in C341.

**Independent test**: one tree with two path lines to projects in it, an unnamed git line, a named git line, a wheel URL, a named sdist URL, a bare `.` in the root project, a path to a directory without `pyproject.toml`, and a URL that is no distribution.

### Tests for User Story 1 (write first; they fail before T012–T016)

- [X] T009 [P] [US1] In `waybill-cli/tests/truthful_identities.rs` module `us1`, one test per spec US1 acceptance scenario (1–7), in all three formats:
  - `./libs/alpha` merges with `pkg:pypi/waybill-fixture-alpha@1.0.0`: one component, its main-module role kept, the owner depends on it;
  - an unnamed git line gives `pkg:github/example/waybill-fixture-gitpkg@v1.0`, with C151 `distribution name not in the requirement`;
  - a wheel URL gives `pkg:pypi/waybill-fixture-wheel@2.1.0?download_url=…`;
  - a bare `.` gives nothing and no self-edge, and so does `..` in `requirements/base.txt` below the project root (U1);
  - two lines naming the same package (the same name, or the same repository and ref) give one component;
  - a non-project path and a non-distribution URL give C341 items with the right reasons;
  - named VCS lines give `pkg:pypi/<name>?vcs_url=git+…@<ref>`, with no version and no CPE;
  - a named sdist URL gives `@3.0.0?download_url=…`;
  - none carries a `PyPI` supplier or a registry reference;
  - no `pkg:pypi/unknown` anywhere.
- [X] T010 [P] [US1] In `waybill-cli/tests/declared_url_credentials.rs`, add pip cases with `{CRED}` in an unnamed git line, a named VCS line and an archive URL. No credential text reaches any field (the suite's existing check), and the `vcs_url`/`download_url` qualifiers hold the stripped URL.
- [X] T011 [P] [US1] Unit tests in the new `waybill-cli/src/scan_fs/package_db/pip/direct_reference.rs`:
  - wheel filenames: plain, with a build tag, `-`/`_`/`.` name spellings;
  - sdists: `.tar.gz`, `.zip`;
  - query strings and fragments, and non-distribution names;
  - VCS refs (`@tag`, `@sha`, none) and `subdirectory=`.

### Implementation for User Story 1

- [X] T012 [US1] Implement `pip/direct_reference.rs` (data-model "DirectReference", "DistributionFilename"):
  - `classify(line) -> Option<DirectReference>`;
  - `distribution_filename(url) -> Option<(name, version)>`;
  - `name_vcs(...)` through `git_submodule::identity::identity` (unnamed) or a `pkg:pypi` `vcs_url` purl via `Purl::from_parts` (named);
  - every URL through `identifiers::sanitize::sanitize_declared_url` before it enters a qualifier (FR-021a).

  Declare it in `pip/mod.rs`.
- [X] T013 [US1] In `waybill-cli/src/scan_fs/package_db/pip/requirements_txt.rs`, replace the three bare branches (`git+`, `http(s)://`, path) and the named `name @ URL` branch with `direct_reference`:
  - **No fallback:** remove the `unwrap_or("unknown")` fallbacks.
  - **Refs:** a ref is never the version (named `@ git+…@<sha>` loses its version).
  - **Archive URLs:** the version comes from the filename, plus a `download_url` qualifier and a download location.
  - **Kept:** `waybill:direct-url-source` and `requirement-ranges` keep their content.
- [X] T014 [US1] Path lines in `requirements_txt.rs` and `pip/mod.rs`:
  - resolve the target from the requirements file's directory under the scan root;
  - with a `pyproject.toml`, name it by `build_pip_main_module_entry` (same purl as the main module, so the deduplicator merges them);
  - the requirements file's own project (the nearest directory at or above the file holding a `pyproject.toml`): drop;
  - a target outside the scan root: never read, `path-outside-scan-root`;
  - otherwise: an `UnnamedDeclaration` (`path-not-a-project` / `path-outside-scan-root`).

  Return the declarations from the pip cataloger's `finalize` as the `UNNAMED_DECLARATIONS` fact.
- [X] T015 [US1] Check R1's merge at the component level. The merged main module keeps its role, tier and main-module fields. The requirement adds nothing that changes its identity (`source-type` must not become `local` on a main module): fix in the deduplicator's merge rule if it does. Assert this in T009's first test. The merged component keeps the main module's supplier: FR-004b's exception, since a scanned project's own registry claim is a separate issue.
- [X] T016 [US1] Make `waybill-cli/tests/truthful_identities.rs` `us1` and the new credential cases pass; run `cargo nextest run -p waybill --lib --bins --test truthful_identities --test declared_url_credentials -E 'test(us1_) | test(direct_reference) | test(requirements_txt) | test(cred)'`.

**Checkpoint**: US1 tests pass; OctoPrint (`measurements/real_trees.sh`) has no `pkg:pypi/unknown`.

## Phase 4: User Story 2 — a git or local dependency is not presented as a registry package (P1)

**Goal**: in all five JavaScript lock formats:
- git dependencies carry `vcs_url` and no registry facts;
- local ones merge with their project;
- specifiers and `0.0.0-use.local` are never versions;
- `patch:` names its base.

**Independent test**: the four committed tool-written lockfiles from T003, plus the committed yarn Berry protocol fixture.

### Tests for User Story 2 (write first; they fail before T019–T024)

- [X] T017 [P] [US2] In `truthful_identities.rs` module `us2`, scan each of T003's fixtures. Assert the contracts/js-non-registry.md "after" table:
  - git dependency: `@5.0.0?vcs_url=git+…waybill-fixture-gitdep.git@<sha>` for npm, yarn and pnpm; versionless with `vcs_url` for bun;
  - no registry URL or supplier on it;
  - one `waybill-fixture-local` component per tool;
  - the registry dependency unchanged.

  Scan `tests/fixtures/yarn_lock/dev_scope_protocols` and assert its table (filed, linked, portal, sibling, patched, runtime).
- [X] T018 [P] [US2] In `tests/declared_url_credentials.rs`, add a `package-lock.json` git dependency with `{CRED}` in `resolved`: the `vcs_url` carries no credential.

### Implementation for User Story 2

- [X] T019 [US2] Add `waybill-cli/src/scan_fs/package_db/npm/source.rs` with `Source` and `name_entry` (data-model "Source"), and unit tests per variant, including `0.0.0-use.local` and a short bun commit. Declare it in `npm/mod.rs`.
- [X] T020 [P] [US2] `npm/package_lock.rs`: classify `resolved` (`git+`, `git:`, `github:`), `link: true` and relative paths, and non-registry tarballs (research R6 table). Name through `source::name_entry`.
- [X] T021 [P] [US2] `npm/yarn_lock.rs`: v1 (`resolved` codeload / `git+…`, `file:` keys) and Berry (`@git+…`, `@https://github…#commit=`, `@github:`, `file:`, `link:`, `portal:`, `workspace:`, `patch:`). Update the unit tests that assert today's protocol identities, each to the contracts/js-non-registry.md table.
- [X] T022 [P] [US2] `npm/pnpm_lock.rs`: `resolution.type: git`; `gitHosted: true` with a codeload tarball (commit from the URL); `link:`/`file:` versions; non-registry `resolution.tarball`.
- [X] T023 [P] [US2] `npm/bun_lock.rs`: specs `@github:`, `@git+`, `@git:` (git); `@file:`, `@link:`, `@workspace:` (local); `@https:` (tarball). The existing `NON_REGISTRY` list at its line ~177 is the starting point.
- [X] T024 [US2] Make `us2` and the new credential case pass, with the per-step subset including `test(npm::)`.

**Checkpoint**: US2 tests pass; `js_lockfiles_probe.sh` with the branch binary shows the "after" column for all four tools.

## Phase 5: User Story 3 — a Gradle version is a version, not a variable's name (P2)

**Goal**: literal definitions resolve; an unresolved version is versionless with a reason; an unresolved group or artifact goes to C341; one-line blocks are read.

**Independent test**: one fixture per definition form (contracts/gradle-variables.md table), plus an undefined variable, a variable group, and a one-line block.

### Tests for User Story 3 (write first; they fail before T027–T029)

- [ ] T025 [P] [US3] In `truthful_identities.rs` module `us3`, one test per definition form, each giving the defined version:
  - Groovy `def`, `ext.x`, `ext { }`, `ext["x"]`;
  - root `buildscript { ext }` used in a subproject;
  - `gradle.properties` (project and root);
  - Kotlin `val`, `extra["x"]`, `${property("x")}`.

  Plus:
  - nearest-first order: a project `gradle.properties` beating the root's;
  - an undefined variable gives a versionless component with C151 naming it, and no `$` in version, purl or CPE;
  - a `$group` that does not resolve gives no component and a C341 `gradle-variable-unresolved` item;
  - a one-line `dependencies { implementation "g:a:1.0" }` is read;
  - **control:** a `~/.gradle/gradle.properties` under the test's `HOME` that defines the variable does not resolve it.
- [ ] T026 [P] [US3] Unit tests in the new `waybill-cli/src/scan_fs/package_db/gradle/variables.rs`: every definition and reference form, expressions left unresolved, last assignment wins, comments ignored.

### Implementation for User Story 3

- [ ] T027 [US3] Implement `gradle/variables.rs`: definition scanning (literal right-hand sides only), the four-step lookup within the scan root (root = the directory with `settings.gradle[.kts]` at or above the project), and `resolve(reference, &Scope) -> Result<String, Unresolved>`. Declare it in `gradle/mod.rs` as `pub(crate)` so `kotlin_dsl` can use it.
- [ ] T028 [US3] In `gradle/static_parser.rs`:
  - resolve every coordinate part through `variables`;
  - unresolved version: versionless entry + C151;
  - unresolved group or artifact: `UnnamedDeclaration`, returned with the gradle cataloger's facts;
  - widen the coordinate regexes so a declaration may follow `{` or `;` on its line (`(?m)(?:^|[{;])\s*(…)`).
- [ ] T029 [US3] In `waybill-cli/src/scan_fs/package_db/kotlin_dsl/build_script.rs`, the same through `gradle::variables`, including the `property("x")`/`findProperty("x")` reference forms. The Kotlin DSL cataloger returns its unnamed declarations too.

**Checkpoint**: `us3` passes; the Android tree (`real_trees.sh`) has 0 `$` versions and its 13 components carry the literal versions.

## Phase 6: User Story 4 — a template is not a project (P2)

**Goal**: no component named after a placeholder; each template manifest (and its same-ecosystem lockfile) set aside, warned and listed in C342.

**Independent test**: one template per reader (cargo-generate `Cargo.toml`, npm `package.json` with a `package-lock.json` beside it, Go `go.mod`, ERB gemspec, templated `Podfile`, a templated `pyproject.toml`) next to one real project.

### Tests for User Story 4 (write first; they fail before T032–T033)

- [ ] T030 [P] [US4] In `truthful_identities.rs` module `us4`:
  - none of the six templates contributes a component, including the npm template's lockfile entries;
  - C342 lists each, with its marker and dropped lockfiles; the pip one comes through `REJECTED_TEMPLATES`;
  - one WARN names each template file (FR-018), read from the scan's stderr;
  - the real project and its dependencies are unchanged;
  - the subject is the real project, not a template;
  - **control:** a lockfile the real project also reads, in a template's directory, is kept.
- [ ] T031 [P] [US4] Unit tests for `name_validation::template_marker`: `{{x}}`, `{{ x }}`, `<%= x %>`, half markers (`{{` alone) not counted, `${x}` not counted.

### Implementation for User Story 4

- [ ] T032 [US4] In `waybill-cli/src/scan_fs/package_db/name_validation.rs`, add `template_marker(s) -> Option<&'static str>` and the internal fact `REJECTED_TEMPLATES`. In `pip/mod.rs`, report a rejected `pyproject.toml` name that has a marker through that fact (spec 677's rejection otherwise unchanged).
- [ ] T033 [US4] In `waybill-cli/src/scan_fs/package_db/entry_passes.rs`, add `pass:template-manifests`, first in `ENTRY_PASSES` (contracts/templates.md):
  - find, drop and keep as the contract says, using `lock_scope::is_lockfile` (make it reachable if needed);
  - one WARN per template;
  - give the C342 items, plus `REJECTED_TEMPLATES`, to `read_all` for `TEMPLATE_MANIFESTS_DOC`.

  Update spec 1704's pass-list test for the new first pass.

**Checkpoint**: `us4` passes; tauri and wasm-pack-template (`real_trees.sh`) have 0 placeholder components, and C342 lists their templates.

## Phase 7: User Story 5 — a Dart SDK or git package carries its locked version (P3)

**Goal**: SDK purls carry the lock's version; git purls carry the lock's version with the ref in `vcs_url` (FR-011, FR-011a).

**Independent test**: the #2045 lockfile, plus a git entry.

### Tests for User Story 5 (write first; they fail before T035)

- [ ] T034 [P] [US5] In `truthful_identities.rs` module `us5`:
  - `_macros@0.3.2` and `sky_engine@0.0.99` in all three formats; `flutter@0.0.0` unchanged;
  - a git entry `pkg:pub/waybill_fixture_lib@0.1.0?vcs_url=git+…@<ref>#<path>`.

### Implementation for User Story 5

- [ ] T035 [US5] In `waybill-cli/src/scan_fs/package_db/dart.rs`:
  - SDK: the purl version comes from `entry.version` (both `LockfileDescription` shapes);
  - git: `pkg:pub/<name>@<lock version>?vcs_url=git+<url>@<resolved-ref>` with its subpath, through `Purl::from_parts`.

  Update the comments that cite "literal @0.0.0", and the git-purl unit tests.

**Checkpoint**: `us5` passes; flutter_pokedex (`real_trees.sh`) has 0 SDK mismatches.

## Phase 8: Polish & cross-cutting

- [ ] T036 Regenerate the predicted committed documents: `declared_url_credentials/ctl-golden` through its own switch (`WAYBILL_DECLARED_URL_BIN=target/debug/waybill WAYBILL_UPDATE_DECLARED_URL_GOLDENS=1`, that suite only). Update the C-ctl comment in `tests/declared_url_credentials.rs`, which says the golden is generated from `main`'s binary: it is regenerated when the shared output changes on purpose, as here. Run `measurements/check.py` and its `--controls`: 0 unpredicted differences, and each control reported. Record the result in `measurements/goldens.md`.
- [ ] T037 [P] Write `specs/1978-truthful-identities/measurements/after.md`. Fetch the trees with `measurements/fetch_trees.sh` (full commits; U2), then run `real_trees.sh` and `js_lockfiles_probe.sh` with the branch binary on the same trees, each defect count against `before.md` (SC-001, SC-002), and C341/C342 as written for each tree.
- [ ] T038 [P] Validate C341 and C342 in all three formats (SC-005): the CycloneDX 1.6 schema via `tests/common/cdx_schema.rs`, and `spdx3-validate` on a document carrying both (a fixture from `us3` plus `us4`). Add the check to `truthful_identities.rs`.
- [ ] T039 [P] Docs:
  - `docs/reference/sbom-format-mapping.md`: C341, C342, and C151's two new reason texts;
  - `CHANGELOG.md` (`[Unreleased]`): the five fixes, the registry gate, and the two records;
  - a CLAUDE.md "Recent Changes" entry for 1978.
- [ ] T040 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '<nextest Summary regex>' prepr -- ./scripts/pre-pr.sh`. Fix anything red, including other suites asserting today's identities.
- [ ] T041 Dispatch the quality corpus on the branch (`gh workflow run quality-corpus.yml --ref 1978-truthful-identities -f branch=1978-truthful-identities`). All 18 targets must be inside their bands (research R9); re-author a band only with a measured, attributed change.
- [ ] T042 Push, open the PR ("Closes #2049, #2036, #2045, #2037, #2038"), and dispatch `public-corpus.yml` read-only (no golden predicted to change, R9).
  - **Mutations** after the PR opens, decision points only:
    - the path/URL naming and its no-fallback rule;
    - the Gradle lookup order and unresolved fallback;
    - the SDK and git purl versions;
    - each JavaScript source classification and `name_entry`;
    - the registry gate's three conditions;
    - the marker test and the template drop/keep rule.
  - **Record:** the results in `measurements/mutations.md`, and the final corpus result in the PR description, not a new commit.

## Dependencies & Execution Order

- **Setup (T001–T004)** first. T002–T004 are parallel.
- **Foundational:** T005 → T006 (the gate) and T007 → T008 (the records), two independent chains.
  - **The gate** (T005–T006) blocks US1, US2 and US5's registry assertions.
  - **The records** (T007–T008) block US1, US3 and US4.
- **Stories:** independent of each other once their foundations are in, in priority order US1 → US2 → US3 → US4 → US5. Within a story, tests come first, then implementation.
- **Polish** last. T036 needs all stories (the control golden holds both a US1 and a US5 component). T040 → T041 → T042 in order.

### Parallel opportunities

- Setup: T002, T003, T004.
- Foundational: the gate chain and the records chain.
- US1: T009, T010, T011.
- US2: T017, T018; then T020–T023 (one lockfile reader each, after T019).
- US3: T025, T026.
- US4: T030, T031.
- Polish: T037, T038, T039.

## Implementation Strategy

1. **MVP:** US1 (#2049), on Setup and the foundations. It removes the only defect that loses dependencies, and proves both the gate and C341.
2. **Then US2:** the same gate across five lockfile readers.
3. **Then US3 and US4:** C341's second producer, and C342.
4. **Then US5:** small, but it shares the control golden with US1, so T036 waits for it.
5. **Each story's checkpoint** includes its real tree from `real_trees.sh`, so every story is measured on real input before the next starts.
