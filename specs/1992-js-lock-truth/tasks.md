# Tasks: JavaScript lockfile truth (#2111, #1874, #1773, #1875)

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/wire.md](contracts/wire.md), [quickstart.md](quickstart.md)

**Tests**: the spec asks for them. SC-001–SC-005 are each a test, and the probe trees become fixtures.

**Iteration:**
- **Per step:** the build-time subset, `cargo nextest run -p waybill-cli --lib --bins --test js_lock_truth`, plus `cargo clippy --workspace --all-targets`.
- **Per story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, compared with T001's census and T005's predictions.
- **No builds while a suite runs.** Revert experiments with `cp`.

`M` = `specs/1992-js-lock-truth/measurements`; `S` = the session scratchpad.

## Phase 1: Setup (baselines and predictions, on main)

- [X] T001 Check that main's CI is green at `a24256a45` (every job's conclusion, not one summary). Build main (`a24256a45`) into `$S/m1992/waybill-base`. Run the full suite once on main and record the `Summary` line, and the set of test names, in `$M/baselines.md`.
- [X] T002 [P] Run `$M/js-probe.sh $S/m1992/waybill-base $M/trees $S/m1992/base` in all three formats. Keep the documents. Confirm the rows match `$M/specify-time.md`, and record any difference in `$M/baselines.md`.
- [X] T003 [P] Census for R4, recorded in `$M/baselines.md`:
  - every committed golden and fixture document (`waybill-cli/tests/**`), the corpus goldens (`waybill-cli/tests/fixtures/public_corpus/`) among them, with a `pkg:npm` component carrying C115 and C104 `complete`. Count them per file. This is FR-004's predicted flip set;
  - where `order-b`'s C159 = 1 is counted: the npm peer accumulator (`npm/mod.rs` ~506) or the generic resolver (`scan_fs/mod.rs` ~1541). Find it by reading the code and confirm with the base binary's log.
- [X] T004 [P] Census for R6, recorded in `$M/baselines.md`:
  - every `yarn.lock` and `pnpm-lock.yaml` in the corpus and quality targets, and in the committed fixtures;
  - per lock, the names held at two or more versions;
  - for each dependent of such a name: the version its descriptor or importer resolves to, and the version the base document's edge points at.
  
  Include workspace members: each member importer (pnpm) and each `packages/<member>` install path (npm), and root edges to a version only a member's path holds (`member-npm`). The mismatches are the predicted edge changes. Use the base binary's documents, not a hand-written parser of project data.
- [X] T005 Write `$M/predictions.md` before any source change, from T002–T004 and the base binary. It covers:
  - which suite tests change and why;
  - which corpus goldens change, per target and per format, including R5's removed `package.json` file components;
  - every quality-corpus target's bands;
  - the bench fixtures, predicted from the work added (per-lock maps); T028 verifies it.
  
  Also census lockfile-less npm projects in committed documents (W2, W4). Predict R3's ordering effect explicitly: whether any document mixes locked and lockfile-less projects.

## Phase 2: Foundational

- [X] T006 Copy `$M/trees/*` into `waybill-cli/tests/fixtures/js_lock_truth/`, which uses synthetic `waybill-fixture-*` names only. Create `waybill-cli/tests/js_lock_truth.rs` with helpers:
  - scan a tree `--offline` with a fresh `HOME` into all three formats;
  - return C104, C105, C115, the components' PURLs, the edges, and the file-tier components;
  - mask (serials, timestamps, content-addressed IDs, given directory names) and compare two documents whole.
  
  Test code uses `#[cfg_attr(test, allow(clippy::unwrap_used))]` per the project convention.

**Checkpoint:** the helpers compile, and one control test (`two-npm`) passes on main.

## Phase 3: User Story 1 — a declared exact version is in the document (P1)

**Goal:** FR-001 and SC-001.
**Independent test:** the `exact` tree.

- [X] T007 [P] [US1] Unit tests in `waybill-cli/src/scan_fs/package_db/version_requirement.rs` for `Grammar::Npm`, with both columns of R1's table as cases.
- [X] T008 [P] [US1] Integration tests in `waybill-cli/tests/js_lock_truth.rs`:
  - `exact` gives `@1.4.0` and `@2.0.1`; `^3.0.0`, `latest` and `4.x` are versionless;
  - each is design tier with its requirement;
  - the same in all three formats (W1);
  - `exact-pip` is unchanged.
  
  They fail on main.
- [X] T009 [US1] Add `Grammar::Npm` to `waybill-cli/src/scan_fs/package_db/version_requirement.rs`, per R1: strip one `=` or `v`; require `MAJOR.MINOR.PATCH` with an optional prerelease and build.
- [X] T010 [US1] In `waybill-cli/src/scan_fs/package_db/npm/walk.rs` (the design-tier path, ~398–449), give the component `exact(Grammar::Npm, &emit_range)` as its PURL version and `version`. Leave aliased declarations unchanged. Compare its C151 and other annotations with `exact-pip`'s pip component; keep or align the reason text per R1, and record the choice in `research.md` R1.
- [X] T011 [US1] Story run: the subset, clippy, then one full suite. Every changed test must be in `$M/predictions.md`, and any surprise goes back into it with its cause before continuing.

