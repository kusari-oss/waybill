# Tasks: A repository scan's document says what the repository is, under what licence, and who owns each file

**Input**: `specs/1977-repository-document/` (plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md)

**Tests**: yes. Each story's acceptance scenarios become integration tests in `waybill-cli/tests/repository_document.rs` (spec: "Independent Test" per story), written before the code they test, plus unit tests beside each rule.

**Iteration**: a build-time subset per step (`cargo nextest run -p waybill --lib --bins --test repository_document …`); the gate (`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`) is the only full suite. Never build while a suite runs. Revert any mutation with `cp`, never `git checkout`.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Copy the base binary (main `54bee123b`, already built at `<scratch>/waybill-main-54bee123b`) to `<scratch>/m1977/waybill-base` and record its commit; it is the "before" side of every comparison below.
- [X] T002 Predict the committed documents this feature changes, before any code, into `specs/1977-repository-document/measurements/predict.md`. For each suite that builds a git repository at a scan root (`common::git_fixture` users and the files calling `git init`: `requirements_owner`, `document_facts`, `read_only_scan`, `cataloger_inputs`, `spdx3_conformance`, `cmake_unresolved_github_fetch`, `file_owners`, `declared_requirements`, `git_submodule_reader`, `identifiers_*`, and the rest from `grep -l 'git_fixture\|"init"' waybill-cli/tests/*.rs`), list each baseline-comparing scan and record two facts with the base binary. Is the scan root the repository's top, with a placeholder subject (`pkg:generic/<dir>@0.0.0` in `metadata.component`)? Does a checked-out submodule there hold a binary, archive or file-tier component? Corpus goldens are predicted unchanged (research R9).
- [X] T003 [P] Write `specs/1977-repository-document/measurements/check.py` (from spec 1976's `check.py`). Compare a regenerated document with its base version (`git show <base>:<path>`), masking only:
  - the subject's identity, licence and download location in all three formats (CycloneDX `metadata.component` `name`/`version`/`purl`/`licenses`; the SPDX 2.3 `documentDescribes` package's `name`/`versionInfo`/purl ref/`downloadLocation`/`licenseDeclared`, plus `hasExtractedLicensingInfos`; the SPDX 3 root element and its licence relationships and elements);
  - the C339 and C69 rows;
  - `parent_purl` containment: CycloneDX nesting, compared as a flattened set of `(bom-ref, parent)` pairs, and SPDX `CONTAINS`/`contains` edges.

  `--controls` damages a copy three ways (a non-subject component's name, a removed component, a changed component licence), and each must be reported.

## Phase 2: Foundational (blocks every story)

- [X] T004 Move spec 1530's hardened git runner out of `waybill-cli/src/scan_fs/package_db/git_submodule/gitlinks.rs` into a new shared `waybill-cli/src/scan_fs/repository/git.rs`, declared in `waybill-cli/src/scan_fs/mod.rs`. Keep the base arguments, environment, budget and error mapping (`GitError`). Changes:
  - **Refused at the call site** (contracts/clean-check.md): add `diff-index`, `diff-files`, `update-index`, `stash` and `reset` to the list; refuse `hash-object` without `--no-filters` or with `-w`, and `check-ignore` without `--no-index`.
  - **Stdin:** `run_git_with_input(repo, args, input: &[u8], budget)` writes the input to a file under spec 1975's per-scan scratch directory (`golang::scratch::scratch_subdir("git-")`), passes it as stdin, and removes it after. This needs a stdin-capable `run_bounded_program` variant in `waybill-cli/src/scan_fs/package_db/nix/eval/invoke.rs` (`Stdio::from(File)`).
  - **Callers:** `gitlinks.rs` keeps its functions and calls the shared runner.
  - **Unit tests:** each refusal, plus a control that an allowed call runs.
- [X] T005 [P] Fix commit dates in `waybill-cli/tests/common/git_fixture.rs` (`GIT_AUTHOR_DATE`/`GIT_COMMITTER_DATE` = `2026-01-01T00:00:00Z`, as `cataloger_inputs.rs` already does), so a repository's commit, and from US1 on its subject, is the same on every run.

**Checkpoint**: `cargo nextest run -p waybill --lib -E 'test(git)'` and `--test git_submodule_reader` pass; no document changes.

## Phase 3: User Story 1 — the document names the repository and its commit (P1) 🎯 MVP

**Goal**: a clean checkout's placeholder subject becomes the repository at its HEAD commit; a dirty one stays `0.0.0` with C339 saying how it differs.

**Independent test**: synthetic git repositories (two sibling crates, a remote) scanned clean, modified and with an untracked file; subject and C339 compared in all three formats.

### Tests for User Story 1 (write first; they fail before T010–T016)

- [X] T006 [US1] Create `waybill-cli/tests/repository_document.rs` with helpers. `repo(files, remote)` builds a `GitFixture` repository with two crates and a `LICENSE`-free root, sets `remote.origin.url`, and commits. `scan(root, extra_args)` writes three formats into a directory outside the repository and returns the parsed documents. `subject(docs)` returns the identity per format. US1 cases:
  - (a) a GitHub remote, clean: `pkg:github/waybill-fixture-org/waybill-fixture-repo@<HEAD>` in all three formats, C339 `{"commit", "state": "clean"}`, SPDX 2.3 `downloadLocation` `git+https://github.com/waybill-fixture-org/waybill-fixture-repo.git@<HEAD>`, C69 `repository-checkout`;
  - (b) a non-forge remote (`https://git.example.com/waybill-fixture-repo.git`): `pkg:generic/waybill-fixture-repo@<HEAD>?vcs_url=…`;
  - (c) no remote: `pkg:generic/<dir>@<HEAD>`;
  - (d) a modified tracked file: `@0.0.0`, C339 `{"commit", "state": "modified", "differences": {"modified": 1}}`;
  - (e) an untracked file: `"untracked": 1`;
  - (f) an ignored file only: clean;
  - (g) `--repo https://github.com/waybill-fixture-org/other --git-ref v1.2.3` on a modified tree: `pkg:github/waybill-fixture-org/other@v1.2.3`, C339 `{"state": "operator"}`;
  - (h) a scan root below the top: unchanged from the base and no C339;
  - (i) a repository with one crate: the crate is the subject, no C339;
  - (j) `--root-name x`: unchanged, no C339; (k) a repository with no commits: the placeholder, C339 `{"state": "unverified", "reason": "no-commit"}`; (l) `--repo` and `--git-ref` on a plain directory with no `.git`: the operator's identity, C339 `{"state": "operator"}`.

  Each case also checks the tree is unchanged after the scan (spec 1975's debug check runs; assert the scan's exit status is 0).
- [X] T007 [P] [US1] Unit tests in the new `waybill-cli/src/scan_fs/repository/clean.rs` for the verdict over synthetic repositories (the 11 cases of `measurements/clean_check_controls.sh`), each asserting the `Difference` kind. Also assert a repository whose config sets a `filter.<x>.clean` program yields a verdict without running it: the program writes a marker file, and the marker must not exist after.

### Implementation for User Story 1

- [X] T008 [US1] Implement `waybill-cli/src/scan_fs/repository/mod.rs` and `clean.rs` (contracts/clean-check.md):
  - **Types:** `CheckoutState` (`Clean`, `Modified`, `NotVerified`), `Difference`, `NotVerified` (data-model.md).
  - **`read_checkout(root) -> Option<CheckoutRead { commit, state, remote }>`:** `None` when the root is not its repository's top.
  - **The check:** `ls-tree` → `hash-object --no-filters --stdin-paths` → symlinks by `cat-file blob` → untracked candidates by directory-pruned walk and `check-ignore --no-index --stdin -z` → recursion into checked-out gitlinks.
  - **Remote:** chosen as `binding::identifiers::auto_detect::discover_repo_url` chooses (expose it `pub(crate)`).
  - **Log:** one INFO line, `source checkout`: state, files hashed, milliseconds.
- [X] T009 [US1] Add to `waybill-cli/src/generate/root_selector.rs`:
  - **Types:** `RepositorySubject` (data-model.md), `ResolvedRootSubject::Repository(Box<RepositorySubject>)`, and `RootSelectionHeuristic::RepositoryCheckout` (`repository-checkout`, 0.90).
  - **`select_root(.., repository: Option<&RepositorySubject>)`:** returns `Repository` exactly where it returned `SyntheticPlaceholder` with `target_kind == Path`. That covers `infer_root`'s two placeholder exits and the uncontained-loss withdrawal.
  - **`ResolvedRootSubject::synthesized_purl()`:** builds the placeholder or repository purl, for every emitter.
  - **Unit tests:** each placeholder exit, plus the controls that a main module, an override, an image and a Maven coordinate are unaffected.
- [X] T010 [US1] Update every `select_root` caller to pass the repository from the document facts, `facts.get(&REPOSITORY_SUBJECT_DOC).and_then(|r| r.subject.as_ref())` (`None` where facts are not in hand), and handle `Repository` in every match (the compiler lists them):
  - `waybill-cli/src/cli/command_passes.rs`;
  - `waybill-cli/src/cli/scan_cmd.rs` (two calls);
  - `waybill-cli/src/generate/openvex/mod.rs`;
  - `waybill-cli/src/generate/spdx/annotations.rs`, `v3_document.rs` (two calls), `v3_annotations.rs` and `document.rs`;
  - `waybill-cli/src/generate/cyclonedx/metadata.rs`;
  - `waybill-cli/src/generate/graph_completeness/document.rs`;
  - `graph_completeness/{mod.rs,bfs.rs}`, where a repository subject is treated as the placeholder is (graph tops attached).
- [X] T011 [US1] Render the repository subject:
  - **CycloneDX** (`generate/cyclonedx/metadata.rs`): `metadata.component` `name`/`version`/`purl` from the subject.
  - **SPDX 2.3** (`generate/spdx/document.rs`): the root package's `name`, `versionInfo`, purl ref and `downloadLocation` (the subject's, else `NOASSERTION`).
  - **SPDX 3** (`generate/spdx/v3_document.rs`): the root element's name, version, purl and `software_downloadLocation`.
