# Research: compressed GPU offload bundles (spec 1684)

## Inputs

All measured on 2026-12-03, in CI only for the SDK.

| Input | Identity |
|---|---|
| SDK tarball | `therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz` sha256 `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a` |
| Census, first run | `census-ccob` run 47183352344, fixture `3f4f213`; `ccob.json` sha256 `4d8379c6953a18e4011f1a03f136e8a7c76c612d8b41ba6697c301802abbffca` |
| Census, second run (adds zstd frame window and content size) | run 47184302572, fixture `b8daa0d`; `ccob.json` sha256 `a2f260e4991827c1dae7fb8e40cb009c325d266684889a6bfb189b1ac370ab63` |
| Probe | `measurements/ccob.py` sha256 `cd782978f95c38a7e6e7c06264683f05f19cb5819e92b66d042fc1a51a345b4c`, byte-identical to the fixture repository's `census/ccob.py` at `b8daa0d` |
| What waybill emits today | `measure-full` run 47165369118, `branch.cdx.json` (spec 1683 branch `2b54386c`; device-code handling identical to main `4881ce96`) |
| Corpus | spec 1683's 25 local trees (`specs/1683-nested-archives/measurements/corpus/README.md`) and `postgres:16` at its pinned digest, scanned locally for `CCOB` files, ELF files containing a bundle magic, and zstd streams |

The probe decodes every compressed payload with the `zstd` command-line tool, streaming it, and keeps the first 1 MiB to parse the entry table.

## R1: What the SDK holds (FR-001a, FR-001d)

| Quantity | Value |
|---|---|
| Compressed bundles | **2,785**: 69 standalone files, 2,716 in host sections |
| Header version / method | all version 3, method 1 (zstd) |
| Decoded as a bundle | 2,785 of 2,785; 0 decode errors |
| Decoded size ≠ declared uncompressed size | 0 |
| zstd frame declares a content size | 2,785; it equals the `CCOB` header's uncompressed size in 2,785 |
| zstd frame window | max 134,217,728 bytes (128 MiB, one frame); 2,784 frames are single-segment (window = content size) |
| Header hash | in all 2,785, the low 8 bytes of the MD5 of the decoded payload, little-endian |
| Decoded size | median 212,552 bytes; largest 4,003,422,801 bytes (`lib/librccl.so.1.0` `.hip_fatbin`, from 316,714,528 compressed); total 7.28 GB |
| Decode cost (`zstd` CLI) | 19.26 s total over all 2,785; 8.20 s for the largest. Peak RSS 761,564 KiB (probe plus decoder) |
| Entry table (the part a reader needs) | largest 2,132 bytes |
| Entries per bundle | 2 (host + one device) in 2,779; 9, 24, 28 (2) and 36 (2) in the others |
| Distinct targets | 35, among them `gfx1150` in 2,783 bundles and generic targets (`gfx9-generic`, `gfx11-generic`, `gfx9-4-generic:sramecc+:xnack-`, …) |

**Sections and concatenation:**
- 713 sections in all.
- 546 hold at least one compressed bundle. Spec 1682 counted 543, because it reads the first bundle only: 3 sections start with an uncompressed bundle and continue with compressed ones.
- 167 hold only uncompressed bundles.
- **253 sections hold more than one bundle**, up to 508 in one section. 66 of those are uncompressed-only, and 4 mix the two forms.
- Between bundles there are no non-zero gap bytes.

**Standalone files:** each is one bundle. 67 hold a host entry and `gfx1150`; one holds 27 device targets, and one holds the 8 generic targets.

**zlib (method 0):** none found.

## R2: What waybill emits today (FR-001b) and the corpus prediction (FR-001c)

**Today:**
- **C250 (standalone files):** 69 compressed bundles with `"entries-read": false` and no entries or targets; 570 uncompressed device-code records.
- **C251 (host sections):** 543 compressed with `"entries-read": false`; 170 uncompressed.

