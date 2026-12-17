# Tasks: Cargo crates not from crates.io are not crates.io packages (#2013)

**Input**: `specs/1971-cargo-source-identity/` (spec.md, plan.md, research.md, data-model.md, contracts/cargo-identity.md, quickstart.md, measurements/)
**Tests**: requested by the spec (each story's Independent Test, FR-012, SC-001 to SC-005), so each story writes its tests first and sees them fail.

**Iteration** (CLAUDE.md, memory):
- Each step runs a build-time subset: `cargo nextest run -p waybill -p waybill-common --lib --bins --test cargo_source_identity --test <touched suites>`.
- The gate is the only full suite.
- Never build while a suite runs.
- Never pipe a check through `head`.

**Fixtures:** synthetic `waybill-fixture-*` crates only.
- **Lockfiles:** written by the test, in the forms measured in `measurements/measurements.md`: `?rev=…#<commit>`, `?branch=…#<commit>`, `?tag=…#<commit>`, a second `registry+` index, a `sparse+` index, two sources for one name and version.
- **Binaries:** written with the synthetic `.dep-v0` ELF writer (`tests/binary_tier_cataloger.rs::cargo_auditable_elf`, moved to `tests/common/` and given a per-crate `source`), using upstream's values: `crates.io`, `registry`, `git`, `local`.
- **deps.dev:** no binary-level redirect exists (spec 1720). Lookups are tested in process against the existing wiremock server, counting requests per package.

## Format: `[ID] [P?] [Story] Description`

---

## Phase 1: Setup (predict before any code)

- [X] T001 [P] Write `specs/1971-cargo-source-identity/measurements/check_docs.py`. It takes a base and a branch copy of a committed document (CycloneDX, SPDX 2.3 or SPDX 3) and applies research R10's per-component transformations to the base:
  - **git crate:**
    - the package URL gains `vcs_url`, and every reference to the old URL follows (CycloneDX `bom-ref`, `dependencies`, `dependsOn`; SPDX identifiers and relationships);
    - a `vcs` reference with the `vcs_url` value appears in row A10's home;
    - crates.io `distribution` and `website` and supplier `crates.io` go.
  - **workspace or path crate:** crates.io `distribution`, `website` and supplier `crates.io` go.
  - **binary `?source=crates.io` crate:** the qualifier goes, references follow, and C272 goes.
  - **binary `?source=local` crate:** crates.io `distribution`, `website` and supplier `crates.io` go.

  It then requires the two documents to be equal, with serials and timestamps masked. Controls, each of which it must report:
  - a crates.io crate's reference removed;
  - a component property changed;
  - a predicted removal not made.

  Run it on known-good input first (base against base: no finding). Run Python with `-I -B`.
- [X] T002 [P] Write `specs/1971-cargo-source-identity/measurements/predicted_documents.txt`: every committed document predicted to change, with the suite and the `WAYBILL_UPDATE_*` variable that writes it. It covers:
  - the 24 CycloneDX documents in `committed_documents_before.tsv`, and their SPDX 2.3 and SPDX 3 siblings, each checked to exist;
  - the cargo format goldens, `tests/fixtures/golden/{cyclonedx,spdx-2.3,spdx-3}/cargo.*` (`WAYBILL_UPDATE_CDX_GOLDENS`, `WAYBILL_UPDATE_SPDX_GOLDENS`, `WAYBILL_UPDATE_SPDX3_GOLDENS`);
  - the corpus goldens `rust-ripgrep` and `nix-closure-slacklinker`, through `regen_goldens` only.

  Suites and variables:

  | Fixtures | Variable |
  |---|---|
  | `binary_hashes_version_files` | `WAYBILL_UPDATE_BINARY_HASHES_VERSION_FILES` |
  | `binary_tier_cataloger` | `WAYBILL_UPDATE_BINARY_TIER_BASELINE` |
  | `bsi_sha512_deployable_hash` | `WAYBILL_UPDATE_BSI_SHA512_DEPLOYABLE_HASH` |
  | `cataloger_errors` | `WAYBILL_UPDATE_CATALOGER_ERRORS_BASELINE` |
  | `cataloger_selection` | `WAYBILL_UPDATE_CATALOGER_SELECTION` |
  | `component_passes` | `WAYBILL_UPDATE_COMPONENT_PASSES` |
  | `document_facts` | `WAYBILL_UPDATE_DOCUMENT_FACTS` |
  | `installed_tree_licences` | `WAYBILL_UPDATE_INSTALLED_TREE_LICENCES` |
  | `pre_join_passes` | `WAYBILL_UPDATE_PRE_JOIN_PASSES` |
  | `root_when_reader_lost` | `WAYBILL_UPDATE_ROOT_WHEN_READER_LOST_BASELINE` |
- [X] T003 [P] Write `specs/1971-cargo-source-identity/measurements/caliptra_predictions.json` from `caliptra_non_crates_io_before.jsonl` and caliptra-sw's root `Cargo.lock` (research R11). For each of the 88 components:
  - its name and version;
  - for a git crate, the expected `vcs_url` value, decoded: `git+<url>@<commit>` from its lockfile `source`;
  - no `distribution`, `website`, supplier, licence, `documentation` or `waybill:deps-dev-match`;
  - C191 `not-queried:source-not-indexed`.

  Also record: the 550 crates.io crates unchanged, the edge count unchanged, and deps.dev `attempted` 642. Stated before the code runs.

---

## Phase 2: Foundational (blocks every story)

- [X] T004 [P] In `waybill-common/src/types/purl.rs`, add `Purl::qualifier(&self, key: &str) -> Option<String>`: the decoded value, parsed through `packageurl`. Unit tests:
  - a `vcs_url` built by `Purl::from_parts` round-trips;
  - an absent key gives `None`;
  - a URL without qualifiers gives `None`;
  - `?source=crates.io` gives `crates.io`.
- [X] T005 [P] Create `waybill-cli/src/scan_fs/package_db/cargo/source.rs` (or `cargo_source.rs` beside `cargo.rs`, whichever fits the module's layout), declared from `package_db/mod.rs`. It holds `LockSource::classify(Option<&str>)` (data-model.md):
  - `CratesIo` for `registry+https://github.com/rust-lang/crates.io-index` and `sparse+https://index.crates.io/`;
  - `Registry { index }` for any other `registry+`/`sparse+`, and for an unknown scheme, with the prefix removed and userinfo removed by `identifiers::sanitize::sanitize_declared_url`; an unknown scheme keeps its source as written;
  - `Git { url, commit }`: `git+` removed, query removed, `#fragment` as the commit (none when absent), userinfo removed;
  - `Path`;
  - `Workspace` for no source.

  Also:
  - **`LockSource::purl(name, version)`:** builds the package URL with `Purl::from_parts`, `vcs_url` from the closure tier's `VcsSource { url, rev }.location()` for git, and `repository_url` for `Registry`.
  - **`from_crates_io(purl: &Purl, source_type: Option<&str>) -> bool`:** a `cargo` URL with no qualifier (`Purl::qualifier` on every key the URL carries, or a qualifier-free canonical string), and `source_type` not `workspace`, `path` or `git`.

  Unit tests:
  - every classification, including `?rev=`, `?branch=` and `?tag=` forms;
  - `git+ssh://git@host/…` and `git+https://user:token@host/…` losing their userinfo;
  - a git source with no fragment;
  - the predicate's truth table: bare registry URL true; workspace, path, git, `vcs_url`, `repository_url` and `?source=` false; a non-cargo URL false.
- [X] T006 [P] In `waybill-cli/src/enrich/deps_dev_outcome.rs`, add `Outcome::SourceNotIndexed` with wire `not-queried:source-not-indexed`. Add the value to C191's closed set in `docs/reference/sbom-format-mapping.md` (research R6's wording). C192 counts it with no change.

**Checkpoint**: subset green; no document changes yet (nothing calls the new code).

---

## Phase 3: User Story 1 - A git crate names the code that was built (Priority: P1) 🎯 MVP

**Goal**: a git crate's URL carries `vcs_url` at its commit, with a `vcs` reference, no crates.io facts and no name lookups; two sources for one coordinate stay two components.

**Independent Test**: a lockfile with a git crate named like a crates.io crate. Its URL carries `vcs_url` with the lockfile's commit and it has a `vcs` reference at it, in three formats, with no crates.io reference, no supplier and nothing from deps.dev.

### Tests for User Story 1 (write first, see them fail)

- [X] T007 [US1] Create `waybill-cli/tests/cargo_source_identity.rs` (`#[cfg_attr(test, allow(clippy::unwrap_used))]` convention, helpers in the file). Every scan is `--offline`, in three formats, with parity on URL and references.
  - `s1971_us1_git_crate_names_its_commit`: a `?rev=…#<commit>` crate. Its `vcs_url` decodes to `git+<url>@<commit>`; one `vcs` reference with that value in CycloneDX `externalReferences`, SPDX 2.3 `externalRefs` `OTHER`/`vcs` and SPDX 3 `software_sourceInfo`; no `distribution`, no `website`, no supplier; `waybill:source-type` `git`.
  - `s1971_us1_branch_names_the_commit`: `?branch=main#<commit>` gives the commit, not `main`.
  - `s1971_us1_userinfo_is_removed`: a `git+https://user:token@…` source; neither the URL nor the reference holds `user` or `token`.
  - `s1971_us1_edges_reach_the_qualified_crate`: a member depending on the git crate by bare name; the edge targets the qualified URL.
  - `s1971_us1_two_sources_two_components`: a registry `waybill-fixture-x 0.1.0` with a checksum and a git `waybill-fixture-x 0.1.0`, each named with its `(source)` by one member. Two components, the registry one with its SHA-256, each member's edge to its own crate.
  - `s1971_us1_crates_io_crate_unchanged` (control): a crates.io crate keeps its bare URL, `distribution`, `website`, supplier and checksum.
- [X] T008 [P] [US1] In `waybill-cli/src/enrich/depsdev_source.rs`'s tests (wiremock), add `s1971_non_crates_io_crates_are_not_asked`. Components:
  - a crates.io crate;
  - a git crate (`vcs_url`);
  - a workspace crate (`source_type` `workspace`) named like a crate the mock serves;
  - a binary `?source=local` crate.

  Only the crates.io crate is requested (request count per path). The other three carry C191 `not-queried:source-not-indexed` online, and nothing offline. A cache entry for the workspace crate's name is not applied (`waybill:deps-dev-match` absent).
- [X] T009 [P] [US1] Unit tests in `waybill-cli/src/enrich/deps_dev_graph.rs` and `waybill-cli/src/enrich/clearly_defined_coord.rs`: no seed and no coordinate for a git, workspace or `?source=` cargo component; the crates.io crate's unchanged. *Done: the graph test failed with no request at all, the crates.io control included. The graph pass seeds Maven only (`SUPPORTED_ECOSYSTEMS = ["maven"]`), so it is not a gate; its test and planned gate were dropped (research R5).*

### Implementation for User Story 1

- [X] T010 [US1] In `waybill-cli/src/scan_fs/package_db/cargo.rs`, `package_to_entry` uses `LockSource`:
  - the package URL from `LockSource::purl`, replacing `build_cargo_purl` for lockfile entries (it stays for the main-module path and spec 1970's `crate_file`);
  - `source_type` as today;
  - the checksum kept as a hash only for `CratesIo`;
  - `registry_cache_authors` only for `CratesIo`.

  Remove `classify_source` and `SourceKind`, and move their tests to T005's.
- [X] T011 [US1] In `waybill-cli/src/scan_fs/package_db/cargo.rs`, edges by source (research R8): a dependency string with `(source)` resolves, within its lockfile, to the exact URL of the package with that name, version and classified source, and that URL goes in `depends`. Strings without a source are unchanged. `lock_scope::first_in_lockfile` then keeps both entries of a two-source coordinate.
- [X] T012 [US1] In `waybill-cli/src/scan_fs/mod.rs`, `external_refs_from_purl` and `supplier_from_purl` take the component's `source_type`:
  - the cargo `distribution` and `website` arms and the `crates.io` supplier row apply only when `from_crates_io` holds;
  - a cargo URL with `vcs_url` adds a `vcs` reference with its value (`Purl::qualifier`);
  - update both production callers: `scan_fs/mod.rs`'s conversion and `scan_fs/package_db/nix/closure/contents.rs::component_from_entry`;
  - update the unit tests at `scan_fs/mod.rs` (`cargo_purl_emits_crates_io_website` and the supplier and distribution tests) to pass `None` for crates.io;
  - add a workspace case and a git case to the same tests.
- [X] T013 [US1] Gate the lookups:
  - `waybill-cli/src/enrich/depsdev_source.rs` key planning: a component `from_crates_io` rejects gets no key and, when online, `Outcome::SourceNotIndexed`;
  - ~~`waybill-cli/src/enrich/deps_dev_graph.rs`: no seed~~ (not a gate: Maven only, T009);
  - `waybill-cli/src/enrich/clearly_defined_coord.rs::cd_coord_for`'s cargo arm: `None`.
- [X] T014 [US1] Run the subset (`--test cargo_source_identity` plus the touched unit tests); T007–T009 pass, and nothing else in the subset changes.

**Checkpoint**: US1 complete; a git crate is named by its commit in three formats.

---

## Phase 4: User Story 2 - The project's own crates claim nothing about crates.io (Priority: P1)

**Goal**: workspace and path crates get no crates.io reference, supplier or lookup, whatever `publish` says.

**Independent Test**: a workspace member named like a crates.io crate has no crates.io reference, no supplier, and no deps.dev data.

### Tests for User Story 2 (write first, see them fail)

- [X] T015 [P] [US2] In `waybill-cli/tests/cargo_source_identity.rs`:
  - `s1971_us2_workspace_member_claims_nothing`: the main module and a sourceless member, with no `website`, `distribution` or supplier in three formats, with and without `publish = false`;
  - `s1971_us2_path_crate_claims_nothing`: a `path+file://` source.
- [X] T016 [US2] Rewrite `waybill-cli/tests/cargo_main_module_website.rs` (#1748's suite), whose premise this spec reverses (clarification 3):
  - a main module has no crates.io `website` in any format, with or without `publish`;
  - parity A9 is checked on a crates.io dependency instead; give the fixture's `waybill-fixture-dep` a `registry+https://github.com/rust-lang/crates.io-index` source and checksum.

  Record in the file's header why the assertion turned.

### Implementation for User Story 2

- [X] T017 [US2] Nothing new in `waybill-cli/src/scan_fs/mod.rs` or `waybill-cli/src/enrich/`: T012 and T013's predicate covers workspace and path crates. Confirm with the subset (`--test cargo_source_identity --test cargo_main_module_website`). If a fact still appears, find its decision site and gate it there with `from_crates_io`, adding it to research R5's table.

**Checkpoint**: US1 and US2 complete.

---

## Phase 5: User Story 3 - A crate in a built binary is the crate in its lockfile (Priority: P2)

**Goal**: a cargo-auditable `crates.io` crate gets the bare URL and merges with its lockfile copy; `registry`, `git` and `local` crates keep `?source=` and get no crates.io facts.

**Independent Test**: a tree with a `Cargo.lock` and a cargo-auditable binary built from it gives one component per crates.io crate.

### Tests for User Story 3 (write first, see them fail)

- [X] T018 [US3] Move `cargo_auditable_elf` from `waybill-cli/tests/binary_tier_cataloger.rs` to `waybill-cli/tests/common/` with a per-crate source argument (existing callers pass `crates.io`, unchanged bytes). In `waybill-cli/tests/cargo_source_identity.rs`:
  - `s1971_us3_binary_and_lockfile_one_component`: a binary recording `waybill-fixture-app` (`local`, root) and `waybill-fixture-dep` (`crates.io`), beside the `Cargo.lock` it was built from. Exactly one `pkg:cargo/waybill-fixture-dep@<v>`, unqualified, listing both files.
  - `s1971_us3_local_crate_claims_nothing`: the `local` crate has `?source=local` and no crates.io `distribution`, `website` or supplier.
  - `s1971_us3_registry_is_not_crates_io`: a `registry` crate has `?source=registry`, C272 `registry`, and no crates.io facts.
  - `s1971_us3_c272_absent_for_crates_io`.

### Implementation for User Story 3

- [X] T019 [US3] In `waybill-cli/src/scan_fs/binary/entry.rs::cargo_auditable_packages_to_entries`:
  - `crates.io` gives the bare URL; any other value gives `?source=<value>`, built with `Purl::from_parts`;
  - C272 written exactly when the URL is qualified;
  - the sort key's default becomes `crates.io`.

  Update the module's unit tests (`cargo_auditable_packages_to_entries_emits_per_crate_components`, `…_emits_vcs_url_for_git_source`) to upstream's values. Update C272's row in `docs/reference/sbom-format-mapping.md`: "absent when it is `crates.io`".
- [X] T020 [US3] Update the expectations that name `?source=crates.io`, each changing as T001 predicts and nothing else:
  - `waybill-cli/src/scan_fs/binary/embedded.rs` (test at `:414`);
  - `waybill-cli/tests/closure_binary_contents.rs` (`:441`, `:467`);
  - `waybill-cli/tests/binary_kind_technique.rs`;
  - `waybill-cli/tests/python_owned_binaries.rs`.

  Run the subset with these suites.

**Checkpoint**: US1–US3 complete.

---

## Phase 6: User Story 4 - A crate from another registry names that registry (Priority: P3)

**Goal**: an alternate-registry crate's URL carries `repository_url`; no crates.io facts, no lookup.

**Independent Test**: a lockfile with a `registry+https://waybill-fixture.example/index` crate.

- [X] T021 [US4] In `waybill-cli/tests/cargo_source_identity.rs`:
  - `s1971_us4_registry_names_its_index`: `repository_url` decodes to `https://waybill-fixture.example/index`, with no crates.io facts in three formats;
  - `s1971_us4_sparse_registry`: `sparse+https://waybill-fixture.example/index/`;
  - `s1971_us4_unknown_scheme`: a source with an unknown scheme keeps it as `repository_url`;
  - `s1971_us4_crates_io_sparse_spelling`: `sparse+https://index.crates.io/` is crates.io (bare URL, crates.io facts).
- [X] T022 [US4] T005 and T010 already build `repository_url` (`waybill-cli/src/scan_fs/package_db/cargo.rs` and its source module). Run the subset; fix only what T021 shows.

**Checkpoint**: all four stories complete.

---

## Phase 7: Polish & cross-cutting

- [X] T023 Regenerate each suite in `predicted_documents.txt` with its variable, one at a time, never while another suite runs. Run `check_docs.py` on every changed file against main's copy.
  - Every predicted document must change, and no other file may (`git status --short`, counted, not piped through `head`).
  - Any unpredicted difference is a finding to explain before going on.
- [X] T024 Measure on the branch, each against its prediction:
  - **caliptra-sw** (online, empty `WAYBILL_DEPS_DEV_CACHE_DIR`) against `caliptra_predictions.json` (SC-001, SC-002);
  - **`measurements/auditable_tree.sh`** (SC-003), expecting one `pkg:cargo/anyhow@1.0.102` and no `?source=crates.io`;
  - **this repository's `Cargo.lock`** alone in an empty directory (#1778's lockfile-without-manifest path), for its real `?tag=` git crate `kusari-sandbox/sigstore-rs`.

  Record each in `measurements/after.md`.
- [X] T025 [P] Docs:
  - `docs/ecosystems.md`'s cargo section: sources, identities, which crates get crates.io facts;
  - `CHANGELOG.md` `[Unreleased]`;
  - `CLAUDE.md` Recent Changes, one entry;
  - `docs/reference/sbom-format-mapping.md` already has C191 and C272 (T006, T019).
- [X] T026 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '<nextest Summary line>' prepr -- ./scripts/pre-pr.sh`, with an empty `WAYBILL_DEPS_DEV_CACHE_DIR` (#2019).
- [X] T027 Commit (`Assisted-by: Claude:claude-opus-5-5`), push, and dispatch `public-corpus.yml` with `regen_goldens` on the branch (one dispatch).
  - Check the returned `rust-ripgrep` and `nix-closure-slacklinker` goldens with `check_docs.py`. No other target may change.
  - Commit them.
  - Open the PR ("Closes #2013") with the read-only corpus run. Nothing is committed after it; its result goes in the PR description.
- [X] T028 After the PR opens, mutations on the decision points only, each restored with plain `cp` plus a fresh mtime, a rebuild after the round, and an unmutated baseline (memory):
  - each `LockSource` classification;
  - the `vcs_url` value (commit, query, userinfo);
  - the `repository_url` value;
  - each crates.io fact's gate (distribution, website, supplier, deps.dev, graph, ClearlyDefined, registry-cache authors);
  - C191's recording;
  - the binary's `crates.io` → bare URL, and `registry`, `git`, `local` → `?source=`;
  - C272's rule;
  - edges by source.

  Record killed and survived in the PR description.

---

## Dependencies & Execution Order

- **Phase 1** (T001–T003) is independent; all three run in parallel, before any code.
- **Phase 2** (T004–T006) blocks every story. T004, T005 and T006 touch different files. T005 calls T004's `Purl::qualifier`, so write T004 first or stub the call.
- **US1** (T007–T014) first; US2–US4 reuse its predicate and gates.
- **US2** (T015–T017) needs T012–T013.
- **US3** (T018–T020) needs T012 for the `local` crate's references; it is otherwise independent of US1's reader changes.
- **US4** (T021–T022) needs T005 and T010.
- **Polish** (T023–T028) after all stories, in order.

## Parallel examples

- Phase 1: T001, T002, T003 together.
- Phase 2: T004, T005 (against T004's signature), T006 together.
- US1 tests: T008 and T009 beside T007.
- US2's T015 beside US3's T018, once T012 lands.

## Implementation Strategy

1. **MVP = US1:** the false licences and repositories on git crates (caliptra-sw's `crypto`) are gone, and the commit is in the identity. Stop and run the subset.
2. **US2:** the subject's own crates, `xtask`'s foreign licence among them.
3. **US3:** the duplicates.
4. **US4:** alternate registries.
5. **Polish:** documents, measurements, the gate, the PR with the corpus, then mutations.
