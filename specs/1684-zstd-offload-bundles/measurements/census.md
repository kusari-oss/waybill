# FR-001 census record (spec 1684)

**Date:** 2026-12-03. Measured in CI only (`kusari-sandbox/waybill-fixture-therock-sdk`).

| Input | Identity |
|---|---|
| SDK tarball | `therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz` sha256 `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a` |
| First run | `census-ccob` run 47183352344, fixture `3f4f213`; `ccob.json` sha256 `4d8379c6953a18e4011f1a03f136e8a7c76c612d8b41ba6697c301802abbffca` |
| Second run (adds zstd frame window and content size) | run 47184302572, fixture `b8daa0d`; `ccob.json` sha256 `a2f260e4991827c1dae7fb8e40cb009c325d266684889a6bfb189b1ac370ab63` |
| Probe | `ccob.py` in this directory, byte-identical (`cmp`) to the fixture repository's `census/ccob.py` at `b8daa0d`; sha256 `cd782978f95c38a7e6e7c06264683f05f19cb5819e92b66d042fc1a51a345b4c` |

The figures below are from the second run. Its probe run took 0:36.07 wall time with 761,564 KiB peak RSS (`/usr/bin/time -v`).

## Summary

| Quantity | Value |
|---|---|
| `files` | 39732 |
| `compressed_bundles` | 2785 |
| `decoded_as_bundle` | 2785 |
| `size_mismatch` | 0 |
| `content_size_absent` | 0 |
| `content_size_mismatch` | 0 |
| `single_segment` | 2784 |
| `max_window` | 134217728 |
| `windows_over_128mib` | 0 |
| `largest_declared_uncompressed` | 4003422801 |
| `largest_decoded` | 4003422801 |
| `largest_compressed_payload` | 316714528 |
| `max_decode_seconds` | 8.196 |
| `total_decode_seconds` | 19.259 |
| `peak_child_rss_kib` | 761564 |
| `by_where` | {'file': 69, 'section': 2716} |
| `by_version_method` | {'v3/m1': 2785} |
| `hash_rules` | {'md5-low-le': 2785} |
| `errors` | [] |
| `entries_per_bundle` | {'2': 2779, '9': 1, '24': 1, '28': 2, '36': 2} |
| largest | `lib/librccl.so.1.0` .hip_fatbin: 316714528 → 4003422801 bytes in 8.196 s |

## Sections

- 713 sections hold an offload bundle; 546 hold at least one compressed bundle, 167 only uncompressed ones.
- 253 hold more than one bundle (66 of them uncompressed-only; 4 mix both forms); the most in one section is 508.
- No section had non-zero bytes between or after its bundles (no `gap` or `trailing-bytes` shape).

## Targets

35 distinct; by number of bundles naming them:

| Target | Bundles |
|---|---|
| `gfx1150` | 2783 |
| `gfx1010` | 5 |
| `gfx1011` | 5 |
| `gfx1012` | 5 |
| `gfx1030` | 5 |
| `gfx1031` | 5 |
| `gfx1032` | 5 |
| `gfx1033` | 5 |
| `gfx1034` | 5 |
| `gfx1035` | 5 |
| `gfx1036` | 5 |
| `gfx1100` | 5 |
| `gfx1101` | 5 |
| `gfx1102` | 5 |
| `gfx1151` | 5 |
| `gfx1200` | 5 |
| `gfx1201` | 5 |
| `gfx900` | 5 |
| `gfx906` | 5 |
| `gfx908` | 5 |
| `gfx90a` | 5 |
| `gfx90c` | 5 |
| `gfx942` | 5 |
| `gfx950` | 5 |
| `gfx1103` | 4 |
| `gfx1152` | 4 |
| `gfx1153` | 4 |
| `gfx10-1-generic` | 3 |
| `gfx10-3-generic` | 3 |
| `gfx11-generic` | 3 |
| `gfx12-generic` | 3 |
| `gfx9-4-generic:sramecc+:xnack-` | 3 |
| `gfx9-4-generic:sramecc-:xnack-` | 3 |
| `gfx9-4-generic:xnack+` | 3 |
| `gfx9-generic` | 3 |

## What waybill emits today (FR-001b)

From `measure-full` run 47165369118, `branch.cdx.json`:

- C250: 69 compressed with `"entries-read": false`; 570 uncompressed.
- C251: 543 compressed with `"entries-read": false`; 170 uncompressed.

C251 reads only the first bundle of a section (research R2).

## Corpus (FR-001c)

None of the 25 public-corpus trees or `postgres:16` holds a compressed bundle or an ELF bundle section. postgres16's `libLLVM.so.19.1` holds the bundle magic as text only, and dpkg owns it. The one zstd stream, ripgrep's `tests/data/sherlock.zst`, is a test input that discovery skips. **Predicted:** all 84 golden files unchanged.
