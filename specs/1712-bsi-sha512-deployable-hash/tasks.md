# Tasks: BSI TR-03183-2's hash of the deployable component

**Input**: `specs/1712-bsi-sha512-deployable-hash/` (spec, plan, research R1–R12, data-model, contracts/, quickstart, measurements/)
**Base commit**: `df5ecc20`. Tests are requested by the spec (FR-015 to FR-017, SC-001 to SC-006).

**Rules for every task:**
- **Fixtures:** synthetic `waybill-fixture-*` trees only.
- **SDK measurement:** on the local sha256-verified copy (`scratchpad/rocm-local/vol/sdk`); only counts are committed.
- **Predictions first:** write every count, size and time down before its run, then mark it held or failed and explain each failure.
- **Python:** run as `python3 -I -B`. Never pipe a check through `head`. Restore mutations with `cp` and check with `cmp`. Never hand-model the reader: ask the binary.
- **Exhaustive matches** on `Profile` and `HashAlgorithm` (Principle IV). No new `unwrap` outside `#[cfg(test)]`.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`.
- **No commit after the final corpus run.** Tick every task before dispatching it; record its result in the PR description.

## Phase 1: Setup

- [x] T001 Build the base binary at `df5ecc20` as `target/release/waybill-base-1712`, after confirming `git diff --stat df5ecc20 -- waybill-cli waybill-common` is empty. In `specs/1712-bsi-sha512-deployable-hash/measurements/environment.md`, record the commit, toolchain, host and the hashbench probe's result (copy it from `measurements/hashbench/README.md`).
- [x] T002 Scan the SDK with the base binary in three formats (the command from spec 1711's `measurements/base.md`). In `specs/1712-bsi-sha512-deployable-hash/measurements/base.md`, record:
  - file components by kind, with bytes hashed;
  - SHA-512 count per format, predicted 0;
  - document sizes;
  - C225's lines, for later byte comparison.

## Phase 2: Foundational

- [x] T003 Write `waybill-cli/tests/bsi_sha512_deployable_hash.rs`, a three-format scan harness copied from `tests/binary_hashes_version_files.rs`.
  - It takes extra arguments, so it can pass `--profile`, `--no-hashes` and `--cyclonedx-version 1.7`.
  - Baselines live in `tests/fixtures/bsi_sha512_deployable_hash/`; the update switch is `WAYBILL_UPDATE_BSI_SHA512_DEPLOYABLE_HASH`.
  - Add a helper, `digests(run, purl) -> per-format {alg → [values]}`, covering both `hashes` and the BSI placement.
- [x] T004 Add these trees, each scanned both without and with `--profile bsi-tr-03183`:
  - `files_all_kinds`: an unowned ELF library, an ELF program, a static library, a tar archive, an AMDGPU code object, an offload bundle, an `amdgcn` bitcode file, and a file-tier file (an ELF-magic file the binary tier cannot parse, as in `file_tier_orphan_emit.rs`);
  - `files_copies`: two identical copies in one directory (spec 1709 fold), plus a link to one of them (spec 1681);
  - `files_odd_paths`: a library whose path has a space and a `%`; also a tar archive holding an ELF, so that an archive member (`<archive>!/<member>`) becomes a component;
  - `lockfile_sha512`: an npm `package-lock.json` with an `integrity` SHA-512 (FR-004 control);
  - `no_file_components`: a `Cargo.lock`-only project (FR-015 control).
- [x] T005 Save every tree's baselines **before any production change**, both without and with the profile. With the profile, the base binary refuses `--profile` and writes no document. For those runs the harness records the exit status and the stderr line naming the unknown argument, and skips the document comparison while no document exists. Once US2 lands they become full baselines.
- [x] T006 Write `specs/1712-bsi-sha512-deployable-hash/measurements/predictions.md`:
  - per tree: the SHA-512 entries per format; under the profile, the references, properties, SPDX 3 files and relationships, and C262;
  - per committed baseline: the SHA-512 entries per file and format. Refine `measurements/baselines-with-file-components.tsv` into `baselines-predicted.tsv`, counting only components that are files waybill hashed, not SPDX 3 `software_File` elements of other origin. Check each suspicious count by reading the document.
  - SDK and corpus numbers from research R11.

## Phase 3: User Story 1 — Each file component carries its SHA-512 (P1) 🎯 MVP

**Goal**: FR-001 to FR-005. **Independent test**: every file component in `files_all_kinds` carries exactly one SHA-256 and one SHA-512 equal to digests the test computes itself, in every format.

- [x] T007 [US1] In `waybill-cli/src/scan_fs/binary/entry.rs`:
  - add `FileDigests { sha256, sha512 }`, `digests(&[u8])` and `digest_file(&Path)` (one streamed pass that updates both hashers);
  - change `make_file_level_component_hashed`, `make_device_code_component`, `make_static_library_component` and `make_archive_component` to take `&FileDigests` and set `hashes: vec![sha256, sha512]`;
  - keep the PURL on the SHA-256, and keep the test-only `make_file_level_component` working.
- [x] T008 [US1] In `waybill-cli/src/scan_fs/binary/mod.rs`:
  - in the prepare stage, `Prepared` carries `FileDigests`, computed by `digests(&bytes)` at both sites;
  - `hash_files` and the archive loop call `digest_file`;
  - `CopyFold`, `SonameIndex` and every other SHA-256 key stay on `sha256`;
  - record the hash timing (`p.hash`) for both digests together.
- [x] T009 [US1] In `waybill-cli/src/scan_fs/file_tier/walker.rs` and `mod.rs`, have `streaming_sha256_hex` return both digests from one pass (rename it). Add `FileTierEntry.sha512_hex` and add the SHA-512 to its `ContentHash` list. The coverage index (`dedupe.rs`) stays SHA-256-only.
- [x] T010 [US1] Add assertions in `tests/bsi_sha512_deployable_hash.rs`:
  - FR-001/FR-003: per-format SHA-512 equals the test's own digest of each file; exactly one of each algorithm;
  - FR-004: `lockfile_sha512` is unchanged, with its `integrity` SHA-512 intact and nothing added;
  - FR-005: `--no-hashes` produces no hash at all;
  - FR-015: `no_file_components` is byte-identical;
  - the fold and link case carries one SHA-512;
  - the archive member carries its own SHA-512.
- [x] T011 [US1] Run the whole suite without update variables. List every failing test against the predictions in `measurements/goldens.md`, and investigate anything unpredicted before regenerating.
- [x] T012 [US1] Regenerate each affected suite through its own variable (the variable list is in spec 1711's `plan.md`; add any new suite found at T011). Check every changed file with `measurements/check_baseline_churn.py`, which is spec 1711's script extended to count SHA-512 entries on file components and to allow nothing else. Every predicted file must change by exactly its predicted count, and no other file may change. Record the result in `goldens.md`. Check digest baselines (`*.sha256`) by dumping their documents at the base and on the branch, as spec 1711 did.

**Checkpoint**: SHA-512 everywhere it belongs; baselines verified.

## Phase 4: User Story 2 — The hash is where the guideline puts it (P2)

**Goal**: FR-006 to FR-011a. **Independent test**: under the profile, `files_all_kinds` has the CycloneDX `distribution` reference and `bsi:component:filename`, plus the SPDX 3 `hasDistributionArtifact` file, for each file component. C262 is present. The documents are schema-valid. Without the profile, none of this appears.

- [x] T013 [US2] In `waybill-cli/src/cli/scan_cmd.rs`, add a `Profile` `ValueEnum` with the single value `bsi-tr-03183`, and `sbom scan --profile` with `env = "WAYBILL_PROFILE"`. Add `ScanArtifacts.profile: Option<Profile>` and thread it into the CycloneDX and SPDX 3 configs as `bsi: bool`; `narrow` clones it into split documents. Add a unit test that an unknown name is refused, with clap's message listing `bsi-tr-03183`. *(Done as an integration test, `s1712_us2_profile_on_nothing_and_unknown_profile`: the refusal is clap's, so it is tested through the CLI.)*
- [x] T014 [US2] Add a deployable-path helper, shared by the emitters (`waybill-cli/src/generate/`). For a file component (PURL with `file-sha256`, or file-tier), it returns the first of the sorted `evidence.source_file_paths` (file-tier: the sorted `waybill:file-paths`), its filename (the last segment) and its `url` (percent-encoding space, controls, `"<>\^`{|}` and `%`; `!` and `/` kept). Unit-test it, including an archive member path and a path with a space.
- [x] T015 [US2] In `waybill-cli/src/generate/cyclonedx/builder.rs`, under `bsi`, for each file component:
  - append `{type: "distribution", url, hashes: [SHA-512]}` to `externalReferences`, without `hashes` when hashes are off;
  - add the property `bsi:component:filename`.
  - Never add either to any other component.
