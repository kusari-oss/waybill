# Tasks: Compressed GPU offload bundles record their targets

**Input**: `specs/1684-zstd-offload-bundles/`: spec, plan, research R1–R9, data-model, `contracts/device-code.md`, quickstart.
**Tests**: requested by the spec (synthetic fixtures, `assert_parity`, mutations, SDK re-measure, corpus dispatch).

Paths are relative to the repository root. `[P]` means a different file with no dependency on an unfinished task.

## Phase 1: Setup (measurement record and dependency)

- [X] T001 Write `specs/1684-zstd-offload-bundles/measurements/census.md` with research R1's tables, both census run IDs, fixture commits `3f4f213` and `b8daa0d`, the SDK tarball sha256, both `ccob.json` sha256s, and the date. Confirm `measurements/ccob.py` is byte-identical to the fixture repository's `census/ccob.py` at `b8daa0d` with `cmp`.
- [X] T002 Measure the size of the release binary before the dependency: `cargo build --release -p waybill`, then `stat` `target/release/waybill`. Record the size in `specs/1684-zstd-offload-bundles/measurements/binary-size.md` along with the platform.
- [X] T003 Add `ruzstd = { version = "0.9.1", default-features = false, features = ["std"] }` to `waybill-cli/Cargo.toml`. Check that `cargo tree -p waybill -i ruzstd` shows no dependencies of its own, that `Cargo.lock` adds exactly one package, and that the build compiles. Rebuild the release binary and record the size after, and the difference, in `measurements/binary-size.md` (research R4).

## Phase 2: Foundational (head read and bundle walk; blocks every story)

- [X] T004 In `waybill-cli/src/scan_fs/binary/device_code.rs`, add:
  - the constants `MAX_HEAD_BYTES: usize = 64 * 1024` and `MAX_ZSTD_WINDOW: u64 = 256 << 20`, with doc comments citing research R3 and R4;
  - `enum UnreadReason { UnknownMethod, WindowTooLarge, Undecodable, ContentSizeMismatch, TableIncomplete, EntryOutOfRange }`, with `as_str()` giving the counter names (data-model);
  - `enum HeadRead { Read(DeviceCode), Unread(UnreadReason) }`.
- [X] T005 In `device_code.rs`, make `compressed_bundle` keep the header length and the payload range. Implement `fn head_read(payload: &[u8], header: &CompressedHeader) -> HeadRead`:
  - **Method:** zstd only, otherwise `UnknownMethod`.
  - **Decoder:** `ruzstd::decoding::FrameDecoder` with `set_max_window_size(MAX_ZSTD_WINDOW)`, wrapped in a `StreamingDecoder` over the payload slice. A window error is `WindowTooLarge`; any other init error is `Undecodable`.
  - **Content size:** `decoder.content_size()` must equal `header.uncompressed_size`, and a frame with no content-size field counts as absent. Otherwise `ContentSizeMismatch`.
  - **Head:** read at most `MAX_HEAD_BYTES` decoded bytes (`take`); a read error is `Undecodable`.
  - **Table:** parse it with the existing uncompressed `bundle()` logic, refactored into `parse_table(bytes) -> Result<(DeviceCode, max_entry_end), TableError>`. A table running past the bytes read is `TableIncomplete`.
  - **Entry range:** an entry whose offset + size exceeds `uncompressed_size` is `EntryOutOfRange`.
  - On success, `Read`, with `compressed` kept.
- [X] T006 [P] Add hand-built zstd frame helpers for tests in `device_code.rs`'s `testing` module:
  - `zstd_frame(data, content_size: Option<u64>, window_log: Option<u8>)`: magic; frame header descriptor (single-segment with a content-size field when `content_size` is `Some` and `window_log` is `None`, otherwise a window descriptor); `Raw` blocks of at most 128 KiB, the last one flagged.
  - `ccob_zstd(entries)`: a version 3 header followed by `zstd_frame(bundle_bytes(entries), Some(len), None)`. Total size is the header plus the frame, and the hash is 8 zero bytes (not checked, R6).
