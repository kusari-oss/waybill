# Tasks: Package archives are packages (#2008)

**Input**: `specs/1970-package-archives/` (spec.md, plan.md, research.md, data-model.md, contracts/output.md, quickstart.md)
**Tests**: requested by the spec (each story's Independent Test, FR-007, SC-001 to SC-004), so each story writes its tests first and sees them fail.

**Iteration** (CLAUDE.md, memory):
- Each step runs a build-time subset: `cargo nextest run -p waybill --lib --bins --test package_archives --test <touched suites>`.
- The gate is the only full suite.
- Never build while a suite runs.
- Never pipe a check through `head`.

**Fixtures:** every gem and crate a test builds is a synthetic `waybill-fixture-*` package, in the real layouts measured in `measurements/measurements.md`:
- **gem:** a plain tar of `metadata.gz` (gzipped YAML tagged `!ruby/object:Gem::Specification`, with `version` tagged `!ruby/object:Gem::Version`), `data.tar.gz` and `checksums.yaml.gz`;
- **crate:** a gzip tar holding `<name>-<version>/Cargo.toml`, `Cargo.toml.orig` and `Cargo.lock`.

## Format: `[ID] [P?] [Story] Description`

---

## Phase 1: Setup (measure and predict before any code)

- [ ] T001 [P] Write `specs/1970-package-archives/measurements/check_c256.py`: given base and branch copies of a committed document, it masks every C256 `waybill:catalogers-selected` value after removing `crate_file` and `gem_file` from its `ran` list, then requires the two documents to be equal. Controls, each of which it must report:
  - a `ran` list gaining a third id;
  - a component property changed;
  - a C256 `deselected` list changed.

  List the 87 committed documents that record C256 (`grep -rl catalogers-selected waybill-cli/tests/fixtures`; 29 scans × 3 formats) in `measurements/c256_documents.txt`, with the suite that writes each.
- [ ] T002 [P] Write `specs/1970-package-archives/measurements/predict_cellar.py` and its output `cellar_predictions.json`, from the census-1963 Cellar document at main `0ebb326` (run 49935696962). For each of the 29 `pkg:generic/<file>.gem?file-sha256=` components:
  - download `<file>.gem` from rubygems.org;
  - require its SHA-256 to equal the component's `file-sha256` (stop on any difference);
  - read its `metadata.gz`: name, version and `licenses`.

  Each row predicts the installed `pkg:gem/<name>@<version>` after the change: source files plus the `.gem` path, SHA-256 and SHA-512, and licences (the installed copy has none). Record also:
  - the 69 components predicted removed (research R9);
  - the root: `synthetic-placeholder`, all 15 remaining main modules as losers;
  - `resolv-replace@0.1.1` no longer a main module.

  Downloaded files go in their own empty scratch directory; run Python with `-I -B`.
- [ ] T003 [P] Record the crate tree before, in `specs/1970-package-archives/measurements/crate_tree_before.json`: three cached `anyhow` crates copied into an empty scratch directory, scanned by a release build of main.
  - **Before:** every component's purl, role and source files.
  - **Predicted after:** three `pkg:cargo/anyhow@<v>`, no main module, nothing from the crates' `Cargo.lock`, each with SHA-256 (equal to the Cargo index checksum), SHA-512 and `MIT OR Apache-2.0`.

  Measure the root, C104 and the cargo composition before, and state their predicted values after (from the code: placeholder root, three `unowned-archive` orphans).

---

## Phase 2: Foundational (blocks both stories)

- [ ] T004 [P] In `waybill-common/src/types/vocab.rs`, add `EvidenceKind::GemFile => "gem-file"` and `CrateFile => "crate-file"`. `is_archive_file` and `is_binary` are false for both; the `is_archive_file` arm carries a one-line reason (research R8: milestone 169's pass would drop the only record of a claimed archive).

  Add both to C4's `**Values:**` clause in `docs/reference/sbom-format-mapping.md`. `s1954_each_vocabulary_equals_its_catalog_row` must pass.
- [ ] T005 [P] In `waybill-cli/src/scan_fs/binary/discover.rs`, add `pub(crate) const DISCOVERY_SKIPPED_DIRS: [&str; 6] = [".git", "target", "node_modules", ".cargo", "__pycache__", ".venv"]` and use it in the walk's `should_skip`. No behaviour change.
- [ ] T006 [P] In `waybill-cli/src/scan_fs/walk_registry/mod.rs`, add `ReaderId::GEM_FILE` (`gem_file`) and `ReaderId::CRATE_FILE` (`crate_file`), and append both to `ALL_READER_IDS`.
- [ ] T007 [P] Make `build_gem_purl` (`package_db/gem.rs`) and `build_cargo_purl` (`package_db/cargo.rs`) `pub(crate)`.
- [ ] T008 Create `waybill-cli/src/scan_fs/package_db/package_archive/mod.rs`, declared in `package_db/mod.rs`. It holds:
  - **`widened_dirs() -> GlobSet`:** `bower_components`, `vendor`, `dist`, `build`, `out`, `coverage`, `venv`, and every dot-directory except `.git`, `.cargo` and `.venv`, as character-class globs (research R2). Unit test over a list of names (each of `should_skip_default_descent`'s, `.git`, `.cargo`, `.venv`, `.gem`, `.bundle`, `.github`, `.gitlab`, `.cache`, `.cargo-home`, `.venv2`, `.c`, `.g`, `.v`, `src`):

    `widened_dirs().is_match(n) == (should_skip_default_descent(n) && !DISCOVERY_SKIPPED_DIRS.contains(&n))`
  - **`registration(id, pattern)`:** `**/*.gem` or `**/*.crate`, `descend_into: Some(widened_dirs())`. Its `on_file` skips symbolic links (`symlink_metadata`) and pushes the path into a `Mutex<Vec<PathBuf>>` state.
  - **`finalize(ctx, registration, kind, read)`:** for each recorded path, sorted:
    - `read(path) -> Result<Metadata { name, version, licenses }, Unread>`, then `binary::digest_file(path)`; a digest error is unread;
    - build the entry per `data-model.md` (`hashes: digests.hashes()`, tier `analyzed`, the evidence kind, the purl from T007, `depends` empty);
    - claim the path, plus its `(dev, ino)` on Unix;
    - on `Unread`, emit a DEBUG line (`target: "waybill::package_archive"`, path and reason) and nothing else.

    Returns `CatalogOutput::from_entries(entries).with_claims(claims)`.
  - **`Unread`:** an enum `NoMetadata`, `OverSizeLimit`, `Undecodable`, `Unparsable`, `NoNameOrVersion`, `Unreadable`, with `as_str`. The cap is `const METADATA_LIMIT: u64 = 1 << 20` (research R4: largest measured 69,072 bytes).

**Checkpoint**: the vocabulary, ids and shared reader exist; no cataloger is listed yet, so no document changes. The subset is green.

---

## Phase 3: User Story 1 - A cached gem is the gem, once (Priority: P1)

**Goal**: a cached `.gem` is one `pkg:gem/<name>@<version>` component, merged with an installed copy, never a main module or root, and nothing inside it is reported.

**Independent Test**: an installed specification and its cached `.gem` give one component at its version, listing both files, with no main module.

### Tests for User Story 1 (write first, see them fail)

- [ ] T009 [US1] Create `waybill-cli/tests/package_archives.rs` (`#![allow(clippy::unwrap_used)]`).
  - **Helpers:** `gem(name, version, platform, licenses, data_files)` builds the layout above; `scan(root)` scans `--offline` in three formats and validates the CycloneDX document (`common::cdx_schema`).
  - **`s1970_us1_a_cached_gem_merges_with_its_installed_copy`:** `lib/ruby/gems/3.4.0/specifications/waybill-fixture-gem-1.2.3.gemspec` (the installed form, as the Cellar's) and `…/cache/waybill-fixture-gem-1.2.3.gem`. The `.gem` declares `licenses: [MIT, Ruby]`, and its `data.tar.gz` holds a gemspec whose version is a constant, plus a `Gemfile`. Asserts:
    - exactly one `pkg:gem/waybill-fixture-gem@1.2.3`;
    - its supplier and `waybill:source-type` are as an installed-only scan gives them;
    - its source files are both files, its occurrences both paths;
    - its hashes are the `.gem`'s SHA-256 and SHA-512, computed in the test;
    - its licences are `MIT` and `Ruby`;
    - no `@0.0.0-unknown`, no main module, no `pkg:generic/…gem?file-sha256=` and no `data.tar.gz` component;
    - the root is not a gem;
    - the three formats agree on the package set.
  - **`s1970_us1_a_lone_gem`:** the `.gem` only. One `pkg:gem/waybill-fixture-gem@1.2.3`, not a main module, C4 `gem-file`, tier `analyzed`, no dependencies, orphan reason `unowned-archive`, licences `MIT` and `Ruby`.
  - **`s1970_us1_a_platform_gem_is_the_same_package`:** metadata `platform: x86_64-linux`, beside an installed `waybill-fixture-gem-1.2.3-x86_64-linux.gemspec`. One `pkg:gem/waybill-fixture-gem@1.2.3`, no qualifier.
  - **`s1970_us1_the_metadata_decides`:** a file named `waybill-fixture-other-9.9.9.gem` whose metadata says `waybill-fixture-gem` `1.2.3` gives `pkg:gem/waybill-fixture-gem@1.2.3`.
  - **`s1970_us1_two_caches_one_component`:** the same gem in two Ruby versions' caches gives one component listing both archives.
  - **`s1970_unreadable_gems_are_opened_as_today`:** in turn, a `.gem` with no `metadata.gz`, an empty one, one that is not YAML, and one with no `version`. Each is a `pkg:generic/<file>.gem?file-sha256=` component and is opened: its `data.tar.gz` component and its inner gemspec's main module (literal version) appear, as on main. `archives.rs::main_module_markers_inside_archives_name_the_archive` is unchanged and still passes.

### Implementation for User Story 1

- [ ] T010 [US1] Create `waybill-cli/src/scan_fs/package_db/package_archive/gem.rs`. `read(path) -> Result<Metadata, Unread>`:
  - stream the plain tar (`tar::Archive`) to the member `metadata.gz`;
  - `flate2::read::GzDecoder` with `take(METADATA_LIMIT + 1)`;
  - `serde_yaml::from_str::<Value>`, untag the top value;
  - `name` must be a non-empty string; `version` is a `Tagged` mapping's `version`, or a plain string, non-empty;
  - `licenses` is a list of strings, resolved by `declared_license::resolve_many(…, LicenseJoin::Conjunction, path)` as `gem.rs` does.

  Unit tests:
  - the real `debug-1.11.0` metadata's structure, with synthetic names and values;
  - a string version;
  - missing name, missing version, empty version;
  - non-YAML;
  - over the cap;
  - no `metadata.gz`.
- [ ] T011 [US1] `GemFileCataloger` in `gem.rs`:
  - id `ReaderId::GEM_FILE`;
  - tags `Ecosystem("gem")`, `Tier("analyzed")`, `Evidence("archive")`; covers `["gem"]`; `claims()` `ClaimKind::Other`;
  - `registration(…, "**/*.gem")`, `finalize` via T008 with `EvidenceKind::GemFile`.

  List it in `waybill-cli/src/scan_fs/catalog/builtin.rs` just before `rpm_file`. Update `builtin.rs`'s claim-producer test (`declared(ClaimKind::Other)`) and `tests/cataloger_reachability.rs::the_migrated_list_is_the_expected_forty` (it derives module names from `builtin.rs`; take the expected list from what it now yields for `package_archive::gem::GemFileCataloger`).
- [ ] T012 [US1] Run the US1 subset: `--lib --bins --test package_archives --test archives --test cataloger_reachability --test cataloger_selection`. T009 passes.

**Checkpoint**: US1 complete; a cached gem is its package.

---

## Phase 4: User Story 2 - A cached crate is the crate, without its lockfile (Priority: P1)

**Goal**: each cached `.crate` is one `pkg:cargo/<name>@<version>`; nothing from its own `Cargo.lock` appears.

**Independent Test**: three `.crate` files give exactly three cargo components and no main module.

### Tests for User Story 2 (write first, see them fail)

- [ ] T013 [US2] Add to `waybill-cli/tests/package_archives.rs` a helper `krate(name, version, license, lock_packages)`, and:
  - **`s1970_us2_three_crates_are_three_components`:** `waybill-fixture-crate` 1.0.0, 1.0.1 and 1.1.0, each with a `Cargo.lock` naming three `waybill-fixture-dev-*` packages. Exactly three `pkg:cargo/waybill-fixture-crate@<v>` components, and no other cargo component. None is a main module; each has C4 `crate-file`, SHA-256 and SHA-512, and licence `MIT OR Apache-2.0`.
  - **`s1970_us2_a_locked_crate_keeps_its_fields`:** a project (`Cargo.toml`, `Cargo.lock` locking `waybill-fixture-crate 1.0.1` with `checksum` = the `.crate`'s SHA-256) beside `cache/waybill-fixture-crate-1.0.1.crate`. Asserts:
    - the project's components, edges, tiers and scopes equal a scan without the cache;
    - except `waybill-fixture-crate@1.0.1`, which lists the `.crate` among its sources, keeps one SHA-256 equal to the checksum, gains the SHA-512, and carries the licence.
  - **`s1970_unreadable_crates_are_opened_as_today`:** a `.crate` with no `<top>/Cargo.toml`, and one whose `[package]` has no `version`. Each is a `file` component and is opened.

### Implementation for User Story 2

- [ ] T014 [US2] Create `waybill-cli/src/scan_fs/package_db/package_archive/crate_.rs`. `read(path)`:
  - stream the gzip tar to the first member whose path is exactly `<top>/Cargo.toml` (one component deep);
  - `take(METADATA_LIMIT + 1)`, then `toml::from_str::<toml::Value>`;
  - `package.name` and `package.version` must be non-empty strings;
  - `package.license`, a string, is resolved by `declared_license::resolve` as `cargo.rs` does.

  Unit tests:
  - the real `anyhow-1.0.102` manifest's `[package]` shape, with synthetic values;
  - `Cargo.toml` two directories deep (ignored);
  - no `[package]`;
  - non-string version;
  - over the cap.
- [ ] T015 [US2] `CrateFileCataloger` in `crate_.rs`, as T011 with `cargo`, `ReaderId::CRATE_FILE`, `**/*.crate`, `EvidenceKind::CrateFile`, listed after `gem_file`. Update the same two tests.
- [ ] T016 [US2] Run the US2 subset. T013 passes, and US1's tests still pass.

---

## Phase 5: Reach, claims, merge and orphan reason (FR-004, FR-008, FR-010), cross-cutting

- [ ] T017 Add `s1970_reach_matches_the_archive_descent` to `waybill-cli/tests/package_archives.rs`. One readable gem or crate in each of:
  - **read as packages:**
    - `vendor/cache/`, `vendor/bundle/ruby/3.3.0/cache/`, `.gem/ruby/3.3.0/cache/` and `build/`;
    - `dist/`, `.rbenv/versions/3.3.0/lib/ruby/gems/3.3.0/cache/`, and a top-level crate.
  - **not reported at all,** neither a package nor a `file` component, as on main:
    - `.cargo/registry/cache/<index>/`;
    - `.git/`, `.venv/`, `node_modules/` and `target/`.

  Plus a symbolic link to a cached gem, which gives one component and the link is not read. Record main's result for each location first, by scanning with a release build of main, so "as on main" is measured.
- [ ] T018 Add `s1970_a_claimed_archive_is_not_opened_under_any_root_spelling`: scan the US1 lone-gem tree through a symbolic link to its directory, and through a path with a `..` segment. No `pkg:generic/…gem?file-sha256=` and no `data.tar.gz` component either way. Windows runs it in CI; the claim must match there through the canonical layer (research R3).
- [ ] T019 In `waybill-cli/src/resolve/deduplicator.rs`, in the loser loop before its fields move:

  ```rust
  if best.licenses.is_empty() && matches!(other.evidence_kind, Some(EvidenceKind::GemFile | EvidenceKind::CrateFile)) {
      best.licenses = other.licenses.clone();
  }
  ```

  Unit tests:
  - a licence-less winner takes a `gem-file` loser's licences;
  - a winner with licences keeps its own;
  - a loser with no package-archive kind gives none;
  - the installed winner keeps its tier, source type and name. This pins research R6's order: build the group in reader order, installed first.
- [ ] T020 In `waybill-cli/src/generate/orphan_reason.rs`'s `analyzed` branch, an unreachable component whose evidence kind is `gem-file` or `crate-file` gets `unowned-archive` (`test-data-binary` under test data, as before). Unit tests beside spec 1683's `archive(&[…])` cases: a lone gem component, a lone crate component, and one under `test/`.
- [ ] T021 [P] In `waybill-cli/src/scan_fs/catalog/tag_consistency.rs`, add a tree with one readable `.gem` and one readable `.crate`, so the two catalogers' emissions are checked against their tags.

---

## Phase 6: Polish & cross-cutting

- [ ] T022 Regenerate the 87 C256 documents through their suites' `WAYBILL_UPDATE_*` variables (T001's list). Check each with `check_c256.py` against the base copy, controls first. Any other difference is unpredicted: investigate, don't regenerate.
- [ ] T023 [P] Docs:
  - `docs/ecosystems.md` (Ruby, Rust): cached `.gem` and `.crate` files are read as their packages, not opened;
  - `docs/architecture/scanning.md`: the two catalogers among the package-file readers, beside `rpm_file` and `ipk_file`;
  - check `quickstart.md` by running it against a debug build.
- [ ] T024 Run the gate (the only full suite):

  ```sh
  ./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh
  ```

  Read `GATE_RESULT`.
- [ ] T025 [P] `CHANGELOG.md` `[Unreleased]` `### Fixed`: cached `.gem` and `.crate` files are read as their packages (name, version, declared licences, archive hashes), merged with an installed copy, and no longer opened. Closes #2008.
- [ ] T026 [P] `CLAUDE.md` Recent Changes: the spec 1970 line, at the top.
- [ ] T027 Commit (`Assisted-by: Claude:claude-opus-5-5`), with every in-repo record ticked first (memory: no post-corpus commit). Push, open the PR ("Closes #2008"; the body ends with the attribution line), and in the same step dispatch:
  - `public-corpus.yml` read-only (no golden predicted to change);
  - `census-1963` at main and at the branch;
  - `measure-full` at the branch (no `.gem` or `.crate` expected in the SDK).
- [ ] T028 Census: compare each branch document with main's, per document, with a checker that applies T002's predictions. Controls must each be reported:
  - a removed component the prediction does not name;
  - a merged gem missing its `.gem` source;
  - a wrong licence;
  - a root other than the placeholder.

  Every other census document must be equal apart from serials and timestamps. Record the outcome, and the SDK's, in the PR description, not a commit.
- [ ] T029 Mutations, after the PR opens, on the decision points only. Each is applied by exact replacement, runs its subset, and is restored with `cp`, checked by `cmp`:
  - each cataloger's pattern (`**/*.gem`, `**/*.crate`) changed to match nothing;
  - the gem `version` read only as a plain string (tagged versions unread);
  - the crate manifest taken at any depth;
  - no claim (the archive is opened as well);
  - claiming an unread archive (nothing reported for it);
  - `vendor` dropped from `widened_dirs`, and `.cargo` added;
  - the metadata's runtime dependency names put in `depends` (edges appear);
  - `is_archive_file` true for `gem-file` (the merged copy loses its archive);
  - the licence fill removed, and applied to every loser;
  - the orphan-reason condition removed.

  Record the results in the PR description.
- [ ] T030 Close-out: re-check each task's claim against the tree, confirm SC-001 to SC-004 from the census and the tests, and report.

---

## Dependencies & Execution Order

- **T001–T003 first** (measure and predict), independent of code and of each other.
- **T004–T008 block both stories.** T008 needs T004–T007.
- **US1** (T009–T012) and **US2** (T013–T016) are independent once T008 is done. They share the test file, so write their tests in sequence.
- **Phase 5:**
  - T017 and T018 need both catalogers;
  - T019 and T020 can run beside the stories (different files), but their end-to-end assertions (T009's licences, T009 and T013's orphan reason) need them;
  - T021 needs both catalogers.
- **Polish:**
  - T022 after T015 (both ids exist);
  - T024 after all code;
  - T002 before T027 (predictions before the census);
  - T028–T030 after the PR opens.

## Parallel opportunities

- T001, T002 and T003.
- T004, T005, T006 and T007 (different files).
- T019, T020 and T021 beside the story phases.
- T023, T025 and T026.

## Implementation strategy

- **MVP:** Phases 2 and 3 fix #2008's reported case: the Cellar's false root and versionless gems.
- **US2** removes the crate lockfile's false components; Phase 5 makes reach, claims, merge and orphan reasons exact.
- One PR, as the spec scopes it.