- [X] T012 [US1] Add `REPOSITORY_SUBJECT_DOC` (a `DocumentFact<RepositoryRecord>`, `ParentOnly`, rows C339 per contracts/repository-subject.md) in `waybill-cli/src/scan_fs/repository/mod.rs`, listed in `catalog/facts.rs::DECLARED_DOCUMENT_FACTS`. Emit its rows in `generate/cyclonedx/metadata.rs`, `generate/spdx/annotations.rs` and `generate/spdx/v3_annotations.rs`, beside C338's. `generate/split.rs` removes it from each split document's facts.
- [X] T013 [US1] Add `pass:repository-subject` to `COMMAND_PASSES` in `waybill-cli/src/cli/command_passes.rs`, after the exclude-scope filter and before `pass:orphan-reasons`. It reads components, the root, `target_name`, `scan_target_kind`, `RootConfig` and a new `Resource::RepositoryFlags` (`--repo`, `--git-ref`, moved into `CommandState` by `scan_cmd::execute`), and writes `DocumentFacts`. It follows contracts/repository-subject.md's table, and the identity comes from `git_submodule::identity::identity` (made `pub(crate)` from the scan's side). It has no `switches` (no network), and passes `Runner::Blocking`. Update spec 1717/1719's pinned pass-order lists.
- [X] T014 [US1] Add catalog row C339 `waybill:source-checkout` (document scope) to `docs/reference/sbom-format-mapping.md`, its three extractors in `waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs` (`SymmetricEqual`, `Scope::Document`), and the value `repository-checkout` to C69's row.
- [X] T015 [US1] Run T006 and T007 until they pass (subset), then the subset for root selection, split and graph completeness: `cargo nextest run -p waybill --lib --test repository_document --test root_selection* --test split* --test graph_completeness*`.

