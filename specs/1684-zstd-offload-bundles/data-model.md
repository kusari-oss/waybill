# Data model: compressed GPU offload bundles (spec 1684)

All types live in `waybill-cli/src/scan_fs/binary/device_code.rs`. Nothing persists beyond a scan.

## CompressedHeader (exists, spec 1682)

| Field | Type | Notes |
|---|---|---|
| `version` | `u16` | 1, 2 or 3; all 2,785 measured are 3 |
| `method` | `CompressionMethod` | `Zlib` (0), `Zstd` (1), `Unknown(u16)` |
| `size` | `Option<u64>` | the header's total size (version 2 and 3) |
| `uncompressed_size` | `u64` | |

**New:** `header_len` (20, 24 or 32) and the payload range, so the reader can find the payload.

## HeadRead (new)

The outcome of decoding a compressed payload's head (research R3).

| Variant | Meaning |
|---|---|
| `Read(DeviceCode)` | the entry table decoded and passed every check; entries and targets as for an uncompressed bundle |
| `Unread(UnreadReason)` | the header-only record is kept |

**`UnreadReason`** is a closed enum. Counter names follow research R8:

| Variant | When |
|---|---|
| `UnknownMethod` | the method is neither zstd nor one this spec reads. zlib is not read: none was measured (FR-006). |
| `WindowTooLarge` | the zstd window is above 256 MiB |
| `Undecodable` | the frame header or the first blocks do not decode |
| `ContentSizeMismatch` | the frame's declared content size is absent, or differs from the `CCOB` header's uncompressed size |
| `TableIncomplete` | the decoded head ends before the entry table does (64 KiB limit, or truncated data) |
| `EntryOutOfRange` | an entry's offset + size passes the uncompressed size |

## Bundles in a byte range (new)

`bundles(bytes) -> BundleRun`: walk a file or section from its start (research R5).

| Field | Type | Notes |
|---|---|---|
| `bundles` | `Vec<BundleOutcome>` | in order; each one is an uncompressed bundle's `DeviceCode`, or a compressed one's `CompressedHeader` plus its `HeadRead` |
| `trailing` | `bool` | non-zero bytes the walk could not parse (counted) |

**Folding a run into one `DeviceCode` for the wire (R5):**
- **One bundle:** the shape is as today. A `Read` compressed bundle carries `entries` and `targets` and drops `entries-read`.
- **More than one:**
  - `entries` in first-seen order, each once; `targets` as the sorted union;
  - `bundles` = N, `compressed-bundles` = k (when k > 0), `unread-bundles` = u (when u > 0);
  - no `compressed` object;
  - `entries-read: false` only when every compressed bundle is unread and there is no uncompressed one.

## Bounds

| Bound | Value | Source |
|---|---|---|
| Decoded bytes per head | 64 KiB | R3: 30× the largest measured entry table (2,132 bytes) |
| zstd window | 256 MiB | R4: 2× the measured maximum (128 MiB), as spec 1683's rule |
| Entries per bundle | 4096 | spec 1682 (unchanged) |

## Archive detection (spec 1683, research R7)

**`Compression::Zstd`:** a zstd stream is peeked (512 decoded bytes) for a tar.

**`ArchiveKind`:**
- `BadGzip` becomes `BadStream(Compression)`, for gzip and zstd alike;
- `Tar(Some(Zstd))` is new, and `extract.rs` opens it through `ruzstd`.