- [x] T016 [US2] In `waybill-cli/src/generate/spdx/v3_packages.rs` and `v3_document.rs`, under `bsi`, for each file-level binary `software_Package`:
  - add one `software_File` (name; `verifiedUsing` with both digests unless hashes are off; `creationInfo`);
  - add one `Relationship` `hasDistributionArtifact` with completeness `complete`;
  - derive both IRIs deterministically with `hash_prefix` from the package's spdxId.
  - File-tier `software_File` components get nothing extra (research R3).
- [x] T017 [US2] Add C262 `waybill:profile`, document scope, written only when the profile is on: `generate/cyclonedx/metadata.rs`, `generate/spdx/annotations.rs`, `generate/spdx/v3_annotations.rs`, beside C256. Add its extractors in `waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs` (`SymmetricEqual`) and its row in `docs/reference/sbom-format-mapping.md`, following `contracts/c262-profile.md`.
- [x] T018 [US2] Add assertions in `tests/bsi_sha512_deployable_hash.rs`:
  - US2 scenarios 1–9 on the trees;
  - with the profile: exactly one `distribution` reference per file component, its SHA-512 equal to the component's, the `url` the predicted relative path, and `bsi:component:filename`;
  - SPDX 3: one file and one relationship per file-level binary, none for file-tier components;
  - FR-009: for every file-level binary, the SPDX 3 distribution file's `name` equals `bsi:component:filename` and the last segment of the `url`; for a file-tier component, `bsi:component:filename` equals the last segment of its `url`, and its own SPDX 3 element's name is recorded as it is at the base;
  - SPDX 2.3: only the checksum;
  - C262 in all three formats with the profile, absent without it;
  - `--no-hashes` with the profile: the `url` and filename remain, no hash;
  - `no_file_components` with the profile: C262 only.
  - Validate profile output against CycloneDX 1.6, and 1.7 via `--cyclonedx-version 1.7`, and with `spdx3-validate` (printing a skip marker when the validator is absent).
  - Check that without the profile the output equals US1's.

