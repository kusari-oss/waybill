# Tasks: ROCm's shipped components have versions, and the graph reaches them

**Input**: `specs/1705-rocm-versions-graph/` (spec, plan, research, data-model, contracts/document.md, quickstart)
**Base commit**: `0328ccb0`. Tests are requested by the spec (SC-001 to SC-007).

**Rules for every task:**
- **ROCm stays in CI.** ROCm artifacts are fetched and scanned only in `kusari-sandbox/waybill-fixture-therock-sdk` CI, never locally. Only small text results (step summaries, JSON reports) are read back.
- **Fixtures are synthetic.** Fixture names are `waybill-fixture-*`, and no host path goes in a committed file.
- **Shell and Python hygiene.** Never pipe a check through `head`. Run Python as `python3 -I -B`.
- **Mutations.** A mutation or throwaway edit is reverted with `cp` and checked with `cmp`, and its edit must compile. The mutation script treats any compile error as a failed mutation.
- **Predictions.** Every count is predicted in the measurement file before the run that measures it, then marked held or failed.
- **Exhaustive matches.** Every `match` on `Reason`, `Loss`, `ReasonCode` and the lifecycle-scope derivation stays exhaustive.
- **Baselines** are saved at the base source and compared byte for byte.

## Phase 1: Setup

