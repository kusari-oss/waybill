# Tasks: Vendored trees nested inside another vendored tree get their own identity (spec 1687)

**Input**: `specs/1687-nested-vendored-trees/`: spec.md, plan.md, research.md (R1–R6), data-model.md, contracts/wire.md, quickstart.md.

**Tests**: requested by the spec (Testing, SC-005).

**Paths**: `M/` = `specs/1687-nested-vendored-trees/measurements/`; `B/` = `waybill-cli/src/scan_fs/binary/`.

**Constraints for every task:**
- **The ROCm SDK** is measured only in `kusari-sandbox/waybill-fixture-therock-sdk` CI.
- **Python** runs as `python3 -I -B`.
- **Fixtures** use synthetic `waybill-fixture-*` names in the paths.
- **Unwrap in tests:** `#[cfg_attr(test, allow(clippy::unwrap_used))]` on test modules.

## Phase 1: Measure first (FR-001)

- [X] T001 Commit the census:
  - **The probe:** copy the fixture repository's `census/nested_vendored.py` to `M/nested_vendored.py`, byte-identical (check with `cmp`), and run 47251519529's `nested.json` to `M/nested.json` after a privacy grep.
  - **`M/census.md`:** the run, the probe's sha256, and the chain table (grpc > boringssl-with-bazel 607, > protobuf 263, > abseil-cpp 98, > re2 44; timemory > gotcha 4), with the files each appears in. It also records the `BoringSSL` identity strings, and that no version or commit string was found.
- [X] T002 Write `M/join_before.py` (FR-001b). From `M/nested.json`'s ELF records (not archive members) and today's `measure-full` run 47241934329 `branch.cdx.json`, it lists for each file:
  - the bundled components today (evidence `embedded-source-path`, joined by `waybill:source-files`);
  - the predicted set after: every tree in the file's chains, through `BUNDLED_ALIASES` and `BUNDLED_EXCLUSIONS`.

  Write the table into `M/census.md`.
