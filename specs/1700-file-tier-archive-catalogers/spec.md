# Feature Specification: The file tier and the archive descent run through the cataloger interface

**Feature Branch**: `1700-file-tier-archive-catalogers`
**Created**: 2026-12-06
**Status**: Draft
**Input**: #1483 slice 3c-3. Related: #1484, #1864. Builds on specs 1683, 1689, 1692, 1693, 1696, 1697, 1699.

## Context

**Where the plugin work stands.** A reader is a part of waybill that finds things of one kind. Since spec 1689, readers have been moved behind one interface (a "cataloger"), so a reader can be added without editing the scan's central code. After spec 1699 the 40 package readers and the binary tier are behind it.

**What is left.** Two parts of a scan that find things are still called by hand, both from the scan command and neither from the scan's outer function:

- the **file tier**: files no component accounts for, reported as file components when the operator asks with `--file-inventory`;
- the **archive descent** (spec 1683): scanning inside each tar the binary tier's walk found, then merging what it finds into the result.

This spec moves both (`specs/1699-binary-tier-cataloger/measurements/scan-path-steps.md`).

**Why these are harder than a reader.** A reader takes the tree and returns packages. The file tier takes the tree *and every component the rest of the scan produced*, because it reports only what nothing else accounts for. The archive descent runs the whole scan again on each archive.

**Read at `main`, `890c212`, before writing this.** The points below are re-measured by FR-001 to FR-006; none of them is a result yet.

- **The file tier is set up and called at two sites,** each building the same five things: the mode, the orphan exclusion globs, the de-duplication index of covered paths, the source-shape restriction and the walker settings.
  - **The scan's own call** runs late in the scan command, after the command's own passes over the components (its comment says after the propagation of non-runtime scope), and before the test-scope pass.
  - **The call for each opened archive** sits inside the function the descent uses to rescan a member. It runs on that member's raw scan result, before any of the command's passes.
- **The two sites differ.** Only the scan's call:
  - skips the tier when `--exclude-path` names the scan root;
  - logs its summary line;
  - keeps the walker's counters for the document (the `waybill:file-inventory-*` counters).
  
  The archive call uses an empty exclusion set and discards its counters. Whether that is a defect, or only a difference no document can show, is not known.
- **Both sites build the de-duplication index the same way.** It is built from the components in hand plus the test-input binaries the binary tier skipped (C223), except under `full`, which uses an empty index.
- **The descent runs right after the scan's outer function returns,** on the archives the binary tier found, which arrive as the internal fact `binary::ARCHIVES`.
  - It extracts each tar to a scratch directory and rescans it through the outer function, with this scan's flags. The rescan has no scan-target name and no exclusions.
  - It merges the member results by occurrence path (`<archive>!/<member>`).
  - Archives it does not open are listed in C252.
- **One whole-descent loss is visible in the code.** When no scratch directory can be created, no archive is opened and a WARN says so. Read at plan: C252 also lists every tar as `unreadable` on this path (research R6), so the document records it.

**The standing assumption**, stated by the maintainer for the plugin work: documents change only where a defect is fixed deliberately, and each change is predicted before the code.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A scan gives the document it gave before (Priority: P1)

Someone scans a tree, with or without `--file-inventory`, with or without tars in it. Every document, warning and exit status is what it was before this change.

**Why this priority**: both parts produce components operators rely on: the file tier for unclaimed files and the descent for everything inside an archive. Nothing else in this spec matters if this does not hold.

**Independent Test**: scan each baseline tree at the base commit and on the branch, and compare the three formats, the warning set and the exit status byte for byte.

**Acceptance Scenarios**:

1. **Given** a tree with unclaimed files, **When** it is scanned under each `--file-inventory` mode (`off`, `orphan`, `full`, `source-tree`, and `source-tree` with a source-shape restriction), **Then** the three documents are byte-identical to the base commit's.
2. **Given** a tree holding a tar whose members include a package manifest, a binary and an unclaimed file, **When** it is scanned with and without a file inventory, **Then** the documents are byte-identical.
3. **Given** a tar over the byte or member budget, and a tar nested deeper than the depth limit, **When** each is scanned, **Then** the documents, including C252, are byte-identical.
4. **Given** `--exclude-path` naming the scan root, and a tree with test-input binaries (C223), **When** each is scanned with a file inventory, **Then** the documents are byte-identical.
5. **Given** a directory scan and an image rootfs scan, **When** each is scanned with a file inventory, **Then** the documents are byte-identical. This pins the build-directory skip, which applies to directories only.

