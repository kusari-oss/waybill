# Tasks: test payload that installed tests name is test-scoped, and the ROCm SDK's samples and examples are decided

**Input**: `specs/1715-test-payload-scope/` (spec, plan, research R1–R13, data-model, contracts/, quickstart, measurements/).
**Base commit**: `7c14accc` (`main`; the branch changes no production code before T005). Tests are requested by the spec (FR-010, FR-011, SC-001 to SC-008).

**Rules for every task:**
- **Fixtures:** synthetic `waybill-fixture-*` trees only. Build ELF files with `common::installed_lib::elf_with_dynamic(e_type, soname, needed, runpath, rodata)`, with chosen `.rodata`.
- **Every target is a component:** a file a test expects to be scoped, held or listed must be one the scan emits. Kernels and other payload are AMDGPU code objects (`common::installed_lib::amdgpu_code_object`, spec 1682's builder); programs and libraries are `elf_with_dynamic`; file-tier targets are executable scripts. Plain data files get no component, so a test on them would exercise nothing. A tree is recognised as installed by a `.pc` file plus its library, and a program is test-scoped by an installed `CTestTestfile.cmake`, both as `tests/installed_test_scope.rs` does. Never use real package bytes.
- **SDK measurement:** on the local sha256-verified copy (`scratchpad/rocm-local/vol/sdk`). Only counts, names and root-relative paths are committed.
- **Predictions first:** write every count down before its run, mark it held or failed, and explain each failure. A prediction may model; a measurement asks the binary.
- **Python:** run as `python3 -I -B`. Never pipe a check through `head`. Restore mutations with `cp`, and check with `cmp`.
- **Code:** exhaustive matches on every extended enum (`TestRule`). No new `unwrap` outside `#[cfg(test)]`. No new Cargo dependency.
- **Fixture names:** never put `prof` in a fixture file name. Before each commit, check that `git ls-files --others --ignored --exclude-standard waybill-cli/tests specs/1715-test-payload-scope` lists nothing new.
- **Other suites:** after each story, run the full `cargo nextest run --workspace --no-fail-fast --color never`. List every failing suite against T011's predictions.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`.
- **No commit after the final corpus run.** Tick every task before dispatching it, and record its result in the PR description.

## Phase 1: Setup

- [x] T001 Build the base binary at `7c14accc` as `target/release/waybill-base-1715`, after confirming that `git diff --stat 7c14accc HEAD -- waybill-cli/src waybill-common` is empty. Scan the SDK in three formats without `--root-name`, and write `specs/1715-test-payload-scope/measurements/base.md`:
  - sizes per format;
  - the C226 value, and the count of each C62 value on file components;
  - the runtime file components in `share/hip/catch_tests` (expect 61), `share/rocrtst` (expect 273), `libexec/hipblaslt-samples` (41) and `share/rocprofiler-systems/examples` (27);
  - `measurements/inputs.jq`'s three counts (expect 3,012, 654, 1,014).
- [x] T002 Create `waybill-cli/tests/test_payload_scope.rs`:
  - a three-format scan harness using `common::installed_lib` (`scan`, `Docs`, `row_all_formats`, `doc_field_all_formats`);
  - baselines in `waybill-cli/tests/fixtures/test_payload_scope/`;
  - `WAYBILL_UPDATE_TEST_PAYLOAD_SCOPE` to regenerate.
- [x] T003 Add these trees to `waybill-cli/tests/test_payload_scope.rs`. Every one is recognised (a `.pc` file plus its library), except where stated.
  - **`named_same_dir`:** `share/waybill-fixture-x/fixture_tests/` holds a test program, test-scoped by an installed CTest declaration. Its `.rodata` holds, as separate strings:
    - `waybill-fixture-helper`, a whole string naming a program beside it;
    - `./waybill-fixture-kernel.code`, a path naming a code object beside it;
    - `run waybill-fixture-token now`: a token only. The program `waybill-fixture-token` exists beside it.
    - `waybill-fixture-sub.code.bak`, a string longer than a file name. The code object `waybill-fixture-sub.code` exists beside it, and no `.bak` file does (US1 scenario 5: not reached).
    - Also beside it: the code object `waybill-fixture-kernel.code.bak`, which no string names, and the program `waybill-fixture-lonely`, named by nothing.

    The helper's own `.rodata` names the code object `waybill-fixture-nested.code` (scenario 2).
  - **`named_by_segment`:** the `rocrtst64` shape, where the program's file name differs from its source segment. `bin/waybill-fixture-kit64` is test-scoped. Its `.rodata` holds the compiled-source path `/b/waybill-fixture-proj/waybill-fixture-kit/suites/main.cpp` and the whole strings `kern.hsaco`, `waybill-fixture-tool` and `libwaybill-fixture-x.so`. Files, kernels as code objects:
    - `share/waybill-fixture-kit/gfxa/kern.hsaco` (reached by its segment);
    - `share/waybill-fixture-elsewhere/kern.hsaco`, different bytes (not reached);
    - `bin/waybill-fixture-tool`, a runtime program (not reached: `bin` is a layout name);
    - `lib/libwaybill-fixture-x.so` (not reached).

    A second test program, `bin/waybill-fixture-suite2`, has a compiled-source path under `/b/lib/` and `/b/src/` and names `libwaybill-fixture-x.so`. The `lib`, `src` and `build` segments never qualify, so it is not reached either.

    A third test program, `bin/waybill-fixture-solo`, has sources only under `/b/waybill-fixture-proj/other/` and names `solo.hsaco`. The code object `share/waybill-fixture-solo/solo.hsaco` is not reached: the program's file name is not a source segment (FR-003, "Not these").
  - **`runtime_holds`:** a test program in `share/waybill-fixture-r/fixture_tests/` names `a.bin`, `b.so` and `c.bin` beside it. `a.bin` and `c.bin` are code objects; `b.so` is a library.
    - A runtime program in the same directory names `a.bin`: held.
    - A runtime program elsewhere links `b.so` (`DT_NEEDED`, with a `RUNPATH` that resolves it): held.
    - A runtime library in `lib/waybill-fixture-r2/` names `c.bin` and has its own `lib/waybill-fixture-r2/hsaco/c.bin`: RDC's shape (R3). The test's `c.bin` is reached, and the runtime library's is not.
  - **`helper_chain`:**
    - a test program names helper A, A names B, and B names A (a cycle); all are programs;
    - separately, a test program names C, and C names D, which a runtime program in that directory names: D is held, C is reached;
    - a cycle with a runtime member stays runtime.
  - **`copies`:** a named code object, and the same name and bytes, unnamed, in another directory, neither contained. The deduplicator keys on name, version, container and content hash (`deduplicator.rs:192`), so they are one component with two paths. It stays runtime under the all-paths rule, as the spec's edge case states. Two contained copies, which stay separate components sharing a PURL, are covered by a unit test in T013.
  - **`examples`:**
    - `libexec/waybill-fixture-samples/` with two programs;
    - `share/waybill-fixture-x/examples/` with one program and one executable script (file tier);
    - `share/doc/waybill-fixture-x/` with text only;
    - a sample a runtime program links (held);
    - a sample a test program names (Test wins, `named-by-test`);
    - a program in `share/waybill-fixture-y/Examples/` (case-insensitive; its own directory, because on a case-insensitive filesystem `Examples/` and `examples/` are one) whose `.rodata` names, through its source segment, a code object in `share/waybill-fixture-e3proj/` (`named-by-example`).
  - **`examples_unrecognised`:** the same `examples/` directory in a tree with no `.pc` file: unchanged.
  - **`no_inputs`:** a recognised tree with a test program naming nothing. Its C226 must stay byte-identical (FR-010).
- [x] T004 Save every tree's baselines **before any production change**, at `7c14accc` with only the test file added. Regenerate twice and confirm the results are identical (determinism). Copy them outside the repository for later comparison.

## Phase 2: Foundational (the reading; no document may change)

- [x] T005 [P] Create `waybill-cli/src/scan_fs/binary/file_names.rs` (`contracts/naming-rule.md`, binary tier):
  - `Strength { Whole, PathSegment }`;
  - `named(region: &[u8], tree_names: &HashSet<String>, own_name: &str) -> BTreeMap<String, Strength>`;
  - the constants `NAMES_FILES_KEY = "waybill:names-files"` and `COMPILED_SOURCE_DIRS_KEY = "waybill:compiled-source-dirs"`.

  Unit tests:
  - whole string;
  - a path's last segment;
  - a token inside a longer string rejected;
  - a substring (`a.code` in `a.code.bak`) rejected;
  - a path containing whitespace rejected;
  - non-UTF-8 chunks skipped;
  - the binary's own name dropped;
  - a name found both ways keeps `Whole`;
  - a name not in `tree_names` dropped.
- [x] T006 [P] In `waybill-cli/src/scan_fs/binary/discover.rs`, collect `Discovered.tree_names: HashSet<String>`: the base name of every regular file the walk visits after the claimed-path skip. Unit test on a tempdir.
- [x] T007 [P] In `waybill-cli/src/scan_fs/binary/embedded_paths.rs`, add `compiled_source_dirs: BTreeSet<String>` to `EmbeddedPathFinding`: the directory segments of every compiled, non-toolchain source path, de-duplicated. Unit tests: compiled paths give their segments; header and toolchain paths give none; a file name is never a segment.
- [x] T008 In `waybill-cli/src/scan_fs/binary/mod.rs`, beside spec 1706's `EVIDENCE_KEY` insertion, call `file_names::named` on `scan.string_region` against `tree_names`. When the result is non-empty, insert `NAMES_FILES_KEY` (an object of name to `"W"`/`"P"`) and `COMPILED_SOURCE_DIRS_KEY` (a sorted array from the binary's finding, empty when none).
  - **Thread** `tree_names` from `discover_binaries` to that loop.
  - **Internal keys:** add both to `waybill-cli/src/generate/root_selector.rs::is_internal_emission_key`, and extend its unit test.
  - **Cover every path:** check each place a file-level binary component is built (ELF/Mach-O/PE, copies folded by spec 1709, aliases), so a folded copy keeps the annotations.