- [x] T001 Build the base-commit release binary from a separate worktree at `0328ccb0` as `target/release/waybill-base-1705`. Record the commit, toolchain and OS in `specs/1705-rocm-versions-graph/measurements/environment.md`.
- [x] T002 In the fixture repository, add `census/rocm_1705.py` (Python 3 stdlib, `-I -B`) and `.github/workflows/census-1705.yml`, with inputs `waybill_ref` and `base_ref`, modelled on `measure-full.yml` and `measure-wheels.yml`. This is a push to the public fixture repository's `main`, as every earlier census was. It builds waybill at the ref, scans the pinned SDK tarball and the core, libraries and devel nightly wheels (the wheels unpacked, as `measure-wheels` does; each wheel pinned by URL and sha256, as the SDK tarball is), and writes a JSON report and a step summary with, per tree:
  - (a) components versioned, versionless and commit-pinned;
  - (b) C225's embedded-path outcomes;
  - (c) linkage edges ending at a versionless file component whose path a versioned package lists, and per such file the incoming-edge count and the package's;
  - (d) bundled trees beside a same-named installed record, with the evidence available beyond the name: shared defined symbols, version strings, build paths;
  - (e) scoped components with unscoped nested components, per scope;
  - (f) per `librocm_sysdeps_*` file: whether an exported target, or pkg-config through a link name, reaches it, and its symbol versions;
  - (g) the TheRock manifest's location in each tree, its submodules, how many binaries' embedded source paths contain each `/<submodule_path>/` (FR-008's match), and how many paths match none;
  - (h) per submodule, the installed records the binaries under it belong to (one, several or none: FR-007's three cases).

## Phase 2: Foundational — measure at the base commit (blocks every story)

No source file under `waybill-cli/src` changes in this phase.

- [x] T003 FR-001: write the predictions for (a) to (g) in `measurements/baseline.md`. Then dispatch `census-1705.yml` with `waybill_ref=0328ccb0` and `base_ref=0328ccb0`, and record the measured counts beside them, marked held or failed, with the run ID.
- [x] T004 FR-002: write `measurements/manifest.md`:
  - the manifest's fields in the SDK and in each wheel, and where it sits in each;
  - per submodule, the binaries whose paths fall under it;
  - per submodule, FR-007's case (same project, several projects, no record) from (h), with the records named;
  - the predicted fall in C225 `no-versioned-match`, and the paths that match no submodule.
- [x] T005 FR-003: write `measurements/sysdeps.md`. Per renamed library, record what reaches it (exported targets, pkg-config through a link name, or neither) on the SDK and on each wheel. Decide which, if any, need a rule specific to the renamed libraries (research R2), and what evidence that rule may use.
- [x] T006 FR-004: write `measurements/bundled.md`. Per bundled tree beside a same-named record, record the evidence beyond the name. Decide the join rule, or decide that only a candidate is recorded.
- [x] T007 FR-005: write `measurements/native-audit.md`. From the vendored schemas, pick and cite the field for each of: a component's source (repository and commit), the file → package edge, the inherited scope, and the ROCm release (research R4).
- [x] T008 FR-006: write `measurements/split.md`, confirming or revising research R5. **If the split changes, stop and report before any code.**
- [x] T009 Save baselines at the base source in `waybill-cli/tests/fixtures/rocm_versions_graph/`, through `waybill-cli/tests/rocm_versions_graph.rs` with an update switch (three formats, warnings, status). The trees:
  - #1894's install prefix (exported targets, a versioned config, a linking binary);
  - a renamed library: `lib/rocm_sysdeps/lib/librocm_sysdeps_waybill-fixture-z.so.1` with exported targets naming it, and one known only through pkg-config with a link-name alias;
  - #1893's install prefix (a test binary with a nested bundled tree);
  - a TheRock-shaped prefix: a synthetic `share/therock/therock_manifest.json` with two `waybill-fixture-*` submodules, one binary whose embedded paths lie under a submodule's path, and one installed record under a submodule's path;
  - a bundled tree beside a same-named record;
  - a control tree with none of these.

  Then write `measurements/goldens.md` (FR-014): every format and corpus golden predicted to change, each with its reason. Expected: those with exported targets plus a linking binary (US3); those with a scoped container holding nested components (US5); none from US1, since no corpus target has TheRock's manifest. Grep the goldens for each shape rather than assuming.

  Commit phase 2 with no source change.

## Phase 3: User Story 3 (and most of US2) — following an edge from a binary reaches the versioned package (P1)

- [x] T010 [US3] `waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs`, and wherever spec 1681's file components get their linkage edges: when exactly one package (exported targets or pkg-config) attributes a file, add `DependsOn(file component → package)`. An ambiguous file gets no edge, and its ambiguity is recorded (the existing installed-library coverage row or a new count, decided in T007). Every existing edge stays.
- [x] T011 [US2] Only if T005 found renamed libraries that nothing reaches: a rule over the `librocm_sysdeps_<name>` prefix and the `AMDROCM_SYSDEPS_1.0` symbol versions that adds an upstream component for that name (no version) with its curated CPE, and a file → package edge, recording the evidence.
- [x] T012 [US3] Tests:
  - #1894's tree: `waybill-fixture-tool` → file → `waybill-fixture-core@2.4.0`, in all three formats (parity);
  - an ambiguous file gets no edge;
  - the renamed-library tree reaches `waybill-fixture-z` through its exported target;
  - the control tree is byte-identical to its baseline.

## Phase 4: User Story 1 — what TheRock builds has a pinned identity (P1)

- [x] T013 [US1] `waybill-cli/src/scan_fs/package_db/therock/mod.rs`: a `TheRockCataloger` registered on `therock_manifest.json` (spec 1689 interface; tags measured as in spec 1703; listed in `builtin.rs`). It parses the manifest and emits one component per submodule: the git-submodule reader's forge PURL at `pin_sha`, with path, patches and derivation `therock-manifest`, plus the TheRock component `pkg:github/rocm/therock@<the_rock_commit>`. Its internal facts are the submodule paths and the release. Each new annotation gets its mapping row and extractors in the same change, unless T007 found a native field.
- [x] T014 [US1] `waybill-cli/src/scan_fs/mod.rs`, after installed-library resolution and T015's attribution: FR-007's three cases, decided from the records of the binaries attributed to each submodule.
  - **one record:** merge; the record keeps its PURL and version and gains the repository and pin through T007's field;
  - **several records:** the submodule stays its own component, and each record gains its repository and pin as source;
  - **none:** the submodule stays its own component.

  Each decision is recorded with its evidence.
- [x] T015 [US1] `waybill-cli/src/scan_fs/binary/embedded_paths.rs` and `entry.rs`: the manifest's submodule paths join the set spec 1534 attributes against, so a binary whose embedded paths contain `/<submodule_path>/` as whole segments (longest `submodule_path` wins) is attributed to that submodule's component, or the record it merged into. Unmatched paths are counted.
- [x] T016 [US1] The ROCm release (`rocm_package_version`) recorded at document scope and as a property of the TheRock component, through T007's fields, with mapping rows and extractors for any non-native field, and never as a component version (Clarification 3). Tests that no component's version equals it.
- [x] T017 [US1] Tests on the TheRock-shaped tree:
  - one component per submodule;
  - a submodule whose binaries belong to one record is merged (one component, the record's version, the pin as source);
  - a submodule whose binaries belong to two records stays its own component, and both records carry its pin as source;
  - a submodule matched only by a name and no binary path is never merged;
  - the binary is attributed, including through an absolute build path;
  - a tree without the manifest is unchanged;
  - the tags-consistency test (spec 1703) passes for the new cataloger.

## Phase 5: User Story 5 — what is compiled into a test binary is test too (P2)

- [x] T018 [US5] `waybill-cli/src/cli/scan_cmd.rs`, after the CI- and test-scope passes and before the tier filter and `--exclude-scope`: every component nested under a container with a non-runtime scope, and with none of its own, takes the container's scope and lifecycle scope, with C62 derivation `inherited`. Add `inherited` to the derivation's closed set and the mapping row's value list.
- [x] T019 [US5] Tests:
  - #1893's tree: the gtest tree is `excluded` and `test`, with derivation `inherited`, in all three formats; in SPDX 2.3 it keeps the container's `CONTAINS` and gains the container's non-runtime relationship type toward the same element;
  - a library bundled into a test binary and a runtime binary: each copy carries its own container's scope;
  - `--exclude-scope test` drops the nested tree with its container.

## Phase 6: User Story 4 — a bundled copy is joined only on evidence (P2)

- [x] T020 [US4] `waybill-cli/src/scan_fs/binary/embedded_paths.rs` / `library_identity`: the join rule T006 decided. Where the evidence holds, the bundled tree takes the record's version and records the evidence. Where it does not, the tree stays versionless and records `{candidate, reason}` (a new row with its mapping entry and extractors, or an existing one, per T007). If T008 moved US4 to a second PR, this task records that and is skipped.
- [x] T021 [US4] Tests: a joined tree carries the version and the evidence; a name-only pair is a candidate, never joined.

## Phase 7: After, and polish

- [x] T022 Dispatch `census-1705.yml` with `waybill_ref=<branch head>` and `base_ref=0328ccb0`, and `measure-full` and `measure-wheels` at the branch. Write `measurements/after.md` with SC-001 to SC-005, each against its T003 prediction, held or failed, with run IDs.
- [x] T023 Mutations, recorded in `measurements/mutations.md`. Each must be caught by a test:
  - the file → package edge added for an ambiguous file;
  - the edge omitted;
  - the binary → file edge removed;
  - the release used as a version;
  - a manifest entry merged into an unrelated record;
  - a monorepo merged into one of its records;
  - two components for a merged project;
  - attribution ignoring submodule paths;
  - a bundled tree joined on its name;
  - inherited scope applied to a component scoped already;
  - inherited scope applied to a runtime container;
  - the inherited pass run before the test-scope pass.
- [x] T024 Docs:
  - `docs/architecture/scanning.md` (the TheRock cataloger, the file → package edge, inherited scope, the bundled rule);
  - the mapping rows and values in `docs/reference/sbom-format-mapping.md`;
  - `CHANGELOG.md`;
  - CLAUDE.md's Recent Changes entry, by hand.
- [x] T025 The pre-PR gate through `scripts/gate.sh` with both `--expect` patterns (it includes the mapping-catalog gate in the `waybill` lib target, which fails on a mapping row without extractors), and `git diff 0328ccb0 -- Cargo.lock '*/Cargo.toml'` empty.
- [x] T026 Open the PR: the attribution line, issues #1541 #1894 #1820 #1893 named (`Refs` for any part not fully done), every golden change listed with its reason, and the ROCm counts before and after. Get CI green, reading every job's conclusion.
- [x] T027 Corpus: `gh workflow run public-corpus.yml -f branch=1705-rocm-versions-graph -f regen_goldens=true`. Check the `scanned commit:` line. Every changed golden must be in `measurements/goldens.md`, and any other change is investigated before merging.

## Dependencies

- T002 (the fixture repository's workflow) before T003. Phase 2 blocks every story, and T008 can stop the work.
- US3 (T010 to T012) first: US2 depends on it, and US1's record merge relies on records being reachable.
- US1, US5 and US4 are independent of each other after US3.
- T022 needs every story done.

**Parallel**: T004 to T007 write separate files. T013 can start alongside T010, and T018 alongside T014.

## Implementation strategy

US3 is the smallest change with the largest reach: the 886 edges on `libamdhip64` alone, plus every renamed library with exported targets. US1 adds pins for the 223 unattributed binaries, and US5 scopes the 445 nested trees. All land in one PR unless T008 moves US4 out.
