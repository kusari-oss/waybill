# Feature Specification: The binary tier runs through the cataloger interface

**Feature Branch**: `1699-binary-tier-cataloger`
**Created**: 2026-12-06
**Status**: Draft
**Input**: #1483 slice 3c-2. Related: #1484, #1864, #1862, #1807. Builds on specs 1689, 1692, 1693, 1696, 1697, 1698.

## Context

**Where the plugin work stands.** A reader is a part of waybill that finds packages of one kind. Since spec 1689 readers have been moved behind one interface (a "cataloger"), so that a reader can be added without editing the scan's central code. After spec 1697 all 40 package readers are behind it.

**What is left.** Three parts of a scan find things and are still called by hand, outside the interface: the binary tier (what compiled files say about themselves), the file tier (files no reader claimed), and the archive descent (scanning inside tar files). This spec moves the first. The other two are the next slice.

**Why the binary tier is harder than a reader.** A package reader takes the tree and returns packages. The binary tier takes the tree *and what the package readers found*, and what it returns is used by several later steps.

**Read at `main`, `1593b88`, before writing this** (re-measured by FR-001 to FR-006; nothing below is a result yet):

- The scan's outer function calls the binary tier after the package readers have all finished.
- What it is given: which files an installed package owns (two sets: any package, and OS packages only); which files a Python package's `RECORD` lists; the exclusions; the `--no-binary-scan` mode; whether to skip binaries under test-input directories and the prefixes where that skip does not apply; the versioned names of installed C libraries.
- Three of those are computed by the outer function from the readers' results just before the call (whether the tree is an installed system, the installed prefixes, the versioned names).
- What it returns: packages; the binaries a Python `RECORD` owns; the archives it found on its walk (spec 1683); and, through arguments it writes into, what binaries' embedded source paths showed and which test-input binaries it skipped.
- Later steps use those: installed-library resolution (spec 1531) needs the binary file components; the bundled-source-trees row (C228) is built from the embedded-path findings; owned binaries are attached under their Python package; the archive descent runs on the archives found.
- With `--no-binary-scan=all` the tier returns nothing, and the document says so in an existing row. Whether anything else can make the whole tier's output go missing is not known.

**The standing assumption** (stated by the maintainer for the plugin work): no document changes except where a defect is fixed deliberately, with each change predicted before the code.

## Clarifications

### Session 2026-12-06

