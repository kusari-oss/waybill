# Tasks: Listed binaries are contained, not orphans, and more of ROCm's unowned binaries get their owner

**Input**: `specs/1714-listed-binary-ownership/` (spec, plan, research R1–R9, data-model, contracts/, quickstart, measurements/)
**Base commit**: `b677be48` (`main`; production code equal to `47599362`). Tests are requested by the spec (FR-014, FR-015, SC-001 to SC-008).

**Rules for every task:**
- **Fixtures:** synthetic `waybill-fixture-*` trees only. ELF files come from the builders in `waybill-cli/tests/rocm_versions_graph.rs` (`rodata`, `lib`, `program`, and `elf_with_dynamic`, `elf_shared_lib`), and static libraries from the `ar` builder in `tests/shipped_binaries_complete.rs`. Copy them; never use real package bytes.
- **SDK measurement:** on the local sha256-verified copy (`scratchpad/rocm-local/vol/sdk`). Only counts, names and root-relative paths are committed.
- **Predictions first:** write every count down before its run, mark it held or failed, and explain each failure. A prediction may model; a measurement asks the binary.
- **Python:** run as `python3 -I -B`. Never pipe a check through `head`. Restore mutations with `cp`, and check with `cmp`.
- **Code:** exhaustive matches on every extended enum (`OrphanReasonCode`). No new `unwrap` outside `#[cfg(test)]`. No new Cargo dependency.
- **Fixture names:** never put `prof` in a fixture file name. Before each commit, check that `git ls-files --others --ignored --exclude-standard waybill-cli/tests specs/1714-listed-binary-ownership` lists nothing new.
- **Other suites:** after each story, run the full `cargo nextest run --workspace` and list every failing suite, against T004's predictions. Spec 1713 missed a cross-suite change by not doing this.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`.
- **No commit after the final corpus run.** Tick every task before dispatching it, and record its result in the PR description.

## Phase 1: Setup

- [x] T001 Build the base binary at `b677be48` as `target/release/waybill-base-1714`, after confirming `git diff --stat bd36ec61 b677be48 -- waybill-cli/src waybill-common` is empty. Scan the SDK in three formats without `--root-name`. Append to `specs/1714-listed-binary-ownership/measurements/base.md`:
  - sizes per format;
  - C45 counts per value;
  - `unowned.jq` (expect 179) and `listed_unowned.jq` (expect 1,432);
  - nested components carrying `unowned-binary` (expect 645);
  - the `TheRock manifest joined` log line (`sysdeps_named`);
  - the count of binaries a pip `RECORD` owns that some C227 also lists (expect 0: no `dist-info`);
  - the one binary with two listers: its path and both listers, and the rule that put it in each list;
  - every lister that is unreachable from the root, with why: which edges are missing, and whether it is a submodule component or a record. T006's `listed_twice` and `listed_under_orphan` trees reproduce these shapes.
- [x] T002 Commit the reader probe as `#[ignore]` test `s1714_probe` in `waybill-cli/src/scan_fs/binary/probe_1714.rs`, registered with `#[cfg(test)] mod probe_1714;` in `binary/mod.rs`.
  - **Inputs:** `S1714_FILES` (a file list), `S1714_SUBMODULES` (comma-separated) and `S1714_OUT`.
  - **Per file:** it calls `scan::scan_binary` and `embedded_paths::extract_with`, and writes `has_paths`, `toolchain_only`, `header_only` and `submodule`.
  - **Run** it over the 179 unowned files, and record the table in `measurements/probe.md` (base).
- [x] T003 FR-012 measurement by one-variable comparison, uncommitted:
  - In a scratch worktree at `b677be48`, change only `therock/join.rs::name_sysdeps` to read the stem from any `librocm_sysdeps_*` source path.
  - Build it, scan the SDK, and compare with T001: `sysdeps_named`, the C55 `therock-sysdeps` components, and the edges from renamed files.
  - Record in `base.md` how many rows the first-path read drops today. FR-012 is implemented in T021 only if that number is above 0.
