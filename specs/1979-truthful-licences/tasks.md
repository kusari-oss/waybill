# Tasks: A component's licence is what its own data says, read once and written once (spec 1979)

**Input**: `specs/1979-truthful-licences/` (spec, plan, research R0–R9, data-model, contracts, quickstart, measurements)
**Tests**: included. Each story's tests come first and fail before its implementation.
**Loop** (revised after spec 1978): after each step, a build-time subset (`cargo nextest run --workspace --no-fail-fast --color never --lib --bins --test truthful_licences …`) plus `cargo clippy --workspace --all-targets`. After each story, one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building. `scripts/corpus-diff-local.sh` before the PR; the gate once, at the end.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Record the "before" binary: `<scratch>/m1979/waybill-base`, built from main's code (`a87c95921`; no code change since the spec 1978 merge). Note its commit in `specs/1979-truthful-licences/measurements/before.md`.
- [X] T002 [P] Create `waybill-cli/tests/truthful_licences.rs`, with helpers copied from `tests/truthful_identities.rs`:
  - `scan(root)` (offline, a fresh `HOME`, all three formats);
  - `write`, `cdx_components`, `component`, `property`, `licences_of(c)` (CycloneDX licence strings), `spdx_declared(d, purl)`, `spdx3_declared(d, purl)`;
  - `seed_deps_dev(dir, system, name, version, licences)`: writes one disk-cache entry the way `waybill-cli/src/enrich/deps_dev_disk_cache.rs` stores it (`DiskEntry`; filename = the first 16 bytes of SHA-256 of `EnrichmentKey::cache_key()` in hex, then `.json`). `scan_with_deps_dev(root, cache_dir)` then runs `--offline` with `WAYBILL_DEPS_DEV_CACHE_DIR` set, as #2019 found offline scans read that cache.
- [X] T003 [P] Write `specs/1979-truthful-licences/measurements/check.py` from `specs/1978-truthful-identities/measurements/check.py`:
  - **Predicted:** the three Go goldens (`public_corpus/{go-cobra,go-opentelemetry,pants-example-golang}/{cdx,spdx-2.3,spdx-3}.json`), where only the root module's licence fields may change (CycloneDX `licenses`; SPDX 2.3 `licenseDeclared` and `hasExtractedLicensingInfos`; SPDX 3 licence elements and their relationships).
  - **Controls:** another component's licence, the root module's purl, a removed component; each must be reported.