- [X] T007 Unit tests for `head_read` in `device_code.rs` (`#[cfg(test)]` with `#[cfg_attr(test, allow(clippy::unwrap_used))]`):
  - **Read:** host + `gfx90a` + `gfx942` gives entries and targets.
  - **One case per `UnreadReason`:**
    - unknown method (method 7);
    - window over the bound (`window_log = 29`, 512 MiB);
    - garbage after the zstd magic (`Undecodable`);
    - a content size one byte off, and no content size (`ContentSizeMismatch`);
    - a table of 4096 entries with 30-byte triples whose head exceeds 64 KiB (`TableIncomplete`);
    - an entry offset past the declared size (`EntryOutOfRange`).
  - **Ground truth:** a frame produced by the real `zstd` tool, committed as a byte constant generated once (record the command in the doc comment), decodes to the same entries.
- [X] T008 In `device_code.rs`, add `fn bundles(bytes: &[u8]) -> BundleRun` (data-model):
  - walk from offset 0;
  - an uncompressed bundle ends at its furthest entry end (and never before its table end);
  - a compressed bundle ends at its header's `size`; version 1 has none, so the walk stops after it;
  - zero bytes are skipped to the next magic;
  - non-zero unparseable bytes set `trailing` and stop the walk;
  - guard against a zero-length step;
  - cap at 4096 bundles per range.
- [X] T009 In `device_code.rs`, add `fn fold(run: &BundleRun) -> Option<DeviceCode>` with research R5's rules:
  - **One bundle:** the shape is as today; a read compressed bundle has no `entries-read`.
  - **Several:**
    - entries in first-seen order, each once; targets as the sorted union;
    - `bundles`, `compressed-bundles` and `unread-bundles` counts;
    - no `compressed`;
    - `entries-read: false` only when nothing was read.

  Extend `DeviceCode` with `bundles: Option<u64>`, `compressed_bundles: Option<u64>`, `unread_bundles: Option<u64>` and `entries_read: Option<bool>`. Make `fields()` emit them per `contracts/device-code.md`. Its key order is sorted by `serde_json::Map`; keep canonical output.
- [X] T010 Unit tests in `device_code.rs`:
  - two plain bundles fold to the union;
  - three bundles (two compressed, one plain, one compressed unread) give `bundles: 3`, `compressed-bundles: 2`, `unread-bundles: 1`;
  - zero padding between bundles is skipped;
  - trailing non-zero bytes set `trailing`;
  - a single read compressed bundle's `fields()` equals the contract's first example exactly (string comparison);
  - a single unread one equals the second example.

**Checkpoint**: `cargo nextest run -p waybill --bins` is green.

## Phase 3: User Story 1 - A compressed device-code file names its GPU targets (P1) 🎯 MVP

**Goal**: standalone `CCOB` files carry entries and targets in C250.

**Independent Test**: quickstart's standalone fixture and its uncompressed twin, in three formats.

- [X] T011 [US1] In `waybill-cli/src/scan_fs/binary/mod.rs` (`prepare_held` → `device_code::bundle` path, about line 1352), use `fold(&bundles(bytes))` for bundle files instead of `bundle(bytes)`. Count the read and unread bundles (by reason) and multi-bundle files into `TierTiming`. Add `compressed_bundles_read`, `compressed_bundles_unread_<reason>`, `multi_bundle_sections` and `head_read_seconds` to the binary pass's INFO line (research R8, R9). `head_read_seconds` is the summed wall time of `head_read()` calls, from both call sites (T014 adds the section path), and feeds SC-005.
- [X] T012 [P] [US1] Add `zstd_frame` and `ccob_zstd` builders to `waybill-cli/tests/common/installed_lib.rs`, the same byte layout as T006, kept separate because tests cannot reach `#[cfg(test)]` code.
- [X] T013 [US1] In `waybill-cli/tests/gpu_device_code.rs`, add:
  - `compressed_bundle_file_names_its_targets`: C250 has the three entries, the targets `gfx90a` and `gfx942`, and `compressed`, with no `entries-read`; checked through `row_all_formats(.., "C250")`;
  - `compressed_and_plain_bundle_agree`: the entries and targets are equal for the same bundle compressed and uncompressed.

  Update every existing test in that file that asserted `"entries-read": false` on a compressed fixture: those fixtures are header-only `ccob_header` bytes with no payload, so they now decode as `Undecodable` and still carry `entries-read: false`. Confirm by running the tests, not by assuming.

