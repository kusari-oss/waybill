# Feature Specification: The last readers called directly run through the cataloger interface

**Feature Branch**: `1697-last-four-readers`
**Created**: 2026-12-06
**Status**: Draft
**Input**: #1483 slice 3c-1. Related: #1865, #1863, #1484. Builds on specs 1689, 1690, 1692, 1693, 1696.

## Context

**Where the plugin work stands.** A reader is a part of waybill that finds packages of one kind. Since spec 1689 readers have been moved behind one interface (a "cataloger"), so that a reader can be added, ordered, failed and recorded without editing the scan's central function. After spec 1696, 37 readers run that way.

**What is left.** The central function still makes four direct reader calls: three readers, and one stub that reads nothing.

| Reader | What it reads | Why it matters here |
|---|---|---|
| Yocto image manifest | `build/tmp/deploy/images/<machine>/<image>.manifest` | returns packages only |
| pants | Pex lockfiles in a Pants repository | returns packages, and one part of a repository-wide summary whose other parts already come from catalogers |
| Helm | a chart at the scan root | can fail as a whole, and today the document says nothing when it does (#1865) |
| Berkeley DB rpm | nothing | a stub: it returns nothing whatever it is given, and a documented flag claims to enable it (#1863) |

Once these are moved, the central function calls no reader by hand. What it still does itself is then the list of things that are not readers, which is where #1484 starts.

**Read at `main`, `18f4e022`, before writing this** (re-measured by FR-001 to FR-006; nothing below is a result yet):

- The Helm reader looks only at `Chart.yaml` in the scan root. With none there it returns nothing.
- It records one value in the scan's diagnostics (how charts were extracted).
- Whether it renders templates comes from a flag the scan command exports as an environment variable, which the central function reads. The reader itself reads a second variable, a render timeout. (The description given for this spec said the reader names the first variable; it names the second.)
- Its errors come from reading the chart: a `Chart.yaml` that cannot be read or parsed, and a packaged dependency (subchart tarball) that cannot be processed, among five error kinds listed in `research.md` R3. The central function turns any that reach it into one warning and no packages. A packaged chart given with `--helm-chart` is resolved by the scan command before any reader runs.
- The pants reader's summary part is put first when the parts are merged, with a comment saying that it leads because the reader is not a cataloger.

**The assumption this work runs under** (stated by the maintainer): moving readers behind the interface changes no document, except where a defect found on the way is fixed deliberately, with the change predicted before the code.

## Clarifications

### Session 2026-12-06

- Q: How is a Helm error recorded? → A: A chart that cannot be read (a `Chart.yaml` that does not parse, a packaged dependency that cannot be opened) is recorded in C255 with the existing reason `unreadable-input`, a failure. A failed `helm` render under `--helm-render` stays a warning with the unrendered result and is not recorded: the reader's output is present, and recording partial results is #1864.
- Q: What happens to the Berkeley DB stub and `--include-legacy-rpmdb`? → A: The stub and its call are deleted. The flag and its environment variable stay accepted; `--help` says the flag currently has no effect and that such a database is recorded as a known gap; passing it logs one warning saying so.
- Q: Does the Helm render timeout variable move to the cataloger context? → A: Yes, with the render setting, as one Helm options value. The reader names no variable.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A scan that uses one of these readers gives the document it gave before (Priority: P1)

Someone scanning a Yocto build tree, a Pants repository or a Helm chart gets the same document after the reader moves.

**Why this priority**: the move must be invisible. A reordered entry or a lost summary part changes a document someone already consumes.

**Independent Test**: scan one saved tree per reader at the base commit and after; compare the three formats byte for byte.

**Acceptance Scenarios**:

1. **Given** a Yocto image manifest, **When** scanned before and after, **Then** the CycloneDX, SPDX 2.3 and SPDX 3 documents are byte-identical.
2. **Given** a Pants repository with a Pex lockfile, alone and with a JVM lockfile, **When** scanned, **Then** each document is byte-identical, including the repository-wide resolve summary.
3. **Given** a Helm chart, scanned with and without `--helm-render` on a machine with no `helm`, **When** scanned, **Then** each document and its warnings are what they were.
4. **Given** a tree with none of the four, **When** scanned, **Then** the document is byte-identical and no new warning appears.
5. **Given** any of these trees, **When** scanned three times, **Then** the three results are identical.

---

### User Story 2 - A Helm chart that cannot be read is in the document (Priority: P1)

Someone scanning a chart whose `Chart.yaml` or packaged dependency cannot be read sees, in the document, that the Helm reader contributed nothing and why.

**Why this priority**: today that scan produces a document with no Helm component and no sign that one was expected (#1865). It is the last known whole-reader loss that only a log line reports.

**Independent Test**: scan a chart with a `Chart.yaml` that is not valid; read C255 and the completeness fields in the three formats.

**Acceptance Scenarios**:

1. **Given** a chart whose `Chart.yaml` cannot be parsed, **When** scanned, **Then** C255 names the Helm reader, the reason `unreadable-input`, and the file, in all three formats, and graph completeness is not `complete`.
2. **Given** a chart with a packaged dependency that cannot be read, **When** scanned, **Then** the same, naming that file where the error is about it.
3. **Given** a readable chart, **When** scanned, **Then** no such record appears.
4. **Given** no `Chart.yaml` at the scan root, **When** scanned, **Then** the Helm reader records nothing.

---

### User Story 3 - The central function calls no reader (Priority: P2)

A contributor reading the scan's central function finds no reader called by name, and a written list of what it still does.

**Why this priority**: it is the state #1484 starts from. It changes no document.

**Independent Test**: the reachability test finds no direct call, with a control built from the base commit's calls; the committed list names every remaining step.

**Acceptance Scenarios**:

1. **Given** the source after this change, **When** the reachability test runs, **Then** it finds no direct call to any of the readers moved here, and it finds each of the base commit's calls in its control.
2. **Given** a direct call added back, **When** the test runs, **Then** it fails.
3. **Given** the committed list of the central function's remaining steps, **When** read, **Then** each step is classed as a merge of facts or a later pass, and none is a reader.

---

### User Story 4 - The Berkeley DB flag says what it does (Priority: P3)

Someone reading `--help` is not told that a flag enables a reader that does not exist.

**Why this priority**: it is a false statement in the interface, but it changes no scan result.

**Independent Test**: read `--help`; scan a Berkeley DB tree with the flag and read the warning and the document.

**Acceptance Scenarios**:

1. **Given** `--help`, **When** read, **Then** it says the flag currently has no effect.
2. **Given** any scan with the flag or its environment variable set, **When** run, **Then** it succeeds as without it and logs one warning that the flag has no effect.
3. **Given** a Berkeley DB rpm tree, **When** scanned with or without the flag, **Then** the document carries spec 1696's known-gap record, as before.

### Edge Cases

- A Helm chart below the scan root, not at it: the reader does not look there today and must not start.
- A packaged chart given with `--helm-chart`: resolved before the readers run, as today; its document is unchanged.
- `--helm-render` with no `helm` on the machine, a render that times out, or one that exits with an error: a warning and the unrendered result, not recorded, as today.
- A Pants repository where a cataloger's summary part and the pants reader's part describe the same resolve: the merged summary is what it was.
- A Pants repository with no Pex lockfile: the reader returns nothing, logs nothing, and contributes no summary part, so a non-Pants scan is unchanged.
- A Yocto tree with both an image manifest and an opkg database: the two readers' packages are merged as before.
- A scan inside an opened archive (spec 1683): the inner scan runs the same readers; an inner Helm failure reaches the outer document with its file as `<archive>!/<member>`.
- The pants reader failing: it returns no error today; if the measurement finds a path that drops its output, that path is listed and recorded as `unreadable-input` when the input is there and cannot be read.
- A reader listed in the wrong order relative to another that reads its summary part: none reads it; the merge is done after dispatch.

## Requirements *(mandatory)*

### Measure first (before any code)

- **FR-001**: For each of the four readers the work MUST record its inputs, everything it returns besides entries, every value of the scan's diagnostics it writes, and every path on which its output is dropped, with a tree that reaches each such path and what the document says today.
- **FR-002**: The work MUST record which inputs make the Helm reader return an error, by running each.
- **FR-003**: The work MUST record whether the order of summary parts changes the merged pants summary: a tree where it does, or a statement that none was found and what was tried.
- **FR-004**: The work MUST list every place each Helm variable is read.
- **FR-005**: The work MUST list every step the central function still performs once no reader is called by hand, each classed as a merge of facts, a later pass over the entries, or something else, and commit the list.
- **FR-006**: Baselines in the three formats, plus warnings, MUST be saved at the base commit for: a Yocto image manifest; a Pants repository with a Pex lockfile, alone and with a JVM lockfile; a Helm chart with and without `--helm-render` and no `helm` available; a tree with none of the four. Fixture names are `waybill-fixture-*`.

### Behaviour

- **FR-007**: The Yocto image-manifest, pants and Helm readers MUST run through the cataloger interface and MUST NOT be called directly from the central function.
- **FR-008**: Entry order MUST be what it was.
- **FR-009**: The pants reader MUST return its summary part the way the other producers of that summary do, and the merged summary MUST be what it was for every baseline.
- **FR-010**: Whether Helm renders templates, and the render timeout, MUST reach the reader through the cataloger context as one options value, read once where the context is built. Neither the central function nor the reader reads an environment variable for them; defaults and accepted values are what they were.
- **FR-011**: What the Helm reader records in the scan's diagnostics MUST reach the place that reads it today.
- **FR-012**: A chart that cannot be read MUST be recorded in C255 as `unreadable-input` with the file when the error is about one (for an error inside a packaged dependency, that dependency's file under the scan root), and the completeness claim withheld for the three package types the reader emits (charts, tagged images, digested images); the scan continues and exits as before. A failed render MUST NOT be recorded and MUST keep its warning and its unrendered result.
- **FR-013**: For each tree FR-002 finds, the changed document MUST be predicted in the measurements before the code, and a test MUST hold the result.
- **FR-014**: The Berkeley DB stub and its call MUST be removed. `--include-legacy-rpmdb` and its environment variable MUST stay accepted; `--help` MUST say the flag currently has no effect; a scan given either MUST log one warning saying so and otherwise behave as without it; a command that does not scan accepts the flag silently, as today. The flag's value MUST NOT be passed into the scan: with the stub gone nothing reads it. (Added at plan, research R5.)
- **FR-015**: With every reader healthy, every document and exit status MUST be what it was and the same warnings MUST be logged (the order of different readers' lines may change, as specs 1694 and 1696 allowed; a scan given `--include-legacy-rpmdb` gains FR-014's warning).
- **FR-016**: The reachability test MUST cover every reader moved here, with a control built from the base commit's direct calls.
- **FR-017**: No new Cargo dependencies.

### Key Entities

- **Cataloger**: a reader behind the common interface; it returns entries, facts, claims, or an error with a reason.
- **Summary part**: one producer's share of the Pants resolve summary; the parts are merged into one document-scope statement.
- **Failure record** (C255): the document's record of a reader whose output is missing.
- **Remaining-steps list**: the committed list of what the central function does that is not a reader.

## Success Criteria *(mandatory)*

- **SC-001**: Every baseline of FR-006 is byte-identical after the change in all three formats, with the same set of warnings.
- **SC-002**: The trees of FR-013 match their predictions in every field predicted; no other committed golden changes. If a committed golden is one of those trees, it is named in the predictions before the gate runs.
- **SC-003**: All 87 corpus goldens, regenerated on CI from the branch, are byte-identical to the committed ones.
- **SC-004**: The central function calls no reader directly: the count in the measurements goes from 4 to 0, and the reachability test fails if one returns.
- **SC-005**: Three scans of each baseline tree give identical results.
- **SC-006**: Mutations of each moved reader's output, the Helm error record, the render setting and the summary merge are each caught by a test; anything not caught is listed with the reason.
- **SC-007**: One run of the pre-PR gate passes in the default configuration; one PR.

## Assumptions

- The Helm reader keeps looking only at the scan root.
- The new warning for `--include-legacy-rpmdb` is the one deliberate change to warnings on a healthy scan, and only when the flag is passed.
- Before the gate, the committed goldens are searched for trees that reach a newly recorded error, because spec 1696's gate found one the predictions had not named.
- Out of scope: the binary tier, file tier and archives (slice 3c-2); #1862; #1864; implementing a Berkeley DB reader; Helm charts below the scan root.
