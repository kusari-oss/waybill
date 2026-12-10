# Tasks: Licences for installed trees, and the document root for a TheRock install

**Input**: `specs/1713-installed-tree-licences/` (spec, plan, research R1–R12, data-model, contracts/, quickstart, measurements/)
**Base commit**: `2fce5c36`. Tests are requested by the spec (FR-016, FR-018, SC-001 to SC-007).

**Rules for every task:**
- **Fixtures:** synthetic `waybill-fixture-*` trees only. Licence texts in fixtures are written for the test, not copied from real projects.
- **SDK measurement:** on the local sha256-verified copy (`scratchpad/rocm-local/vol/sdk`); only counts and paths are committed.
- **Predictions first:** write every count and size down before its run, then mark it held or failed and explain each failure.
- **Python:** run as `python3 -I -B`. Never pipe a check through `head`. Restore mutations with `cp` and check with `cmp`. Never hand-model the reader: ask the binary.
- **Code:** exhaustive matches on every new reason enum (Principle IV). No new `unwrap` outside `#[cfg(test)]`. No new Cargo dependency, and the `spdx` crate's `text` feature stays off.
- **Fixture names:** never put `prof` in a fixture file name (`.gitignore`'s `*.prof*`). Before each commit, check `git ls-files --others --ignored --exclude-standard waybill-cli/tests specs/1713-installed-tree-licences` lists nothing new.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`.
- **No commit after the final corpus run.** Tick every task before dispatching it; record its result in the PR description.

## Phase 1: Setup

- [x] T001 Build the base binary at `2fce5c36` as `target/release/waybill-base-1713`, after confirming `git diff --stat 2fce5c36 -- waybill-cli waybill-common` is empty. In `specs/1713-installed-tree-licences/measurements/environment.md`, record the commit, version, toolchain, host and SDK copy.
- [x] T002 Scan the SDK with the base binary in three formats, without `--root-name`. In `specs/1713-installed-tree-licences/measurements/base.md` (append), record:
  - sizes per format;
  - components with a licence (predicted 0);
  - the root and its heuristic;
  - the C40, C55 and C18 values of the 54 candidate packages.

  This confirms `base.md`'s figures from the base binary itself rather than from spec 1712's branch.
- [x] T003 Write `specs/1713-installed-tree-licences/measurements/attribution_predict.py`. It applies research R2's steps 1–4 to the base SDK document and the tree on disk.
  - **Output:** for each licence-bearing `<P>/share/doc/<name>` directory, one line with the attaching PURL or the reason; each file's predicted form (header id, DEP-5 ids, text, or unread reason); and C264's predicted `attached` count and `unattributed` list.
  - **It runs against what waybill emitted.** It reads the base document's components and source paths and does not re-parse CMake. Save its output as `measurements/attribution_predicted.txt`.
  - Also measure `image-postgres16` (the corpus pin's image, extracted with `docker save`). Count the licence-named files under `usr/share/doc/*/` that are reachable but not named by any dpkg `.list`, both as found and after resolving symlinks. Record the result in `measurements/base.md`. A non-zero count *after* resolving changes the corpus prediction (U1).

## Phase 2: Foundational

- [x] T004 Write `waybill-cli/tests/installed_tree_licences.rs`, a three-format scan harness copied from `tests/bsi_sha512_deployable_hash.rs`.
  - It takes extra arguments (`--root-name`, `--conclude-licenses`, `--profile bsi-tr-03183`, `--cyclonedx-version 1.7`).
  - Baselines live in `tests/fixtures/installed_tree_licences/`, with the update switch `WAYBILL_UPDATE_INSTALLED_TREE_LICENCES`.
  - Helpers return, per component and per format: declared licences, concluded licences, CycloneDX licence `text`/`url`, SPDX 2.3 `extractedText` per ref, SPDX 3 `simplelicensing_licenseText` per ref, C263, document C264, and the root (PURL, heuristic).
- [x] T005 Add these trees. Package components come from `lib/cmake/<name>/<name>-config-version.cmake`, as in the quickstart.
  - **`doc_text`:** packages `waybill-fixture-a` and `waybill-fixture-b`, each with `share/doc/<name>/LICENSE` holding different licence text, and `waybill-fixture-a` also with a `NOTICE`.
  - **`doc_ids`:**
    - `waybill-fixture-h`: a `LICENSE` with `SPDX-License-Identifier: MIT`;
    - `waybill-fixture-d`: a DEP-5 `copyright` file (`License: Apache-2.0`);
    - `waybill-fixture-x`: a header that is not a valid expression.
  - **`doc_unmatched`:**
    - `share/doc/waybill-fixture-proj/LICENSE` with no component of that name;
    - `share/doc/NOTICES.txt`;
    - two components named `waybill-fixture-dup` with different PURLs, and `share/doc/waybill-fixture-dup/LICENSE`;
    - a non-UTF-8 licence file;
    - a licence file over 128 KiB.
  - **`doc_prefix`:**
    - `lib/sysdeps/lib/pkgconfig/waybill-fixture-z.pc` (a pkg-config record, as the SDK's `mpfr`) with `lib/sysdeps/share/doc/waybill-fixture-z/COPYING`;
    - a second `waybill-fixture-z`, a Python package outside the prefix, with no licence file;
    - (found while building it: the shared walker skips directories named `vendor`, so `lib/vendor/` was never read);
    - one directory whose name differs from its package only in case.
  - **`doc_already`:** a Python dist-info package carrying a `License-Expression`, plus `share/doc/<its name>/LICENSE` (FR-008).
  - **`doc_dpkg`:** a minimal dpkg status with one package and `usr/share/doc/<pkg>/copyright` listed in its `.list` (FR-010).
  - **`brew_forms`:** `opt/homebrew/Cellar/<f>/<v>/` kegs with `INSTALL_RECEIPT.json` and `.brew/<f>.rb`, one per form in `contracts/homebrew-licence.md`:
    - a string; `any_of` on one line; `all_of` on one line;
    - multi-line nested `all_of` with comments;
    - `=> { with: }`;
    - `:public_domain`; no `license` line;
    - a `license` inside `on_macos do … end`;
    - a listed id absent from CycloneDX 1.6's licence list (`HPND-export2-US`), recorded as #1928 exposure: the 1.7 document validates, and the 1.6 result is recorded, not asserted valid;
    - a keg without `.brew`.
  - **`therock_root`:** `share/therock/therock_manifest.json` at the scan root (commit, `rocm_package_version` `9.9.0a20260101`, one submodule). Also a variant `therock_nested` with the same manifest under `opt/sdk/`.
  - **`no_inputs`:** a `Cargo.lock`-only project (FR-016 control).

  Scan every tree without extra flags. Additionally: `therock_root` with `--root-name waybill-fixture-root`; `doc_text` with `--conclude-licenses`, and with `--profile bsi-tr-03183`.
- [x] T006 Save every tree's baselines **before any production change**, at the base commit with only the test file added. Then write `specs/1713-installed-tree-licences/measurements/predictions.md`:
  - **Per tree and format:** the predicted change from base (licences, texts, C263, C264, root).
  - **Repository-wide:** 0 corpus goldens and 0 committed baselines change (research R11).
  - **SDK:** from T003's output.
  - **Homebrew host:** per-form counts equal to `homebrew_census.txt`, and 0 `unsupported-form`.

## Phase 3: User Story 1, licence files attached to their package (P1) 🎯 MVP

**Goal**: FR-001 to FR-010.
**Independent Test**: the `doc_*` trees' licences, texts, C263 and C264 in all three formats, and `no_inputs` byte-identical to its base.

- [x] T007 [P] [US1] Create `waybill-cli/src/scan_fs/package_db/licence_files/text.rs`:
  - move `extract_spdx_header` and `LICENSE_READ_LIMIT` there from `golang/legacy.rs`, leaving that caller unchanged and still passing its tests;
  - add `licence_ref(bytes) -> String` (`LicenseRef-` + 16 base32 chars of SHA-256), `MAX_LICENCE_TEXT_BYTES` (128 KiB) and `FileLicence` (data-model);
  - add `fn classify(bytes) -> FileLicence`, which reads the header first, then DEP-5, then text, and gives `Unread(NotUtf8)` for non-UTF-8 input.
  - Unit tests for each branch, and for `LicenseRef` determinism and grammar.
- [x] T008 [P] [US1] In `waybill-cli/src/scan_fs/package_db/copyright.rs`, add `pub(crate) fn dep5_licenses(text: &str) -> Option<Vec<SpdxExpression>>`. It returns `None` when the text is not DEP-5, and otherwise the same normalised values `extract_licenses` gives for DEP-5 input. Add a unit test that it agrees with `read_copyright` on the existing DEP-5 tests, and returns `None` on the free-form ones.
- [x] T009 [US1] Create the cataloger in `waybill-cli/src/scan_fs/package_db/licence_files/mod.rs`:
  - `ReaderId::LICENCE_FILES` (wire id `licence_files`); patterns `**/share/doc/*/*` and `**/share/doc/*`; `reads_claims()`;
  - tags from spec 1703's vocabulary (`catalog/tags.rs`), with no ecosystem tag because it emits no entries and its `covers()` is empty; spec 1703's tag-consistency test must pass;
  - `finalize`: keep licence-named files, drop paths in `ctx.os_claims`, read up to the cap, and return the internal fact `FILES` with no entries.
  - Register it in `waybill-cli/src/scan_fs/catalog/builtin.rs` after the claiming catalogers (`inputs::admit` must accept it).
  - Add it to `catalogers list` output tests if they enumerate.
- [x] T010 [US1] Create `waybill-cli/src/scan_fs/package_db/licence_files/attach.rs`:
  - `attach(entries: &mut [PackageDbEntry], files, root) -> Coverage`, per research R2 steps 1–4 and R3;
  - for each attached entry: append the licences, set the internal `waybill:licence-texts`, and set C263 `waybill:licence-files`;
  - `Coverage::wire() -> Option<String>` renders C264 with sorted keys, and is absent when empty.
  - Unit tests: exactly one PURL; none; several; case-only match; the `<P>` condition; an existing licence kept; ordering by path.
- [x] T011 [US1] In `waybill-cli/src/scan_fs/mod.rs`, take `FILES` from the read result, call `licence_files::attach` after `binary::owned::attach` and before `db_entries.extend(archive_entries)`, and carry the coverage string through `ScanResult` into `ScanArtifacts.licence_coverage: Option<&str>`, as C252 is carried. Add `licence_coverage: None` to every `ScanArtifacts` literal. Add `waybill:licence-texts` to `root_selector::is_internal_emission_key`.
- [x] T012 [US1] Emitters, text and URL:
  - **CycloneDX** (`waybill-cli/src/generate/cyclonedx/licenses.rs` and its caller): for a component carrying `waybill:licence-texts`, a `LicenseRef-<id>` entry gets `text {content, contentType: "text/plain"}`. Every licence entry whose expression came from a licence file gets `url` = `generate::bsi::iri_path(path)` (C263's paths, matched by expression). An `expression` choice gets no `url`.
  - **SPDX 2.3** (`waybill-cli/src/generate/spdx/document.rs`, milestone 153's sweep): use the carried text for a ref when any component carries one, and the placeholder otherwise.
  - **SPDX 3** (`waybill-cli/src/generate/spdx/v3_licenses.rs`, milestone 154's sweep): the same.
  - Unit tests for each sweep with and without carried text.
- [x] T013 [US1] Rows:
  - **C263:** SPDX 2.3 and SPDX 3 component annotation (`spdx/annotations.rs`, `spdx/v3_annotations.rs`), with no CycloneDX property.
  - **C264:** CycloneDX `metadata.properties`, SPDX 2.3 and SPDX 3 document annotations (`cyclonedx/metadata.rs`, `spdx/annotations.rs`, `spdx/v3_annotations.rs`), beside C252.
  - **Extractors** in `waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs`, `SymmetricEqual`, with the table kept sorted:
    - C263 in CycloneDX: the sorted, percent-decoded set of licence `url`s on the component;
    - C264: the property or annotation.
  - **Mapping rows** in `docs/reference/sbom-format-mapping.md` for C263 (with the parity-bridge justification) and C264.
- [x] T014 [US1] Assertions in `waybill-cli/tests/installed_tree_licences.rs` for every US1 acceptance scenario and edge case:
  - identical text gives one ref;
  - several files per package;
  - no licence attached to more than one PURL;
  - `--conclude-licenses` copies the added licences to concluded, with `operator-asserted`;
  - `--profile bsi-tr-03183` does not conclude (clarification 2);
  - CycloneDX 1.6 and 1.7 schema-valid (vendored validator, plus T024's official-schema check);
  - `spdx3-validate` passes.

  Then regenerate this spec's baselines and compare them with `predictions.md`.

## Phase 4: User Story 2, Homebrew formula licences (P1)

**Goal**: FR-011, FR-012.
**Independent Test**: the `brew_forms` tree's declared licences and C264 `homebrew`.

- [x] T015 [P] [US2] In `waybill-cli/src/scan_fs/package_db/brew.rs`, add `formula_licence(text) -> Result<SpdxExpression, UnreadFormula>`: a tokenizer over strings, `any_of:`, `all_of:`, `with:`, `[ ] { } , =>` and `#` comments, with the grammar in `contracts/homebrew-licence.md`, then `try_canonical`. `UnreadFormula::{UnsupportedForm, InvalidExpression}`. A `license` inside a `do … end` block is `UnsupportedForm` (`do`/`end` depth).
  - Unit tests: every contract row, unbalanced brackets, interpolation, a method call.
  - Probe the reader on this host's 169 declarations through a `#[ignore]`d test (reads `/opt/homebrew/Cellar` when present). Record per-form results in `measurements/homebrew_host.txt`; predicted 0 unsupported.
- [x] T016 [US2] In `read_formulae` in `brew.rs`, read `<version_dir>/.brew/<formula>.rb` when present and set the entry's `licenses`. Return Homebrew counts (`read`, `absent`, `unread`) to the coverage record: add the `homebrew` part to `licence_files::Coverage`, merged in `scan_fs/mod.rs`. Replace the "FR-011 deferred" test with assertions for the new licence.
- [x] T017 [US2] Assertions in `tests/installed_tree_licences.rs` for US2's scenarios 1–5. A keg without `.brew` must equal its base entry byte for byte. Regenerate and compare with `predictions.md`.

## Phase 5: User Story 3, the TheRock release root (P2)

**Goal**: FR-013, FR-014.
**Independent Test**: `therock_root` (root `pkg:generic/rocm@9.9.0a20260101`, `therock-release`), `therock_nested` (unchanged from base), and `therock_root --root-name` (operator root; `rocm` demoted).

- [x] T018 [US3] In `waybill-cli/src/scan_fs/package_db/therock/mod.rs::read_manifest`, when the manifest's root-relative path is exactly `share/therock/therock_manifest.json` and `rocm_package_version` is present, emit `pkg:generic/rocm@<rocm_package_version>` as in data-model "TheRock release root":
  - C55, C40 `main-module`, the internal `waybill:therock-release-root`, `SOURCE_VCS_KEY`, and a dependency on TheRock's PURL.
  - Add `waybill:therock-release-root` to `is_internal_emission_key`.
- [x] T019 [US3] In `waybill-cli/src/generate/root_selector.rs`:
  - add `RootSelectionHeuristic::TheRockRelease` (`"therock-release"`, 0.95) to `name()` and `confidence()`, as exhaustive matches;
  - add a rung after `NixEvaluatedPackage`: exactly one component with `waybill:therock-release-root` → `MainModule(picked)`, with the other main modules as `losers`;
  - unit tests: one tag, two tags (falls through), none;
  - update the heuristic list in `docs/reference/sbom-format-mapping.md`'s root-selection row.
- [x] T020 [US3] Assertions in `tests/installed_tree_licences.rs` for US3's scenarios 1–4, in all three formats:
  - the `vcs` reference (CycloneDX `externalReferences`, SPDX 2.3 `externalRefs` `vcs`, SPDX 3 `software_sourceInfo`);
  - the dependency on TheRock;
  - `--root-name` demotion.

  Confirm spec 1705's `tests/rocm_versions_graph.rs` and `tests/llvm_runtime_ownership.rs` baselines are unchanged (manifest below the scan root).

- [x] T020b [US3] (added at T023, FR-019) In `waybill-cli/src/resolve/scope_propagation.rs`, `shipped_packages`: a package a runtime file component depends on is immune to transitive scope propagation. Unit test `s1713_a_package_with_a_shipped_file_is_not_development` (the defect reproduced without the file edge, fixed with it, and a test program's file protecting nothing). SDK: `amd_smi` and five pre-existing mislabels become `required`.

## Phase 6: User Story 4, the BSI licence mapping (P3)

**Goal**: FR-015.

- [x] T021 [P] [US4] In `docs/reference/sbom-format-mapping.md`'s "BSI TR-03183-2 profile" section, add a "Licences" subsection covering research R10:
  - distribution → concluded (§8.2 Table 3, required), original → declared (Table 5), effective → not emitted, citing §3.2.8 and §8.1.13;
  - this feature's licences are declared;
  - `--conclude-licenses` is the operator's way to distribution licences;
  - the profile does not conclude.

  In `docs/cisa-2026-coverage.md`, give the licence row the SDK share from T023.

## Phase 7: Polish & cross-cutting

- [ ] T022 Corpus regeneration, early (goldens under `waybill-cli/tests/fixtures/public_corpus/`). Commit, push, then run `gh workflow run public-corpus.yml -f branch=1713-installed-tree-licences -f regen_goldens=true`.
  - Predict 0 changed goldens (R11).
  - Check the `scanned commit:` line.
  - Download `corpus-goldens-regen` and compare every file (`cmp`).
  - Any change is a failed prediction: explain it before continuing.
- [x] T023 SDK after-run, without `--root-name`, against `measurements/attribution_predicted.txt`, recorded in `measurements/sdk-after.md`:
  - each directory's attachment or reason;
  - each licence's form;
  - C264;
  - the root and its `vcs` reference and TheRock dependency;
  - sizes per format, against T002;
  - every carried text byte-equal to its file, checked by reading each `url`'s file;
  - no other component changed: with the added licences, C263, C264 and the root change removed, the documents equal the base.
- [x] T024 Schema validation of T023's documents and of this spec's fixture documents. CycloneDX against the official 1.6 **and** 1.7 schemas, each with its real `spdx.schema.json` (as in spec 1712), with a positive control. The vendored 1.6 schema differs from upstream, so it is not used here. `spdx3-validate` on the SPDX 3 document, with a positive control. SPDX 2.3 against the vendored schema.
- [x] T025 Timing: base against branch on the SDK, 3 alternating runs; record min, median and max of wall, user and sys in `sdk-after.md`.
- [x] T026 Mutations, in `measurements/mutate.py`, each killed by a named test, results in `measurements/mutations.md`:
  - (a) fuzzy name matching (strip `-`/`_`);
  - (b) the `<P>` condition removed;
  - (c) several PURLs → pick the first;
  - (d) an existing licence overwritten;
  - (e) the OS-claim filter removed;
  - (f) DEP-5 replaced by the free-form heuristics;
  - (g) an invalid header accepted as an id;
  - (h) the placeholder kept in SPDX 2.3;
  - (i) the same in SPDX 3;
  - (j) a concluded licence set;
  - (k) Homebrew `any_of` → `AND`;
  - (l) an unsupported form accepted as text;
  - (m) the root rung accepting a nested manifest;
  - (n) C264 written when empty;
  - (o) the claim check without symlink resolution;
  - (p) a `license` inside a `do` block read as the formula's licence.
  - (q) (added with FR-019) shipped packages not exempt from transitive scope propagation.
- [x] T027 [P] `CHANGELOG.md` `[Unreleased]` and a hand-written `CLAUDE.md` Recent Changes entry.
- [ ] T028 Gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Read the positive lines. Check `git diff --stat 2fce5c36 -- Cargo.lock '*Cargo.toml'` is empty, and that no new file is git-ignored.
- [ ] T029 Push and open the PR, with its body built from `specs/1713-installed-tree-licences/measurements/` and ending with the attribution line. Enumerate every CI job's conclusion.
- [ ] T030 Final corpus run at the PR head, predicting 0 changed goldens. Check `scanned commit:` equals the head, and record the result in the PR description with `gh pr edit --body-file`, with no commit. *(Ticked in the last commit before the dispatch.)*

## Dependencies

- **Phase 1** (T001–T003) blocks the predictions (T006).
- **Phase 2** (T004–T006) blocks every story: baselines must be saved before production code changes.
- **US1** (T007–T014): T007, T008 → T009 → T010 → T011 → T012, T013 → T014.
- **US2** (T015–T017) needs T010's `Coverage` for the `homebrew` part (T016). T015 can start in parallel with US1.
- **US3** (T018–T020) is independent of US1 and US2.
- **US4** (T021) needs T023's SDK share.
- **Polish:** T022 after US1–US3; T023–T026 after T022; T027–T030 last; T030 is the final step.

## Parallel opportunities

- T007, T008 and T015: different files, no shared state.
- T018–T019 (US3) alongside US1's emitter work (T012–T013): different files.
- T021 and T027: documentation.
- T022's corpus run proceeds in the background during T023–T026.

## Implementation strategy

1. **MVP = US1** (T001–T014): ROCm's 35 packages get their licences. That is the largest consumer-visible gap.
2. **US2** next: smallest risk, real SPDX ids.
3. **US3:** a visible root fix.
4. **US4:** documentation.

One PR, as with every spec; the corpus run covers all stories at once.