---

### User Story 2 - The file tier is defined once (Priority: P2)

A maintainer changes how the file tier is set up. They change it in one place, and the change applies both to the scan and to every archive it opens.

**Why this priority**: today the setup is copied, and the copies already differ (Context). A third copy, or a fix applied to one copy only, would make the scan and its archives disagree without anyone noticing.

**Independent Test**: count the places that build the file tier's settings, and check that one test fails when either the scan's or an archive's file tier is removed.

**Acceptance Scenarios**:

1. **Given** the branch, **When** the code is searched for where the file tier's settings are built, **Then** there is one place.
2. **Given** each difference between the two sites that FR-002 found, **When** the spec's measurement is written, **Then** each difference is either kept as an explicit, named parameter of the one definition, or removed with the document change predicted.

---

### User Story 3 - A lost file tier or descent is in the document (Priority: P3)

Someone scans a tree on which the file tier's or the descent's whole output is lost for a reason other than the operator asking. The document says so, as it does for a lost package reader.

**Why this priority**: it applies only to the loss paths the measurement finds. If it finds none for a tier, that tier's part closes by saying what was searched.

**Independent Test**: for each such path found, build a tree that reaches it. The document records the loss in `waybill:cataloger-failures` and does not claim the scan is complete.

**Acceptance Scenarios**:

1. **Given** no scratch directory can be created, **When** a tree holding a tar is scanned, **Then** the document is unchanged from the base commit's, and a test pins it. Read at plan: every tar is already listed in C252 as `unreadable` on this path (research R6).
2. **Given** any other whole-tier loss the measurement found, **When** a tree that reaches it is scanned, **Then** the loss is recorded in all three formats as predicted.
3. **Given** the binary tier did not run (`--no-binary-scan=all`), **When** a tree holding a tar is scanned, **Then** what the descent does is unchanged from the base commit and pinned by a test.

---

### User Story 4 - The next slice starts from a list (Priority: P3)

A maintainer starts #1484, the cross-reader passes. They start from a committed list of what the scan command still does between the scan's outer function returning and the documents being written.

**Why this priority**: after this spec, nothing that finds things is called by hand. What remains is passes, which is #1484.

**Independent Test**: the list exists and is checked against the code: every call it names exists, and every call in that stretch is named.

**Acceptance Scenarios**:

1. **Given** the branch, **When** the list is read, **Then** it names each step in order with a class, as spec 1699's list does.

### Edge Cases