**Checkpoint:** SC-001 holds.

## Phase 4: User Story 2 — the same document in every read order (P1)

**Goal:** FR-002–FR-004, FR-009; SC-002.
**Independent test:** `order-a` against `order-b`.

- [X] T012 [P] [US2] Integration tests in `waybill-cli/tests/js_lock_truth.rs`, all formats:
  - (a) `order-a` and `order-b` are equal masked documents, with C104 `partial`;
  - (b) `workspace`, plus a copy whose member sorts before the root's other children, give equal documents, with `member -> dep@2.1.0`;
  - (c) a member declaring a dependency the root's lock lacks gives C115, C105 `declared-dependencies-unresolved: 1 npm`, C104 `partial`, and npm's composition `incomplete` (W3);
  - (d) no file-tier `package.json` component in `order-b` or `workspace` (W4);
  - (e) a nested lockfile-less directory not matched by `workspaces` is standalone;
  - (f) a pnpm member listed only as an importer, and a Berry member only as `@workspace:`, resolve through their root.
  
  They fail on main where the spec says they should.
- [X] T013 [P] [US2] Unit tests in `waybill-cli/src/scan_fs/package_db/npm/workspace_members.rs` for each source in data-model's WorkspaceDeclaration table, and for the nearest-root rule.
- [X] T014 [US2] Create `waybill-cli/src/scan_fs/package_db/npm/workspace_members.rs`: `ProjectRole` and `WorkspaceDeclaration` per data-model.md, reusing `yarn_workspace_patterns` and `yarn_member_pattern_set` from `yarn_lock.rs` (moved or made `pub(super)`).
- [X] T015 [US2] In `waybill-cli/src/scan_fs/package_db/npm/mod.rs` (347–440), split the loop into two passes (R3):
  - pass 1 runs Tiers A and B for every project, and keeps each project's entries;
  - pass 2 decides each empty project's role and runs Tier C. A `Member` resolves against `build_cross_workspace_index` of its root's entries only; a `Standalone` project uses the design-tier path.
  
  Also make `read()` return each project's `package.json` path, for T017.
- [X] T016 [US2] Add `ReasonCode::DeclaredDependenciesUnresolved` in `waybill-cli/src/generate/graph_completeness/reason_codes.rs`, with its string and a unit test. Then:
  - apply it in `graph_completeness/document.rs`, after `apply_unread_declarations`, counting C115 names on `pkg:npm` components (R4);
  - name its ecosystems in `waybill-cli/src/generate/cyclonedx/compositions.rs`, with a unit test next to `spec1981_unread_declarations_degrade_their_ecosystems`;
  - check that SPDX 2.3 and 3 reach it through the shared document path (`generate/spdx/document.rs` ~694, `v3_document.rs` ~692).
- [X] T017 [US2] Pass the npm project manifests from T015 to the file tier's `DedupeIndex::with_claimed_paths` (`waybill-cli/src/scan_fs/file_tier/dedupe.rs` 133), at the call site where the index is built in `waybill-cli/src/scan_fs/mod.rs` (R5).
- [X] T018 [US2] Document W3 in C105's vocabulary in `docs/reference/sbom-format-mapping.md` (row C105, line ~158), and check every parity extractor or vocabulary test that enumerates C105 codes.
- [X] T019 [US2] Story run: the subset, clippy, then one full suite, against predictions as in T011.

**Checkpoint:** SC-002 holds; `workspace` is otherwise unchanged.

## Phase 5: User Story 3 — a dependent points at the version its lock entry names (P1)

**Goal:** FR-005–FR-007; SC-003.
**Independent test:** `two-yarn1`, `two-berry` and `two-pnpm`.

- [X] T020 [P] [US3] Integration tests in `waybill-cli/tests/js_lock_truth.rs`:
  - `two-yarn1` and `two-berry` give `a -> shared@1.0.0`, with no `dead-lockfile-entry` on `shared@1.0.0`;
  - `two-pnpm` gives the root `-> shared@1.0.0` and `a -> shared@2.0.0`;
  - `member-pnpm` gives the member `-> shared@1.0.0`; `member-npm` gives the root edges to `shared@2.0.0` only, and the member `-> shared@1.0.0` (FR-010);
  - `two-npm` and `two-pnpm-swap` are unchanged as whole masked documents.
  
  Unit tests in `yarn_lock.rs` and `pnpm_lock.rs` cover:
  - a v1 multi-descriptor header (`shared@^1.0.0, shared@^1.2.0`);
  - a descriptor that matches no key (the bare-name fallback);
  - a pnpm peer suffix and a `link:` version;
  - a single-version name, whose `depends` stay bare;
  - a Berry `patch:` descriptor, which resolves through its own key.
