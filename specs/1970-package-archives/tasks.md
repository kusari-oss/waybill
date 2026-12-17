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

- [X] T001 [P] Write `specs/1970-package-archives/measurements/check_c256.py`: given base and branch copies of a committed document, it masks every C256 `waybill:catalogers-selected` value after removing `crate_file` and `gem_file` from its `ran` list, then requires the two documents to be equal. Controls, each of which it must report:
  - a `ran` list gaining a third id;
  - a component property changed;
  - a C256 `deselected` list changed.

  List the 87 committed documents that record C256 (`grep -rl catalogers-selected waybill-cli/tests/fixtures`; 29 scans × 3 formats) in `measurements/c256_documents.txt`, with the suite that writes each.
- [X] T002 [P] Write `specs/1970-package-archives/measurements/predict_cellar.py` and its output `cellar_predictions.json`, from the census-1963 Cellar document at main `0ebb326` (run 49935696962). For each of the 29 `pkg:generic/<file>.gem?file-sha256=` components:
  - download `<file>.gem` from rubygems.org;
  - require its SHA-256 to equal the component's `file-sha256` (stop on any difference);
  - read its `metadata.gz`: name, version and `licenses`.

  Each row predicts the installed `pkg:gem/<name>@<version>` after the change: source files plus the `.gem` path, SHA-256 and SHA-512, and licences (the installed copy has none). Record also:
  - the 69 components predicted removed (research R9);
  - the root: `synthetic-placeholder`, all 15 remaining main modules as losers;
  - `resolv-replace@0.1.1` no longer a main module;
  - no file-tier component naming a `.gem`;
  - the graph-derived values, each derived from main's document by R9's rule: the placeholder root's `dependsOn`, C104 and its reasons, C45 on every component, each composition.

  Downloaded files go in their own empty scratch directory; run Python with `-I -B`.