## Phase 4: User Story 2 - Embedded compressed device code names its GPU targets (P1)

**Goal**: `.hip_fatbin` sections read every bundle, compressed or not, into C251.

**Independent Test**: quickstart's host ELF fixtures (compressed section, three-bundle section, two-plain-bundle section).

- [X] T014 [US2] In `waybill-cli/src/scan_fs/binary/scan.rs` (about lines 425–430), replace `device_code::bundle(data)` with `fold(&bundles(data))`. `embedded_wire` keeps `section` and `size`. The counters flow into the same INFO line as T011.
- [X] T015 [US2] In `waybill-cli/tests/gpu_device_code.rs`, add:
  - `compressed_section_names_its_targets`;
  - `section_with_three_bundles_is_folded`: `bundles: 3`, `compressed-bundles: 2`, union of targets, no `compressed`;
  - `two_plain_bundles_both_read`: the spec 1682 defect, research R2;
  - `host_is_otherwise_unchanged`: the host component's purl, type, C12 and edges equal those of the same host with an uncompressed section; compare the documents with C251 removed;
  - `multi_bundle_output_is_deterministic` (SC-006): three scans of the three-bundle fixture give identical documents after `mask_nondeterministic`.

  Use `host_with_hip_fatbin(payload)` with concatenated payloads.

## Phase 5: User Story 3 - A bad or oversized payload never misleads and never breaks the scan (P1)

**Goal**: every unread reason keeps the header-only record and is counted; the scan completes.

**Independent Test**: quickstart's failure fixtures.

- [X] T016 [US3] In `waybill-cli/tests/gpu_device_code.rs`, add `unreadable_payloads_keep_the_header_only_record`, one case each for: size mismatch, truncated payload, window over the bound, and unknown method. For each:
  - C250 has `"entries-read": false`, `compressed`, and no `entries`;
  - the scan succeeds;
  - the stderr INFO line names the reason count.
- [X] T017 [US3] Add `a_bundle_count_is_never_silently_short`: a section with a read bundle followed by an unread one gives `bundles: 2`, `unread-bundles: 1`, and the read bundle's targets only.

## Phase 6: User Story 4 - zstd streams in a scanned tree are looked inside (P2)

**Goal**: spec 1683's archive pass reads zstd as it reads gzip.

**Independent Test**: quickstart's zstd-tar, zstd-single-file and garbage-zstd fixtures in `tests/archives.rs`.

- [X] T018 [US4] In `waybill-cli/src/scan_fs/archive/detect.rs`:
  - rename `ArchiveKind::BadGzip` to `BadStream(Compression)`, and update `format()`, `compression()` and every match;
  - add `zstd_holds_tar(reader)`: peek at most 512 decoded bytes with `ruzstd`, under the T004 window bound;
  - make `classify` route `Stream(Zstd)` through it: a tar gives `Tar(Some(Zstd))`; not a tar gives `None`; a decode error gives `BadStream(Zstd)`.

  Update the unit tests, and add: a zstd tar (`zstd_frame` of a ustar header), a zstd text file, and garbage after the zstd magic.
- [X] T019 [US4] In `waybill-cli/src/scan_fs/archive/extract.rs::open`, decode `Some(Compression::Zstd)` with `ruzstd::decoding::StreamingDecoder` under the window bound. In `archive/mod.rs::level`, map `BadStream(_)` to `unreadable`.
- [X] T020 [US4] In `waybill-cli/tests/archives.rs`, add:
  - `zstd_tar_is_opened`: members with `pkg/waybill-fixture.tar.zst!/…` paths, no C252;
  - `zstd_single_file_is_not_reported`;
  - `undecodable_zstd_is_unreadable`: C252 `[{"compression":"zstd","format":"stream","path":…,"reason":"unreadable"}]`.

  Update `unsupported_compression_is_reported`, whose fixture is xz, only if it fails, so that it still checks xz.