- [x] T009 Commit the probe as the `#[ignore]` test `s1715_probe` in `waybill-cli/src/scan_fs/binary/probe_1715.rs`, registered with `#[cfg(test)] mod probe_1715;` in `binary/mod.rs` (R12).
  - **Inputs:** `S1715_ROOT`, `S1715_ALL` (every binary path, for the tree's names), `S1715_PROGRAMS` and `S1715_OUT`.
  - **Per program:** it calls `scan::scan_binary`, `file_names::named` and `embedded_paths::extract`, and writes `program\tnamed\tsegs`, the format `measurements/predict_reach.py` reads (`name:W` or `name:P`, comma-separated). Add a fourth column, `needed`, with `BinaryScan::imports`.
  - **Run it** over `inputs.jq`'s test and runtime lists (`quickstart.md`), then `predict_reach.py`.
  - **Record** in `measurements/probe.md`. It must reproduce research: 330 files reached (58 catch_tests, 270 rocrtst, 2 already scoped), 0 held, 30 not named. Any difference is explained before T011.
  - **FR-002's count:** the names a test-scoped program names (W or P) that match more than one file in the tree, from this run (research: 10 on the SDK, the rocrtst kernels at 27 each and `gpuReadWrite_kernels.hsaco` at 51). Corpus: 0, as no corpus target has a test-scoped binary (R10).
- [x] T010 Run the full `cargo nextest run --workspace --no-fail-fast --color never`. Every baseline must be byte-identical, including T004's: the reading writes only internal keys. Scan the SDK with this build and compare it with T001, masking serial, timestamp and version. It must be identical, which proves that no internal key leaked.
- [x] T011 Write `specs/1715-test-payload-scope/measurements/predictions.md` before any rule exists:
  - **SC-001, SC-002:** commit `predict_reach.py`'s per-file output as `measurements/predicted-reach.tsv` (file, arm, namer). Map it to components: 58 catch_tests and 246 rocrtst PURLs.
  - **FR-007:** the 30 `not-named` paths.
  - **SC-004:** the 68 sample and example components, and the 14 installed-library records with a sample path, which stay runtime (R7).
  - **SC-005:** `kept-runtime` empty.
  - **C226:** the predicted SDK value, in full.
  - **SC-006, committed baselines:** read each test-scope suite's tree builders for `.rodata` strings that equal a file the same tree writes. Also find recognised trees holding binaries or scripts under example, sample, doc or bench directories, with `grep -rn` across `waybill-cli/tests/*.rs`: `installed_test_scope`, `catch_discovery_scope*`, `test_runner_evidence`, `rocm_versions_graph`, `listed_binary_ownership`, `llvm_runtime_ownership`, `shipped_binaries_complete`, `installed_tree_licences`, and any other the grep finds. List each predicted change, or 0. Corpus: 0 (R10).
  - **SC-008:** each format's size, +0.2% or less, and wall time within noise.

## Phase 3: User Story 1, a file an installed test names is test payload (P1) 🎯 MVP

**Goal**: SC-001 and SC-002: 304 SDK components become `named-by-test`, and the 30 left are listed.
**Independent test**: the `named_same_dir`, `named_by_segment`, `runtime_holds`, `helper_chain`, `copies` and `no_inputs` trees, against `contracts/naming-rule.md` and `contracts/wire.md`.

- [x] T012 [US1] In `waybill-cli/src/scan_fs/test_scope.rs`:
  - add `TestRule::{NamedByTest, InstalledExampleDirectory, NamedByExample}` with their `c62()` values;
  - add `scope()`: `Development` for the two example rules, `Test` for the rest;
  - add `TestRule::NAMING`;
  - `apply`'s assignment uses `rule.scope()`.
  - **Byte identity:** `TestRule::ALL` (always listed in C226) stays unchanged.
  - **SPDX 3 purpose:** `scoped_by_this_feature` also accepts `named-by-test` (wire.md). Unit test: a component scoped `named-by-test` is `scoped_by_this_feature`, and one scoped `installed-example-directory` is not.
- [x] T013 [US1] Create `waybill-cli/src/scan_fs/test_scope/naming.rs` (`mod naming;` in `test_scope.rs`) with `Index`, `reaches`, `closure` and `NamingOutcome` (data-model, `contracts/naming-rule.md`).
  - **Shared definitions:** `LAYOUT` and `BUILD_TREE` constants with the R2 citation. The target filter (`Kind::BinaryFile`/`FileTier`, no scope, not truncated, not OS-owned) is the existing `kind`, `os_owned` and truncation check, made shareable rather than copied.

  Unit tests:
  - same directory;
  - same directory blocked in `bin`;
  - segment reach;
  - segment blocked for each of `lib`, `src` and `test`;
  - all-paths, with a partial reach scoping nothing;
  - two components sharing a PURL (contained in different packages), one reached and one not: neither is scoped (spec 1705's rule, I1);
  - held by a runtime namer;
  - held by a runtime dependent;
  - RDC's shape not held;
  - helper chain;
  - cycle;
  - cycle with a runtime member;
  - Test beats Development for one target in one closure. *Done differently:* each closure carries one scope, and the Test closure (step 2) runs before the example steps, so a target both reach takes Test. This is tested in `test_scope`'s `s1715_examples_are_development_unless_a_rule_or_evidence_says_otherwise` and the `examples` tree;
  - records, OS-owned and truncated components never targets;
  - deterministic output order.
- [x] T014 [US1] In `waybill-cli/src/scan_fs/test_scope.rs::apply`:
  - take `relationships: &[Relationship]`;
  - after the per-component loop, run step 2 (`closure` with Test-scoped namers, `NamedByTest`);
  - add its count to `scoped`;
  - add `not_named` and `kept_runtime` to `TestScopeCoverage`.

  In `wire()`:
  - list `NAMING` rules in `scoped` only when non-zero;
  - add `not-named` and `kept-runtime` only when non-empty;
  - return `Some` when any of these is present.

  Update the one call site in `waybill-cli/src/cli/scan_cmd.rs` (`:6039`) and the existing unit tests' calls. Unit test: `wire()` of a coverage with no new rule equals the pre-change string, byte for byte.

  **Diagnostics (SC-005):** emit one DEBUG event per decision under target `waybill::test_scope::naming`, so the run can be checked against the prediction without a model:
  - `scoped`, with `{path, by, arm, rule}`;
  - `held`, with `{path, by, evidence: name|dependent}`;
  - `not-named`, with `{path}`.

  Paths are root-relative, and `arm` is `same-directory` or `source-segment:<segment>`.
- [x] T015 [US1] Assertions in `waybill-cli/tests/test_payload_scope.rs` for US1's scenarios 1–5 and the edge cases, in three formats.
  - **Positive control first:** every target T003 names (scoped, held or listed) is present as a component in each format. A test of a scope on a missing component fails here, not silently later.
  - **CycloneDX:** `scope: excluded`, with C62 `named-by-test`.
  - **SPDX 2.3:** the inverted test relationship, as `installed_test_scope.rs` asserts it.
  - **SPDX 3:** the `LifecycleScopedRelationship` with `test`, and `software_primaryPurpose: test` with the role kept as additional purpose.
  - **C226:** `scoped.named-by-test`, `not-named` (`waybill-fixture-lonely`, `waybill-fixture-token`, `waybill-fixture-kernel.code.bak`, `waybill-fixture-sub.code`) and `kept-runtime`.
  - **Internal keys:** neither appears in any document.
  - **`copies`:** the merged component stays runtime, as the spec's edge case states. If the scan shows otherwise, stop and explain before amending anything.
  - **`no_inputs`:** byte-identical to its T004 baseline.
  - **Parity:** `sbom parity-check` on each tree's three documents reports no new gap.
- [ ] T016 [US1] Run the full nextest and list failing suites against T011. Write `measurements/check_scope_diff.py`. Every change must be one of:
  - a predicted component gaining scope, C62 and SPDX 3 purpose;
  - its SPDX 2.3 relationship type;
  - C226's new keys.

  Regenerate only the predicted suites, with their update variables, and check each with the script. Investigate an unpredicted suite before regenerating it.
- [x] T017 [P] [US1] In `docs/reference/sbom-format-mapping.md`, add the three C62 values and C226's `not-named` and `kept-runtime` keys. Check `waybill-cli/src/parity/extractors/` for a closed C62 or C226 value list, and extend it.

## Phase 4: User Story 2, the gtest pair's missing edge (P2)

**Goal**: SC-003. The cause is recorded, with no rule (FR-009 as amended).
**Independent test**: the probe's `needed` and `named` columns for the three `rdctst_tests` files.

- [x] T018 [US2] Run `s1715_probe` over `share/rdc/rdctst_tests/{rdctst,libgtest.so.1.14.0,libgtest_main.so.1.14.0}`. Record in `measurements/rdctst.md`:
  - `DT_NEEDED`, `RUNPATH` and names;
  - research R4's claims, each held or failed.
- [x] T019 [US2] Add a tree `unlinked_neighbour` to `waybill-cli/tests/test_payload_scope.rs`: a test program and a library beside it that it neither links nor names. Assert the library stays runtime in three formats. It guards against a directory rule reaching it later.

## Phase 5: User Story 3, samples and examples are development code (P3)

**Goal**: SC-004. The 68 SDK programs become `Development`, with C62 `installed-example-directory`.
**Independent test**: the `examples` and `examples_unrecognised` trees, against `contracts/example-directories.md`.

- [x] T020 [US3] In `waybill-cli/src/scan_fs/test_scope.rs::apply`, add step 3, then step 4 (`contracts/naming-rule.md`, order):
  - **Step 3, the directory rule:** under `inputs.installed_tree.path_rules()`, a target whose every root-relative source path has a segment in `cmake::projects::EXAMPLE_DIRS` (lowercased) or ending in `-samples`/`-examples` becomes `Development` with `InstalledExampleDirectory`. Candidates held by FR-004 go to `kept-runtime`; the evidence considered is from components that stay runtime and are not candidates.
  - **Step 4:** `closure` with namers = step 3's components, scope `Development`, `NamedByExample`.

  Unit tests:
  - case-insensitive names;
  - `-samples` and `-examples`;
  - an installed-library record with a sample path stays runtime (R7);
  - a not-recognised tree is a no-op;
  - a sample a test names keeps Test;
  - a held sample;
  - a doc directory without file components changes nothing.
- [ ] T021 [US3] Assertions for US3's scenarios 1–2 and step 4 in `waybill-cli/tests/test_payload_scope.rs`:
  - **CycloneDX:** `scope: excluded` with C62 `installed-example-directory` or `named-by-example`.
  - **SPDX 2.3:** the Development relationship form the existing rules use.
  - **SPDX 3:** the `LifecycleScopedRelationship` with `development`, and no `test` purpose.
  - **Unrecognised tree:** `examples_unrecognised` is byte-identical to its T004 baseline.

  Then run the full nextest and regenerate the predicted suites with `check_scope_diff.py`.

## Phase 6: Polish & cross-cutting

- [ ] T022 Corpus regeneration, early: push, then run `gh workflow run public-corpus.yml -f branch=1715-test-payload-scope -f regen_goldens=true`. Predict 0 changed goldens (R10). Check that `scanned commit:` equals the branch head, and record the result in `measurements/goldens.md` with the committed-baseline changes from T016 and T021.
- [ ] T023 SDK after-run without `--root-name`, against `predictions.md`. Record in `measurements/sdk-after.md`:
  - SC-001 to SC-005, each held or failed. Run with `RUST_LOG=waybill::test_scope::naming=debug` and compare the `scoped`, `held` and `not-named` events (path, namer, arm) with `predicted-reach.tsv`, file by file. The namer is the binary's answer, not the model's;
  - a normalised diff against T001: components by PURL, with nesting walked. The only allowed changes are scope, C62, SPDX 3 purpose and C226;
  - sizes (SC-008).
- [ ] T024 Schema validation of T023's documents and of this spec's fixture documents:
  - CycloneDX against the official 1.6 and 1.7 schemas;
  - SPDX 2.3 against the vendored schema;
  - `spdx3-validate` 0.0.5.

  One positive control each.
- [ ] T025 Timing: base against branch on the SDK, 3 alternating rounds. Record min, median and max of wall, user and sys in `sdk-after.md`.
- [ ] T026 Mutations in `measurements/mutate.py`, each killed by a named test, with results in `measurements/mutations.md`:
  - (a) tokens accepted;
  - (b) substring match;
  - (c) the same-directory layout exclusion removed;
  - (d) the segment layout exclusion removed;
  - (e) the build-tree exclusion removed;
  - (f) the runtime-namer hold removed;
  - (g) the runtime-dependent hold removed;
  - (h) one pass instead of a fixed point;
  - (i) any-path instead of all-paths;
  - (j) FR-006 applied to records;
  - (k) FR-006's installed-tree gate removed;
  - (l) step 3 before step 2;
  - (m) the binary's own name kept;
  - (n) `not-named` and `kept-runtime` always emitted;
  - (o) the same-PURL rule removed.

  Restore with `cp` and check with `cmp`, then rebuild before the next mutation.
- [ ] T027 Write the hand-written `CLAUDE.md` "Recent Changes" entry for 1715 (do not run `update-agent-context.sh`) and the `CHANGELOG.md` `[Unreleased]` entry, with SDK figures. Re-read `spec.md` for statements T009 to T023 made false, and amend each with a note.
- [ ] T028 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Show the `Summary` and doctest lines.
- [ ] T029 Open the PR (`Refs #1913`, `Refs #1896`). Its body lists predictions against results, the spec amendments and the corpus result, and ends with the attribution line. After the user lands it, sync `main`, delete the branch, and comment on #1913 and #1896.

## Dependencies

- **Setup:** T001–T004 run in order. T004 must precede T005.
- **Foundational:** T005, T006 and T007 are parallel. T008 needs all three. T009 needs T005, T007 and T008's wiring of names. T010 needs T008. T011 needs T009 and T010.
- **US1:** needs Phase 2. T012 → T013 → T014 → T015 → T016; T017 is parallel with T015.
- **US2:** needs T009 (the probe) only, so it can run beside US1.
- **US3:** needs T014 (the `apply` structure, closure and wire).
- **Polish:** T022 can start after T016. T023–T026 need T021. T027 → T028 → T029.

## Parallel examples

- **Phase 2:** T005 (`file_names.rs`), T006 (`discover.rs`) and T007 (`embedded_paths.rs`) touch different files.
- **US1 and US2:** T017 (docs) beside T015, and T018/T019 beside T013–T016.

## Implementation strategy

- **MVP:** Phases 1–3 (US1). They deliver the 304 components and the listing, and are a shippable increment on their own.
- **Then** US2 (a record and a guard), then US3, then Polish.
- **Stop points:** T010 is a hard stop if any document changes from the reading alone. T009 is one if the probe does not reproduce the research figures.