- [x] T004 Write `specs/1714-listed-binary-ownership/measurements/predictions.md` before any production change:
  - **SC-001:** per lister, the listed and record-attributed binaries that become reachable, and those that become `contained-in-orphan` because the lister is unreachable. Use `measurements/predict_reachability.py`, which models containment on T001's document seeded with waybill's own reachable set; it is a prediction, labelled as such. Also list every committed suite whose fixtures carry a file → package edge from spec 1705 (they change).
  - **SC-002:** the exact pkg-config list. `pkgconfig_predict.py` applies `contracts/pkgconfig-link-names.md` to the SDK's `.pc` files and its file components.
  - **SC-003:** the 11 vendored-tree builds, their chains, and the nested children to be dropped (11, research R5). Chain data from `base.md`'s path counts.
  - **SC-004:** per renamed sysdeps file, its upstream from its build path, with T003's FR-012 result.
  - **SC-005:** 179 → N, per `base.md` group.
  - **SC-006, committed baselines:** list every fixture expected to change, by grepping `waybill-cli/tests/fixtures` for:
    - C227 (`llvm_runtime_ownership`, `rocm_versions_graph`);
    - `.pc` files whose `Libs:` names a file the record name does not;
    - binaries whose compiled paths lie wholly in a vendored tree;
    - renamed sysdeps files.

    Corpus: 0 (research R7).
  - **SC-008:** expected size changes per format.

## Phase 2: Foundational

- [x] T005 Write `waybill-cli/tests/listed_binary_ownership.rs`:
  - a three-format scan harness copied from `tests/rocm_versions_graph.rs`, with its ELF helpers;
  - baselines in `tests/fixtures/listed_binary_ownership/`;
  - `WAYBILL_UPDATE_LISTED_BINARY_OWNERSHIP` to regenerate.
- [x] T006 Add these trees:
  - `listed_by_record`: a CMake record whose package name appears in one program's `.rodata` paths (spec 1534's C227), plus one binary with no evidence.
  - `listed_by_submodule`: a TheRock manifest at the scan root, and a library whose paths lie under a submodule path.
  - `listed_twice`: the two-lister shape T001 records.
  - `listed_under_orphan`: T001 found no unreachable lister on the SDK (31 of 31 reachable). So this is the shape of the 645 nested components that do become `contained-in-orphan`: an unlisted binary holding a bundled tree (`third_party/waybill-fixture-bt/` paths). A listed binary under an unreachable lister (US1 scenario 5) is a unit test in T010.
  - `pc_link_names`, a prefix `waybill-fixture-sys` with these `.pc` files:
    - `waybill-fixture-nl-3.0.pc`: `exec_prefix=${prefix}`, `libdir=${exec_prefix}/lib`, `prefix=${pcfiledir}/../..`, `Libs: -L${libdir} -lwaybill-fixture-nl-3`. Its file is `lib/libwaybill-fixture-nl-3.so`, a link to `librocm_sysdeps_waybill_fixture_nl_3.so.200`.
    - `waybill-fixture-cap.pc`: `-lwaybill-fixture-cap`, naming an executable `lib/libwaybill-fixture-cap.so` (`program()`, so its role is application) and `lib/libwaybill-fixture-cap.a`.
    - a `.pc` with `Libs.private: -lwaybill-fixture-priv` and `Requires: waybill-fixture-req`, whose files `libwaybill-fixture-priv.so` and `libwaybill-fixture-req.so` exist;
    - a `.pc` naming `-lwaybill-fixture-absent`;
    - a `.pc` with `-L/opt/outside`.
  - `vendored_tree`:
    - five libraries whose `.rodata` paths lie wholly under `/b/waybill-fixture-proj/external/waybill-fixture-dyn/`;
    - one under `…/external/waybill-fixture-outer/external/waybill-fixture-inner/`;
    - one with one extra path outside the tree;
    - one under `/b/waybill-fixture-other/_deps/waybill-fixture-z-src/`, with no record for `waybill-fixture-other`;
    - a CMake record `waybill-fixture-proj` with a version.
  - `sysdeps_paths`: a TheRock manifest at the root, and these renamed libraries:
    - `lib/rocm_sysdeps/lib/librocm_sysdeps_waybill_fixture_up.so.1`, paths under `/b/output/build/third-party/sysdeps/linux/waybill-fixture-up/source/`, with a link `libwaybill-fixture-up.so` sorting first;
    - one with paths in two sysdeps directories (no name).

    US4's scenario 2 (a stem with a table row keeps its table name) needs a real row's stem, which fixtures avoid. It is covered by `tests/rocm_versions_graph.rs`'s existing sysdeps tree, re-run unchanged, plus a unit test in `join.rs` with a row's stem and a conflicting `sysdeps_dir`.
  - `no_inputs`: a control with none of these.