**Defect found by this census.** Spec 1682's section reader (`scan.rs` → `device_code::bundle`) parses only the first bundle of a section. The other bundles of the 253 multi-bundle sections are never read. That includes the 66 uncompressed-only multi-bundle sections, whose C251 today claims entries and targets for one bundle of several, without saying so. This spec reads every bundle (R5).

**Corpus:**
- No compressed bundle and no ELF bundle section in any of the 25 trees or postgres16.
- The one ELF containing the bundle magic, `usr/lib/x86_64-linux-gnu/libLLVM.so.19.1` in postgres16, holds it as text only: it has no such section, and dpkg owns the file.
- The one zstd stream is ripgrep's `tests/data/sherlock.zst`, which spec 1683's discovery skips as a test input.

**Prediction:** all 84 golden files are byte-identical.

## R3: Read the head of the payload, not all of it (FR-002, FR-004, FR-005)

**Decision:** decode each compressed payload only as far as its entry table: at most 64 KiB of decoded bytes, 30 times the largest measured table (2,132 bytes). Do not decode the whole payload.

**Rationale:**
- **Equal treatment:** spec 1682 reads an uncompressed bundle's entry table and never its images. Reading a compressed bundle's head gives the same facts by the same rule (FR-002).
- **Cost:** a full decode of all 2,785 payloads took 19.26 s with the C `zstd` CLI. ruzstd decoded about 3× slower in a local comparison (283 MB of synthetic data: 0.587 s against 0.194 s, arm64; not the SDK), which puts a full decode near 60 s, on a scan whose `measure-full` median is 21.4 s. The largest payload alone is 4.0 GB decoded.