- [X] T021 [US4] Update `docs/reference/archives.md`: zstd is now read like gzip; `unsupported-compression` now lists xz, bzip2, lz4 and lzip.

## Phase 7: Polish

- [X] T022 [P] Update `docs/reference/sbom-format-mapping.md` rows C250 and C251 with the new fields: `bundles`, `compressed-bundles` and `unread-bundles`, and `entries-read` now present only when `false`. Run the lib-target catalog gate. Confirm that the C250/C251 extractors compare whole values and need no change: read `parity/extractors/{cdx,spdx2,spdx3}.rs`, and do not assume.
- [X] T023 [P] Add a "Compressed bundles" paragraph to `docs/reference/binary-identity.md`'s "GPU device code" section: head-only read, the checks, several bundles per section. At the top of `specs/1682-gpu-device-code/contracts/device-code.md`, add one line pointing to `specs/1684-zstd-offload-bundles/contracts/device-code.md` as amending C250/C251.
- [X] T024 Mutations (SC-007, quickstart table). For each: copy the file aside, apply the mutation, run the named test, restore with `cp`, and check with `cmp`. Never use `git checkout`. Record the results in `specs/1684-zstd-offload-bundles/measurements/mutations.md`.
- [X] T025 [P] Add a `CHANGELOG.md` entry under Unreleased, covering the compressed-bundle targets, the multi-bundle sections (spec 1682 correction), zstd archives, and the one new dependency. Add a "Recent Changes" line for 1684 to `CLAUDE.md` by hand.
- [X] T026 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Read the log's `GATE_RESULT=` and Summary line.
- [X] T027 Push the branch and dispatch `measure-full` (`waybill_ref` = the branch, `base_ref` = main) in the fixture repository. Record in `measurements/after.md`:
  - **SC-001:** C250/C251 entries and targets for all 2,785 bundles, checked against `ccob.json`. Write a join script beside the spec, run with `python3 -I -B`, over `ccob.json` and `branch.cdx.json`.
  - **SC-003:** components unchanged apart from C250/C251.
  - **SC-005:** branch median ≤ `base` median + `base` spread + median `head_read_seconds`. Take the last term from the branch runs' INFO lines in the `measure-full` logs.
  - **SC-006:** the three branch runs' CycloneDX documents are identical after masking (the same normalised diff the corpus uses).
- [X] T028 Dispatch `public-corpus.yml` with `branch=` the branch and `regen_goldens=true`. Verify the log's `scanned commit:`. Expect 84 of 84 golden files byte-identical (research R2); any difference is a finding to explain, not to accept.
- [X] T029 Run the privacy check on every new or changed file and on the fixture-repository commits. Count matches with `grep -c` against the private-repository pattern list held outside the repository, plus tool names. Expect 0.
- [X] T030 Close out:
  - verify each task's claim against the code;
  - tick `checklists/requirements.md`;
  - open the PR, its body ending with the attribution line; `Refs #1808, #1533, #1530, #1543`.

## Dependencies & Execution Order

- **Setup (T001–T003):** T002 before T003.
- **Foundational (T004–T010):** blocks every story. T006 can run alongside T005.
- **US1 (T011–T013) and US2 (T014–T015):** both need Phase 2; they touch different call sites and can run in either order. Both edit `tests/gpu_device_code.rs`, so do those test tasks one after the other.
- **US3 (T016–T017):** after US1 and US2 (it uses both call sites).
- **US4 (T018–T021):** needs only T004 (the window bound) and T003; it can run alongside US1–US3.
- **Polish (T022–T030):** after all stories. T027 and T028 need T026 green and the branch pushed.

### Parallel examples

- T006 (test helpers) alongside T005 (`head_read`).
- T012 (integration builders) alongside T011.
- US4 (T018–T021) alongside US1–US3, since they touch different modules.

## Implementation Strategy

- **MVP = US1 + US2:** compressed bundles name their targets, and sections read every bundle. This is the #1808 gap and the spec 1682 correction.
- **US3** is the safety net, and lands in the same PR.
- **US4** is the spec 1683 payoff.
- **Last:** the SDK re-measure and the corpus dispatch confirm research R1/R2 before the PR is opened.
