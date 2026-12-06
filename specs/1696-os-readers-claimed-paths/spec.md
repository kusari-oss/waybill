# Feature Specification: The OS-package readers, maven and go_binary run through the cataloger interface

**Feature Branch**: `1696-os-readers-claimed-paths`
**Created**: 2026-12-05
**Status**: Draft
**Input**: #1483 slice 3b. Builds on specs 1689 (the interface), 1692 (recorded failures), 1693 (inputs between catalogers) and 1694 (slice 3a).

## Context

**Where the plugin work stands.** A reader is a part of waybill that finds packages of one kind. Since spec 1689 readers are being moved behind one interface (a "cataloger"), so that a reader can be added, ordered, failed and recorded without editing the scan's central function. After spec 1694, 29 readers run that way.

**What is left, and why.** The readers of installed operating-system packages (dpkg, apk, pacman, Homebrew, opkg, and the sqlite rpm database reader) are still called one by one from the central function. Each does two things: it returns packages, and it says which files on disk those packages own (the "claimed paths"). Two other readers, maven and go_binary, are also still called by hand, for one reason: they take the claimed paths, so that a jar or a Go binary owned by an OS package is not reported a second time. They cannot move until what they read comes from a cataloger.

**Read at `main`, `d3793c98`, before writing this** (each item is re-measured by FR-001 to FR-005; nothing below is a result yet):

- Order today: dpkg, apk, pacman, Homebrew and opkg run before the shared walk of the tree; the readers already on the interface run during and after it; the sqlite rpm database reader runs after them; then go_binary; then the legacy rpm database reader; then maven.
- There are two claim sets, each with a twin keyed by file identity (device and inode) on Unix. The OS set holds only what OS-package readers claimed. The shared set holds the OS set plus what the `.ipk` archive reader and the catalogers claimed. Both leave the central function and are read later (the binary tier, the test-scope pass, the archive merge).
- The interface already carries claims from a cataloger, but only into the shared set. Only maven's tests and the interface's own tests use that channel.
- Homebrew claims nothing (a documented gap). opkg and the sqlite rpm reader return no error at all.
- A read error from dpkg, apk, pacman or Homebrew is logged at DEBUG as "expected" and the reader's whole output is dropped; the document says nothing. Spec 1692 listed these.
- The OS readers take values the central function reads from `os-release` (a namespace per reader, the distribution version). The cataloger context carries the version only.
- Also still called by hand and not named by this slice: the Helm reader (its whole-reader failure is a WARN and nothing in the document) and the Yocto image-manifest reader.

**The assumption this work runs under** (stated by the maintainer): moving readers behind the interface changes no document, except where a defect found on the way is fixed deliberately, with the change predicted before the code.

## Clarifications

### Session 2026-12-05

- Q: Do the whole-reader drops logged at DEBUG (dpkg, apk, pacman, Homebrew) become recorded failures in this slice? → A: Yes. A database that exists and cannot be read is a failure recorded in C255. A database that is absent is not an error and records nothing; a reader that returns an error for an absent database is corrected to return nothing. Each document that changes is predicted before the code.
- Q: Do the Helm and Yocto image-manifest readers move in this slice? → A: No. A later slice.
- Q: What do maven and go_binary do when an OS-package reader was lost? → A: They run as if that reader claimed nothing, keep their output, and are recorded with `input-unavailable`, as spec 1693 defines. Duplicate components are possible in that scan.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A scan of an installed system gives the document it gave before (Priority: P1)

Someone scanning a container image or root filesystem gets the same packages, in the same order, with the same file ownership, after the OS-package readers move behind the interface.

**Why this priority**: installed-system scans are the most common use, and a move that reorders entries or loses a claim changes which components appear.

**Independent Test**: scan one saved tree per OS-package reader at the base commit and after; compare the three formats byte for byte.

**Acceptance Scenarios**:

1. **Given** a tree with a dpkg database and files it owns, **When** scanned before and after, **Then** the CycloneDX, SPDX 2.3 and SPDX 3 documents are byte-identical.
2. **Given** the same for apk, pacman, Homebrew, opkg and the sqlite rpm database, **When** scanned, **Then** each is byte-identical. (The legacy rpm database reader is a stub that returns nothing, found at plan, research R7; it is not moved.)
3. **Given** a tree with two OS package databases, **When** scanned, **Then** entries appear in the order they did before.
4. **Given** any of these trees, **When** scanned three times, **Then** the three results are identical.

---

### User Story 2 - A jar or Go binary an OS package owns is treated as owned, as today (Priority: P1)

Someone scanning a system where an OS package ships a jar or a Go binary gets the same document as today.

