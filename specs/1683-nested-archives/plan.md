# Implementation Plan: Archives inside a scanned tree are reported, and tar members are scanned

**Branch**: `1683-nested-archives` | **Date**: 2026-12-03 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1683-nested-archives/spec.md`. Refs #1530, #1543.

## Summary

**The problem.** waybill opens Maven jars, Helm charts, `.rpm`/`.ipk` files and image layers. Every other archive in a scanned tree is invisible. It gets no component and no note, so a package whose content sits in a `.tar` produces a document that looks complete and is not (#1530).

**Measured** (research R1–R5; census run 47144434036 on the SDK fixture and the ROCm devel wheel, plus all 28 corpus targets' trees):
- **The devel wheel:** `rocm_sdk_devel-10.1.0` holds one uncompressed `rocm_sdk_devel/_devel.tar`.
  - **Size:** 3,089,222,884 member bytes; 15,716 files and 3,388 symlinks.
  - **Members:** 650 static libraries, 43 pkg-config files, 174 CMake package files, 15 ELF files; no nesting.
  - **Cost to open:** GNU tar extracts it in 2.85 s (median of 3) with 4 MB RSS.
  - **Today:** waybill emits 0 components for the wheel.
- **The SDK:** no tar, zip or gzip file at all. 822 `ar` archives (out of scope) and 4 bzip2 single files under `tests/`, which discovery skips. Predicted unchanged.
- **Corpus:**
  - `hpack-ogmios` and its twin gain one opened `.tar.gz`;
  - `image-postgres16` gains one unowned `.xz` apt log, reported `unsupported-compression`, which caps its `complete` claims;
  - the other 25 targets are byte-identical.
- **Compressions:** no tar on any measured tree is compressed with anything but gzip, so no decoder dependency is added (R3).

**Design: discover, report, descend by sub-scan, merge.**
1. **Discovery** rides the binary tier's walk (`binary/discover.rs`), so it inherits every existing exclusion:
   - reader-claimed and OS-owned paths;
   - `--exclude-path`;
   - the skipped directories;
   - test-input directories in a source tree (R2).

   A file whose magic is tar, zip or 7z, or a compressed stream, becomes an `ArchiveCandidate`.
2. **Report:** every candidate becomes a file component with role `Archive`. Each one not descended into is listed in C252 `waybill:archives-not-opened` with its reason.
3. **Descend:** a tar, plain or in a compression the scan reads (R3), is extracted into a per-scan scratch directory. This is bounded by a scan-wide bytes and members budget (R4) and a depth limit (R5), with path validation (R7). The extracted tree is scanned by `scan_fs::scan_path` itself, so every reader and the binary tier see the members exactly as if extracted.
4. **Merge:** the sub-scan's components and relationships join the document. Every path is prefixed with `<archive>!/`, and the document-scope fields are combined by R8's table. The scan-level `deduplicate` in `scan_cmd` then folds a member identical to a file elsewhere into one component with both paths.
5. **Coverage:** a non-empty C252 caps spec 1677's per-ecosystem `assemblies` at `incomplete` (FR-004, R6).

**Why a sub-scan, and not one walk over a combined tree** (R8): the scanned tree is never written to, and about 30 sites normalise paths against a single root. A sub-scan reuses the whole pipeline unchanged. Its cost is a merge table for the document-scope fields. Its one limitation: a binary inside the archive and a library outside it do not resolve to each other.

## Technical Context

- **Language/version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:**
  - existing: `tar` 0.4, `flate2` 1 (gzip), `tempfile` (scratch), `sha2`, `serde_json`, `tracing`, `clap`;
  - **Zero new Cargo dependencies** (R3: no measured tar uses a compression other than gzip).
- **Storage:** a per-scan scratch directory (`tempfile::TempDir`), removed on drop. One archive is extracted at a time, so peak disk is the largest archive chain: about 3.09 GB on the devel wheel.
- **Testing:**
  - `cargo nextest` and doctests through `scripts/pre-pr.sh`;
  - synthetic `waybill-fixture-*` archives built at test time (quickstart);
  - `assert_parity` in all three formats;
  - mutations per SC-006.
- **Target platform:** all hosts. Link members are counted and not created on Windows (R7).
- **Project type:** single Rust workspace (`waybill-cli`).
- **Performance goal (SC-005, R4):** on the devel wheel, median scan time ≤ median extraction time + median scan of the extracted tree as a directory + that scan's run-to-run spread, all measured in one run. A tree with no archives does no extra work beyond a magic check on files the binary walk already opens.
- **Constraints:**
  - nothing is written outside scratch (FR-009);
  - the output is deterministic (FR-010);
  - no version comes from a name (FR-011);
  - no scan-time network.
- **Scale:** the motivating archive is 3.09 GB of member data in 19,104 members (R1). The defaults are 8 GiB, 65,536 members and depth 3 (R4, R5).

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass: no new dependency. gzip is read through `flate2`, which is already in the tree. xz, zstd and bzip2 are reported, not decoded (R3). |
| III. Fail closed (scan mode → X) | Pass. An archive that cannot be read is reported `unreadable`; members read before the error stay. |
| IV. Type-driven correctness | Pass. `ArchiveKind`, `Compression` and `NotOpenedReason` are closed enums with exhaustive matches; the budget is a type, not loose integers. |
| V. Specification compliance | Pass, with audit (R6): native A13 purposes (`ARCHIVE` / `archive`), native CycloneDX `compositions` for the coverage cap; one new row (C252) only for the reason list, which no format can express. |
| VII. Test isolation | Pass. Synthetic fixtures built at test time; no SDK or wheel bytes in the repository; the census runs in the fixture repository's CI only. |
| VIII. Completeness | Improved: archive content is inventoried, and what is not is listed. |
| IX. Accuracy | Pass: no version from a name, no containment edge invented (#1807). |
| X. Transparency | Improved: C252 and the coverage cap make an unscanned payload visible. |

No violations. Complexity tracking: one entry (the R8 merge table).

## Project Structure

### Documentation (this feature)

```text
specs/1683-nested-archives/
├── spec.md
├── plan.md
├── research.md            R1–R9
├── data-model.md
├── quickstart.md
├── contracts/archives.md
├── checklists/requirements.md
├── measurements/
│   ├── containers.py       census probe (copy of the fixture repository's census/containers.py)
│   ├── containers_join.py  FR-001b join (copy)
│   └── corpus/*.json       FR-001c census of the 28 corpus targets' trees
└── tasks.md               (/speckit-tasks)
```

### Source code

```text
waybill-cli/src/scan_fs/archive/
├── mod.rs        NEW: Budget, NotOpened, NotOpenedReason, the pass: descend(), counters line
├── detect.rs     NEW: ArchiveKind / Compression by magic; decoded-head peek for compressed streams
├── extract.rs    NEW: bounded, validated tar extraction into scratch
└── merge.rs      NEW: prefix rewriting; R8's document-scope merge table
waybill-cli/src/scan_fs/binary/discover.rs   Discovered.archives; candidates from the same walk
waybill-cli/src/scan_fs/binary/{mod,entry}.rs   archive file components (role Archive, C10 archive)
waybill-cli/src/scan_fs/mod.rs               ScanResult.archives (candidates + not-opened)
waybill-cli/src/cli/scan_cmd.rs              three budget flags; archive::descend() after scan_path, before deduplicate
waybill-common/src/resolution.rs             BinaryRole::Archive
waybill-cli/src/generate/cyclonedx/compositions.rs   coverage(): the cap
waybill-cli/src/generate/{cyclonedx/metadata,spdx/annotations,spdx/v3_annotations}.rs   C252
waybill-cli/src/generate/spdx/{packages,v3_*}.rs     ARCHIVE / archive purpose
waybill-cli/src/generate/orphan_reason.rs    archive components' orphan reason (R9)
waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs   C252; A13 and C10 values
docs/reference/sbom-format-mapping.md       A13, C10, C252
docs/reference/archives.md                  NEW: what is opened, what is reported, the budget flags
waybill-cli/tests/common/archives.rs        fixture builders
waybill-cli/tests/archives.rs               NEW: integration tests
```

**Structure decision:** archive handling is one module with a pure detection layer (bytes in, kind out), an extraction layer that touches only scratch, and a merge layer that touches only `ScanResult`s. Each can be tested without the others. The only new coupling to the existing pipeline is three points: the discovery walk, the `ScanResult` field, and the call in `scan_cmd`.

## Phase order

1. **Detection:** `detect.rs`, with unit tests on hand-built bytes for every magic, the decoded-head peek, and `ar` exclusion.
2. **Discovery and components:** archive candidates from the binary walk; `BinaryRole::Archive`; C10 `archive`. Every archive is a component, and nothing is opened yet. This is US1's reporting with `not-supported-format` / `unsupported-compression` / `over-budget` (budget 0).
3. **C252 and the coverage cap:** catalog rows and extractors in the same change.
4. **Extraction:** `extract.rs`, with the escape, link and truncation unit tests.
5. **Descent and merge:** `descend()` and `merge.rs` (R8's table, each rule unit-tested), the budget and depth limit, and the counters line.
6. **Integration tests** (quickstart), then mutations.
7. **Docs, CHANGELOG, CLAUDE.md** (by hand; the agent-context script truncates it).
8. **Gate**, then:
   - re-measure the SDK (`measure-full`) and the devel wheel (`census-containers` at the branch);
   - run the corpus dispatch against R2's predictions.

## Complexity Tracking

| Addition | Why needed | Simpler alternative rejected because |
|---|---|---|
| R8's merge table for `ScanResult`'s document-scope fields | A sub-scan produces its own coverage summaries. Dropping them loses the archive content's coverage, and overwriting loses the tree's. | A single walk over a combined tree needs either writing into the scanned tree (forbidden) or a second root at about 30 path-normalisation sites (R8). |