**Checkpoint**: profile output complete and valid.

## Phase 5: User Story 3 — The checks hold the claim (P3)

**Goal**: FR-012 to FR-014.

- [x] T019 [US3] Extend I17 in `waybill-cli/tests/corpus_harness_195/invariants/checks/file_hash_present.rs` per `contracts/i17-sha512.md`:
  - new kinds `file-sha512-missing` and `file-placement-disagrees`;
  - unit tests for a missing, a repeated and a differing SHA-512, and for a disagreeing `distribution` reference and SPDX 3 file;
  - update `invariants/mod.rs`'s statement and `docs/reference/sbom-invariants.md`.

  Predict the golden matrix: on the committed `image-postgres16` golden, `file-sha512-missing` until that golden is regenerated; n/a elsewhere.
- [x] T020 [P] [US3] Docs:
  - `docs/reference/sbom-format-mapping.md`: a "BSI TR-03183-2 profile" section per `contracts/bsi-placement.md`. It states that the `url` deviates from the TR's example and why, and what the profile does not deliver (#1926, #1907, #1908).
  - `docs/cisa-2026-coverage.md`, rows 12–13: SHA-512 alongside SHA-256 on file components, with the SDK share from T022.
  - Run `cisa_2026_coverage_matrix`.

## Phase 6: Polish & cross-cutting

