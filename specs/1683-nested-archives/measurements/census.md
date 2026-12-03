# FR-001 census record (spec 1683)

**Date:** 2026-12-03.
**Run:** `kusari-sandbox/waybill-fixture-therock-sdk` `census-containers` run 47144434036, fixture commit `2509251`.
**waybill scanned with:** `bb8dc224ec6b2eb37c0035195e5805c341c67d7b`.

**Probe:** `containers.py` and `containers_join.py` in this directory are byte-identical to the fixture repository's `census/` copies at `2509251` (checked with `cmp`).

| File | sha256 |
|---|---|
| `containers.py` | `48151e00fa7e0d30bd674d63672bbacb64fd4f8e3f437ad454661923e13f6842` |
| `containers_join.py` | `f0b218fb6d439d111ed0d91c2ad562a0c309412a2409dbd29262635800c494e0` |
| `containers-sdk.json` (run artifact, not committed) | `d2df0b8b8e02bc34bd0962587074ea8f59309241f403e297faec480fe0884832` |
| `containers-wheel.json` (run artifact, not committed) | `4d2a8ad32193a36e24bcbaaa34c3ffd37040a6259efc7fb577de72881ee14fd6` |

## Inputs

| Input | sha256 | Bytes |
|---|---|---|
| `therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz` | `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a` | 3317540625 |
| `rocm_sdk_devel-10.1.0-py3-none-linux_x86_64.whl` | `05ae5a21df8909c37e692dd74477ce58b083a740be8b3d857b43ab0808ef4a1a` | 697514177 |

## Census summaries (FR-001a)

**SDK:**

```json
{
 "by_kind": {
  "ar/none": 822,
  "single-file/bzip2": 4
 },
 "depth": {
  "1": 826
 },
 "files": 39732,
 "largest": null,
 "member_class_bytes": {},
 "member_classes": {},
 "records": 826
}
```

The four non-`ar` records are bzip2 single files under `tests/rocgdb/gdb/testsuite/gdb.arch/`:
- `cordic.ko.bz2` (ELF relocatable inside);
- `cordic.ko.debug.bz2` (ELF relocatable inside);
- `core-file-pid0.x86-64.core.bz2` (ELF core inside);
- `i386-biarch-core.core.bz2` (ELF core inside).

**Devel wheel:**

```json
{
 "by_kind": {
  "tar/none": 1
 },
 "depth": {
  "1": 1
 },
 "files": 8,
 "largest": {
  "compression": null,
  "format": "tar",
  "members": 15716,
  "path": "rocm_sdk_devel/_devel.tar",
  "peak_rss_kib": 35132,
  "seconds": 2.031,
  "size": 3124981760,
  "uncompressed_bytes": 3089222884
 },
 "member_class_bytes": {
  "ar": 2032544874,
  "cmake-config": 321973,
  "cmake-version": 173040,
  "elf:dyn": 198751136,
  "elf:exec": 4249336,
  "header": 259431126,
  "other": 593735070,
  "pkgconfig": 16329
 },
 "member_classes": {
  "ar": 650,
  "cmake-config": 100,
  "cmake-version": 74,
  "elf:dyn": 10,
  "elf:exec": 5,
  "header": 10827,
  "other": 4007,
  "pkgconfig": 43
 },
 "records": 1
}
```

`_devel.tar` special members: 3,388 symlinks. It has no hard links, devices or FIFOs, no unsafe names, and no read error. Its largest member is 220,675,904 bytes.

## Extraction cost (FR-001d)

The largest top-level tar, extracted three times with GNU tar under `/usr/bin/time -v`:

| Archive | Run | Wall | Max RSS | Files | Bytes |
|---|---|---|---|---|---|
| `rocm_sdk_devel/_devel.tar` | 1 | 0:02.96 | 4044 KiB | 15716 | 3089487092 |
| `rocm_sdk_devel/_devel.tar` | 2 | 0:02.83 | 4064 KiB | 15716 | 3089487092 |
| `rocm_sdk_devel/_devel.tar` | 3 | 0:02.85 | 4028 KiB | 15716 | 3089487092 |

The SDK has no top-level tar, so nothing was extracted there.

## What waybill emits today (FR-001b)

Each tree was scanned three times: `waybill --offline sbom scan --no-deep-hash --format cyclonedx-json`.

**SDK:**
- scan run 1: 33.766762921 s
- scan run 2: 23.071388497 s
- scan run 3: 22.591190023 s

top-level records: 826; named in document: 758; components in document: 3117

The four bzip2 files are named by no component; neither are 64 of the 822 `ar` files.

**Devel wheel:**
- scan run 1: .012894385 s
- scan run 2: .014850091 s
- scan run 3: .013111307 s

| archive | format | compression | named in document | components in its directory |
|---|---|---|---|---|
| `rocm_sdk_devel/_devel.tar` | tar |  | no | 0 |

top-level records: 1; named in document: 0; components in document: 0
