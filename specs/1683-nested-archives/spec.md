# Feature Specification: Archives inside a scanned tree are reported, and tar members are scanned

**Feature Branch**: `1683-nested-archives`
**Created**: 2026-12-03
**Status**: Planned
**Input**: #1530. Related: #1543 (identifying components in built artifacts), #1534 (static `ar` archives, shelved), #1808 (zstd-compressed offload bundles), spec 1677 (coverage claims in `compositions` and the SPDX E1 annotation).

## Context

A package can ship most of its content as an archive inside itself. #1530 measured a wheel holding three Python files and a 3.3 GB `_devel.tar`. The tar has 21,350 entries, among them 725 static libraries, 44 pkg-config files and 78 CMake package version files.

waybill reports nothing for that wheel: no component for the archive, and no note that an opaque payload was left unscanned. A consumer reading the document cannot tell that most of the package was never looked at.

### What waybill opens today (main `bb8dc22`, read from the source)

In a directory scan, waybill opens these archives:
- Maven jars (zip);
- Helm charts (tar.gz);
- `.rpm` and `.ipk` package files;
- container-image layers (the image path, not the directory scan).

Any other archive in the tree, a `.tar` included, is never descended into. Discovery for the binary tier matches on ELF, Mach-O, PE and (since spec 1682) GPU device-code magics only, so an archive is not even listed as a file.

### Not yet measured, and required before design (FR-001)

- How many archives the ROCm SDK fixture and the ROCm devel wheel hold, in which formats and compressions, and what is inside them.
- Whether #1530's wheel is the ROCm devel wheel. That is an inference from the entry counts, and FR-001 confirms or corrects it.
- What waybill emits today for each archive and for the files beside it.
- Which public-corpus goldens contain any archive file, and so would change.
- The time and peak memory to stream the largest archive's members on a CI runner.

## Clarifications

### Session 2026-12-03

- Q: What is reported for a compressed stream (xz or zstd) the scan cannot decode, and so cannot tell whether it holds an archive? → A: Every such stream whose path no OS package owns: a file component, listed as not opened with the reason `unsupported-compression`. The census counts them.
- Q: Is a zip-format file that no existing reader opens listed as not opened? → A: Yes. Every such zip that no OS package owns is a file component, listed under its own reason `not-supported-format`, so a consumer can tell it apart from a tar the scan declined.
- Q: Must the default budget open #1530's 3.3 GB archive? → A: Yes. The default budget must admit every tar in the ROCm devel wheel, and an operator can raise or lower it.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - An archive the scan did not open is visible, with the reason (Priority: P1)

A security engineer scans an unpacked package. Every archive file the scan did not descend into appears in the document as a file component with its hash. A document-level statement lists each one and why it was not opened. The engineer can tell that the inventory does not cover that content.

**Why this priority**: today the document is silently incomplete. Saying so is the minimum honest output, and it needs no decoding at all.

**Independent Test**: scan a synthetic tree holding an archive in a compression the scan does not read. The archive is a file component with its hash, it is listed as not opened with reason "unsupported compression", and all three formats agree.

**Acceptance Scenarios**:

1. **Given** a tree with an archive whose compression is not supported, **When** scanned, **Then** the archive is a file component with its hash, and the document lists it as not opened with the reason "unsupported compression".
2. **Given** an archive larger than the budget, **When** scanned, **Then** it is listed as not opened with the reason "over budget", and none of its members appear.
3. **Given** a file whose header claims an archive format but whose content is not readable, **When** scanned, **Then** it is listed with the reason "unreadable", and the scan completes.
4. **Given** a tree with no archive files, **When** scanned, **Then** the document has no not-opened list and is unchanged from today.

---

### User Story 2 - Content inside a tar archive is inventoried as if it were extracted (Priority: P1)

The same engineer scans a package whose libraries, pkg-config files and CMake package files sit inside a tar (plain or compressed). The components that extracting the tar and scanning it would produce now appear in the document. Each one says where it came from, as `<archive>!/<member>`.

**Why this priority**: this is the content #1530 found missing. Reporting the gap (US1) is necessary, but most of the value is in filling it.

**Independent Test**: scan a synthetic tree holding a tar with an ELF shared library, a pkg-config file and a CMake package version file. The components match those from scanning the same files extracted, and every occurrence path names the archive and the member.

**Acceptance Scenarios**:

1. **Given** a plain tar holding a shared library, a pkg-config file and a CMake version file, **When** scanned, **Then** the binary component, the pkg-config record and the CMake record appear, each with an occurrence path `<archive>!/<member>`.
2. **Given** the same content as a gzip-compressed tar, **When** scanned, **Then** the result is the same apart from the archive's own name and hash.
3. **Given** the same tar extracted beside the archive, **When** scanned, **Then** each component lists both the extracted path and the `<archive>!/<member>` path, and no component is duplicated.
4. **Given** an opened archive, **When** scanned, **Then** the archive itself is still a file component with its hash, and it is not in the not-opened list.

---

### User Story 3 - Nesting and hostile archives are bounded (Priority: P2)

