# Data model: archives inside a scanned tree (spec 1683)

All types live in a new module, `waybill-cli/src/scan_fs/archive/`. Nothing persists beyond one scan.

## ArchiveKind (detect.rs)

What a file's first bytes say it is. Decided by magic, never by name (FR-001a's magics):

| Variant | Magic |
|---|---|
| `Tar` | `ustar` at offset 257 (ustar, GNU and pax all carry it) |
| `Zip` | `PK\x03\x04`, or `PK\x05\x06` for an empty zip |
| `SevenZip` | `7z\xBC\xAF\x27\x1C` |
| `Compressed(Compression)` | the compression magics below |

`ar` (`!<arch>\n`, `!<thin>\n`) is recognised only so it can be excluded (spec Edge Cases, #1534). It is never an `ArchiveKind`.

**`Compression`:** `Gzip` (`1f 8b`), `Xz` (`FD 37 7A 58 5A 00`), `Zstd` (`28 B5 2F FD`), `Bzip2` (`BZh` + digit), `Lz4` (`04 22 4D 18`), `Lzip` (`LZIP`). Which ones are *read* is research R3. A compression the scan reads is decoded far enough to see the first 512 bytes. A tar there makes the file a compressed tar. Anything else makes it a single compressed file, which is not reported (spec Edge Cases).

## ArchiveCandidate

One archive found by discovery.

| Field | Type | Notes |
|---|---|---|
| `path` | `PathBuf` | absolute, as discovery reports it |
| `rel` | `String` | root-relative, `/`-separated: the `<archive>` of an occurrence path |
| `kind` | `ArchiveKind` | |
| `size` | `u64` | on-disk size |

Discovery is the binary tier's walk (`binary/discover.rs`), so a candidate is never at a path a package reader claims, an OS package owns, `--exclude-path` excludes, or a skipped directory holds (research R2).

## Archive component

A `ResolvedComponent` built like a binary file-level component (`entry.rs::make_file_level_component_hashed`):
- **purl:** `pkg:generic/<file name>?file-sha256=<hex>`, with no version (FR-011);
- **hashes:** SHA-256 of the file;
- **evidence:** `source_file_paths = [rel]`;
- **`binary_role`:** `Archive`, a new `BinaryRole` variant. Through row A13 it gives CycloneDX `file`, SPDX 2.3 `ARCHIVE` and SPDX 3 `archive` (research R6);
- **C10 `waybill:binary-class`:** `archive`, the CycloneDX-side signal the A13 extractor reads (R6).
- **C197 `waybill:version-absence`:** `by-construction`, because no version exists to find (invariant I8, R9).
- **Placement:** added to the scan after the passes over binary entries, so those passes (the installed-library resolver's embedded-path count) never see archives.

Every candidate gets one, opened or not (US2 AS4, FR-002).

## NotOpened

| Field | Type | Notes |
|---|---|---|
| `path` | `String` | the occurrence-path form: `rel` at depth 1, `<a>!/<b>` inside an archive |
| `reason` | `NotOpenedReason` | |
| `format` | `&'static str` | `tar`, `zip`, `7z`, or `stream` for an undecoded compressed stream |
| `compression` | `Option<&'static str>` | |

**`NotOpenedReason`** is a closed enum (FR-003). Its wire strings are:

| Variant | Wire | When |
|---|---|---|
| `UnsupportedCompression` | `unsupported-compression` | a compression the scan does not decode (R3) |
| `NotSupportedFormat` | `not-supported-format` | zip, 7z (Clarifications Q2) |
| `OverBudget` | `over-budget` | the archive would exceed what is left of the bytes or members budget |
| `NestingDepth` | `nesting-depth` | found at depth > `max_depth` |
| `Unreadable` | `unreadable` | a header or stream error; members read before the error stay scanned (spec Edge Cases) |

The list is sorted by `path`, so it does not depend on traversal or thread order (FR-010).

## Budget

| Field | Type | Default | Flag |
|---|---|---|---|
| `max_bytes` | `u64` | 8 GiB (R4) | `--archive-max-bytes` |
| `max_members` | `u64` | 65,536 (R4) | `--archive-max-members` |
| `max_depth` | `u8` | 3 (R5) | `--archive-max-depth` |

**Scope:** one per scan. `max_bytes` and `max_members` are shared by every archive the scan opens, nested ones included. Archives are opened in `rel` order, depth first, so which archive exhausts the budget is deterministic.

**Off switch:** `--archive-max-bytes 0` opens nothing. Every tar is then reported `over-budget`, and reporting stays on (R4).

**Accounting:** an archive whose extraction would pass either limit is abandoned whole. Its scratch subtree is removed, it is reported `over-budget`, none of its members appear (US1 AS2), and its bytes are given back.

## Member occurrence

A string, not a type: `<rel>!/<member path>`, and for a nested archive `<a>!/<b>!/<member>` (FR-006). Member paths are `/`-separated, with no leading `/`, as the tar holds them after validation (R7). It is written into every path-bearing field of a component found inside the archive (R8's merge table).

## Extraction (extract.rs)

- **Location:** a scratch root from `tempfile::TempDir`, one per scan. It is removed on drop, which covers both success and error paths (FR-009). Each archive gets its own numbered subdirectory, removed as soon as its sub-scan has been merged, so peak disk use is the largest open archive chain, not the sum of all of them.
- **Members written:**
  - **Regular files:** created (or, for a repeated member name, replaced, as `tar` does) under a path validated lexically: relative, no `..`, no root or prefix component. No link exists under the destination yet, so no write can pass through one.
  - **Directories:** created as needed.
- **Members not written:**
  - an absolute or escaping name (counted `unsafe-name`);
  - devices and FIFOs (counted `special`).
- **Links:** symlink and hard-link members are created last, after every regular file. Each is created only if its target, resolved lexically from the link's directory, stays inside this archive's subdirectory; otherwise it is counted `link-outside`. Nothing is ever written through a link (R7). On Windows, links are counted and not created.

## Counters (FR-014)

One INFO line in `waybill::archive` at the end of the pass:
- `seen`, `opened`, and `not_opened` by reason;
- `members_scanned`, `bytes_read`;
- `unsafe_name`, `special`, `link_outside`.

## Relationships

- **Archive to member:** no edge or containment relationship (spec Assumptions; #1807). The occurrence path carries where a member came from.
- **Member components and edges:** a sub-scan's components and relationships merge into the document, apart from the merge table's exceptions (R8).
