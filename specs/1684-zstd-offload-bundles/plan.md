# Implementation Plan: Compressed GPU offload bundles record their targets

**Branch**: `1684-zstd-offload-bundles` | **Date**: 2026-12-03 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1684-zstd-offload-bundles/spec.md`. Refs #1808, #1533, #1530, #1543.

## Summary

**The problem.** A compressed offload bundle (`CCOB`) records only its header, so waybill cannot say which GPUs that code runs on.

**Measured** (research R1–R2; `census-ccob` runs 47183352344 and 47184302572 on the ROCm SDK fixture):
- **Scale:** 2,785 compressed bundles, not the 612 the spec assumed. 69 are standalone files and 2,716 sit in host sections. Every one is zstd, decodes, and declares a frame content size equal to its header's.
- **Spec 1682 defect:** 253 sections concatenate several bundles, up to 508 in one. Spec 1682's reader parses only the first, so even 66 uncompressed sections under-report today.
- **Full decoding is too expensive:** a full decode costs 19 s with C `zstd`, so about 60 s with ruzstd, against a 21 s scan, and the largest payload is 4.0 GB decoded. The entry table, the only part a reader needs, is at most 2,132 bytes.

**Design:**
1. **Head-only read:** decode each compressed payload only as far as its entry table (≤ 64 KiB) with `ruzstd`, pure Rust with zero transitive dependencies. Accept it only when:
   - the frame's content size equals the header's;
   - the table is complete;
   - every entry fits (R3).

   Otherwise keep today's header-only record, with the reason counted.
2. **Walk every bundle** in a section or file. Fold them into one C250/C251 value: union of targets, entries each once, plus `bundles`, `compressed-bundles` and `unread-bundles` counts (R5). A read compressed bundle drops `entries-read`.
3. **Spec 1683 benefits:** zstd streams in a scanned tree are peeked as gzip streams are. A zstd tar is opened; an undecodable stream is `unreadable` (R7).

**Spec amendments (from measurement):**
- **FR-004/FR-005:** no full decode. The bound is on decoded head bytes and the decoder's window. The size cross-check is the frame's declared content size.
- **FR-006:** no zlib bundle was found.
- **Context, SC-001:** the counts become 2,785 bundles and 546 sections.
- **Edge Cases:** reading several bundles per section becomes a requirement.

## Technical Context

- **Language/version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:**
  - **New:** `ruzstd = { version = "0.9.1", default-features = false, features = ["std"] }`. Pure Rust, MIT, no transitive dependencies (R4).
  - **Existing:** `object` (sections), `serde_json`, `tracing`, `flate2` (unchanged).
- **Storage:** N/A, in process per scan.
- **Testing:**
  - `cargo nextest` plus doctests via `scripts/pre-pr.sh`;
  - synthetic `waybill-fixture-*` fixtures with hand-built zstd frames (quickstart);
  - `assert_parity`;
  - mutations per SC-007.
- **Target platform:** all hosts; the decoder is pure Rust.
- **Project type:** single Rust workspace (`waybill-cli`).
- **Performance goal (SC-005, R9):** branch median ≤ `main` median + `main` spread + median `head_read_seconds`. That last term is the scan's own timing of its head reads, in the same `measure-full` run. Each read decodes at most 64 KiB, and there is no full decode.
- **Constraints:**
  - decoded bytes per head ≤ 64 KiB;
  - zstd window ≤ 256 MiB, refused before any allocation;
  - entries ≤ 4096 per bundle;
  - no target from a file name;
  - no scan-time network.
- **Scale:** 2,785 payloads, 713 sections, up to 508 bundles in one section (R1).

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. One new dependency, `ruzstd`, which is pure Rust; the C-compiling alternatives are rejected with reasons (R4). Binary-size cost to be measured and recorded. |
| III / X. Transparency | Improved. A bundle whose entries were not read keeps `entries-read: false` and is counted by reason; a section's record says how many bundles it covers and how many were unread. |
| IV. Type-driven correctness | Pass. `HeadRead` and `UnreadReason` are closed enums, and the bounds are named constants traced to R3/R4. |
| V. Specification compliance | Pass. No new row; C250/C251 gain fields under the existing audit (spec 1682 R6: no native field exists for targets or entries). |
| VII. Test isolation | Pass. Synthetic hand-built frames; no SDK bytes in the repository. The census runs in the fixture repository's CI only. |
| VIII. Completeness | Improved. 2,785 payloads' targets read, and the 253 multi-bundle sections are read in full. |
| IX. Accuracy | Improved. The 66 uncompressed multi-bundle sections no longer claim one bundle's entries as the section's. |

No violations. Complexity tracking: none.

## Project Structure

### Documentation (this feature)

```text
specs/1684-zstd-offload-bundles/
├── spec.md
├── plan.md
├── research.md            R1–R9
├── data-model.md
├── quickstart.md
├── contracts/device-code.md
├── checklists/requirements.md
├── measurements/
│   ├── ccob.py             census probe (copy of the fixture repository's census/ccob.py)
│   └── census.md           FR-001 record (task)
└── tasks.md               (/speckit-tasks)
```

### Source code

```text
waybill-cli/Cargo.toml                         ruzstd (decode-only)
waybill-cli/src/scan_fs/binary/device_code.rs   head_read(), HeadRead/UnreadReason, bundles() walk, folding for the wire
waybill-cli/src/scan_fs/binary/scan.rs          .hip_fatbin: walk every bundle (was: first only)
waybill-cli/src/scan_fs/binary/mod.rs           standalone bundles: walk; counters line
waybill-cli/src/scan_fs/archive/detect.rs       zstd peek; BadGzip -> BadStream(Compression)
waybill-cli/src/scan_fs/archive/extract.rs      open Tar(Some(Zstd)) via ruzstd
waybill-cli/src/scan_fs/archive/mod.rs          descend(): Zstd tars; BadStream -> unreadable
docs/reference/sbom-format-mapping.md           C250/C251 field rules (bundles, compressed-bundles, unread-bundles, entries-read)
docs/reference/binary-identity.md               "GPU device code": compressed bundles, several per section
docs/reference/archives.md                      zstd peek
specs/1682-gpu-device-code/contracts/device-code.md   pointer to spec 1684's amendment
waybill-cli/tests/common/installed_lib.rs       zstd_frame(), ccob_zstd()
waybill-cli/tests/gpu_device_code.rs            new cases
waybill-cli/tests/archives.rs                   zstd cases
```

**Structure decision:** decoding stays inside `device_code.rs`, as pure functions over bytes, so each check is testable without a filesystem. The section and file walks share one `bundles()`.

## Phase order

1. **Record FR-001:** commit `measurements/census.md`.
2. **Dependency:** add `ruzstd` and measure the release binary size before and after.
3. **Head read:** `head_read()` with the window bound, the 64 KiB limit and the three checks, unit-tested on hand-built frames.
4. **Walk:** `bundles()` and the folding rules, then the section and file callers. Unit tests include the two-plain-bundles case.
5. **Wire and docs:** C250/C251 field rules; the extractors are unchanged (whole-value comparison), but must be confirmed.
6. **zstd archives:** the spec 1683 peek and extraction, with tests.
7. **Integration tests, then mutations.**
8. **Docs, CHANGELOG, CLAUDE.md** (by hand).
9. **Gate,** then the SDK re-measure (`measure-full`) and the corpus dispatch (predicted 84 of 84 unchanged).

## Complexity Tracking

None.