**Checkpoint**: US1 works alone. A clean checkout has a named, commit-anchored subject.

## Phase 4: User Story 2 — the document states the repository's licence (P1)

**Goal**: a single root licence file is the repository subject's declared licence, identified by exact body.

**Independent test**: the US1 repository with each root licence shape.

### Tests for User Story 2 (write first)

- [X] T016 [US2] Add US2 cases to `waybill-cli/tests/repository_document.rs`:
  - (a) `LICENSE` = waybill's own `LICENSE` (`include_str!("../../LICENSE")`, measured exact Apache-2.0): declared `Apache-2.0` in all three formats, C263 `["LICENSE"]`, C339 `licence-files` `[{"licence": "Apache-2.0", "path": "LICENSE"}]`;
  - (b) an `SPDX-License-Identifier: MIT` header: `MIT`;
  - (c) the MIT text with a `Copyright (c) 2026 waybill-fixture` line and a `MIT License` title: `MIT`;
  - (d) the Apache text with one word changed: a `LicenseRef-…` with its text (SPDX 2.3 `hasExtractedLicensingInfos`, SPDX 3 `CustomLicense`, CycloneDX `license.text`);
  - (e) `LICENSE-MIT` plus `LICENSE-APACHE`: no declared licence, no C263, C339 lists both with their ids;
  - (f) crates with no `license`: still none;
  - (g) a single-crate repository with `license = "ISC"` and an Apache root `LICENSE`: the crate subject keeps `ISC`;
  - (h) a modified tree: the placeholder subject, no licence, C339 still lists the file.