- [x] T007 Save every tree's baselines **before any production change**, at `b677be48` with only the test file added. Regenerate twice and confirm the results are identical (determinism). Copy them outside the repository for later comparison. Write the per-tree predicted change in `predictions.md`.

## Phase 3: User Story 1, listed binaries are contained (P1) 🎯 MVP

**Goal**: 0 listed binaries carry `unowned-binary`. Each is contained in its lister in three formats.
**Independent test**: the `listed_*` trees against `contracts/containment.md`.

- [x] T008 [US1] In `waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs`, change `add_file_package_edges` into `file_package_owners(entries, attributions) -> (FilePackageOwners, FilePackageContainment)`, with the same selection and a different output (research R10, FR-018):
  - It returns, for each owned file (keyed by PURL and source path), its owner PURLs, and adds **no** `depends`.
  - `FilePackageEdges` becomes `FilePackageContainment { added, ambiguous }`.
  - C225's key `file-package-edges` becomes `file-package-containment`; update its writer and the mapping document's C225 row.
- [x] T008b [US1] Create `waybill-cli/src/scan_fs/package_db/installed_lib/contain.rs` with `pub(crate) fn contain_listed(entries: &mut Vec<PackageDbEntry>, owners: &FilePackageOwners, root: &Path) -> ContainCoverage`:
  - Take each binary file entry's owners: the records `owners` gives it (FR-018) and every C227 lister whose list holds its `source_path` or an `extra_source_paths` entry. The union is keyed by owner PURL, so a record that is also a C227 lister counts once.
  - Set `parent_purl` to the first owner, and clone the entry for each further owner (spec 1536).
  - Skip entries whose `parent_purl` is already set.
  - Return counts: contained by record, contained by C227 lister, contained by both, several owners, skipped as already contained.