- Q: One cataloger or several, and what moves with it? → A: One cataloger, listed last. It walks, analyses binaries and returns its entries plus declared facts: the `RECORD`-owned binaries, the archives found, the embedded-path findings and the skipped test inputs. Its entries are kept apart from the package readers' entries, as today, so the passes that run over the readers' entries do not see them. The three joining steps (installed-library resolution, identity reconciliation, attaching `RECORD`-owned binaries) stay in the outer function and take those facts: they edit entries other readers produced, which a cataloger cannot do.
- Q: How do the three computed inputs reach it? → A: The binary cataloger computes them itself from two things it declares: the installed-library records (an existing fact, read as a declared input) and the OS-package claims. The interface changes in one way: a claims reader is handed the OS-only claim set beside the all-claims one. The `--include-test-binaries` setting, which the outer function reads from the environment today, is read where the context is built.
- Q: Which losses are recorded? → A: The tier is recorded as having run without claims when a claiming reader was lost, as the two existing claim readers are. A whole-tier loss is recorded only if the measurement finds one, each predicted first. A single binary that cannot be read is out of scope (#1864); the measurement lists those paths.
- Noted while reading for these answers (re-measured by FR-001): the binary tier runs only when the package readers run, in the same step of the scan, so it never runs without the dispatcher.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A scan that finds binaries gives the document it gave before (Priority: P1)

Someone scans a tree or image with compiled files. Every document, warning and exit status is what it was before this change.

**Why this priority**: the binary tier produces most of the components of an image scan. Nothing else in this spec matters if this does not hold.

**Independent Test**: scan each baseline tree at the base commit and on the branch; compare three formats, the warnings and the exit status byte for byte.

**Acceptance Scenarios**:

1. **Given** a tree of ELF binaries, **When** it is scanned, **Then** the three documents are byte-identical to the base commit's.
2. **Given** the same tree with an OS package database that owns some of the binaries, **When** it is scanned, **Then** the owned binaries are treated as before and the documents are byte-identical.
3. **Given** a Go binary, a Rust binary with an embedded dependency list, a Python wheel's native library listed in its `RECORD`, an installed C library with a pkg-config record, and a tar holding a binary, **When** each is scanned, **Then** each document is byte-identical.
4. **Given** each `--no-binary-scan` mode, **When** a tree with binaries is scanned, **Then** the documents are byte-identical to the base commit's for that mode.
5. **Given** a tree with no binary, **When** it is scanned, **Then** the documents are byte-identical.

---

### User Story 2 - A scan is no slower (Priority: P2)

Someone scans a large image. The scan takes the time it took.

**Why this priority**: the binary tier dominates the time of large scans, and a change in how it is run can cost time without changing any document.

**Independent Test**: alternate base and branch runs on two trees, at least three each; compare medians against the run-to-run spread.

**Acceptance Scenarios**:

1. **Given** the largest cached corpus target with binaries, **When** it is scanned on the base commit and on the branch in alternation, **Then** the branch's median is within the spread measured between runs of the base commit.
2. **Given** a synthetic tree of many ELF files, **When** the same is done, **Then** the same holds.

---

### User Story 3 - A lost binary tier is in the document (Priority: P3)

Someone scans a tree on which the binary tier's whole output is lost for a reason other than the operator asking for it. The document says so, as it does for a lost package reader.

**Why this priority**: it applies only if the measurement finds such a path. If it finds none, the story is closed by saying so.

**Independent Test**: for each such path found, a tree that reaches it; the document records the tier in `waybill:cataloger-failures` and does not state the scan complete.

**Acceptance Scenarios**:

1. **Given** a tree that reaches a whole-tier loss the measurement found, **When** it is scanned, **Then** the loss is recorded in all three formats, and the predicted document matches.
2. **Given** no such path was found, **When** the measurement is written up, **Then** it states the search that was made and its result, and no document changes.
3. **Given** a claiming reader was lost (spec 1696), **When** the tree is scanned, **Then** the binary tier is recorded as having run without those claims, as the two existing claim readers are.

### Edge Cases

- `--no-binary-scan=all`: the operator's choice, already stated in the document; not a loss. If a claiming reader was lost on such a scan, the tier is not recorded as having run without its claims, because it did not run; this is how the Go binary reader is treated today, and a test pins it.
- `--no-package-db`: the readers do not run; what the binary tier is given and does is measured and unchanged.
- A binary that is a symbolic link to another in the tree (spec 1681), a file an OS package owns by inode but not by path, and a test-input directory inside an installed prefix: covered by a baseline each if no existing test covers them.
- A scan inside an opened archive runs the whole scan, binary tier included; it is one of the baselines.
- A binary an OS package owns through a hard link (owned by file identity, not by path; Unix only): one of the baselines.
- `repo report` and any other command that runs a scan: measured for whether they call the binary tier, and unchanged.
- The order of log lines from different parts of the scan may change; the set of warnings does not.
- A panic or an error inside the analysis of one binary: measured and listed (FR-002), not changed (#1864).

## Requirements *(mandatory)*

### Measured first

- **FR-001**: Before any code, list every input of the binary tier and where each value comes from; every output and every later step that reads it; every diagnostics field and document row it feeds.
- **FR-002**: Before any code, list every path on which the tier is skipped or its output dropped, in whole or for one binary, with a tree that reaches each and what the document says today.
- **FR-003**: Before any code, state for each input whether it fits an existing channel (path claims, a declared input, a context field), and for each that does not, the smallest change that would carry it or the reason the step stays outside the interface.
- **FR-004**: Before any code, measure scan time on the two timing trees at the base commit: at least three runs each, minimum, median and maximum.
- **FR-005**: Before any code, search committed goldens and fixtures for documents that hold binary-tier components, and for every document that records a reader as having run without an input (those gain an entry for the binary tier), and list both with the predicted change for each.
- **FR-006**: Baselines are saved at the base commit for every tree of User Story 1, in three formats, with the warning set and the exit status. Fixture names are `waybill-fixture-*`; binaries are built by the tests or are fixtures already in the repository.

### Behaviour

- **FR-007**: The binary tier MUST run through the cataloger interface as one cataloger, listed after every package reader. The scan's outer function MUST NOT call it directly. Its entries MUST be returned apart from the package readers' entries and joined to them where the outer function joins them today, so that no pass over the readers' entries sees a binary-tier entry it did not see before.
- **FR-008**: Every input MUST reach the tier through a declared channel: both claim sets through the claims channel (which gains the OS-only set for a claims reader), the `RECORD` owners and the installed-library records as declared inputs, and the rest as context fields. The three values the outer function computes today (installed system, installed prefixes, versioned library names) are computed by the cataloger from those. `--include-test-binaries` is read where the context is built, and the outer function reads no environment variable for the binary tier.
- **FR-009**: Every output a later step reads MUST reach that step as a declared fact or as the tier's entries: the `RECORD`-owned binaries, the archives found, the embedded-path findings, the skipped test inputs, and any value a later step needs that the cataloger computed (whether the tree is an installed system). The joining steps (installed-library resolution, identity reconciliation, attaching owned binaries) stay in the outer function and are listed by FR-015.
- **FR-010**: With every reader healthy, every document, warning set and exit status MUST be what it was (FR-006's baselines, the format goldens, the corpus goldens).
- **FR-011**: When a cataloger whose path claims the tier reads was lost, the tier MUST be recorded as having run without that input, as spec 1696 records the existing claim readers, on every such scan on which the tier runs, whether or not the tree holds a binary. Under `--no-binary-scan=all` the tier does not run and is not recorded, as the Go binary reader is not under either mode (measured: that is the existing behaviour for a reader the mode switches off). The tier covers no ecosystem of its own, so the record lowers no ecosystem's completeness claim beyond what the existing records already lower.
- **FR-012**: A whole-tier loss the measurement finds MUST be recorded in `waybill:cataloger-failures`, with an existing reason where one fits, and each changed document MUST be predicted in writing before the code. If the measurement finds none, it says what was searched and no document changes. A single binary that cannot be read is not recorded here (#1864); FR-002 lists those paths.
- **FR-013**: Scan time on the two timing trees MUST be within the run-to-run spread FR-004 measured.
- **FR-014**: A test MUST fail if a direct call to the binary tier returns to the outer function, with a control built from the base commit's call.
- **FR-015**: What the outer function still does between the readers finishing and the documents being written MUST be listed and committed, as the starting point for the file tier, the archive descent and #1484.
- **FR-016**: What the binary tier detects MUST NOT change: no component, identification or edge is added or removed.
- **FR-017**: No new dependency is added.

## Success Criteria *(mandatory)*

- **SC-001**: Every baseline is byte-identical in three formats, warnings and exit status, apart from two kinds of change, each predicted first: a whole-tier loss the measurement finds; and every document of a scan that lost a claiming reader, which gains the binary tier in its lost-reader record and in the completeness reason that names the catalogers. That second kind includes committed baselines of earlier specs (spec 1696's lost OS readers), found by FR-005.
- **SC-002**: The format goldens are unchanged except the three for the rpm fixture, which holds a Berkeley DB rpm database and so records a lost claiming reader (they change as SC-001 says). All 87 corpus goldens are byte-identical after regeneration through the corpus workflow.
- **SC-003**: Zero direct calls to the binary tier from the outer function; the test of FR-014 finds the base commit's call in its control.
- **SC-004**: On both timing trees the branch's median is within the base commit's measured spread.
- **SC-005**: Three scans of each tree give identical output, and the three formats hold the same packages.
- **SC-006**: Every mutation is caught by a test: the tier's output, each input channel, each recorded loss, each skip mode.
- **SC-007**: Zero prediction mismatches, or each explained and the prediction corrected before the gate.
- **SC-008**: The list of FR-015 is committed.

## Assumptions

- "The binary tier" is everything the outer function reaches through its one call into the binary module, including the walk that finds binaries and archives.
- The archives the tier finds on its walk reach the archive descent as a declared fact. The descent itself does not move.
- One gate, one PR. If the measurement shows the tier cannot move in one PR without changing a document, the spec is narrowed and says what was left.

## Out of Scope

- The file tier and the archive descent (slice 3c-3).
- #1862 (who made a claim), #1864 (partial losses), #1807 (device-code ownership).
- Any change to what the binary tier detects, or to `--no-binary-scan`.