- [X] T017 [P] [US2] Unit tests in the new `waybill-cli/src/scan_fs/package_db/licence_files/known.rs`:
  - each row's hash recomputed from a known body for Apache-2.0 (waybill's `LICENSE`);
  - MIT and BSD-3 from texts written in the test;
  - controls: a changed word, extra text after the body, a non-notice line before it, a BSD-3 text naming its holder (not identified), and BSD-2 versus BSD-3 distinguished.

### Implementation for User Story 2

- [X] T018 [US2] Implement `waybill-cli/src/scan_fs/package_db/licence_files/known.rs` (contracts/licence-identification.md: normalisation, phrases, the six hashes from `measurements/licence_bodies.txt`, preamble and suffix rules). Call it from `text::classify` as step 4.
- [X] T019 [US2] Teach the `licence_files` cataloger (`waybill-cli/src/scan_fs/package_db/licence_files/mod.rs`) root files: names `LICENSE*`/`LICENCE*`/`COPYING*` (ASCII case-insensitive) directly under the scan root, not OS-claimed, classified. It returns them as an internal fact, `ROOT_FILES` (`FactDecl`, `to_json: None`). `read_all` (`waybill-cli/src/scan_fs/package_db/mod.rs`) inserts `ROOT_LICENCES_DOC` (`DocumentFact`, no rows, `ParentOnly`). C264 is unchanged.
- [X] T020 [US2] In `pass:repository-subject`, read `ROOT_LICENCES_DOC`. With exactly one file and a repository subject, set the subject's `licences`, `licence_file` and `licence_text`. Fill C339's `licence-files` whenever root licence files exist and the rule was consulted.
- [X] T021 [US2] Render the subject's licence:
  - **CycloneDX:** `metadata.component.licenses`, declared, with `license.url` = the file and `text` for a `LicenseRef`.
  - **SPDX 2.3:** the root package's `licenseDeclared`, with the `LicenseRef` text joining `hasExtractedLicensingInfos` through `licence_files::texts`.
  - **SPDX 3:** `hasDeclaredLicense` and a `CustomLicense` for a `LicenseRef`.
  - **C263:** an annotation on the SPDX subject package.

  Files: `generate/cyclonedx/metadata.rs`, `generate/spdx/document.rs`, `generate/spdx/v3_document.rs`, `generate/spdx/v3_licenses.rs`.
- [X] T022 [US2] Run T016 and T017 to green (subset), plus `--test installed_tree_licences --test licence*`.

**Checkpoint**: US1 + US2. caliptra-sw's subject would carry `Apache-2.0`.

## Phase 5: User Story 3 — files inside a pinned submodule belong to it (P2)

**Goal**: binaries, archives and file-tier components that a submodule's pinned tree lists are contained in that submodule.

**Independent test**: a repository with two submodules, each tracking an ELF file and a script (one identical in both), plus an untracked file in one.

### Tests for User Story 3 (write first)

- [X] T023 [US3] Add US3 cases to `waybill-cli/tests/repository_document.rs`. Build each submodule repository with `GitFixture` (an ELF file copied from an existing ELF fixture, `waybill-cli/tests/fixtures/` by `find -name '*.so'` or the one `shipped_binaries_complete.rs` uses, plus an executable `run.sh`), and add both with `git submodule add` over `file://`. Cases:
  - (a) each binary is nested under its submodule in CycloneDX and `CONTAINS`/`contains` in SPDX, with no `waybill:orphan-reason`;
  - (b) the file identical in both submodules gives one copy under each;
  - (c) the script (file tier) is contained;
  - (d) an untracked ELF file inside a submodule is not contained and keeps `unowned-binary`;
  - (e) a submodule not checked out: nothing changes; (f) a submodule nested inside another, each tracking a binary: each binary is contained in its innermost submodule only.

### Implementation for User Story 3