- [x] T009 [US1] In `waybill-cli/src/scan_fs/mod.rs`, keep `file_package_owners` where `add_file_package_edges` ran (`:892`), carry its owners map, and call `contain_listed` after `binary::owned::attach` and before the licence attach (research R8). Log one INFO line with the counts.
- [x] T009b [US1] In `waybill-cli/src/resolve/scope_propagation.rs::shipped_packages` (spec 1713 FR-019), also take each runtime file component's container (`parent_purl`) as a shipped package, beside the targets of its edges. Extend `s1713_a_package_with_a_shipped_file_is_not_development` with a contained file and no edge. Re-check `cmake_link_attach::depended_on`'s unit tests (research R10).
- [x] T010 [US1] In `waybill-cli/src/generate/orphan_reason.rs`, add `OrphanReasonCode::ContainedInOrphan` (`contained-in-orphan`) and `UnrecordedVendoringProject` (`unrecorded-vendoring-project`).
  - `ContainedInOrphan` applies to a component with `parent_purl` whose container's node is unreachable. It is decided before the binary-derived fallback; `test-data-binary` keeps precedence for files under test data (research R3).
  - `UnrecordedVendoringProject` applies to an unreachable component with `waybill:source-mechanism` `vendored-tree-build` and no container. It uses that emitted value, with no internal key. (Revised at T018: no tree component is created, so the arm reads the build's internal `waybill:vendoring-project`.)
  - Add both to `as_str`, the counts and the tally.
  - Unit tests: a nested component under an unreachable container; one under a reachable container (no reason); a nested component under test data.
- [x] T011 [US1] Documentation and catalog:
  - `docs/reference/sbom-format-mapping.md` C45: add both values to the enum list.
  - Check `waybill-cli/src/parity/extractors/` for a closed C45 value list and extend it.
  - Note in the mapping document's C227 row that the lister now contains the binary.
- [x] T012 [US1] Assertions in `tests/listed_binary_ownership.rs` for US1's scenarios 1–5:
  - CycloneDX: the nested `bom-ref` `<file>#<lister>`, and the file absent from the top level;
  - SPDX 2.3: `CONTAINS`;
  - SPDX 3: `contains`;
  - no `waybill:orphan-reason` under a reachable lister, `contained-in-orphan` under an unreachable one;
  - two copies, and two `CONTAINS`, for `listed_twice`;
  - edges into and out of a now-nested binary: a program's link edge to a listed library resolves in CycloneDX to the library's nested `bom-ref`, and in SPDX 2.3 and 3 to its package. The listed program's own outgoing edges keep their targets;
  - **graph parity:** the root's outgoing dependency edges have the same count in the three formats, resolving SPDXIDs and IRIs to names first. That is the topology check; `sbom parity-check` compares annotations only. Each nested binary's outgoing `dependsOn`/`DEPENDS_ON` count also matches across formats;
  - `sbom parity-check` on the three documents reports no new annotation gap against the tree's baseline;
  - `unowned-binary` unchanged on the unlisted binary.
- [x] T013 [US1] Run the full `cargo nextest run --workspace --no-fail-fast`, and list every failing suite against T004. Expected:
  - the suites with C227 listings;
  - those whose records attribute binaries through spec 1705's edge (`rocm_versions_graph`, `llvm_runtime_ownership`, `shipped_binaries_complete`, `pkgconfig_cmake_versions`, `binary_hashes_version_files` and others: T004 lists them);
  - tests that assert a file → package edge, which change to containment by design.
  - Regenerate the predicted ones (`llvm_runtime_ownership`, `rocm_versions_graph`) with their update variables.
  - Write `measurements/check_containment_diff.py` and check each regenerated file with it: every change must be a component moving under its lister, its `bom-ref` gaining `#<lister>`, a `CONTAINS`/`contains` relationship added, or an orphan reason removed or changed to `contained-in-orphan`.
  - An unpredicted suite is investigated before regenerating.

## Phase 4: User Story 2, pkg-config link names (P2)

**Goal**: files a `.pc` file's `-l` names are attributed to the record, whatever their binary role.
**Independent test**: `pc_link_names` against `contracts/pkgconfig-link-names.md`.

- [x] T014 [P] [US2] In `waybill-cli/src/scan_fs/package_db/installed_lib/pkgconfig.rs`:
  - define `pcfiledir` as the `.pc` file's directory before expanding;
  - parse `Libs:` into `libs: Vec<LinkName { dirs, name }>` (`-L` and `-l`, attached or separated, quote-aware, as the reader splits other fields);
  - ignore `Libs.private`;
  - keep a `Libs:` line's link names only when it names exactly one library (FR-004a); the in-tree check is T015's.

  Unit tests: two-variable `libdir`, `${pcfiledir}/../..`, a separated `-L dir`, an undefined variable (it attributes nothing), and `Libs.private` ignored.
- [x] T015 [US2] In `waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs`, add `link_names: Vec<(PathBuf, String)>` to `Live`, resolved against the scan root, with directories outside the root dropped.
  - In `match_binaries`, add a second match: a candidate path (source or alias) equal to `<dir>/lib<name>.so`, `lib<name>.so.<digits…>` or `lib<name>.a`, **whatever `binary_role`**.
  - Record-name matching keeps its shared-library filter.
  - FR-004a: a line naming more than one library with a file in the tree attributes nothing. A file a record already attributes by name or exported target is not attributed again by `-l`. Unit tests for both: the `mpfr`/`gmp` shape, and a line whose second `-l` has no file in the tree.
  - Unit tests: an executable `.so`, a `.a`, a link alias, and two records naming one file.
- [x] T016 [US2] Assertions for US2's scenarios 1–5, and the edge cases: `-L` outside the root, undefined variable, a file reached both by `-l` and by record name (listed once). Run the full nextest; regenerate the predicted suites with a normalised check; investigate any unpredicted suite.

## Phase 5: User Story 3, vendored-tree builds (P2)

**Goal**: a build lying wholly in one vendored-tree chain is contained in the vendoring project's record, and keeps its nested tree identity.
**Independent test**: `vendored_tree` against `contracts/vendored-tree-builds.md`.

- [x] T017 [P] [US3] In `waybill-cli/src/scan_fs/binary/embedded_paths.rs`, add `sole_tree: Option<Vec<String>>` to `EmbeddedPathFinding` (data-model).
  - For each compiled, non-toolchain path, compute its chain: the segment before the outermost marker, then each tree.
  - Set `sole_tree` when every such path has a chain and all chains are equal. Header paths are ignored.
  - FR-010a: add `C`, `cp` and `CPP` to `COMPILED`, case-sensitive, with a unit test per suffix and one that `.c` is still C.
  - Unit tests: the Dyninst-shaped chain (with `.C` sources), a nested chain, `_deps/<x>-src`, one path outside the tree (`None`), two different trees (`None`), header-only paths from another tree (ignored), toolchain paths (ignored).
- [x] T018 [US3] Create `waybill-cli/src/scan_fs/package_db/installed_lib/vendored.rs` with `pub(crate) fn vendored_owners(entries, findings, owners, root) -> VendoredCoverage` (revised at T018, clarification: no tree components):
  - **Which builds:** binary file entries (`?file-sha256=`) whose finding has `sole_tree`, uncontained, listed in no C227, and without an owner in `FilePackageOwners`.
  - **The project record:** installed versioned records (`pkg-config`, `cmake-package-version`) whose lowercase name equals the chain's first element, `STOPLIST` excluded. One PURL: add it to `owners` for the build, so `contain_listed` contains it. Several PURLs: count `ambiguous`, contain nothing.
  - **No record:** insert the internal annotation `waybill:vendoring-project` on the build, and add the key to `is_internal_emission_key`. `orphan_reason.rs`'s `UnrecordedVendoringProject` arm reads it (replacing T010's `vendored-tree-build` source-mechanism test).
  - **Wiring:** in `scan_fs/mod.rs`, call it after `owned::attach` and before `contain_listed`; one INFO line with its counts.