**Integrity without a full decode** (FR-005's intent). A payload's head is accepted only if all of these hold:
1. **Frame content size:** the zstd frame declares a content size equal to the `CCOB` header's uncompressed size (measured: 2,785 of 2,785).
2. **Table fits:** the decoded entry table is complete within the 64 KiB read and within that size.
3. **Entries fit:** every entry's offset + size lies within that size.

A payload that fails any of these keeps today's header-only record, with the reason counted.

**What this does not check:**
- that the whole payload decodes;
- the header's MD5 (R6).

`entries-read` is about the entry table, and that table is read in full.

**Spec amendment.** FR-004 and FR-005 assumed a full decode ("decodes to a size other than the header declares"). They are restated with the checks above, and the bound applies to the bytes decoded and to the decoder's window (R4).

**Rejected:**
- **Full decode with a size check:** about 60 s added to a 21 s scan, and up to 4 GB of output per payload to stream, to confirm images waybill does not otherwise read.

## R4: The decoder and its bounds (FR-007)

**Decision:** `ruzstd` 0.9.1, `default-features = false, features = ["std"]`.

**Facts:**
- pure Rust, MIT licence, Rust 1.87 or later (the workspace pins 1.98.1);
- **zero transitive dependencies** with these features (`cargo tree`). The default `hash` feature would add `twox-hash` for frame checksums; it is not needed, because the head read stops before a checksum;
- streaming `Read` decoder (`StreamingDecoder`);
- the frame header's content size is available (`FrameDecoder::content_size`);
- windows above a maximum (default 128 MiB) are refused before anything is allocated (`FrameDecoder::set_max_window_size`).

**Window bound:** 256 MiB, by spec 1683's rule: the smallest power of two at least twice the measured maximum, 128 MiB. A larger window is refused, and the bundle keeps its header-only record (`window-too-large`).

**Head bound:** 64 KiB decoded per payload (R3).

**Binary size:** measured during implementation (a release build before and after) and recorded in `measurements/`.

**Rejected:**
- **`zstd` / `zstd-sys`:** compile C. Principle I allows them only when no pure-Rust decoder is viable, and one is.
- **`zstd-sys` with `rust-backend`** (`libzstd-rs-sys`): a C-to-Rust translation behind the same C-shaped API. A larger surface than a decoder written in Rust, for no gain here.

## R5: Several bundles in one section, and the wire (FR-002, FR-003, Edge Cases)

**Decision:** the section and file readers walk every bundle in the byte range in order:
- **An uncompressed bundle** ends at the end of its furthest entry.
- **A compressed bundle** ends at its header's total size.
- **Padding:** zero bytes between bundles are skipped.
- **Stop:** the walk stops at non-zero bytes it cannot parse, and counts them.

The probe's walk found 2,716 compressed and every uncompressed bundle this way, with no non-zero gap.

**The C250/C251 value for a single bundle:** unchanged in shape, except that a compressed bundle whose head was read now carries `entries` and `targets`, and `entries-read` is **removed**.

`entries-read: false` keeps its meaning, "these entries were not read". Removing it when they were read makes a read compressed bundle look like an uncompressed one, which is the spec's equal-treatment rule (FR-002). The alternative, `true`, would add a value to 2,785 records that says nothing an uncompressed bundle's record does not.

**For a byte range holding more than one bundle:**

| Field | Value |
|---|---|
| `bundles` | **new**: the number of bundles, present only when more than one |
| `entries` | entry IDs in first-seen order across all bundles, each once |
| `targets` | union of the bundles' targets, sorted |
| `compressed` | absent: its fields describe one bundle |
| `compressed-bundles` | **new**: how many of the bundles are compressed, present when at least one |
| `unread-bundles` | **new**: how many compressed bundles kept a header-only record, present when at least one |
| `entries-read` | `false` only when every bundle's entries went unread; otherwise absent, and `unread-bundles` says how many |

**Why aggregate, not a list per bundle:** 2,779 of 2,785 bundles hold the same two-entry shape (host plus `gfx1150`). One section with 508 bundles would repeat it 508 times. The union keeps every fact a consumer asks about ("which GPUs") and the counts say how many bundles stood behind it.

**Spec 1682's contract** (`specs/1682-gpu-device-code/contracts/device-code.md`) is amended by this spec's contract. The SDK's 66 uncompressed multi-bundle sections change too: today they list one bundle.

## R6: The header hash

**Measured:** the hash is the low 8 bytes of the payload's MD5, little-endian, in all 2,785.

**Decision:** not verified. Verifying it needs the whole decoded payload (R3). No document field claims verification. It is recorded here so a later spec that does decode in full knows what to check.

## R7: zstd streams in a scanned tree (FR-008)

**Decision:** spec 1683's detection peeks a zstd stream as it peeks gzip:
- decode at most 512 bytes (with the R4 window bound);
- **A tar:** `Tar(Some(Zstd))`, extracted through the same decoder;
- **Not a tar:** a compressed single file, not reported;
- **Fails to decode:** `unreadable`, as an undecodable gzip is (spec 1683's `BadGzip`, now a `BadStream(Compression)`).

`unsupported-compression` stays for xz, bzip2, lz4 and lzip.

**Corpus:** no change; ripgrep's one zstd stream is skipped as a test input (R2).

## R8: Counters (FR-005)

The binary pass's INFO line gains:
- `compressed_bundles_read`;
- `compressed_bundles_unread`, by reason: `window-too-large`, `undecodable`, `content-size-mismatch`, `table-incomplete`, `entry-out-of-range`, `unknown-method`;
- `multi_bundle_sections`.

## R9: Performance (SC-005)

**Bound:** branch median ≤ `main` median + `main` spread (max − min) + median `head_read_seconds`. All three terms come from one `measure-full` run, three runs each.

**`head_read_seconds`:** reported by the scan itself, the summed wall time of `head_read()` on the binary pass's INFO line. The cost in the bound is therefore measured, in the same run, by per-phase timing. Spec 1683's lesson: a bound that leaves out a cost the feature adds, or predicts it, is not a check.

**Prediction, for orientation only:** each of the 2,785 reads decodes at most 64 KiB, and the first block of a frame is at most 128 KiB. That suggests well under a second in total. The bound does not use this figure.