- [X] T003 Confirm the golden prediction (FR-001c, research R1) in `M/census.md`:
  - **The probe on the image:** run it over the `image-postgres16` root filesystem locally (`docker export` into a volume, the probe in `debian:bookworm-slim`, as spec 1685's `corpus_census.py` does) and over the cached corpus trees.
  - **The goldens:** `grep -l 'embedded-source-path\|bundled-source-trees'` over all 28 `cdx.json`.
  - **The prediction:** 0 golden changes, unless the probe finds a nested chain. In that case, list each predicted change.

## Phase 2: Foundation

- [X] T004 Read every vendored directory in `B/embedded_paths.rs::extract` (research R2).
  - **The loop:** no `break` after the first tree.
  - **Each tree:** a marker followed by a name, or `_deps/<x>-src`, gives a tree, which goes into `bundled` or, if listed in `BUNDLED_EXCLUSIONS`, into `bundled_excluded`.
  - **Attribution unchanged:** `matched` package attribution still stops at the first tree.

  Unit tests (`s1687_extract_*`):
  - two and three levels;
  - mixed markers;
  - excluded under kept, and kept under excluded;
  - `_deps/x-src` under `third_party`;
  - header-only nested paths;
  - a single level, unchanged against the spec 1534 tests;
  - the same tree in two chains;
  - a marker with no following name.
- [X] T005 Add `pub(crate) const BUNDLED_ALIASES: &[(&str, &str)] = &[("boringssl-with-bazel", "boringssl")]` to `B/embedded_paths.rs`, with `pub(crate) fn component_name(dir: &str) -> &str`. Each entry's comment cites `census-nested` run 47251519529.
  - **Tests (`s1687_alias_*`):** entries sorted by directory and unique; no entry maps a name to itself; the lookup is case-insensitive.

## Phase 3: User Story 1 — a library vendored inside another vendored library is named (P1) 🎯 MVP

**Goal**: each tree in a chain is a bundled component of the binary, named through `BUNDLED_ALIASES`, with C254 when renamed.
**Independent test**: a synthetic ELF whose `.rodata` holds nested paths carries a bundled component for each tree in all three formats, and the aliased one carries C254.

- [X] T006 [US1] Change `B/entry.rs::bundled_tree_to_entry` to take the component name and the directory names it came from.
  - **purl and name:** set from the component name.
  - **C254 `waybill:bundled-tree-directory`:** inserted into `extra_annotations` when a directory name differs from the component name. Its value is a string for one name, or a JSON array encoded as a string, sorted, for several.
- [X] T007 [US1] In `B/mod.rs`, near the spec 1534 bundled loop (`finding.bundled`, around line 861), group a binary's kept trees by `component_name`, and emit one entry per component name with its sorted directory names. C228's `components` counts emitted entries, so after aliasing.
- [X] T008 [P] [US1] Add catalog row C254 to `docs/reference/sbom-format-mapping.md`, after C253, with its parity extractors in the same change (`waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3}.rs` macro lines and a `mod.rs` `ParityExtractor`, `SymmetricEqual`). Use contracts/wire.md for the text and the Principle V audit.
- [X] T009 [US1] Write integration tests in `waybill-cli/tests/nested_vendored_trees.rs` (`s1687_us1_*`). The binaries are synthetic ELFs (`common::installed_lib::elf_shared_lib` with `.rodata` holding compiled-source paths).
  - **Build on spec 1534's fixture shape:** check that a synthetic ELF's `.rodata` reaches the string region `extract` reads, using the shape spec 1534's integration tests use. The one-level control below must then give exactly one component.
  - **Two levels:** `third_party/waybill-fixture-outer/source/third_party/waybill-fixture-inner/` gives both bundled, versionless.
  - **Three levels:** all three trees bundled.
  - **The alias:** an inner `boringssl-with-bazel` gives `pkg:generic/boringssl` with C254 `"boringssl-with-bazel"`.
  - **C228:** its `components` count matches.
  - **Parity:** `assert_parity` on the written documents.
  - **A control:** the same binary with only the outer level carries one bundled component.

## Phase 4: User Story 2 — exclusions and existing behaviour still hold (P1)

**Goal**: exclusions apply at every position; single-level binaries are unchanged.
**Independent test**: the cases below.

- [X] T010 [US2] Write integration tests in `waybill-cli/tests/nested_vendored_trees.rs` (`s1687_us2_*`):
  - **Excluded under kept:** `third_party/waybill-fixture-outer/third_party/sysdeps/x.cc` gives the outer tree bundled, and `sysdeps` counted in C228 `excluded`.
  - **Kept under excluded:** `third_party/sysdeps/third_party/waybill-fixture-inner/x.cc` gives the inner tree bundled.
  - **Header-only nested paths:** spec 1534's header rule is unchanged.
  - **A single-level binary:** the same components and C228 contribution as on `main`. The expectation is written from spec 1534's existing test shapes.

## Phase 5: Polish and verification

- [X] T011 [P] Docs:
  - **C228 text** in `docs/reference/sbom-format-mapping.md`: every vendored directory counts, and `components` counts after aliasing;
  - **`docs/ecosystems.md` around line 89**, where spec 1534's bundled trees are described: nesting and `BUNDLED_ALIASES`;
  - **CHANGELOG.md:** an Unreleased entry;
  - **CLAUDE.md:** a Recent Changes line, added by hand.
- [X] T012 Mutations, recorded in `M/mutations.md`. Each is reverted with `cp` and checked with `cmp`, and the build is redone afterwards.
  - **M1:** restore the `break` after the first tree. Expect T004's and T009's nesting tests to fail.
  - **M2:** an empty `BUNDLED_ALIASES`. Expect T005's and T009's alias tests to fail.
  - **M3:** exclusions applied only to the first tree. Expect T010's excluded-under-kept test to fail.
- [X] T013 Check `git diff main -- Cargo.lock` adds no package (FR-009). Then run the full gate. Require `GATE_RESULT=pass` and the `Summary` line.
- [X] T014 Privacy-grep, commit (`Assisted-by: Claude:claude-opus-5-5`) and push. Then:
  - **Dispatch:** `measure-full` with `waybill_ref=1687-nested-vendored-trees` and `base_ref=main`.
  - **Join:** write `M/join_after.py`, comparing T002's predicted set with `branch.cdx.json`'s bundled components per file.
  - **Record in `M/after.md`:**
    - SC-001: `rdcd` and `librdc_client.so.1.3` carry `pkg:generic/boringssl` with C254;
    - SC-002: every other change is one T002 predicted, by a component diff against `base.cdx.json`. Document-level consequences of the predicted components (C228's counts, the CycloneDX `compositions` entries, CPE coverage counts) are listed as expected, not as unpredicted;
    - SC-004: three branch runs identical once serial and timestamp are masked;
    - C228 before and after.
- [X] T015 Dispatch `public-corpus.yml` with `branch=1687-nested-vendored-trees` and `regen_goldens=true`. Verify `scanned commit:` is the branch head, and that the regenerated goldens match T003's prediction (SC-003). Record the result in `M/after.md`.
- [X] T016 Close-out:
  - **File the follow-up issue (FR-004):** "join bundled trees to installed records, top-level or nested", citing the SDK's protobuf, abseil-cpp and re2 and the existing top-level cases.
  - **Then:** privacy-grep the branch diff and the fixture-repository commits, tick the tasks, and open the PR with "Refs #1819, #1532, #1534, #1543" and the attribution line.

## Dependencies

- **Measurement first:** T001 → T002. T003 is independent.
- **Foundation:** T004 → T005, both in `embedded_paths.rs`.
- **US1:** T006 → T007, both needing T004 and T005. T008 is independent `[P]`. T009 needs T006–T008.
- **US2:** T010 needs T004 and T007.
- **Polish:** T011 runs alongside the code. T012 needs T009 and T010. T013 → T014 → T015 → T016.

## Parallel examples

- T008 (catalog and extractors) alongside T006 and T007.
- T011 (docs) alongside Phases 3 and 4.
- T003 (corpus probe) alongside T001 and T002.

## Implementation strategy

**MVP:** Phases 1–3. BoringSSL is named in the two SDK binaries. US2 then locks in the exclusions and the unchanged single-level behaviour. One PR, one gate.