- [x] T021 Corpus regen, early. Commit, push, then run `gh workflow run public-corpus.yml -f branch=1712-bsi-sha512-deployable-hash -f regen_goldens=true`.
  - Predict: only the 13 goldens change, by one SHA-512 on each of their 187 file components per format.
  - Check the `scanned commit:` line.
  - Download `corpus-goldens-regen` and compare all files with `check_baseline_churn.py`.
  - Commit only the verified goldens. The I17 golden matrix must then pass on `image-postgres16`.
  - SC-005: validate the 13 regenerated CycloneDX goldens against the 1.6 schema (`tests/common/cdx_schema.rs`) and their SPDX 3 goldens with `spdx3-validate`, unless the corpus lane is shown to validate them already, in which case cite the step. Record the result in `goldens.md`.
- [x] T022 SDK after-run, without and with the profile (two scans). In `measurements/sdk-after.md`, record against `predictions.md`:
  - SHA-512 on 2,796 of 2,796 file components and nowhere else;
  - with the profile: CycloneDX references and filename properties 2,796 each; SPDX 3 files and relationships 2,692 each; C262 present;
  - every placement SHA-512 equal to its component's;
  - sizes per format, both runs;
  - schema validation of both runs' CycloneDX against 1.6, and `spdx3-validate` on the profile run's SPDX 3.
- [x] T023 Timing: spec 1709's `sdk_timing.sh`, base and branch alternating, 3 runs each. Record min, median and max, and the per-stage `prepare_wall_ms`. Compare the added CPU with the probe's cost per GiB (SC-003), and state the measured wall change.
- [x] T024 Mutations, written to `measurements/mutate.py`; each must be killed by a named test, with results in `measurements/mutations.md`:
  - (a) a builder drops the SHA-512;
  - (b) the SHA-512 is computed from the wrong bytes (e.g. hashing the hex SHA-256);
  - (c) the file tier omits it;
  - (d) the profile is ignored, so no placement;
  - (e) placement emitted without the profile;
  - (f) the distribution hash is the SHA-256;
  - (g) a placement appears on a non-file component;
  - (h) the SPDX 3 file is added for file-tier components;
  - (i) `url` not percent-encoded;
  - (j) C262 missing;
  - (k) I17's SHA-512 check removed;
  - (l) FR-002: the static-library path computes its SHA-512 by a second `digest_file` call. Kill it with a test that counts opens of one file (a FIFO or a file removed after its first open); otherwise record FR-002 as verified by code review and by T023's timing, and say which.
- [x] T025 [P] `CHANGELOG.md` `[Unreleased]` and a hand-written `CLAUDE.md` Recent Changes entry.
- [x] T026 Gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Read the positive lines, and check that `git diff --stat df5ecc20 -- Cargo.lock '*Cargo.toml'` is empty.
- [x] T027 Push and open the PR (body from the measurements; it ends with the attribution line). Enumerate every CI job's conclusion.
- [x] T028 Final corpus run at the PR head, predicting 0 changed goldens. Check that `scanned commit:` equals the head, and record the result in the PR description with `gh pr edit --body-file`, with no commit. *(Ticked in the last commit before the dispatch.)*

## Dependencies

- Setup T001–T002 → Foundational T003–T006, with baselines and predictions before any production change.
- US1 (T007–T012) → US2 (T013–T018): placement needs the SHA-512.
- US3: T019 needs US1; T020 needs T022's numbers.
- T021 needs US1 and T019, and can run alongside US2. Under the plan, its regenerated goldens carry only the SHA-512, because the corpus scans without the profile.
- T022–T028 last; T028 is the final step.

## Parallel opportunities

- T020 and T025 (docs) run alongside the code tasks.
- T021's corpus run proceeds in the background during US2.
- T014 (path helper) runs alongside T013 (CLI).

## Implementation strategy

The MVP is US1 alone: SHA-512 in every format's hash field, which is useful by itself and costs one shared read. US2 then adds the TR's own placement behind the profile, and US3 makes the claim checked and documented.
