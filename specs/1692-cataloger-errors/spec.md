# Feature Specification: Cataloger errors recorded in the document, and cargo and npm on the interface

**Feature Branch**: `1692-cataloger-errors`
**Created**: 2026-12-05
**Status**: Draft
**Input**: #1483 (slice 2b). Related: #1545, #1834, #1843. Builds on specs 1689 and 1690.

## Context

**Where specs 1689 and 1690 left things.** Readers have one interface and 18 of them run through it. A cataloger returns entries, resolved components with relationships, path claims and document-scope facts. When a cataloger returns an error, the dispatcher logs one warning, keeps nothing of its output, and the scan continues. The document does not say that a reader failed, so it would silently lack that reader's results. Spec 1689's FR-010c therefore forbids any built-in cataloger from returning an error, and `tests/cataloger_reachability.rs` enforces it.

**cargo and npm today** (read from the code at `main`, `67ecc702`, 2026-12-05):

| Reader | Returns | Its one error | What the caller does with the error |
|---|---|---|---|
| cargo | entries, plus divergence records copied into the shared diagnostics | an unsupported `Cargo.lock` format version | the scan stops, non-zero exit, no document |
| npm | entries | a version 1 `package-lock.json` anywhere among its project roots | one warning; **every** npm entry of the scan is dropped; the scan continues |

Both are called by hand from the walker pass and returned through two fields of its result structure (20 fields today).

**The input to this spec said both errors stop the scan. That is true of cargo only.** `read_all` turns npm's error into a warning and continues (the comment there names the case: a v1 lockfile under `third_party/` of a C/C++ project must not stop the C/C++ readers). So one silent drop of a whole reader's results already exists in a shipped reader: a tree with one v1 lockfile and ten supported ones gets a document with no npm components and nothing saying why. That is the defect FR-010c was written to prevent, and it predates the interface. Whether the document carries any trace of it today is confirmed by measurement before code (FR-001).

**This feature** gives a cataloger error two kinds, records the recoverable kind in the document and in its completeness claims, replaces FR-010c, and moves cargo and npm onto the interface. npm's v1-lockfile skip becomes a recorded error: the one intended change to any document.

## Clarifications

### Session 2026-12-05

- Q: What does a failure record carry? → A: The cataloger's identifier, the reason, and the offending file's path relative to the scan root when the error has one. The error's free-text message is never emitted.
- Q: On a v1 `package-lock.json`, is all of npm dropped or only that project? → A: All of it, as today; the record names the lockfile. Skipping only the affected project is a follow-up issue, filed with this PR.
- Q: Are the other ways a cataloger's whole output is lost recorded too? → A: Yes. An output discarded for an undeclared fact and a cataloger whose registration fails to build are each recorded as a failure with their own reason.
- Q: Where does the completeness claim change when the failed cataloger's ecosystem has no component in the document? → A: Any recorded failure withholds the document-level `complete` claim. The per-ecosystem claim becomes `incomplete` where that ecosystem has components. No composition is added for an ecosystem with none.

### Session 2026-12-05 (review of the implementation)

- Q: A lost cataloger was reported as `partial` / `incomplete` whatever the cause. Is that right? → A: No. There are three states. *Complete*. *Incomplete*: waybill knows why something is missing because it explicitly does not support that input, and says so. *Unknown*: a reader or plugin failed, and what was lost is not known. The reason decides which: `unsupported-lockfile-version` is a known gap; `undeclared-fact`, `registration-failed` and any later failure-type reason are failures.
- Q: When the document's root is a main module of an ecosystem whose graph is complete, does it keep that `complete` claim after a cataloger is lost? → A: No. A lost cataloger must not leave the root claiming a complete dependency list. The underlying cause, that a lost cataloger changes which component is selected as the root, is to be fixed in root selection, as its own spec; until then the root is removed from every `complete` record and stated as `incomplete` or `unknown`.
- Q: Should a scan with a recorded loss exit non-zero? → A: Deferred to a follow-up issue.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A document says when a reader's results are missing (Priority: P1)

A consumer reads a document produced from a tree where one reader failed and the scan continued. The document names the reader and why, in all three formats, and does not claim that reader's ecosystem is completely inventoried.

**Why this priority**: a document that omits an ecosystem without saying so reads as "this tree has none". Principle X.

**Independent Test**: scan a tree with a supported and a v1 `package-lock.json`; read the three documents.

**Acceptance Scenarios**:

1. **Given** a tree with a v1 `package-lock.json`, **When** it is scanned, **Then** the scan succeeds, the warning logged today is logged unchanged, and each of the three documents carries one document-scope record naming the npm cataloger and a reason from the closed set.
2. **Given** the same scan, **When** the CycloneDX `compositions` are read, **Then** the root is in no `complete` dependency record and its dependency list is `incomplete`, graph completeness is `partial`, npm's `assemblies` is `incomplete` if any npm component is present, and the SPDX 2.3 and SPDX 3 completeness annotations agree.
3. **Given** a tree whose readers all succeed, **When** it is scanned, **Then** no such record exists and every completeness claim is what it was before this feature (control).
4. **Given** a test cataloger that returns a recoverable error, **When** a scan runs with it, **Then** its record appears in all three formats, nothing of its output is in the document, and every other cataloger's output is unchanged.
5. **Given** two catalogers that fail in one scan, **When** the document is read, **Then** it carries both records in a fixed order.

### User Story 2 - An error that must stop the scan still stops it (Priority: P1)

An operator scans a tree with a `Cargo.lock` of an unsupported format version. The scan fails exactly as it does today: same message, same exit status, no document.

**Why this priority**: a partial document from a lockfile the tool cannot read is the outcome the existing contract refuses.

**Independent Test**: scan such a tree at the base commit and after; compare stderr, exit status and output files.

**Acceptance Scenarios**:

1. **Given** a `Cargo.lock` with an unsupported format version, **When** the tree is scanned, **Then** stderr's error text and the exit status equal the saved baseline and no output file is written.
2. **Given** a test cataloger that returns a fatal error, **When** the readers run with it, **Then** they return that error with its message and no result. (Test catalogers are not compiled into the binary; the exit status and the absent output file are proven by scenario 1.)
3. **Given** a fatal and a recoverable error in one scan, **When** it runs, **Then** the fatal one decides the outcome.

### User Story 3 - cargo and npm run through the interface, and every other document is what it was (Priority: P1)

An operator scans trees that exercise cargo and npm. Every document is byte-for-byte what the previous build produced, except a document from a tree with a v1 `package-lock.json`, which differs only by User Story 1's record and claims.

**Why this priority**: this is a restructuring; any other observable change is a defect.

**Independent Test**: regenerate every golden; scan the baseline trees saved at the base commit; compare.

**Acceptance Scenarios**:

1. **Given** the format goldens and the 87 public-corpus goldens, **When** each is regenerated, **Then** every file is byte-identical, or the corpus holds a v1 lockfile, in which case the changed files and fields are exactly those predicted before the run.
2. **Given** baselines saved before any production change for a well-formed cargo and npm tree and a malformed one, **When** each is scanned, **Then** documents and warnings equal the baseline.
3. **Given** a tree with two crates whose identities collide, **When** it is scanned, **Then** the document-scope collision record is what it was (cargo's divergence records still arrive).
4. **Given** one tree scanned three times, **Then** the three documents are identical once serial number and timestamp are masked.

### Edge Cases

- **A cataloger that fails covers several ecosystems, or none that the tree shows.** The completeness claim is withheld for what that cataloger covers, whether or not any component of that ecosystem came from elsewhere (an npm component from a binary reader does not restore `complete`).
- **A failed cataloger whose ecosystem has no component in the document.** The record is emitted and the root's dependency claim is withheld; no per-ecosystem composition is invented.
- **An error message containing a host path.** npm's error carries the lockfile's path. What of an error reaches the document is bounded so that no absolute host path does (#1843 is the same defect elsewhere).
- **An archive's sub-scan** (spec 1683). A recoverable error inside an opened archive is recorded in the parent document. A fatal error inside one: the outcome it has today for cargo is measured and kept.
- **The undeclared-fact discard** (spec 1690). An output discarded for carrying an undeclared fact is the same loss to the document as a recoverable error; it is recorded the same way with its own reason.
- **A registration that fails to build.** Today cargo and npm treat it as empty output. It is recorded as a failure (FR-010). Whether a built-in can reach it is measured (FR-001); the test uses a test cataloger.
- **Order of log lines** from different readers may change; content and level may not (spec 1689).
- **`--split` and `sbom edit`.** Each split document carries the record and the lowered claims; an edit preserves the record. This holds whatever the comparison row (spec 1683's archives-not-opened) does today; a gap found there is filed, not copied.

## Requirements *(mandatory)*

### Functional Requirements

**Measured before code**

- **FR-001**: Before any production change, these MUST be recorded under the spec's `measurements/`:
  - every place cargo's and npm's results are consumed between the reader and the emitters, with file and line (entry order, the divergence records, the registration-failed branches);
  - baselines at the base commit: documents and warnings for a well-formed cargo and npm tree and for a malformed one; stderr, exit status and output files for an unsupported `Cargo.lock` version; documents, warnings and exit status for a v1 `package-lock.json` beside a supported one, including whether anything in today's document reflects the skip;
  - how many public-corpus targets hold a v1 `package-lock.json`, with the predicted golden change for each;
  - every other place a reader's whole result is dropped after a logged failure without the document saying so, across the 18 on the interface and the readers not yet on it: a count and a list. They are not fixed here unless the fix is this feature's error path.
  - how the single coverage decision of spec 1677 can learn that a cataloger failed.

**Two kinds of error**

- **FR-002**: A cataloger error MUST state its kind: *recoverable* or *fatal*. The cataloger chooses the kind when it builds the error; the dispatcher never infers it.
- **FR-003**: On a recoverable error the scan continues, the whole output of that cataloger is discarded, the one existing warning is logged, and the error is recorded in the document (FR-006).
- **FR-004**: On a fatal error the scan stops with the error's own message and a non-zero exit, and no document is written. When a scan has both kinds, the fatal one decides.
- **FR-005**: A cataloger error MUST carry a reason from a closed set. The set starts with the reasons this feature needs (`unsupported-lockfile-version`, `undeclared-fact`, `registration-failed`) and a new reason is a reviewed addition.

**In the document**

- **FR-006**: Each recoverable error MUST appear once at document scope in CycloneDX, SPDX 2.3 and SPDX 3, as one new row of the format-mapping catalog whose value lists, per failed cataloger, its identifier, its reason and, when the error names a file, that file's path (FR-007). The row is absent when no cataloger failed. Records are ordered by cataloger identifier. The parity extractor for the row lands with it.
- **FR-007**: When the error names a file, the record carries that file's path relative to the scan root, `/`-separated (inside an opened archive, in the `<archive>!/<member>` form). No absolute host path and no free text from the error may reach the document. A file outside the scan root is not recorded.
- **FR-008**: A recorded loss is one of two states, decided by its reason (see Clarifications, second session). A **known gap** is `incomplete`: graph completeness is `partial`, and the root component's dependency list is `incomplete`. A **failure** is `unknown`: graph completeness is `unknown`, and the root's dependency list is `unknown`. In both, the root is listed in no `complete` dependency record, even when it is a main module of an ecosystem whose own graph is complete (CycloneDX `compositions`; in SPDX 3 the root's relationships are `incomplete` in both states; and that input of row E1). The root's inventory aggregate, which is derived from trace integrity, is unchanged. For each ecosystem the lost cataloger covers that has components in the document, CycloneDX `assemblies` is: for a known gap, `incomplete` (or `unknown` where spec 1677's rule gives `unknown` regardless, an ecosystem with only declarations); for a failure, `unknown`. No composition is added for an ecosystem with no component. The SPDX annotations and SPDX 3 claims follow from the same single decision (spec 1677). Each cataloger declares the ecosystems it covers.
- **FR-009**: The graph-completeness result and the compositions MUST NOT disagree about a failed cataloger's ecosystem.
- **FR-010**: Any cataloger whose results are missing from the document is named in it. An output discarded for an undeclared fact (spec 1690) and a cataloger whose registration fails to build are each recorded by FR-006 with their own reason, and FR-008 applies to both. Their existing warnings are unchanged. A reader not yet on the interface declares no ecosystems: if FR-001 finds that any such reader's registration can fail, the registry carries a reader-to-ecosystem table for them so FR-008's per-ecosystem rule applies; if none can, a failure of theirs withholds the root's claim only, and that limit is recorded for #1483 slice 2c.

**The rule that replaces spec 1689's FR-010c**

- **FR-011**: A built-in cataloger may return an error. An error cannot be built without a kind and a reason from the closed set: the type has no other constructor. A test MUST confirm the kind-less constructor is gone from the source, with a control showing its search finds a constructor call, and that every reason is listed in the catalog row.

**cargo and npm**

- **FR-012**: cargo and npm MUST implement the interface and have no caller outside it. Their entries keep their position in the output.
- **FR-013**: cargo's unsupported-lockfile error is fatal; message, exit status and the absence of a document are unchanged.
- **FR-014**: npm's v1-lockfile error is recoverable. The reader's own warning is unchanged, the dispatcher's failure warning is logged as well (one new line on such a tree), npm contributes no entry from any project in the scan (as today), and the document now records it, naming the lockfile (FR-006, FR-008). When several v1 lockfiles exist, the one named is the one the reader reports today.
- **FR-015**: cargo's divergence records MUST travel as a declared document fact and arrive in the same place they arrive today.
- **FR-016**: The walker pass's result structure loses the two fields these readers owned.

**Unchanged**

- **FR-017**: No flag or environment variable is added, removed or changed. No existing log line changes in content or level.
- **FR-018**: Apart from a tree where a failure is recorded (FR-014's v1 lockfile; an undeclared fact or a failed registration, which no built-in is known to produce), every document is byte-identical to the base commit's.
- **FR-019**: Zero new Cargo dependencies.

### Key Entities

- **Cataloger error**: kind (recoverable, fatal), reason (closed set), an optional file, and a message for the log and the terminal only.
- **Cataloger-failure record**: document scope; for each failed cataloger its identifier, reason and optional scan-root-relative file path.
- **Covered ecosystems**: what each cataloger declares it inventories; the join between a failure and a completeness claim.
- **Divergence fact**: cargo's collision records as a declared document fact.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A tree with a v1 `package-lock.json` yields, in 3 of 3 formats, one failure record naming npm and the lockfile's relative path, the root in no `complete` dependency record and in one `incomplete` one, graph completeness `partial`, and 0 `complete` inventory claims for npm. A control tree, identical but for a supported lockfile, carries the root's `complete` dependency claim; FR-001 measures a tree that does, so the test cannot pass on one that never had it. Before this feature the same tree yields 0 records.
- **SC-002**: A tree with no failing reader yields 0 failure records and the same completeness claims as the base commit, the root's dependency claim included.
- **SC-003**: An unsupported `Cargo.lock` version gives the baseline's stderr text and exit status and 0 output files.
- **SC-004**: A test cataloger's fatal error makes the readers return that error and no result; its recoverable error appears in 3 of 3 formats.
- **SC-005**: Format goldens: 0 files changed. Corpus goldens: 0 of 87 changed, or exactly the predicted files and fields, with 0 prediction mismatches (run on the branch, scanned commit verified).
- **SC-006**: Every saved baseline other than the v1-lockfile one is byte-identical; the v1 one differs only in the failure record, the completeness claims (the graph-completeness row included) and one added warning line.
- **SC-007**: 20 readers on the interface; cargo and npm have 0 callers outside it; the result structure has 18 fields (from 20).
- **SC-008**: 0 absolute host paths in any failure record, checked on a scan whose error carries one.
- **SC-009**: Three scans of one tree give identical documents once serial number and timestamp are masked.
- **SC-010**: Each of these mutations is caught by a test: not recording the error; not lowering the completeness claim; continuing after a fatal error; dropping cargo's divergence fact; emitting the error's message.

## Follow-ups

| Follow-up | Where |
|---|---|
| The other silent drops FR-001 lists, each moved to the error path with its reader | #1483 slices 2c and 3, or an issue per reader if not on the interface soon |
| Skip only the project whose `package-lock.json` is v1, keeping the scan's other npm projects | a new issue, filed with this PR |
| Declared inputs between catalogers; git_submodule, cmake, pip, installed_lib | #1483 slice 2c |
| Emitters read facts from the channel | #1834 |

## Testing

- Baselines as tests, written by the test at the base commit, in the pattern of `cataloger_byte_identity.rs`. Fixtures use `waybill-fixture-*` names only.
- Recoverable and fatal paths with test catalogers through `read_all_with`, and end to end with the two real cases.
- Parity for the new row; a positive control (a document with the record) and a negative one (without).
- The completeness downgrade tested against a control tree that keeps `complete`, so the test cannot pass on a tree that never had the claim.
- `cataloger_reachability.rs`: the list is 20; FR-011's check and its control replace the FR-010c check.
- The existing v1-lockfile tests (`polyglot_legacy_lockfile_robustness.rs`, `scan_npm.rs`) keep passing unedited.
- One gate, one PR; a `public-corpus.yml` run on the branch.

Also in this PR: tick T030 in `specs/1691-release-without-churn/tasks.md` (done 2026-12-05: nightly `v0.20.1-nightly.20261205`; every binary and both image architectures reported the tag).

## Assumptions

- **A1**: npm's v1-lockfile skip stays recoverable (the polyglot case it protects is real) and becomes recorded. The alternative, leaving it unrecorded so that every document is byte-identical, would keep a Principle X violation the feature exists to remove.
- **A3**: Each cataloger declares its covered ecosystems; the mapping is not derived from the entries it would have returned, because a failed cataloger returns none. Form decided at planning.
- **A4**: Fatal remains "no document". Turning cargo's fatal error into a recorded recoverable one is a behaviour change for another spec.
- **A5**: No public-corpus target holds a v1 `package-lock.json`. Unverified; FR-001 measures it, and SC-005 covers either answer.