- [X] T004 [P] #2019 (research R8):
  - in `waybill-cli/tests/conclude_licenses.rs` `run_scan`, set `WAYBILL_DEPS_DEV_NO_CACHE=1`;
  - in `.cargo/config.toml` `[env]`, add `WAYBILL_DEPS_DEV_NO_CACHE = "1"`, with the reason in a comment. (Amended: the plan's `WAYBILL_DEPS_DEV_CACHE_DIR = target/deps-dev-cache` shared one cache across the suite and failed 9 Go document tests; R8, `measurements/deps_dev_writers.md`.)

  Run `conclude_licenses` with the real `HOME` holding a cached licence for one of the fixture's crates (the positive control #2019 describes): it passes.

## Phase 2: Foundational

- [X] T005 `waybill-common/src/types/license.rs`: `pub fn same_meaning(a: &str, b: &str) -> bool`, plus a private structural key (data-model "Licence meaning key").
  - Parse both strictly (`spdx::Expression::parse`, the mode `try_canonical` uses), and fold `expr.iter()`'s postfix nodes into a tree: same-operator children flattened into a sorted set, each requirement keyed by its `Display`.
  - Unit tests: every row of `contracts/licence-rules.md` "Same meaning", plus `a == a` for an unparsable text.
- [X] T006 The two component rows (`contracts/records.md`), C343 `waybill:licence-disagreement` and C344 `waybill:vcpkg-port-version`:
  - `waybill-common/src/types/annotation_keys.rs` `COMPONENT_KEYS`;
  - `docs/reference/sbom-format-mapping.md` rows (scope `component`, SymmetricEqual, each with its native-field audit, R3 and R7);
  - extractors in `waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs` (`cdx_anno!`, `spdx23_anno!`, `spdx3_anno!`).

  - C294 `waybill:license-source`'s catalog row gains the value `deps-dev` (FR-003b).

  `mapping_doc_bidirectional` and spec 1955's key-catalogue tests pass.

## Phase 3: User Story 1 — a choice of licences stays a choice (P1) 🎯 MVP

**Goal**: one licence per meaning, the package's own winning (#2044; clarify Q1, Q2).
**Independent test**: the #2044 fixture with a seeded deps.dev cache gives one `(MPL-2.0 OR Apache-2.0)` in all three formats, identical to a scan with no cache.

### Tests (fail before T009)

- [X] T007 [P] [US1] Unit tests in `waybill-cli/src/enrich/depsdev_source.rs` for `apply_version_info`:
  - every row of `contracts/licence-rules.md` "Own data and a lookup";
  - applying the same info twice changes nothing more;
  - the same cases with `system` `pypi`, `cargo` and `maven`;
  - lookup values equal to one another are added once on a fill;
  - C343's value is sorted and absent when empty;
  - C294 is `deps-dev` after a fill and after a replacement, and unchanged when the package's own licence stays declared (FR-003b).
- [X] T008 [P] [US1] In `waybill-cli/tests/truthful_licences.rs`, module `us1`, using `seed_deps_dev`:
  - spec US1 scenarios 1–4, in all three formats: the npm `dompurify` case, `MIT` against `Apache-2.0`, Guice's `The Apache Software License, Version 2.0` against `Apache-2.0` (a `pom.xml` with real coordinates), and a PyPI package spelled differently;
  - the documents with and without the seeded cache are byte-identical for `dompurify`'s licence fields (FR-005).

### Implementation

- [X] T009 [US1] The own-data rule in `DepsDevSource::apply_version_info` (`waybill-cli/src/enrich/depsdev_source.rs`), per data-model "Licence decision per component". Write C343 to the component's `extra_annotations` as a sorted JSON array string, and C294 `waybill:license-source` = `deps-dev` whenever the declared licence is the lookup's (FR-003b).
- [X] T010 [P] [US1] `waybill-cli/src/enrich/clearly_defined_source.rs` `apply_definition`: skip a concluded licence `same_meaning` as an existing one; add a unit test. Then audit every other place that pushes onto `licenses` or `concluded_licenses` (the deduplicator, the supplement merge, the Nix closure join, `pass:conclude-licenses`; `grep` for `licenses.push`, `licenses.extend`, `concluded_licenses.push`). Apply `same_meaning` wherever two sources meet on one component, and list each site with its outcome in `measurements/merge_sites.md` (FR-001, analyze C1).
- [X] T011 [US1] Confirm the emitters: a single declared expression is CycloneDX `{"expression": …}` and SPDX's expression with no `AND`, and C343 appears in all three formats. Component annotations normally flow through `extra_annotations`; add an emitter row only if a format drops it. Run T007, T008 and the subset; full nextest for the story.

## Phase 4: User Story 2 — a locked composer package carries its licence (P1)

**Goal**: `composer.lock` licences are declared (#2043).
**Independent test**: the #2043 fixture offline: `MIT` and `MIT OR Apache-2.0` in all three formats.

- [X] T012 [P] [US2] Tests in `tests/truthful_licences.rs`, module `us2`:
  - string `"MIT"`;
  - `["MIT"]`;
  - `["MIT", "Apache-2.0"]` gives `MIT OR Apache-2.0`;
  - absent, and `[]`;
  - `"proprietary"`, compared with what the same value gives in `composer.json` today;
  - a `packages-dev` entry;
  - a `vendor/composer/installed.json` package.
- [X] T013 [US2] `waybill-cli/src/scan_fs/package_db/composer.rs` `build_entry_from_lockfile_package`: resolve `pkg.license` with `declared_license::resolve` (string) or `resolve_many(…, LicenseJoin::Disjunction, …)` (array), as the `composer.json` path does (research R5). Remove `#[allow(dead_code)]` from `LockfileLicense` if nothing else needs it. Subset, then full nextest.

## Phase 5: User Story 3 — a Go module's own licence file gives it a licence (P2)

**Goal**: plain-named licence files classified as installed trees classify them (#2056; clarify Q4).
**Independent test**: the #2056 fixture offline: both modules `Apache-2.0`, declared, with C263.

- [X] T014 [P] [US3] Tests in `tests/truthful_licences.rs`, module `us3`, one per row of `contracts/licence-rules.md` "Go module licence files":
  - **Rows:** exact Apache-2.0 text, gives `Apache-2.0`; unrecognised text, gives `LicenseRef-<hash>`, with SPDX 2.3's `hasExtractedLicensingInfos` carrying the text; an SPDX header, unchanged; `LICENSE` beside `LICENSE-3rdparty.csv`; `LICENSE-APACHE` beside `LICENSE-MIT`; `LICENSE` beside `LICENSE.md`; a nested module with none.
  - **Each checked:** C263's path, and all three formats.
  - **Fixture text:** commit the Apache-2.0 text the classifier identifies (the SPDX `v3.27.0` text spec 1977 uses) under `waybill-cli/tests/fixtures/truthful_licences/`.
- [X] T015 [US3] `waybill-cli/src/scan_fs/package_db/golang/legacy.rs`: replace `detect_main_module_license` per research R6. Plain-named files, exactly one, under the licence-file reader's size limit, go through `licence_files::text::classify`. Attach as `licence_files/attach.rs` does: licences, C263 `waybill:licence-files` (root-relative path), and `LICENCE_SOURCES_KEY` (`{expr: {path, text?}}`). Update the unit tests that asserted a plain-text `LICENSE` gives none (changes by design; list them in the commit message). Subset, then full nextest.

## Phase 6: User Story 4 — an overlay port's version and licence reach its dependency (P2)

**Goal**: overlay ports read as ports (#2046; clarify Q3).
**Independent test**: the #2046 fixture offline: `pkg:vcpkg/waybill-fixture-codec@1.2.3`, `MIT`; `vcpkg-cmake` the port's build dependency.

- [X] T016 [P] [US4] Tests in `tests/truthful_licences.rs`, module `us4`:
  - **Where ports are named:** inline `overlay-ports`; a `vcpkg-configuration.json` beside the manifest.
  - **Directory shapes:** an overlay directory named `ports`; an entry that is one port against a directory of ports.
  - **Port fields:** each version field (`version`, `version-semver`, `version-date`, `version-string`); `port-version` 2 gives C344 `"2"` and an upstream version in purl and CPE; `port-version` 0 gives no C344; the port's `license`, declared.
  - **Edges:** a `host: true` dependency is a build-scope dependency of the port, with an edge from it, and not a top-level dependency of the project.
  - **Paths:** a missing port directory, and an overlay path outside the scan root, are not read.
  - **Other dependencies:** a dependency no port provides is unchanged.
- [X] T017 [US4] `waybill-cli/src/scan_fs/package_db/vcpkg.rs`, per research R7:
  - `VcpkgManifest` fields, and the inline `vcpkg-configuration`;
  - read `vcpkg-configuration.json`;
  - resolve overlay entries within the scan root;
  - in `finalize`, take port manifests out of the project set;
  - provided dependencies take the port's version and licence, and C344;
  - the port's dependencies become entries with `depends` from the provided entry, `host` ones `LifecycleScope::Build`.

  Subset, then full nextest.

## Phase 7: Polish and verification

- [X] T018 SC-003: an ignored test in `waybill-cli/tests/truthful_licences.rs` (`s1979_sc003`) runs `same_meaning` over every pair of distinct licence expressions on one component in two populations:
  - the committed goldens;
  - T019's online "before" documents (`<scratch>/before1979/*.on.cdx.json`, given by an environment variable).

  It reports the number of pairs examined per population, and every pair called equal. Record them in `measurements/sc003.md`, and confirm by reading each that it is a reordering or regrouping only.
  - **Positive control:** the online documents must give express's `type-fest` pairs as equal.
  - **Negative control:** Guice's `The Apache Software License, Version 2.0` against `Apache-2.0` must not appear (analyze A1).
- [X] T019 Real trees after, with the branch binary:
  - run `measurements/real_trees.sh`, with the same arguments as `before.md`;
  - run `own_data.py` and `licence_classes.py`;
  - write `measurements/after.md`, holding SC-002: doubled 0; Guice's 3 declared `Apache-2.0` with C343 `package`; BookStack 149; go-agent and Kubernetes per their single-file counts; rustdesk's overlay dependencies versioned;
  - record how many Go licence files were identified by exact text, and how many became a `LicenseRef` (R6).
- [X] T020 [P] Quality bands: `sbomqs` (local, the quality corpus's pinned version) on the before and after documents of Kubernetes (its pin) and go-cobra (corpus cache). Record each score against its band in `after.md`, and re-author a band only if a score leaves it, with the measurement.
- [X] T021 [P] SC-005: a test in `tests/truthful_licences.rs` validating a document that carries C343 and C344 against the CycloneDX 1.6 schema and with `spdx3-validate`, skipped as other suites skip when the validator is absent.
- [X] T022 #2019's other half:
  - run the full suite with `WAYBILL_DEPS_DEV_CACHE_DIR` pointing at an empty directory;
  - list the entries it writes;
  - attribute them by running the writing test binaries alone;
  - fix a test that reaches deps.dev over the network if the fix is trivial, else draft an issue (filing waits for Mike).

  Record in `measurements/deps_dev_writers.md`.
- [X] T023 Committed documents:
  - run the suite;
  - regenerate only test baselines that change by design (the Go unit tests in T015), naming each;
  - run `scripts/corpus-diff-local.sh`, expecting exactly go-cobra, go-opentelemetry and pants-example-golang, by the root module's licence;
  - record in `measurements/goldens.md`.
- [X] T024 Docs:
  - `docs/reference/sbom-format-mapping.md` C263's row mentions Go modules;
  - CHANGELOG `[Unreleased]`;
  - the spec's note at the top of "Recent Changes" in `docs/development/spec-notes.md` (not CLAUDE.md);
  - a draft follow-up issue for vcpkg's `version>=` floor emitted as a version (R7), for Mike to approve before filing.
- [X] T025 The gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '<nextest Summary regex>' prepr -- ./scripts/pre-pr.sh`. Every doctest suite `0 failed`.
- [X] T026 Dispatch `quality-corpus.yml` on the branch: 18 of 18 in band, or the re-authored bands from T020 hold.
- [X] T027 Corpus goldens:
  - push, and dispatch `public-corpus.yml` with `regen_goldens` on the branch head;
  - check the artifact holds all 87 goldens, and that exactly the three predicted targets differ (T023);
  - run `check.py --controls` and `check.py`;
  - commit the goldens.
- [ ] T028 Open the PR ("Closes #2044, #2043, #2056, #2046, #2019"), and dispatch the final read-only `public-corpus.yml`. Then:
  - run mutations on the decision points (`measurements/mutations.py`, from spec 1978's): the meaning comparison, each row of the own-data rule, composer's array rule, Go's plain-name and single-file rules and its `LicenseRef` fallback, the overlay port's version, licence, `port-version` and host-dependency rules;
  - write `measurements/mutations.md`;
  - record the corpus result in the PR description, with no commit after the final corpus run.

## Dependencies & Execution Order

- **Setup** (T001–T004): T002–T004 are parallel.
- **Foundational:** T005 blocks US1 and T018. T006 blocks US1 (C343) and US4 (C344).
- **Stories:**
  - US1 needs T005 and T006.
  - US2 and US3 need nothing from Phase 2 and can run beside US1.
  - US4 needs T006.
  - Stories touch different files, except `tests/truthful_licences.rs`, where each has its own module.
- **Polish:** T019–T023 after all stories; T025 after T018–T024; T026, then T027, then T028.

## Parallel Example

```
T002, T003, T004           # setup, different files
T012 + T013 (US2) beside T014 + T015 (US3) once Phase 1 is done
T007 + T008 (US1 tests) before T009
```

## Implementation Strategy

- **MVP:** US1. It removes a false legal statement, and its rule covers every ecosystem's lookups.
- **Then:** US2 (one builder), US3 (reuses spec 1713's classifier), US4 (the largest reader change).
- **Before the PR:** the local corpus diff confirms the three predicted goldens; the CI regeneration then supplies them.