**Measured at the base commit** (`measurements/claim-sets.md`; this story's first wording, "reported once", was wrong): a claimed jar is still reported by its Maven coordinate, tagged `waybill:co-owned-by`, and is not mistaken for the scan's own build output; a claimed Go binary is still read, and only the diagnostic entry for unreadable build information is withheld. The package-less file component is what a claim removes, and later passes do that from the same claim sets.

**Why this priority**: this is the reason maven and go_binary read the claimed paths. If the claims arrive late, empty or in the wrong set, owned jars lose their tag and can be taken for the scan's subject, and every Go toolchain binary an OS package ships gains a diagnostic component.

**Independent Test**: a tree where a dpkg package owns a jar and a Go binary, and a second of each is owned by nothing; scan before and after.

**Acceptance Scenarios**:

1. **Given** a jar owned by an OS package and a Go binary with unreadable build information owned by one, **When** scanned, **Then** the jar's component is tagged as co-owned and the binary has no diagnostic entry, as before.
2. **Given** an unowned jar and such a Go binary beside them, **When** scanned, **Then** the jar has no tag and the binary has its diagnostic entry, as before.
3. **Given** a file claimed only by a non-OS reader, **When** scanned, **Then** it is in the shared claim set and not in the OS claim set, as before.
4. **Given** a hard link to an OS-owned file (Unix), **When** scanned, **Then** it is treated as owned, as before.

---

### User Story 3 - A lost OS-package reader is visible to the readers that depend on it (Priority: P2)

Someone reading a document from a scan where an OS-package reader failed can see that maven and go_binary ran without the ownership information they normally use.

**Why this priority**: without it, duplicates caused by a lost reader look like real findings.

**Independent Test**: run the scan with a test cataloger list in which one OS-package reader fails; read C255.

**Acceptance Scenarios**:

1. **Given** an OS-package reader that fails (a test cataloger, or a database that cannot be read) and a tree with jars and Go binaries, **When** scanned, **Then** maven and go_binary still run and keep their output, and the document records for each that its input from that reader was unavailable.
2. **Given** maven or go_binary listed before a reader that declares claims, **When** the scan starts, **Then** it is rejected with one warning and a recorded `registration-failed`, as spec 1693 defines, and the other readers run.
3. **Given** every OS-package reader healthy, **When** scanned, **Then** no such record appears.

---

### User Story 4 - Adding an OS-package reader no longer means editing the central function (Priority: P3)

A contributor adding a reader for another package database writes the reader and one registration line; its claims reach maven, go_binary and the later passes without further edits.

**Why this priority**: it is the purpose of #1483, but it has no effect on any document today.

**Independent Test**: a test cataloger that returns one entry and one OS claim, added to the list; its claim is in both claim sets and suppresses a jar it covers.

**Acceptance Scenarios**:

1. **Given** a new cataloger that claims a path as OS-owned, **When** scanned, **Then** the path is in the OS claim set and the shared claim set, and maven does not report a jar at that path.
2. **Given** the reachability test, **When** an OS-package reader, maven or go_binary is called directly from the central function again, **Then** the test fails.

### Edge Cases

- A tree with no package database at all: every OS-package reader returns nothing and no warning, as today.
- A database that exists and cannot be read: today a DEBUG line and no output. After this change it is a recorded failure (FR-017).
- A database that is absent: no error, no record, no warning, in every OS-package reader.
- An unreadable database is a failure, so under spec 1695 an inferred root that is not at the scan root is withdrawn (the lost packages could be anywhere). A root at the scan root, a scanned image and a named root are unaffected.
- An unreadable database also records maven and go_binary as having run without its claims, and lowers their ecosystems' completeness as spec 1693 defines, whether or not the tree holds a jar or a Go binary: both readers run on every scan.
- opkg's "is this an SDK sysroot or a root filesystem" ambiguity is recorded at document scope today; it must still be.
- The sqlite rpm reader runs after the shared walk today and its entries land after the walk's; the legacy reader later still. Positions are kept.
- Homebrew claims nothing; it must not start claiming.
- The scan root is itself inside an opened archive (spec 1683): the sub-scan's claim sets are merged into the parent's as before.
- The `--no-binary-scan` modes that skip go_binary: it is not registered, and nothing records an unavailable input for a reader that did not run.
- A cataloger that claims a path outside the scan root.
- Windows: no file-identity twin of either claim set.

## Requirements *(mandatory)*

### Measure first (before any code)

- **FR-001**: The work MUST list every reader still called by hand from the central function at the base commit, with what each takes and returns, and state which of them this slice moves.
- **FR-002**: For each OS-package reader the work MUST record its inputs, everything it returns besides entries, and every path on which its output is dropped, with a tree that reaches each such path. Spec 1692's list is the starting point and is re-run, not copied.
- **FR-003**: The work MUST record every writer and every reader of each claim set, and whether any reader both adds to a set and reads it.
- **FR-004**: The work MUST record the order these readers run in and, for each adjacent pair, whether swapping them changes any document, by running it.
- **FR-005**: Baselines in the three formats, plus warnings, MUST be saved at the base commit for: one tree per OS-package reader; a maven tree and a go_binary tree each with and without OS-owned files; a tree with two OS databases. Fixture names are `waybill-fixture-*`.

### Behaviour

- **FR-006**: Each OS-package reader in scope MUST run through the cataloger interface and MUST NOT be called directly from the central function.
- **FR-007**: A cataloger MUST be able to state that a path it claims is owned by an OS package. Such a claim MUST reach both claim sets; any other claim MUST reach the shared set only. How the distinction is carried is decided at plan from FR-003's measurement.
- **FR-008**: maven and go_binary MUST run through the cataloger interface and MUST declare that they read claimed paths. A cataloger that produces claims MUST declare that it does. (Corrected at plan, research R1: claims come from many producers, so they are declared by kind on each side and not one producer at a time as a spec 1693 input is.)
- **FR-008a**: go_binary also reads the pip reader's record of which installed wheel owns which file, computed today by a direct call. It MUST arrive as a declared input from the pip cataloger, and the place that reads it today MUST still receive it. (Found at plan, research R5.)
- **FR-009**: When a producer of claimed paths was lost, maven and go_binary MUST still run, keep their output, and be recorded with `input-unavailable` naming the producer, as spec 1693 defines.
- **FR-010**: The identifier and version the OS-package readers are passed from `os-release` MUST reach them through the cataloger context, read once per scan, with the same fallbacks as today. (opkg also reads a distribution tag from `os-release` itself; that is existing behaviour and unchanged.)
- **FR-011**: Everything a moved reader returns besides entries and claims (opkg's ambiguity, maven's scan-target coordinate, go_binary's main modules, and whatever FR-002 finds) MUST reach the place that reads it today, through a declared fact or the output's existing fields.
- **FR-012**: Entry order MUST be what it was. A moved reader's entries land where they landed.
- **FR-013**: Both claim sets, and their file-identity twins, MUST hold exactly what they held, for every consumer after the central function.
- **FR-014**: With every reader healthy, every document and exit status MUST be what it was, and the same warnings MUST be logged. The order of log lines from different readers may change, because five readers move from before the tree walk to after it (spec 1694 allowed the same). The only documents that change are those of trees where an OS-package database cannot be read (FR-017).
- **FR-015**: The reachability test MUST cover every reader moved here, with a control built from the base commit's direct calls that fails as expected.
- **FR-016**: No new Cargo dependencies.
- **FR-017a**: A database in a format waybill explicitly does not read (measured: a Berkeley DB rpm database with no sqlite one) MUST be recorded in C255 as a known gap, with its path, under its own reason. (Added from the measurement: it is the sixth whole-reader drop found, and it is unsupported input, not a failure.)
- **FR-017**: An OS-package reader whose database exists and cannot be read MUST be recorded in C255 as a failure (not a known gap), with the database's path when there is one, and its ecosystem's completeness lowered as spec 1692 defines. The scan continues and exits as before.
- **FR-018**: An OS-package reader whose database is absent MUST return nothing and record nothing. FR-002 measures which readers return an error for an absent database today; each is corrected.
- **FR-019**: For each tree FR-002 finds that reaches a read error, the changed document MUST be predicted in the measurements before the code, and a test MUST hold the result. A reader for which no reachable tree is found still records its error if one occurs.

### Key Entities

- **OS-package reader**: a reader of an installed-package database. Returns entries and the files they own.
- **Claimed path**: a file some package owns. Two kinds: owned by an OS package, or claimed by another reader. Each kind is also tracked by file identity on Unix.
- **OS claim set / shared claim set**: the first holds OS claims only; the second holds every claim.
- **Claims declaration**: a cataloger's statement that it produces claims (OS-owned or other), or that it reads the claims of the catalogers listed before it.
- **Failure record** (C255, spec 1692): the document's record of a cataloger whose output is missing or that ran without an input.

## Success Criteria *(mandatory)*

- **SC-001**: Every baseline of FR-005 is byte-identical after the change in all three formats, with the same set of warnings. The trees of FR-019 match their predictions in every field predicted.
- **SC-002**: The format goldens pass unchanged except the rpm one, whose fixture is a Berkeley DB database with no sqlite one and which changes as FR-017a says (found by the gate, `measurements/predictions.md`); and all 87 corpus goldens, regenerated on CI from the branch, are byte-identical to the committed ones.
- **SC-003**: The number of readers called by hand from the central function drops by the number FR-001 says this slice moves, and the reachability test fails if any returns.
- **SC-004**: In a scan where one OS-package reader is made to fail, the document names maven and go_binary as having run without that reader's input, in all three formats, and both kept their output.
- **SC-005**: Three scans of each baseline tree give identical results.
- **SC-006**: Mutations of the claims declarations, the list-order check, the OS/non-OS distinction, and each moved reader's claim output are each caught by a test; any equivalent mutant is listed with the reason.
- **SC-007**: One run of the pre-PR gate passes, in the default configuration; one PR.

## Assumptions

- Spec 1693's rule holds unchanged: list order is run order, nothing is reordered, and a consumer of a lost producer runs.
- A reader whose claims are unavailable behaves as if nothing was claimed. This can produce duplicate components in that scan; the failure record is what tells a consumer so.
- The Helm and Yocto image-manifest readers stay where they are (a later slice). Helm's whole-reader failure stays a warning with nothing in the document until then.
- A read failure's warning level and text may change from the DEBUG line to the dispatcher's one WARN; that is part of FR-017's predicted change.
- The public corpus has one image target, so the corpus goldens exercise little of this; the saved baselines are the control.
- Out of scope: slice 3c (binary tier, file tier, archives), #1848, #1850, Homebrew file claims.