- [X] T024 [US3] In `waybill-cli/src/scan_fs/package_db/git_submodule/mod.rs`, for each emitted gitlink whose directory is a checkout's top, run `ls-tree -r -z --name-only --full-tree <pin>` (through `gitlinks.rs`). Collect root-relative paths into `TrackedSubmodule`s. Return them as an internal fact, `TRACKED` (`FactDecl`, `to_json: None`), which `read_all` inserts as `TRACKED_DOC` (`ParentOnly`, no rows). C222 is unchanged.
- [X] T025 [US3] Add `pass:submodule-files` to `COMMAND_PASSES` (`waybill-cli/src/cli/command_passes.rs`), after `pass:resolved-phase` and before `pass:ci-scope` (contracts/submodule-files.md: candidates, innermost submodule, copies per further submodule, INFO line). Update the pinned pass-order lists.
- [X] T026 [US3] Check that file-tier components nest under `parent_purl` in `generate/cyclonedx/builder.rs`, and get `CONTAINS`/`contains` in `generate/spdx/relationships.rs` and `generate/spdx/v3_document.rs`; fix where they do not (T023 (c) is the test). Check that `graph_completeness::add_containment_edges` makes them reachable.
- [X] T027 [US3] Run T023 to green (subset), plus `--test git_submodule_reader --test listed_binary_ownership --test file_owners`.

## Phase 6: User Story 4 — a spreadsheet is not an archive the scan failed to open (P2)

**Goal**: Office Open XML and OpenDocument files give no component and no C252.

**Independent test**: an otherwise complete tree plus documents, with NuGet and EPUB controls.

### Tests for User Story 4 (write first)