- [X] T021 [US3] In `waybill-cli/src/scan_fs/package_db/npm/yarn_lock.rs`:
  - build the DescriptorIndex for v1 headers and Berry keys;
  - keep each dependency's range (v1, ~729–740) or value (Berry, 259–266);
  - write `name version` for a dependency only under R6's rule.
  
  The m181 optional-children sets and the m1272 hard-edge sets keep reading bare names.
- [X] T022 [US3] In `waybill-cli/src/scan_fs/package_db/npm/pnpm_lock.rs`, expose ImporterVersions for an importer path (R6).
- [X] T023 [US3] In `waybill-cli/src/scan_fs/package_db/npm/walk.rs` (~600–688), version the root main module's `depends` from `yarn.lock` (through the DescriptorIndex, with the `package.json` range) or `pnpm-lock.yaml` (ImporterVersions) beside it, under R6's rule. The `package-lock.json` path stays unchanged.
- [X] T024 [US3] Member links (FR-010). In the member path of `waybill-cli/src/scan_fs/package_db/npm/mod.rs` (T015) and `walk.rs` (~384–395), a resolved member dependency is written `name version` under R6's rule, from its root's lock: the pnpm importer for the member's path (T022), the `package-lock.json` walk-up from `packages/<member>`, or the yarn DescriptorIndex for the member's range (T021). Also FR-011 (R9): a member's declared name that is another project of the same root resolves to that project's main module and leaves C115; test it with a two-member pnpm tree whose members depend on each other through `link:`. Find and fix where `member-npm`'s root gains `-> shared@1.0.0`: confirm the cause by changing one variable first, and record it in `research.md` R6.
- [X] T025 [US3] Story run: the subset, clippy, then one full suite, against predictions as in T011.

**Checkpoint:** SC-003 holds; the controls are unchanged.

## Phase 6: Polish and verification

- [X] T026 Run the probe on the head and diff it against T002's documents, whole and masked, in every format. Record the result in `$M/after.md`:
  - every changed line maps to W1–W5;
  - the controls are byte-identical (SC-004);
  - `order-a` equals `order-b` (SC-002).
- [X] T027 [P] Update the docs:
  - `docs/ecosystems.md` (npm): exact versions, the member rule, two-version resolution;
  - `CHANGELOG.md`: W1–W5;
  - `docs/development/spec-notes.md`: a 1992 note at the top of "Recent Changes".
- [X] T028 Run `scripts/corpus-diff-local.sh` and every quality-corpus target, base against head. Record the results in `$M/corpus-local.md` and `$M/quality-bench.md`, each target against `$M/predictions.md`, and diff the `FAILED` test sets of head.log against base.log. Run the bench with the local harness against T005's prediction.
- [X] T029 Draft the follow-up issues in `$S/m1992/followups.md` for Mike's approval; none is filed without it:
  - C115 for other ecosystems doesn't lower C104 (R8);
  - `npm:` aliases without a lockfile.
- [X] T030 Run the gate once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '<nextest Summary regex from CLAUDE.md>' prepr -- ./scripts/pre-pr.sh`.
- [X] T031 Commit with `Assisted-by: Claude:claude-opus-5-5` and push. Then:
  - dispatch `public-corpus.yml` `regen_goldens` with `-f branch=1992-js-lock-truth`, and check every changed golden against `$M/predictions.md` with a normalised, sorted diff;
  - dispatch `quality-corpus.yml` and `bench.yml` on the branch;
  - open the PR, with "Closes #2111", "Closes #1874", "Closes #1773", "Closes #1875" and the footer.
- [X] T032 After the PR opens, mutate the decision points in `$M/mutations/`. Revert each with `cp`, run only the tests that cover it, and record the results in `results.tsv`:
  - the R1 rule (operator stripping, three-part check);
  - the R2 member test (each source, nearest root);
  - R3's per-root index;
  - R4's count, and its composition naming;
  - R5's claim;
  - R6's ambiguity rule and its fallback, for v1, Berry and pnpm;
  - R9's sibling resolution.
- [ ] T033 Run the final read-only corpus run on the PR's head and record its result in the PR description. No commit follows it, so this task stays unticked in the repository.

## Dependencies

- **Setup:** T001–T005 run before any source change. T002, T003 and T004 can run in parallel once T001 has built the base binary; the suite runs alone.
- **T006** blocks every story's tests.
- **US1, US2 and US3** are independent in code. The order is US1, then US2 (which also touches `walk.rs`, after T010), then US3 (which touches `walk.rs` and the member path again, after T015). They are sequential, because each story's full suite is measured against the predictions.
- **Phase 6** follows all stories. Within it: T030 before T031, then T032 and T033.

## Parallel examples

- **US1:** T007 and T008 together, then T009 and T010.
- **US2:** T012 and T013 together; then T014, T015 and T016. T016 is in a different crate area, so it can be written beside T015 but is verified after it.
- **US3:** T020; then T021 and T022 together; then T023 and T024.

## Implementation strategy

There is no partial delivery: the PR closes all four issues. The order runs from the smallest blast radius to the largest:
- US1 changes only lockfile-less exact declarations;
- US2 changes C104 and file components;
- US3 changes only two-version names.

Each story's suite run is checked against the predictions before the next one starts.
