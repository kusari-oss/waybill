# Archives inside a scanned tree

A package can ship its content as an archive inside itself, such as a wheel holding a multi-gigabyte `_devel.tar`. Since spec 1683 (#1530), waybill reports every archive it finds in a scanned tree. It opens the tar archives it can read and scans their contents as if they were extracted.

## What is found

Archives are found by the binary tier's walk, by their first bytes and never by their names. The walk recognises:
- **Containers:** tar (ustar, GNU or pax), zip and 7z.
- **Compressed streams:** gzip, xz, zstd, bzip2, lz4 and lzip.

A gzip or zstd stream is decoded far enough to see whether it holds a tar (zstd since spec 1684). A single compressed file, such as a `*.1.gz` manual page, is not an archive and is not reported.

The walk's exclusions apply to archives as they do to binaries. These are never reported:
- a path an OS package database (dpkg, rpm, apk) or another reader claims;
- a path excluded by `--exclude-path`;
- anything under `.git`, `target`, `node_modules`, `.cargo`, `__pycache__` or `.venv`;
- in a tree with no OS package database, anything under a `test`, `tests`, `unittests` or `Inputs` directory (#1524). These are counted in the log line.

Archives that another reader opens keep that reader's handling:
- Maven jars;
- Helm subcharts (`charts/*.tgz` beside a `Chart.yaml`);
- `.ipk` and `.rpm` packages;
- static `ar` libraries (`.a`, #1534).

`--no-binary-scan=all` turns this off along with the rest of the binary tier.

## What is reported

Every archive found is a component:

| Field | Value |
|---|---|
| purl | `pkg:generic/<file name>?file-sha256=<hex>`, never a version from the name |
| hash | its SHA-256 |
| CycloneDX `type` | `file`, with `waybill:binary-class: archive` (C10) |
| SPDX 2.3 `primaryPackagePurpose` | `ARCHIVE` |
| SPDX 3 `software_primaryPurpose` | `archive` |
| `waybill:version-absence` | `by-construction` (C197): an archive has no version to find |
| `waybill:orphan-reason` | `unowned-archive` (C45) when nothing reaches it |

Every archive that is **not** opened is listed at document scope in `waybill:archives-not-opened` (C252), with one of these reasons:

| Reason | When |
|---|---|
| `unsupported-compression` | xz, bzip2, lz4 or lzip, which waybill does not decode. It cannot tell whether such a stream holds an archive, so every one is listed. |
| `not-supported-format` | zip or 7z |
| `over-budget` | opening it would pass the byte or member budget |
| `nesting-depth` | it is deeper than `--archive-max-depth` |
| `unreadable` | its header or stream is damaged, including a gzip or zstd stream that does not decode. Members read before the damage are kept. |

**Coverage:** when C252 is present, the scan cannot know what those archives hold. So CycloneDX `compositions` claims no ecosystem's `assemblies` as `complete`; any that would be is `incomplete`. The SPDX E1 annotation follows the same decision.

## What is opened

A tar, uncompressed, gzip- or zstd-compressed, is extracted into a scratch directory and scanned with the same flags as the parent scan, with two differences:
- the archive is not the scan's subject;
- `--exclude-path` patterns, which are relative to the scan root, do not apply inside it.

What it holds is merged into the document:
- **Paths:** every path inside an archive is written `<archive>!/<member>`, for example `wheels/_devel.tar!/lib/pkgconfig/hip.pc`. An archive inside an archive repeats the form: `a.tar!/b.tar!/x`.
- **Duplicates:** a file that is both inside an archive and on disk is one component listing both paths.
- **No archive edge:** no edge ties a member's component to the archive's.

**Safety:**
- Nothing is written outside the scratch directory, which is removed when the scan ends.
- A member whose name is absolute or contains `..` is skipped and counted.
- Links are created only after every file, and only if they resolve inside the archive. On Windows they are not created.
- Devices and FIFOs are never created.

The file tier (`--file-inventory`) also runs over each opened archive, with the parent's mode.

**Known limit:** a binary inside the archive and a library outside it do not resolve to each other.

## The budget

| Flag | Default | Meaning |
|---|---|---|
| `--archive-max-bytes` | 8 GiB | member bytes, summed over every archive the scan opens. `0` opens nothing, and every tar is then listed as `over-budget`. |
| `--archive-max-members` | 65,536 | members (files and links), summed the same way |
| `--archive-max-depth` | 3 | the deepest archive opened. 1 is an archive in the tree. |

**Order:** archives are opened in path order. One that would pass the budget is abandoned whole, and none of its members appear.

**Why these defaults:** each is the smallest power of two at least twice the largest measured archive. That archive is the ROCm devel wheel's `_devel.tar`: 3,089,222,884 member bytes in 19,104 members. With these defaults it is opened, and extracting it takes about 3 GB of scratch space. See `specs/1683-nested-archives/research.md` R4–R5.

## The log line

One INFO line, `waybill::archive`, reports:
- archives seen and opened;
- archives not opened, by reason;
- members scanned and bytes read;
- names refused, special members, links outside;
- archives skipped under test-input directories;
- sub-scan summaries that could not be merged.