- [X] T028 [US4] Add US4 cases to `waybill-cli/tests/repository_document.rs`. The test writes each file with the `zip` crate:
  - `.xlsx` with `[Content_Types].xml` last and `xl/workbook.xml` (mirroring caliptra's layout, main part past the first KiB);
  - `.docx` and `.pptx`;
  - `.odt` (`mimetype` first, stored);
  - controls: `.nupkg` (`[Content_Types].xml`, `_rels/`, `x.nuspec`, `lib/`) and `.epub` (`mimetype` `application/epub+zip`).

  Assert no component and no C252 entry for the documents. Assert the controls are archive components with C252 `not-supported-format`. Assert a crate tree with only an `.xlsx` added has the same graph completeness and compositions as without it.
- [X] T029 [P] [US4] Unit tests in the new `waybill-cli/src/scan_fs/archive/documents.rs` for each rule and control, and for a `.zip` the crate cannot open (stays an archive).

### Implementation for User Story 4

- [X] T030 [US4] Implement `waybill-cli/src/scan_fs/archive/documents.rs` (`is_document(path)`, contracts/office-documents.md), declared in `scan_fs/archive/mod.rs`, and call it from `archive::detect::classify` for `ArchiveKind::Zip`.
- [X] T031 [US4] Run T028 and T029 to green (subset), plus `--test nested_archives* --test file_tier*`.

## Phase 7: User Story 5 — a git-sourced crate states its own licence (P3)

**Goal**: a git crate whose pinned commit is in the host's cargo checkout cache carries the licence its manifest declares, marked by C340.

**Independent test**: a cargo project with git dependencies, and a synthetic `CARGO_HOME`.

### Tests for User Story 5 (write first)

- [X] T032 [US5] Add US5 cases to `waybill-cli/tests/repository_document.rs`. Each writes a `Cargo.lock` with git crates `git+https://github.com/waybill-fixture-org/waybill-fixture-dep.git#<sha>`, and a synthetic `CARGO_HOME/git/checkouts/waybill-fixture-dep-0123456789abcdef/<sha7>/` (`.cargo-ok`, `.git/HEAD` → `ref: refs/heads/main`, `.git/refs/heads/main` = sha) holding a manifest. Cases:
  - (a) `license = "MIT"`: the crate carries `MIT` and C340;
  - (b) `license.workspace = true` with `[workspace.package] license = "Apache-2.0"` at the checkout root: `Apache-2.0`;
  - (c) `HEAD` naming another commit (same short prefix): nothing;
  - (d) `packed-refs` instead of a loose ref: found;
  - (e) no `.cargo-ok`: nothing;
  - (f) no `CARGO_HOME` cache (an empty directory): unchanged from the base;
  - (g) the manifest declares no licence: nothing and no C340; (h) a checkout holding three crates under `crates/<name>/` beside a workspace root: each lock entry gets its own crate's licence.
- [X] T033 [P] [US5] Unit tests in the new `waybill-cli/src/scan_fs/package_db/cargo/git_checkout.rs` for `resolve_head` (detached, loose ref, packed ref, missing) and for the bounded manifest walk.

### Implementation for User Story 5

- [X] T034 [US5] Implement `waybill-cli/src/scan_fs/package_db/cargo/git_checkout.rs` (contracts/git-crate-licence.md: cargo home, `checkouts_at`, `resolve_head`, manifest walk, `resolve_cargo_declared_license` over a checkout `WorkspaceContext`). Declare it in `cargo.rs`. Apply it in the cargo cataloger's `finalize` to lock entries with `LockSource::Git` and no licence when `ctx.scan_mode == ScanMode::Path`, adding C340.
- [X] T035 [US5] Add C340 `waybill:host-cache-facts` to `COMPONENT_KEYS` (`waybill-common/src/types/annotation_keys.rs`), its catalog row in `docs/reference/sbom-format-mapping.md` (component scope), and three extractors (`SymmetricEqual`).
- [X] T036 [US5] Run T032 and T033 to green (subset), plus `--test cargo_source_identity --test artifact_contents`.

## Phase 8: Polish & cross-cutting

- [X] T037 Regenerate the baselines `predict.md` lists (each suite's `WAYBILL_UPDATE_*` variable; never `WAYBILL_UPDATE_C249_BASELINE`). Run `check.py` over every changed document, and `check.py --controls` on one per format, and record the outcome in `specs/1977-repository-document/measurements/goldens.md`. Any change outside the masked fields, or any predicted change missing, stops the work.
- [X] T038 [P] Measure caliptra-sw after (`measurements/after.md`, with `caliptra_profile.py` and `quickstart.md`'s commands), against R0:
  - the subject and `Apache-2.0`;
  - C339 clean;
  - orphans 48 → 9;
  - no spreadsheet component;
  - 10 of 19 git crates licensed with C340;
  - a modified-file run giving `0.0.0`;
  - `git status` empty after each scan;
  - three timed runs with the base and the branch, for the clean check's cost.
- [X] T039 [P] Measure the shared classifier's effect on installed trees, if a ROCm SDK copy is on this host (`<scratch>/rocm-local`): component licences that change from `LicenseRef-…` to an identifier, recorded in `after.md`. Otherwise record that it was not measured.
- [X] T040 [P] Documentation:
  - `docs/user-guide/cli-reference.md`: the repository subject, C339, `--repo`/`--git-ref`; `--exclude-path` for non-dot CI directories, with R7's numbers (#2051);
  - `docs/reference/sbom-format-mapping.md`: rows C339/C340, the C69 value, the subject's `downloadLocation`, and C263 now on the subject;
  - `CHANGELOG.md`;
  - `CLAUDE.md` Recent Changes.
- [X] T041 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary …' prepr -- ./scripts/pre-pr.sh`. Read the per-target pass lines.
- [ ] T042 Open the PR ("Closes #2053, #2050, #2015, #2016, #2051"; "Refs #2023", with the description half filed as a new issue). Dispatch `public-corpus.yml` read-only (no `regen_goldens`, research R9 predicts no change). Mutations follow, only on the decision points:
  - the placeholder-to-repository rule and the clean verdict;
  - the exact-body match and the single-file attachment;
  - the commit check of a checkout;
  - submodule containment;
  - the document rule.

## Dependencies & Execution Order

- **Setup** (T001–T003) → **Foundational** (T004, T005) → stories.
- **US1** (T006–T015) is the MVP. US2 depends on US1's subject and pass (T009–T013).
- **US3, US4, US5** depend only on Foundational and are independent of each other and of US1/US2. US4 does not need T004 either.
- **Polish** after all stories; T037 after every story's code.

### Parallel opportunities

- T003 ∥ T001/T002; T005 ∥ T004.
- Within each story, the unit-test task marked [P] runs beside the integration-test task.
- US3, US4 and US5 can be implemented in any order after Foundational. They touch different modules (`git_submodule/` + `command_passes.rs`, `archive/`, `cargo/`); only US3 shares `command_passes.rs` with US1.
- T038 ∥ T039 ∥ T040.

## Implementation Strategy

1. **MVP:** Setup, Foundational, US1. Stop and check (a clean checkout's subject), then US2.
2. **Then** US4 (smallest, independent), US3, US5.
3. **Then** baselines (T037), measurements, documentation, gate, PR with the corpus dispatch.