- **`--no-package-db`.** The readers and the binary tier do not run. The measurement records what the file tier and the descent do then (no archives fact), and that stays unchanged.
- **`--no-binary-scan=all`.** The binary tier does not run, so no archives are found. The descent has nothing to do, and that is not a loss.
- **A zero byte budget** (`--archive-max-bytes 0`). Nothing is opened, by the operator's choice. It is already in C252, and it is not a loss.
- **A tar inside a tar** at and beyond the depth limit. Both are baselines.
- **An archive member that is itself excluded or a test input.** The rescan gets no exclusions today; the measurement records this, and it does not change.
- **`--split`, `repo report` and any other command that runs a scan.** Each is measured for whether it calls the file tier or the descent. Each stays unchanged.
- **Log lines.** The order of log lines from different parts of the scan may change. The set of warnings does not.
- **Partial losses.** One archive that cannot be extracted, or one file the walker cannot read, is a partial loss (#1864). It is listed by FR-002 and not changed. Both are already counted in C252 and the walker's counters.

## Requirements *(mandatory)*

### Measured first

- **FR-001**: Before any code, list every input of the file tier and of the descent and where each value comes from: components, path sets, facts, operator flags, environment variables and context. Also list every output and every document row it feeds: the file-tier counters and mode rows (C91, C93 to C97, C156, C168), C223 as an input, and C252.
- **FR-002**: Before any code, list every difference between the file tier's two call sites. For each, give a tree on which it would change a document, or the reason no tree can.
- **FR-003**: Before any code, list every path on which either tier is skipped or its output dropped, in whole or in part. For each, give a tree that reaches it and what the document says today, and predict it before checking.
- **FR-004**: Before any code, state which components the file tier de-duplicates against at each site, and at which point in the scan. Then decide whether the file tier becomes:
  - a cataloger in a later phase that runs once the resolved components exist, or
  - a declared consumer of the resolved set, reached through the interface.
  
  Record the reason. The decision MUST NOT move the file tier relative to any pass: at each site it sees exactly the components it sees today.
- **FR-005**: Before any code, measure scan time at the base commit, with at least three runs each, reporting minimum, median and maximum. Use two trees: a large tree under `--file-inventory=full`, and a tree with many tar members.
- **FR-006**: Save baselines at the base commit for every tree of User Story 1, in three formats, with the warning set and the exit status. Fixture names are `waybill-fixture-*`, and tars and binaries are built by the tests.

### Behaviour

- **FR-007**: The scan command MUST NOT call the file tier's walker or the archive descent directly.
  - **The file tier** is reached through the cataloger interface, in the place FR-004 decides.
  - **The descent** is reached through the scan's one entry point, which runs the interface. It is not a cataloger: it finds nothing itself, and its output is merged scan results (amended at plan, research R3).
- **FR-008**: The file tier MUST be defined once, and that one definition serves the scan and every opened archive. Each difference FR-002 found is either an explicit parameter of that definition, which keeps the document, or removed with its document change predicted in writing.
- **FR-009**: The descent MUST take the archives as the declared fact `binary::ARCHIVES`. It MUST scan each opened archive through the same entry point the top-level scan uses, so that an archive's members go through the same catalogers, the file tier included, with the flags they get today.
- **FR-010**: Every input MUST reach either tier through a declared channel: a context field, a declared input or fact, or the resolved set FR-004 names. No environment variable is read for them outside where the context is built.
- **FR-011**: With nothing lost, every document, warning set and exit status MUST be what it was. This covers FR-006's baselines, the format goldens and the corpus goldens.
- **FR-012**: A whole-tier loss the measurement finds MUST be recorded in `waybill:cataloger-failures`, with an existing reason where one fits, and each changed document MUST be predicted in writing before the code. If the measurement finds none for a tier, it says what was searched, and no document changes. A partial loss is not recorded here (#1864).
- **FR-013**: The operator's choices are not losses and change nothing: `--file-inventory=off`, a zero archive budget, the depth limit, and the binary tier off.
- **FR-014**: A test MUST fail if a direct call to either tier returns to the scan command. Its control is built from the base commit's calls.
- **FR-015**: Scan time on the two timing trees MUST be within the run-to-run spread FR-005 measured.
- **FR-016**: What the scan command still does between the scan's outer function returning and the documents being written MUST be listed and committed, as the starting point for #1484.
- **FR-017**: What either tier detects MUST NOT change: no component, file or archive is added or removed, except by a predicted fix under FR-008 or FR-012.
- **FR-018**: No new dependency is added.

## Success Criteria *(mandatory)*

- **SC-001**: Every baseline is byte-identical in three formats, warnings and exit status. The only exceptions are changes predicted in writing first, under FR-008 (a removed site difference) or FR-012 (a recorded whole-tier loss).
- **SC-002**: The format goldens are unchanged, and all corpus goldens are byte-identical after regeneration through the corpus workflow.
- **SC-003**: The scan command makes zero direct calls to either tier, and the test of FR-014 finds the base commit's calls in its control.
- **SC-004**: The file tier's settings are built in exactly one place.
- **SC-005**: On both timing trees, the branch's median is within the base commit's measured spread.
- **SC-006**: Three scans of each tree give identical output, and the three formats hold the same packages and files.
- **SC-007**: Every mutation is caught by a test: removing either tier's output (for the scan, and for an opened archive), each input channel, each site parameter FR-008 keeps, and each recorded loss.
- **SC-008**: There are zero prediction mismatches, or each is explained and the prediction corrected before the gate.
- **SC-009**: The list of FR-016 is committed.

## Assumptions

- "The file tier" means everything the scan command reaches through its calls into the file-tier walker, including building the settings. "The descent" means everything it reaches through its one call into the archive module, including the rescan.
- Test scope (spec 1533), CI scope, and the passes between the scan's outer function and the file tier are passes, not finders. They stay where they are (#1484).
- This is one gate and one PR. If the measurement shows a tier cannot move without changing a document beyond a predicted fix, the spec is narrowed and says what was left.

## Out of Scope

- #1484 (the cross-reader passes and operator selection of catalogers) and #1864 (partial losses).
- Any change to which files the file tier reports, to the archive formats, budgets or limits, or to C252's vocabulary.
- Giving an archive's rescan the scan's exclusions or scan-target name: this is a behaviour change, filed separately if FR-002 shows it matters.