A tar can hold another tar, and an archive can be crafted to exhaust disk or memory or to write outside its directory. The scan descends only to a fixed depth and within a size and member budget. It never writes outside its own scratch area, and anything it declines is reported, not dropped.

**Why this priority**: descent (US2) must not make a scan unsafe or unbounded. The census decides the numbers; the bounds themselves are required.

**Independent Test**: scan a tar nested deeper than the depth limit, an archive over budget, and a tar whose member paths escape its root. The scan completes, nothing is written outside scratch, and each declined item is listed with its reason.

**Acceptance Scenarios**:

1. **Given** a tar inside a tar, deeper than the limit, **When** scanned, **Then** the innermost archive is listed as not opened with the reason "nesting depth", and the levels above it are scanned.
2. **Given** a tar with members named `../x` or `/etc/x`, **When** scanned, **Then** those members are not extracted outside scratch and are counted as skipped.
3. **Given** any scan, **When** it finishes, **Then** its scratch area has been removed.

---

### Edge Cases

- **A compressed single file is not an archive:** a gzip-compressed file whose content is not an archive (a man page `*.1.gz`) is neither listed as not opened nor turned into a component by this feature.
- **A compressed stream that can't be decoded:** without decoding, the scan can't tell whether an xz or zstd stream holds an archive. Every such stream whose path no OS package owns is a file component and is listed as not opened with the reason `unsupported-compression` (Clarifications 2026-12-03). The OS-package exclusion covers distro payloads such as `*.ko.xz` / `*.ko.zst` kernel modules. FR-001a and FR-001c count what remains. If research adds a decoder for a compression, a stream in it is checked for an archive header, and a single compressed file is then treated like a gzip one: not reported.
- **Files an OS package owns:** an archive at a path claimed by an OS package database (dpkg, rpm, apk) is not reported or opened, the same rule the binary tier applies today.
- **Archives under test-input directories:** in a tree with no OS package database, an archive under `test`, `tests`, `unittests` or `Inputs` is skipped, as the binary tier skips a binary there (#1524). It is counted in the FR-014 log line, not in C223 (research R2).
- **Archives already handled:** Maven jars, Helm charts, `.rpm`, `.ipk` and container layers keep their current handling and are not double-reported.
- **Static `ar` archives (`.a`):** out of scope (#1534, shelved after its census), and not listed as not opened.
- **Special members:** symlinks, hard links, device files and FIFOs inside a tar are not followed or extracted. A link member is scanned only if its target is another member of the same archive.
- **Identical members in different archives:** they behave like identical files on disk today, one component with both occurrence paths.
- **Member order:** the archive's member order never affects the output.
- **A tar that is truncated part-way:** members before the damage are scanned, and the archive is listed with the reason "unreadable".

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001 (measure first; the SDK and the wheel in CI only)**: Before any design is fixed, a probe committed beside the spec and run as `python3 -I -B` MUST record the following. Measurements of the ROCm SDK and the devel wheel run in `kusari-sandbox/waybill-fixture-therock-sdk` workflows only; the public-corpus census (c) may run locally over the targets' pinned trees.
  - **a.** A census of archive files by magic, not extension: tar (ustar/GNU/pax), gzip, xz, zstd, bzip2, zip and 7z, plus `ar` so it can be excluded. Run it over the pinned SDK tree and over the ROCm devel wheel, fetched as `measure-wheels` fetches rocm-sdk-libraries, with its sha256 recorded. For each archive record:
    - path, size and compression;
    - member count and uncompressed size;
    - nesting depth;
    - what the members are, by the same magics: ELF, pkg-config, CMake config and version files, `.dist-info`, other archives.
  - **b.** What waybill emits today for each archive and for the files beside it, joined with `measure-full` / `measure-wheels` output.
  - **c.** Which public-corpus goldens contain any archive file, and the predicted change to each.
  - **d.** The wall time and peak memory to stream the largest archive's members on the runner.

  The probe and its results record the date and every input's sha256. No ROCm SDK or wheel is fetched or scanned locally.
- **FR-002**: An archive the scan does not descend into MUST appear as a file component with its content hash, unless an exclusion in Edge Cases applies.
- **FR-003**: The document MUST list, at document scope, every archive not descended into. Each entry gives the path and one reason from a closed set: `unsupported-compression`, `not-supported-format`, `over-budget`, `nesting-depth`, `unreadable`. `not-supported-format` is an archive format this feature does not descend into (zip and 7z), excluding OS-owned paths and the files an existing reader already opens (Maven jars, Helm charts, `.rpm`, `.ipk`). If research adds a reason, it adds it to the closed set.
- **FR-004**: Before a new `waybill:` row is added for FR-003, research MUST audit whether CycloneDX 1.6 (`compositions`), SPDX 2.3 and SPDX 3.0.1 can state natively that part of the subject was not analysed, and use the native construct where one fits (Principle V). Wherever spec 1677's coverage decision applies, a not-opened archive MUST make it at most `incomplete` for the content it may hold.
- **FR-005**: Members of tar archives, uncompressed or in any compression the scan reads, MUST be scanned as if extracted. Every existing reader and the binary tier see them, within the size and member budget FR-001d sets. The default budget MUST admit every tar in the ROCm devel wheel, #1530's archive included (Clarifications 2026-12-03). An operator MUST be able to raise or lower it.
- **FR-006**: A component found inside an archive MUST carry an occurrence path of the form `<archive path>!/<member path>`. For a member of a nested archive the form repeats, as in `<a>!/<b>!/<member>`.
- **FR-007**: Which compressions are read is decided in research from FR-001a. gzip is read, because its decoder is already in the dependency tree. xz and zstd are read only if research justifies the dependency against the census (constitution: new dependencies must be justified). A compression that is not read MUST be reported under FR-003: every stream in it whose path no OS package owns, whether or not it holds an archive, since the scan cannot tell.
- **FR-008**: Descent MUST stop at a fixed nesting depth chosen in research from FR-001a. An archive beyond that depth MUST be reported as `nesting-depth`.
- **FR-009**: Extraction, if used, MUST stay inside a scratch directory that is removed when the scan ends, success or failure. A member path that would resolve outside it MUST NOT be written.
- **FR-010**: The output MUST be deterministic: the same input gives the same document, independent of member order and of thread scheduling.
- **FR-011**: Nothing MUST be versioned from an archive's or a member's file name.
- **FR-012**: Container-image, rpm, deb, ipk, Helm and Maven archive handling MUST be unchanged. A scan of a tree with no archive files MUST produce the same document as today.
- **FR-013**: All three formats MUST carry the archive components, the occurrence paths and the not-opened list with equal content. Any new catalog row lands with its parity extractors.
- **FR-014**: The binary pass's INFO log MUST report counts:
  - archives seen, opened and not opened, by reason;
  - members scanned;
  - bytes read.

### Key Entities

- **Archive file**: a file in the scanned tree whose magic identifies a multi-member container (tar, zip, 7z) or a compressed stream (gzip, xz, zstd, bzip2). Attributes: path, content hash, format, compression, size, and whether it was opened.
- **Not-opened entry**: one archive the scan declined. Attributes: path, reason (closed set).
- **Member occurrence**: the location of a file inside an archive, written `<archive>!/<member>`, nestable.
- **Budget**: the limits on uncompressed bytes, member count and nesting depth for one scan, set from measurement. The default admits the devel wheel's archives, and an operator can change it.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the ROCm devel wheel, with the default budget, every tar FR-001a finds is opened (#1530's archive included), and every other archive is in the not-opened list with a reason: 0 archives absent from the document.
- **SC-002**: For every opened archive on the fixtures, the pkg-config, CMake package and binary components found among its members equal those from scanning the same members extracted to disk, file for file. A count from FR-001a gives the expected total.
- **SC-003**: Every component that FR-001b records for the SDK tree is present after the change with the same content, apart from added occurrence paths. Corpus goldens change only as FR-001c predicts, with 0 prediction mismatches.
- **SC-004**: Three scans of the same input produce identical documents once serial number and timestamps are masked.
- **SC-005**: Scan time on the SDK fixture rises by no more than the cost FR-001d measures for the archives it opens. The plan states the bound as a ratio to the baseline scan, from that measurement.
- **SC-006**: The synthetic fixtures named in Testing pass in all three formats, and a mutation of each of the following is caught by at least one test:
  - the budget check;
  - the depth limit;
  - the not-opened reporting;
  - the occurrence-path form.

## Testing

Synthetic `waybill-fixture-*` archives are built at test time:
- a plain tar containing an ELF shared library, a pkg-config file and a CMake version file;
- a tar.gz of the same;
- an archive over the budget;
- a tar inside a tar beyond the depth limit;
- a member path that escapes the archive root;
- an unsupported compression.

The tests assert the occurrence paths, the not-opened list and the three formats with `assert_parity`. Mutation tests cover SC-006's list, and the results are recorded beside the spec. After the change, re-measure on the SDK fixture and the devel wheel. Goldens are regenerated only through the `public-corpus.yml` dispatch, and checked against FR-001c's predictions.

## Assumptions

- **Zip is reported, not opened:** zip-format files (wheels, eggs, `.nupkg`, `.vsix`, plain `.zip`) are not descended into by this feature, unless FR-001a shows they hold content the scan misses. Each one no existing reader opens and no OS package owns is a file component and is listed as `not-supported-format` (Clarifications 2026-12-03). Maven jars keep their current handling.
- **Descent is on by default:** it runs within the budget, as reporting does. Research decides from FR-001d whether an operator switch to turn descent off is needed.
- **No containment edge:** where a member came from is carried by the occurrence path. No edge or containment relationship ties a member's component to the archive's. This is consistent with spec 1682, which left ownership to #1807.
- **The archive's own component:** an archive file component is identified the way the binary tier identifies a file today: a file purl with its content hash, no version.
- **One PR:** one gate, one PR. Refs #1530, #1543.
