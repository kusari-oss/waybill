# Tasks: A component's closed values are typed (#1835 item 1)

**Input:** `specs/1954-component-value-types/`: the spec (2 clarifications, corrected at plan), the plan, research R1–R13, the data model, `contracts/component-values.md` and the quickstart.
**Base:** `main` at `7481bc27`.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-005 are tests.

**Rules for every task:**
- **Iteration (per memory):** after each step, run the targeted subset. The full suite runs once per batch (a phase's last task), and the gate before the PR. When the full suite fails, find the step within the batch.
- **The targeted subset:** `cargo nextest run --workspace --no-fail-fast --color never -E 'kind(lib) | kind(bin) | binary(/^(cdx_regression|spdx_regression|spdx3_regression)$/)'`, plus the suites that name the field being changed. Each batch task says which.
- **Sites come from the compiler:** change the type first, then fix every error it reports. Don't hand-write a probe to find sites (research R1).
- **No value text changes:** an emitter writes `value.as_str()` where it wrote the string. Each value's text appears once, in `vocab.rs`.
- **Order:** never build while a suite runs.
- **Clippy:** after adding tests too, `cargo clippy --workspace --all-targets -- -D warnings`.
- **Formatting:** never run `cargo fmt`.
- **Shell:** Python as `python3 -I -B`. Never pipe a check through `head`. zsh does not word-split `$var`.
- **Mutations:** only on new logic (SC-005). Restore with `cp` and check with `cmp`, never `git checkout`.
- **Code:**
  - no new `unwrap` outside `#[cfg(test)]`, no new dependency, no `debug_assert!` left on these values;
  - **a new `match` on one of the eight names every variant.** A `_ =>` arm is allowed only with a comment saying the default is intended (spec US4).
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`. No commit after the final corpus run; its result goes in the PR description.

## Phase 1: Setup

- [x] T001 Write `specs/1954-component-value-types/measurements/inventory.md`. Record the grep counts before the change (research R1: lines that are neither `field: None` nor the declaration, for each of the seven fields, and lines naming `waybill:source-mechanism`). Label them approximate. Also record the readers of tier text outside the component: `sbom edit` (`waybill-cli/src/edit/mod.rs`) and `tier_matches` (`waybill-cli/src/cli/scan_cmd.rs`).
- [x] T002 Write `specs/1954-component-value-types/measurements/predictions.md` before any code change:
  - **documents:** none change; every committed document holding the eight rows passes unchanged;
  - **tests that change:**
    - the `nonsense-tier` test (`waybill-cli/src/generate/cyclonedx/metadata.rs`): it becomes a refusal test in `vocab.rs`, or goes;
    - `apply_tier_filter_source_and_binary_keeps_both` (`scan_cmd.rs`), built on `binary` tiers: it moves to real tiers (research R9);
    - the drift tests in `waybill-cli/src/scan_fs/binary/mod.rs`;
    - `every_binary_evidence_kind_survives_cyclonedx_emission` (`builder.rs`);
    - the round-trip tests in `waybill-common/src/resolution.rs`;
    - tests that build components with string values, which change type, not meaning;
    - tests that put synthetic mechanism strings into the annotation map (for example `waybill-fixture-declared` in `deduplicator.rs`). Once passes branch through the typed accessor, such a value reads as `None`. Each such test either keeps to a raw-copy path or moves to a real variant (T012).

  Search for them by every changed name: the seven fields, `BINARY_EVIDENCE_KINDS`, `BINARY_CONFIDENCE_VALUES`, `tier_to_phase`, `tier_to_spdx3_sbomtype_value`, `tier_matches`, `binary_kind_technique`.

## Phase 2: Foundational (blocking every story)

- [x] T003 Write the unit tests first, in a new `waybill-common/src/types/vocab.rs`, with the `#[cfg(test)]` module and the `allow(clippy::unwrap_used)` guard. They cover:
  - each type's every value round-trips through `FromStr`, `as_str`, `Display` and serde;
  - an unknown value is refused with `UnknownValue { vocabulary: T::KEY, value }`, and the serde error message holds both;
  - `ALL` has no duplicate text;
  - `SbomTier::cdx_phase` and `spdx3_sbom_type` give today's mappings for all seven tiers (data model);
  - `EvidenceKind::is_binary` holds exactly the 8 binary kinds.
- [x] T004 Implement `vocab.rs` (data model):
  - the `vocabulary!` macro;
  - `UnknownValue`, implementing `std::error::Error`;
  - `EvidenceKind` (38, research R4; `rpmdb-bdb` dropped, R6), `SbomTier`, `BinaryClass`, `LinkageKind`, `BuildinfoStatus`, `BinaryPacked`, `Confidence`;
  - `SourceMechanism`, with the values C55 lists and every value the code sets that grep finds now. C55's prose also quotes other rows' values, `dataset` (C160) and `not-declared` (C197), which are not mechanisms and are left out (research R5). Batch 4 (T012) corrects the list against the compiler.

  Export the module from `waybill-common/src/types/mod.rs`. T003's tests pass. Commit.

## Phase 3: User Story 1 — an unknown value is refused at the boundary (P1) 🎯 MVP

**Goal:** the seven fields hold types on both component forms, and the source mechanism is typed where it is set and read. Deserialising a component refuses an unknown value and keeps custom keys.

**Independent test:** `cargo nextest run -p waybill-common -E 'test(/vocab/)'`. One refusal case per value, one round trip, and the custom-key case.

- [x] T005 [US1] Write the component-boundary tests (they fail until T013). *(Done in `waybill-common/src/resolution.rs`'s `s1954_boundary_tests`, where a component is built. Components are built from JSON, so the cases compile before and after typing. The refusal table `REFUSED` starts empty, and each batch adds its fields, so the full suite stays green between batches. T013 adds the annotation cases and checks the table holds all seven.)*
  - **refusals:** for each of the seven fields, a serialised `ResolvedComponent` holding an unknown value is refused. The error names the field's key and the value. An eighth case puts an unknown `waybill:source-mechanism` value in `extra_annotations`; a ninth puts a non-string value there.
  - **round trip:** a component with known values in all eight round-trips to identical text.
  - **custom key:** a component whose `extra_annotations` holds `"acme_corp_owner": "Bill"` deserialises, and serialises back unchanged (FR-011).
- [ ] T006 [US1] **Batch 1, the binary group, part 1: the fields.**
  - Type `binary_class`, `linkage_kind`, `binary_packed`, `confidence` and `buildinfo_status` on `ResolvedComponent` (`waybill-common/src/resolution.rs`) and `PackageDbEntry` (`waybill-cli/src/scan_fs/package_db/mod.rs`).
  - Fix every compiler error. The main sites are in:
    - `waybill-cli/src/scan_fs/binary/{entry,scan}.rs`;
    - `waybill-cli/src/scan_fs/package_db/installed_lib/{vendored,resolve,contain}.rs`;
    - `waybill-cli/src/scan_fs/test_scope{,/naming}.rs`;
    - `waybill-cli/src/scan_fs/mod.rs`;
    - `waybill-cli/src/scan_fs/package_db/nix/closure/contents.rs`.
  - Where `binary/scan.rs` holds `binary_class: &'static str`, it becomes `BinaryClass`. The constants `static_lib::CLASS` and `entry::ARCHIVE_CLASS` become variants.
- [ ] T007 [US1] **Batch 1, part 2: the emitters.**
  - In `waybill-cli/src/generate/cyclonedx/builder.rs`, write `.as_str()` and remove the four `debug_assert!`s: confidence, binary class, linkage, packing.
  - In `waybill-cli/src/scan_fs/binary/mod.rs`, remove `BINARY_CONFIDENCE_VALUES` and its drift test, recording each removal's reason in `inventory.md`.
  - Write `.as_str()` in the SPDX emitters too (`waybill-cli/src/generate/spdx/*.rs`).

  Run the targeted subset, plus `binary_role_parity`, `binary_role_disambiguation`, `shipped_binaries_complete` and `gpu_device_code`, if present. Then the full suite. All committed documents unchanged. Commit.
- [ ] T008 [US1] **Batch 2, evidence kind.**
  - Type `evidence_kind` on both forms. Fix every compiler error, including:
    - the Helm, Haskell, Composer and CocoaPods parameters;
    - `library_identity.rs`'s two constants, which become variants;
    - `deduplicator.rs`'s test helper, which takes the type.
  - Replace `BINARY_EVIDENCE_KINDS` with `EvidenceKind::is_binary` at every use.
  - Make `binary_kind_technique` an exhaustive match.
- [ ] T009 [US1] **Batch 2, part 2.**
  - In `builder.rs`, remove the evidence-kind `debug_assert!` and its hand list, and change `every_binary_evidence_kind_survives_cyclonedx_emission` to iterate `EvidenceKind::ALL`.
  - Remove or keep each drift test in `binary/mod.rs` (research R7), recording each decision in `inventory.md`.

  Run the targeted subset, plus every `package_db` reader suite the compiler touched. Then the full suite. Commit.
- [ ] T010 [US1] **Batch 3, tier, part 1.** Type `sbom_tier` on both forms. Fix every compiler error (about 400 lines, mostly tests' `Some("source".to_string())`, which become `Some(SbomTier::Source)`). The `nonsense-tier` test in `metadata.rs` goes; its case is covered by T003's refusal test (record this in `predictions.md`).
- [ ] T011 [US1] **Batch 3, part 2.**
  - In `waybill-cli/src/generate/lifecycle_phases.rs`:
    - `aggregate_phases` and `aggregate_spdx3_sbom_types` use `SbomTier`'s methods;
    - `tier_to_phase` and `tier_to_spdx3_sbomtype_value` stay for `sbom edit` as "parse, then map", the SPDX 3 one keeping its explicit `runtime` arm (research R8). Their tests stay.
  - In `scan_cmd.rs`, `tier_matches` matches on `SbomTier`, and `SourceAndBinary` keeps `Source` alone, as today (R9). Its unit test moves to real tiers, and a line records that the mode keeps no binary component.

  Run the targeted subset, plus `tier_filter_flag`, `lifecycle_phases` and `sbom_edit*`. Then the full suite. Commit.
- [ ] T012 [US1] **Batch 4, source mechanism, part 1.**
  - Add `set_source_mechanism` and `source_mechanism` to `vocab.rs`.
  - Change every production site that sets `waybill:source-mechanism` to the setter. The C/C++ readers, `therock`, `git_submodule`, `installed_lib`, `library_identity`, `cmake_*` and `vcpkg` hold about 121 lines in 41 files.
  - Change every site that branches on its value to the accessor plus a `match`: `cmake_link_attach.rs`, `cmake.rs`, `vcpkg.rs`, `scan_fs/mod.rs`, `pre_join_passes.rs`, `reconciler.rs` and others the search finds.
  - Leave copies, such as the `waybill:also-detected-via` collection in `deduplicator.rs`, as raw strings (research R5).
  - Record every value and its setter in `inventory.md`, and correct `SourceMechanism`'s values to exactly that set.
- [ ] T013 [US1] **Batch 4, part 2.**
  - Add `#[serde(deserialize_with = …)]` to `ResolvedComponent.extra_annotations` (`resolution.rs`). It deserialises the map, then refuses a present `waybill:source-mechanism` value that is not a known string. Every other key passes.
  - T005's tests pass.

  Run the targeted subset, plus every suite whose source names `waybill:source-mechanism` (`cmake_*`, `vcpkg*`, `conan*`, `bazel*`, `therock*`, `git_submodule*`, `installed_lib*`). Then the full suite. Commit.

**Checkpoint:** every component field and the mechanism are typed, and the boundary refuses unknown values.

## Phase 4: User Story 2 — documents do not change (P1)

**Goal:** byte-identical output, checked after every batch (above) and against the corpus.

**Independent test:** the gate and the corpus, with every committed document unchanged.

- [ ] T014 [US2] Mark each prediction in `predictions.md` held or failed, from batches 1–4: documents unchanged after each, and the tests that changed against those predicted. Explain any test changed that was not predicted.

## Phase 5: User Story 3 — the catalog states each vocabulary (P2)

**Goal:** the eight rows each list their type's values, and a test keeps them equal.

**Independent test:** `cargo nextest run -p waybill -E 'test(/s1954_.*catalog/)'`.

- [ ] T015 [US3] Write the test first, in `waybill-cli/src/parity/catalog.rs` beside spec 1723's tests: `s1954_each_vocabulary_equals_its_catalog_row`. For each of the eight types, the row's `**Values:**` list equals `T::ALL`'s texts as a set. A failure names the row and each value found on one side only. Add the helper `catalog_values(row) -> Option<Vec<String>>`, which parses the clause.
- [ ] T016 [US3] Edit `docs/reference/sbom-format-mapping.md`:
  - **C4:** rewrite the value sentence as a `**Values:**` clause listing the 38. The five values the builder rejected go: `deb-status-file`, `rpm-status-file`, `apk-status-file`, `dpkg-info-fallback`, `pacman-desc`. Keep the prose on installed-database versus archive-file kinds.
  - **C5, C12, C13, C15 and C16:** add a clause each.
  - **C10 and C55:** restate their lists as a clause, keeping the history prose.

  T015 passes. Run `mapping_doc_bidirectional` and spec 1723's catalog tests. Commit.

## Phase 6: User Story 4 — branching on a value is checked by the compiler (P3)

**Goal:** no string comparison of these values outside the types' own conversions.

**Independent test:** `inventory.md`'s counts after (SC-001).

- [ ] T017 [US4] Search the matches written in T006–T013 for `_ =>` arms without the comment the rules require, and fix each one. Then search for comparisons that still compile, `.as_str() == "…"` or `matches!(x.as_str(), …)`, on any of the eight. Replace each with a match on the type, unless it is the conversion itself or `sbom edit`'s text path. Record the grep counts after in `inventory.md`. Targeted subset; commit.

## Phase 7: Polish and cross-cutting

- [ ] T018 Run the deserialisation tests in a release build, `cargo test --release -p waybill-common vocab`, and record the result line in `inventory.md` (SC-003).
- [ ] T019 Write `specs/1954-component-value-types/measurements/mutate.py` (spec 1723's, adapted) and `mutations.md`. New logic only (SC-005):
  - the refusal in `FromStr`, one value per type;
  - the `extra_annotations` check: skipped, and also the non-string case;
  - the custom-key pass-through broken, by refusing any unknown key;
  - `is_binary`, by moving one kind across;
  - `binary_kind_technique`, `cdx_phase` and `spdx3_sbom_type`, one arm changed each;
  - `tier_matches`' `SourceAndBinary` arm;
  - the catalog test, in both directions.

  Each survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test.
- [ ] T020 File the `--tier=source-and-binary` issue (research R9). First, scan a synthetic tree holding a binary with `--tier=source-and-binary`. Then a positive control: the same tree with `--tier=all` keeps the binary component.
- [ ] T021 Write the CHANGELOG entry (`Unreleased`, `Changed`) and the `CLAUDE.md` "Recent Changes" entry by hand; `update-agent-context.sh` is not run. Add a short paragraph to `docs/architecture/scanning.md` naming `vocab.rs` and the boundary rule.
- [ ] T022 Run the gate: `scripts/gate.sh` with both `--expect` patterns. Confirm no Cargo file changed against `main`.
- [ ] T023 Push. Dispatch the corpus with `-f branch=1954-component-value-types`, and confirm its `scanned commit:` line names the branch head. Open the PR (`Refs #1835`; not "fixes", since item 2 remains), ending with the attribution line. Put the corpus result in the description. After the land: sync `main`, update memory, and comment on #1835 that item 1 is done and item 2 remains.

## Dependencies

- **Setup (T001–T002)** comes before any code change.
- **Foundational (T003–T004)** blocks every story.
- **US1 (T005–T013):** batches in order, because each changes shared files (`resolution.rs`, `package_db/mod.rs`, `builder.rs`).
- **US2 (T014)** follows US1.
- **US3 (T015–T016)** needs only T004, and can run after it, before or after US1. Its `SourceMechanism` row needs T012's final value list.
- **US4 (T017)** follows US1.
- **Polish:** T018 after T013; T019 after US1, US3 and US4; then T020 and T021, then T022 → T023.

## Parallel opportunities

The tasks share files, and a build must never overlap a running suite, so the batches run in sequence. Two pieces can run beside a running suite:
- T016's catalog edits are documentation, with no build;
- T020's issue scan runs with a copied binary, not `target/debug`.

## Implementation strategy

**MVP:** US1. Components refuse unknown values at the boundary, and code cannot produce one. It is safe to ship alone, because documents are unchanged (US2 is its invariant).

**Then:**
- **US3** makes the vocabularies public, in the catalog;
- **US4** removes the last string comparisons.