- [x] T019 [US3] Unit tests in `vendored.rs`: a qualifying build gets its record; a listed, attributed or pip-owned build is left; two records of the project name with different PURLs contain nothing; no record gives the internal annotation; `STOPLIST` names never match.
- [x] T020 [US3] Assertions for US3's scenarios 1–6 in `tests/listed_binary_ownership.rs` (`vendored` tree): containment in three formats, nested children kept, `unrecorded-vendoring-project` on the `_deps` build, the internal key absent from every document; no containment cycle anywhere (walk every `parent_purl` chain to a top). Run the full nextest; regenerate the predicted suites with a normalised check (`tests/nested_vendored_trees.rs`, `tests/installed_lib_embedded_paths.rs` are candidates for FR-010a's `.C`).

## Phase 6: User Story 4, TheRock sysdeps names from build paths (P3)

**Goal**: renamed sysdeps libraries are named from `third-party/sysdeps/linux/<name>/`; the table is the fallback.
**Independent test**: `sysdeps_paths` against `contracts/sysdeps-naming.md`.

- [ ] T021 [US4] In `waybill-cli/src/scan_fs/binary/embedded_paths.rs`, add `sysdeps_dir: Option<String>`: the unique `third-party/sysdeps/linux/<name>` directory among the compiled paths (unit tests: one, two, none).
  - In `waybill-cli/src/scan_fs/package_db/therock/join.rs::name_sysdeps`, use `SYSDEPS_NAMES` first, and the finding's `sysdeps_dir` only for a stem without a row (FR-011; `dw` stays `libdw` though built in `elfutils/`). Unit test: a row's stem with a conflicting `sysdeps_dir` keeps the table's name.
  - FR-012: T003 measured no dropped row (identical documents), so the stem read is left as it is.
  - The upstream contains the renamed file (records of the upstream name in one version, else the versionless component) instead of the file depending on it, as FR-018 does for spec 1705's other edge. Route it through `contain_listed`'s owners map.
  - `join` already receives `findings`.
- [ ] T022 [US4] Assertions for US4's scenarios 1–3. Run the full nextest; regenerate the predicted suites (`tests/rocm_versions_graph.rs`) with a normalised check.

## Phase 7: Polish & cross-cutting

- [ ] T023 Extend `s1714_probe` with `sole_tree` and `sysdeps_dir`. Run it over the SDK's 179 base files, and append the after-table to `measurements/probe.md`.
- [ ] T024 Corpus regeneration, early: push, then run `gh workflow run public-corpus.yml -f branch=1714-listed-binary-ownership -f regen_goldens=true`.
  - Predict 0 changed goldens (research R7).
  - Check that `scanned commit:` equals the branch head.
  - Record the result in `measurements/goldens.md`.
- [ ] T025 SDK after-run without `--root-name`, against `predictions.md`. Record in `measurements/sdk-after.md`:
  - SC-001 to SC-005, each held or failed;
  - a normalised diff against T001: components compared by PURL plus container, with nesting walked and `bom-ref` chains masked;
  - sizes (SC-008).