- [X] T003 [P] Record the crate tree before, in `specs/1970-package-archives/measurements/crate_tree_before.json`: three cached `anyhow` crates copied into an empty scratch directory, scanned by a release build of main.
  - **Before:** every component's purl, role and source files; the root and its `dependsOn`; C104; every C45; the cargo composition.
  - **Predicted after:** three `pkg:cargo/anyhow@<v>`, no main module, nothing from the crates' `Cargo.lock`, each with SHA-256 (equal to the Cargo index checksum), SHA-512 and `MIT OR Apache-2.0`. Each is in the placeholder root's `dependsOn` (as main's archive `file` components are, research R8), with no C45, and the cargo composition and C104 as the code gives them, stated before the code runs.

---

## Phase 2: Foundational (blocks both stories)

- [X] T004 [P] In `waybill-common/src/types/vocab.rs`, add `EvidenceKind::GemFile => "gem-file"` and `CrateFile => "crate-file"`. `is_archive_file` and `is_binary` are false for both; the `is_archive_file` arm carries a one-line reason (research R8: milestone 169's pass would drop the only record of a claimed archive).

  Add both to C4's `**Values:**` clause in `docs/reference/sbom-format-mapping.md`. `s1954_each_vocabulary_equals_its_catalog_row` must pass.
- [X] T005 [P] In `waybill-cli/src/scan_fs/binary/discover.rs`, add `pub(crate) const DISCOVERY_SKIPPED_DIRS: [&str; 6] = [".git", "target", "node_modules", ".cargo", "__pycache__", ".venv"]` and use it in the walk's `should_skip`. No behaviour change.
- [X] T006 [P] In `waybill-cli/src/scan_fs/walk_registry/mod.rs`, add `ReaderId::GEM_FILE` (`gem_file`) and `ReaderId::CRATE_FILE` (`crate_file`), and append both to `ALL_READER_IDS`.
- [X] T007 [P] Make `build_gem_purl` (`package_db/gem.rs`) and `build_cargo_purl` (`package_db/cargo.rs`) `pub(crate)`.
- [X] T008 Create `waybill-cli/src/scan_fs/package_db/package_archive/mod.rs`, declared in `package_db/mod.rs`. It holds:
  - **`widened_dirs() -> GlobSet`:** `bower_components`, `vendor`, `dist`, `build`, `out`, `coverage`, `venv`, and every dot-directory except `.git`, `.cargo` and `.venv`, as character-class globs (research R2). Unit test over a list of names (each of `should_skip_default_descent`'s, `.git`, `.cargo`, `.venv`, `.gem`, `.bundle`, `.github`, `.gitlab`, `.cache`, `.cargo-home`, `.venv2`, `.c`, `.g`, `.v`, `src`):

    `widened_dirs().is_match(n) == (should_skip_default_descent(n) && !DISCOVERY_SKIPPED_DIRS.contains(&n))`
  - **`registration(id, pattern)`:** `**/*.gem` or `**/*.crate`, `descend_into: Some(widened_dirs())`. Its `on_file` skips symbolic links (`symlink_metadata`) and pushes the path into a `Mutex<Vec<PathBuf>>` state.
  - **`finalize(ctx, registration, kind, read)`:** for each recorded path, sorted:
    - `read(path) -> Result<Metadata { name, version, licenses: Vec<SpdxExpression> }, Unread>`, then `binary::digest_file(path)`; a digest error is unread;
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

- [X] T009 [US1] Create `waybill-cli/tests/package_archives.rs` (`#![allow(clippy::unwrap_used)]`).
  - **Helpers:**
    - `gem(name, version, platform, licenses, data_files)` builds the layout above;
    - `scan(root)` scans `--offline` in three formats, default `--file-inventory`, and validates the CycloneDX document (`common::cdx_schema`);
    - `archive_mentions(doc, file)` returns every component, of any kind including file-tier, whose source files, occurrences or name mention the archive's path.
  - **`s1970_us1_a_cached_gem_merges_with_its_installed_copy`:** `lib/ruby/gems/3.4.0/specifications/waybill-fixture-gem-1.2.3.gemspec` (the installed form, as the Cellar's) and `…/cache/waybill-fixture-gem-1.2.3.gem`. The `.gem` declares `licenses: [MIT, Ruby]`, and its `data.tar.gz` holds a gemspec whose version is a constant, plus a `Gemfile`. Asserts:
    - exactly one `pkg:gem/waybill-fixture-gem@1.2.3`;
    - its supplier and `waybill:source-type` are as an installed-only scan gives them;
    - its source files are both files, its occurrences both paths;
    - its hashes are the `.gem`'s SHA-256 and SHA-512, computed in the test;
    - its licences are `MIT` and `Ruby`;
    - no `@0.0.0-unknown`, no main module, no `pkg:generic/…gem?file-sha256=` and no `data.tar.gz` component;
    - `archive_mentions` is that one component (no file-tier duplicate, Strict Boundary 5);
    - the root is not a gem;
    - the three formats agree on the package set.
  - **`s1970_us1_a_lone_gem`:** the `.gem` only. One `pkg:gem/waybill-fixture-gem@1.2.3`, not a main module, C4 `gem-file`, tier `analyzed`, no dependencies, licences `MIT` and `Ruby`. `archive_mentions` is that one component. Its reachability and C45 are what T003 measured for a lone archive beside a placeholder root.
  - **`s1970_us1_an_unreferenced_cached_gem_beside_a_project`:** a `Gemfile` and `Gemfile.lock` project (a main module, locking `waybill-fixture-dep 2.0.0`) and `vendor/cache/waybill-fixture-gem-1.2.3.gem`, which the lock does not name. The cached gem is unreachable from the project's root, with C45 `unowned-archive` (research R8).
  - **`s1970_us1_a_platform_gem_is_the_same_package`:** metadata `platform: x86_64-linux`, beside an installed `waybill-fixture-gem-1.2.3-x86_64-linux.gemspec`. One `pkg:gem/waybill-fixture-gem@1.2.3`, no qualifier.
  - **`s1970_us1_the_metadata_decides`:** a file named `waybill-fixture-other-9.9.9.gem` whose metadata says `waybill-fixture-gem` `1.2.3` gives `pkg:gem/waybill-fixture-gem@1.2.3`.
  - **`s1970_us1_two_caches_one_component`:** the same gem in two Ruby versions' caches gives one component listing both archives.
  - **`s1970_unreadable_gems_are_opened_as_today`:** in turn, a `.gem` with no `metadata.gz`, an empty one, one that is not YAML, and one with no `version`. Each is a `pkg:generic/<file>.gem?file-sha256=` component and is opened: its `data.tar.gz` component and its inner gemspec's main module (literal version) appear, as on main. Also a `.gem` that is not a tar at all (plain text), which comes out as on main. `archives.rs::main_module_markers_inside_archives_name_the_archive` is unchanged and still passes.

### Implementation for User Story 1

- [X] T010 [US1] Create `waybill-cli/src/scan_fs/package_db/package_archive/gem.rs`. `read(path) -> Result<Metadata, Unread>`:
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
- [X] T011 [US1] `GemFileCataloger` in `gem.rs`:
  - id `ReaderId::GEM_FILE`;
  - tags `Ecosystem("gem")`, `Tier("analyzed")`, `Evidence("archive")`; covers `["gem"]`; `claims()` `ClaimKind::Other`;
  - `registration(…, "**/*.gem")`, `finalize` via T008 with `EvidenceKind::GemFile`.

  List it in `waybill-cli/src/scan_fs/catalog/builtin.rs` just before `rpm_file`. Update `builtin.rs`'s claim-producer test (`declared(ClaimKind::Other)`) and `tests/cataloger_reachability.rs::the_migrated_list_is_the_expected_forty` (it derives module names from `builtin.rs`; take the expected list from what it now yields for `package_archive::gem::GemFileCataloger`).
- [X] T012 [US1] Run the US1 subset: `--lib --bins --test package_archives --test archives --test cataloger_reachability --test cataloger_selection`. T009 passes.

**Checkpoint**: US1 complete; a cached gem is its package.

---

## Phase 4: User Story 2 - A cached crate is the crate, without its lockfile (Priority: P1)

**Goal**: each cached `.crate` is one `pkg:cargo/<name>@<version>`; nothing from its own `Cargo.lock` appears.

**Independent Test**: three `.crate` files give exactly three cargo components and no main module.

### Tests for User Story 2 (write first, see them fail)

- [X] T013 [US2] Add to `waybill-cli/tests/package_archives.rs` a helper `krate(name, version, license, lock_packages)`, and:
  - **`s1970_us2_three_crates_are_three_components`:** `waybill-fixture-crate` 1.0.0, 1.0.1 and 1.1.0, each with a `Cargo.lock` naming three `waybill-fixture-dev-*` packages. Exactly three `pkg:cargo/waybill-fixture-crate@<v>` components, and no other cargo component. None is a main module; each has C4 `crate-file`, SHA-256 and SHA-512, and licence `MIT OR Apache-2.0`. For each `.crate`, `archive_mentions` is its one component. Reachability and C45 are as T003 measured.
  - **`s1970_us2_a_locked_crate_keeps_its_fields`:** a project (`Cargo.toml`, `Cargo.lock` locking `waybill-fixture-crate 1.0.1` with `checksum` = the `.crate`'s SHA-256) beside `cache/waybill-fixture-crate-1.0.1.crate`. Asserts:
    - the project's components, edges, tiers and scopes equal a scan without the cache;
    - except `waybill-fixture-crate@1.0.1`, which lists the `.crate` among its sources, keeps one SHA-256 equal to the checksum, gains the SHA-512, and carries the licence.
  - **`s1970_unreadable_crates_are_opened_as_today`:** a `.crate` with no `<top>/Cargo.toml`, and one whose `[package]` has no `version`. Each is a `file` component and is opened.

### Implementation for User Story 2

- [X] T014 [US2] Create `waybill-cli/src/scan_fs/package_db/package_archive/crate_.rs`. `read(path)`:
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
- [X] T015 [US2] `CrateFileCataloger` in `crate_.rs`, as T011 with `cargo`, `ReaderId::CRATE_FILE`, `**/*.crate`, `EvidenceKind::CrateFile`, listed after `gem_file`. Update the same two tests.
- [X] T016 [US2] Run the US2 subset. T013 passes, and US1's tests still pass.
- [X] T017 [US2] Scan T003's real three-crate tree with a release build of the branch, and compare every component, the root's `dependsOn`, C104, C45 and the cargo composition with T003's predicted after. Record the comparison in `measurements/crate_tree_after.md`. A difference is investigated, not accepted.

---

## Phase 5: Reach, claims, report, merge and orphan reason (FR-004, FR-008, FR-010), cross-cutting

- [X] T018 Add `s1970_reach_matches_the_archive_descent` to `waybill-cli/tests/package_archives.rs`. Record main's result for each location first, by scanning with a release build of main, so "as on main" is measured. One readable gem or crate in each of:
  - **read as packages:**
    - `vendor/cache/`, `vendor/bundle/ruby/3.3.0/cache/`, `.gem/ruby/3.3.0/cache/` and `build/`;
    - `dist/`, `.rbenv/versions/3.3.0/lib/ruby/gems/3.3.0/cache/`, and a top-level crate.
  - **read, where main reported nothing** (spec FR-010's addition): `test/fixtures/`.
  - **not reported, as on main:** 18 directories deep (both walks stop at 16; measured at depths 12–18).
  - **not reported at all,** neither a package nor a `file` component, as on main:
    - `.git/`, `.venv/`, `node_modules/` and `target/`.
  - **as on main, unchanged:** `.cargo/registry/cache/<index>/`, where only the artifact walker's path-identified component appears (no `crate-file` kind).

  Plus:
  - a symbolic link to a cached gem, which gives one component and the link is not read;
  - a `.tar` holding `cache/waybill-fixture-gem-1.2.3.gem`: one `pkg:gem` component whose source is `<tar>!/cache/waybill-fixture-gem-1.2.3.gem`, and no `data.tar.gz` component (spec Edge Cases);
  - `--catalogers=-gem_file`: the gem is opened as on main, and C255 and C256 record the deselection.
- [X] T019 Add `s1970_a_claimed_archive_is_not_opened_under_any_root_spelling`: scan the US1 lone-gem tree through a symbolic link to its directory, and through a path with a `..` segment. No `pkg:generic/…gem?file-sha256=` and no `data.tar.gz` component either way. Windows runs it in CI; the claim must match there through the canonical layer (research R3).
- [X] T020 The repo report (research R12):
  - run `waybill repo report` with release builds of main and the branch on a tree holding `vendor/x/y.rb`, `.idea/workspace.xml`, `build/out.txt` and `vendor/cache/waybill-fixture-gem-1.2.3.gem`, and on the trees of the two committed `*.repo-report.txt` baselines and of each `tests/repo_report_*.rs` case;
  - write the predicted difference in `measurements/repo_report.md` before running: files in the newly walked directories appear, unclaimed except the `.gem`/`.crate` the new catalogers take, and nothing else changes;
  - compare. Any committed baseline that changes is regenerated only after its change matches the prediction.
- [X] T021 In `waybill-cli/src/resolve/deduplicator.rs`, in the loser loop before its fields move:

  ```rust
  if best.licenses.is_empty() && matches!(other.evidence_kind, Some(EvidenceKind::GemFile | EvidenceKind::CrateFile)) {
      best.licenses = other.licenses.clone();
  }
  ```

  Unit tests:
  - a licence-less winner takes a `gem-file` loser's licences;
  - a winner with licences keeps its own;
  - a loser with no package-archive kind gives none;
  - the installed winner keeps its tier, source type and name.

  The end-to-end order (installed first) is pinned by T009's and T013's merge tests.
- [X] T022 In `waybill-cli/src/generate/orphan_reason.rs`'s `analyzed` branch, an unreachable component whose evidence kind is `gem-file` or `crate-file` gets `unowned-archive` (`test-data-binary` under test data, as before). Unit tests beside spec 1683's `archive(&[…])` cases: a lone gem component, a lone crate component, and one under `test/`.
- [X] T023 [P] In `waybill-cli/src/scan_fs/catalog/tag_consistency.rs`, add a tree with one readable `.gem` and one readable `.crate`, so the two catalogers' emissions are checked against their tags.

---

## Phase 6: Polish & cross-cutting

- [X] T024 Regenerate the 87 C256 documents through their suites' `WAYBILL_UPDATE_*` variables (T001's list). Check each with `check_c256.py` against the base copy, controls first. Any other difference is unpredicted: investigate, don't regenerate.
- [X] T025 Time the wider walk (research R12). Use release builds of main and the branch, alternating, at least 3 rounds each, recording min, median and max of wall time:
  - the corpus target with cache id `f12f3d8cb55abc01` (the one with the most newly walked directories);
  - a local tree with a large dot-directory.

  The SDK's time comes from T030's `measure-full` run. If the branch's range does not overlap main's, narrow the dot-directory part of `widened_dirs` to Ruby's gem homes (`.gem`, `.local`, `.rbenv`, `.rvm`, `.asdf`, `.bundle`), update T008's test and T018's locations, re-measure, and record it in research R12. Results go in `measurements/timing.md`.
- [X] T026 [P] Docs:
  - `docs/ecosystems.md` (Ruby, Rust): cached `.gem` and `.crate` files are read as their packages, not opened;
  - `docs/architecture/scanning.md`: the two catalogers among the package-file readers, beside `rpm_file` and `ipk_file`;
  - check `quickstart.md` by running it against a debug build.
- [X] T027 Run the gate (the only full suite):

  ```sh
  ./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh
  ```

  Read `GATE_RESULT`.
- [X] T028 [P] `CHANGELOG.md` `[Unreleased]` `### Fixed`: cached `.gem` and `.crate` files are read as their packages (name, version, declared licences, archive hashes), merged with an installed copy, and no longer opened. Closes #2008.
- [X] T029 [P] `CLAUDE.md` Recent Changes: the spec 1970 line, at the top.
- [X] T030 Commit (`Assisted-by: Claude:claude-opus-5-5`), with every in-repo record ticked first (memory: no post-corpus commit). Push, open the PR ("Closes #2008"; the body ends with the attribution line), and in the same step dispatch:
  - `public-corpus.yml` read-only (no golden predicted to change);
  - `census-1963` at main and at the branch;
  - `measure-full` at the branch (no `.gem` or `.crate` expected in the SDK; its timing against main's last run feeds T025).
- [ ] T031 Census: compare each branch document with main's, per document, with a checker that applies T002's predictions, the graph-derived values included. Controls must each be reported:
  - a removed component the prediction does not name;
  - a merged gem missing its `.gem` source;
  - a wrong licence;
  - a root other than the placeholder;
  - a file-tier component naming a `.gem`.

  Every other census document must be equal apart from serials and timestamps. Record the outcome, and the SDK's, in the PR description, not a commit.
- [ ] T032 Mutations, after the PR opens, on the decision points only. Each is applied by exact replacement, runs its subset, and is restored with `cp`, checked by `cmp`:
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
- [ ] T033 Close-out: re-check each task's claim against the tree, confirm SC-001 to SC-004 from the census and the tests, and report.

---

## Dependencies & Execution Order

- **T001–T003 first** (measure and predict), independent of code and of each other.
- **T004–T008 block both stories.** T008 needs T004–T007.
- **US1** (T009–T012) and **US2** (T013–T017) are independent once T008 is done. They share the test file, so write their tests in sequence. T017 needs T003.
- **Phase 5:**
  - T018–T020 need both catalogers;
  - T021 and T022 can run beside the stories (different files), but their end-to-end assertions (T009's licences and orphan reason, T013's licence) need them;
  - T023 needs both catalogers.
- **Polish:**
  - T024 after T015 (both ids exist);
  - T025 after T018 (if it narrows the reach, T018 and T008's test change);
  - T027 after all code;
  - T002 before T030 (predictions before the census);
  - T031–T033 after the PR opens.

## Parallel opportunities

- T001, T002 and T003.
- T004, T005, T006 and T007 (different files).
- T021, T022 and T023 beside the story phases.
- T026, T028 and T029.

## Implementation strategy

- **MVP:** Phases 2 and 3 fix #2008's reported case: the Cellar's false root and versionless gems.
- **US2** removes the crate lockfile's false components; Phase 5 makes reach, claims, the report, merge and orphan reasons exact.
- One PR, as the spec scopes it.