- [ ] T026 Schema validation of T025's documents and of this spec's fixture documents:
  - CycloneDX against the official 1.6 and 1.7 schemas, each with its real `spdx.schema.json` (1.6 directory holding only 1.6's files);
  - SPDX 2.3 against the vendored schema, with `creationInfo` unmasked for baselines;
  - `spdx3-validate` 0.0.5 on the SDK document.

  One positive control each.
- [ ] T027 Timing: base against branch on the SDK, 3 alternating rounds. Record min, median and max of wall, user and sys in `sdk-after.md`.
- [ ] T028 Mutations in `measurements/mutate.py`, each killed by a named test, with results in `measurements/mutations.md`:
  - (a) containment skips submodule listers;
  - (b) a second lister gets no copy;
  - (c) the already-contained check is removed;
  - (d) `contained-in-orphan` is decided after the binary-derived fallback;
  - (e) `pcfiledir` is left undefined;
  - (f) `Libs.private` is read;
  - (g) the `-l` match is restricted to shared libraries;
  - (h) `-L` outside the root is accepted;
  - (i) `sole_tree` accepts a path outside the tree;
  - (j) header paths count toward `sole_tree`;
  - (k) a qualifying build is contained in a record of a different name (the project match is skipped);
  - (l) the vendoring project is matched by substring;
  - (m) `sysdeps_dir` accepts two directories;
  - (n) `sysdeps_dir` is consulted before the table;
  - (o) not applicable: FR-012 was measured unnecessary (T003);
  - (p) a listed or attributed binary with `sole_tree` is given its project as a further owner;
  - (q) `unrecorded-vendoring-project` is given to a build that has a container;
  - (r) a record-attributed file keeps spec 1705's `dependsOn` edge;
  - (s) `shipped_packages` ignores containment;
  - (t) a file whose attributing records disagree on version is contained anyway;
  - (u) `.C` is not a compiled suffix;
  - (v) a `Libs:` line naming two in-tree libraries attributes both;
  - (w) `-l` overrides an attribution by record name.
- [ ] T029 [P] Documentation:
  - `docs/reference/sbom-format-mapping.md`: C45 values (T011, `unrecorded-vendoring-project` revised for T018); a note on C227 and containment;
  - `CHANGELOG.md` `[Unreleased]`;
  - a hand-written `CLAUDE.md` Recent Changes entry. Do **not** run `update-agent-context.sh`: it truncates the hand-written history.
- [ ] T030 Gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Read the positive lines.
  - Check that `git diff --stat b677be48 -- Cargo.lock '*Cargo.toml'` is empty.
  - Check that no new file is git-ignored.
- [ ] T031 Push and open the PR. Its body is built from `specs/1714-listed-binary-ownership/measurements/` and ends with the attribution line. Enumerate every CI job's conclusion.
- [ ] T032 Final corpus run at the PR head, predicting 0 changed goldens. Check that `scanned commit:` equals the head, and record the result in the PR description with `gh pr edit --body-file`, with no commit. *(Ticked in the last commit before the dispatch.)*

## Dependencies

- **Phase 1:** T001 and T002 block the predictions (T004). T003 decides whether FR-012 is implemented (T021).
- **Phase 2:** T005–T007 block every story; baselines must be saved before production code changes.
- **US1** (T008–T013): T008 → T008b → T009 → T009b → T010 → T011, T012 → T013.
- **US2** (T014–T016) is independent of US1; T014 → T015 → T016.
- **US3** (T017–T020) needs T010's `UnrecordedVendoringProject` and T008's pass, because it runs before `contain_listed` and shares its coverage log. T017 → T018 → T019 → T020. T017 can start in parallel with US1.
- **US4** (T021–T022) is independent of US1–US3, apart from the shared `embedded_paths.rs` (sequence T021 after T017).
- **Polish:** T023 after T017 and T021; T024 after US1–US4; T025–T028 after T024 starts; T029–T032 last; T032 is the final step.

## Parallel opportunities

- T014 (pkg-config reader) alongside US1 (T008–T012): different files.
- T017 (`sole_tree`) alongside US1.
- T024's corpus run proceeds in the background during T025–T028.
- T029 documentation alongside T026–T028.

## Implementation strategy

1. **MVP = US1** (T001–T013): 1,432 contradictions removed, with the most existing machinery reused.
2. **US2:** exact attribution from the record's own statement; 6 to 11 files.
3. **US3:** 11 builds, and the cycle rule.
4. **US4:** the smallest change, and dependent on T003.

One PR, as with every spec; the corpus run covers all stories at once.
