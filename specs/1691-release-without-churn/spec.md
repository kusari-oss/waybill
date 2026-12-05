# Feature Specification: Releases without golden churn or a development-bump PR

**Feature Branch**: `1691-release-without-churn`
**Created**: 2026-12-04
**Status**: Draft
**Input**: #1841. Related: #1133 (scripted version bumps), #1136 (a bot identity for release automation), #1263 (the nightly baseline from tags).

## Context

**A release takes two version-bump PRs today, and both are fragile.**

1. **The release bump** changes the version and regenerates every golden test file that contains it.
2. **The development bump** moves `main` one patch ahead after the release, so a build from `main` does not report the version just released (RELEASING.md §2 step 10). A workflow prepares the branch; a person must open the PR.

**Why each is a 37-file change.** The tool's own version is written into the documents waybill emits: the tool entry in CycloneDX, the annotator on every SPDX annotation, and the SPDX and OpenVEX identifiers, which are hashes that include it. 34 committed test documents therefore change on every bump, beside `Cargo.toml` and two lockfiles. Each bump needs a regeneration sweep, a version-only check with a stale-file sweep, and a CI run.

**Measured (main at `58db3028`, 2026-12-04):**

| Fact | Evidence |
|---|---|
| The development bump was prepared and never landed after 4 releases | remote branches `release/begin-v0.14.1`, `-v0.15.1`, `-v0.17.1`, `-v0.18.1` exist; `main` has no "begin … development" commit for those versions |
| It went stale on v0.20.0 | its PR waited for hours, two PRs merged meanwhile, and the land was refused as not current |
| 34 test documents carry the version | the 33 format goldens and one alias-binding document; the 87 public-corpus goldens do not |
| The version reaches documents from three call sites | one configuration value read by the SPDX 2.3, SPDX 3 and OpenVEX emitters (including their identifier hashes), the CycloneDX metadata builder, and the split manifest |
| Three other places read the version a different way | `sbom edit` (two sites) and the report ignore the build-time version override |
| No workflow or script sets the build-time version override | so a nightly's binary is expected to report `Cargo.toml`'s version, not its tag's (to confirm by running one, FR-002) |
| A plain `-dev` suffix sorts the wrong way | SemVer orders `X.Y.Z-dev` before `X.Y.Z` |
| Step 10 no longer protects the nightly channel | since #1263 the nightly's base version comes from the latest stable tag |

**This feature** takes the version out of the test documents, so a bump touches three files, and replaces the development bump with a version the build works out for itself. A release becomes one small PR and a tag.

## Clarifications

### Session 2026-12-04

- Q: Where is the placeholder version honoured? → A: Development (debug) builds only. A release build ignores it.
- Q: What form does a development build's version take? → A: A pre-release of the next patch, for example `0.20.1-dev`.
- Q: What does a build with no version-control metadata report? → A: The plain `Cargo.toml` version.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A version bump touches three files (Priority: P1)

A maintainer bumps the version for a release. The change is `Cargo.toml`, two lockfiles and the changelog. No test document changes, nothing is regenerated, and no check has to prove that 34 files changed "only by the version".

**Why this priority**: it removes the cost every release pays twice, and the reason a bump PR goes stale against any change to the goldens.

**Independent Test**: change the version and regenerate every golden; no committed test document differs.

**Acceptance Scenarios**:

1. **Given** the committed goldens, **When** the version is changed to any other valid version and every golden is regenerated, **Then** 0 test documents differ.
2. **Given** a real scan (no test placeholder in effect), **When** it emits a document in each of the three formats, **Then** the document carries the build's real version, and is byte-identical to what the previous build emitted for the same version.
3. **Given** `sbom edit` and the report, **When** they record the tool's version, **Then** it is the same version every other output of that build reports.

---

### User Story 2 - There is no development-bump PR (Priority: P1)

After a release, nobody opens a second PR. A build from `main` after the release still reports a version that is not the release's, and that orders after it.

**Why this priority**: this is the step that was abandoned after four releases and went stale on the fifth.

**Independent Test**: build at the release tag and at a later commit; compare what each reports.

**Acceptance Scenarios**:

1. **Given** a commit that is exactly a release tag, **When** waybill is built there, **Then** it reports exactly that release's version.
2. **Given** a later commit on `main`, **When** waybill is built there, **Then** it reports a development version that SemVer orders after the last release and before the next one, and that differs from every released version.
3. **Given** a source tree with no version-control metadata, **When** waybill is built, **Then** it reports what the spec states for that case, and the build does not fail.
4. **Given** the release process document, **When** it is followed, **Then** it has one version-bump PR and one tag, and no step asks for a second PR.

---

### User Story 3 - The changelog is ready to release (Priority: P3)

A maintainer cuts a release. The unreleased section of the changelog needs its heading changed and a summary written, and nothing else: no merging of duplicate headings.

**Why this priority**: small, but it was manual work on the last release (two "Fixed" headings).

**Independent Test**: a check fails when the unreleased section has a heading twice.

**Acceptance Scenarios**:

1. **Given** an unreleased section with two headings of the same name, **When** the checks run, **Then** one fails and names the heading.
2. **Given** the changelog as committed, **When** the checks run, **Then** they pass.

---

### Edge Cases

- **The placeholder must not leak.** A document from a released binary must never carry the placeholder version in place of the real one. The placeholder is a runtime setting that only a development (debug) build honours; a release build ignores it, so a released waybill cannot be made to write a false tool version into an SBOM. Consequence: a test that runs a release build cannot use the placeholder (the corpus goldens, which do not carry the version, are the release-build tests).
- **Tests that assert the real version.** They keep doing so, without the placeholder.
- **Identifier hashes.** SPDX and OpenVEX identifiers include the version; the placeholder applies before they are computed, so the goldens' identifiers are stable too.
- **A nightly build.** Its binary's version and its tag should agree; today nothing makes them (to confirm, FR-002).
- **A build of an old release tag** reports that release's version.
- **A build at a commit with local changes on top of a release tag** is not the release.
- **Rebuild cost.** Working out the version from version-control state must not force a rebuild on every commit when the reported version would not change. Whether the build tool allows that is measured before the rule is built (FR-015a); if it does not, the rule watches only what can change the answer.
- **Source inside another repository.** A vendored copy, or an archive unpacked under some other checkout, is a tree with no version-control metadata of its own: the surrounding repository's tags say nothing about it.
- **A published container image.** Its binary must report the same version as the archives of the same release or nightly, however the image is built.
- **A development build and a nightly of the same cycle.** `0.20.1-dev` orders before every `0.20.1-nightly.<date>`, whichever was built first. Both are after the last release and before the next; they are not ordered against each other by time.
- **The stale branches.** The five `release/begin-*` branches are deleted once nothing needs them.

## Requirements *(mandatory)*

### Functional Requirements

**Measured before code**

- **FR-001**: Before any code changes, every place waybill's own version reaches an output MUST be recorded (documents in every format, attestations, the report, the split manifest, `--version`, user-agent strings), marking which ones the 34 test documents depend on.
- **FR-002**: Before any code changes, it MUST be recorded what a nightly binary reports today (by running one), and what each release script and workflow reads the version from.
- **FR-003**: Before any code changes, every test that asserts on the real version MUST be listed.
- **FR-004**: The central claim MUST be shown by experiment before the design is fixed: with the placeholder in effect, regenerating the goldens at two different versions gives identical files.

**The version in test documents**

- **FR-005**: The committed golden documents MUST NOT contain the build's real version. Golden tests MUST run with one fixed placeholder version, applied before any identifier is computed from it.
- **FR-006**: Every consumer of the tool's version, in every output, MUST get it from one place, so that the placeholder, the build-time override and the real version cannot disagree within one build. `sbom edit` and the report are included.
- **FR-007**: A scan without the placeholder MUST emit the real version, and its documents MUST be byte-identical to the previous build's for the same version.
- **FR-008**: The placeholder MUST be honoured only by a development (debug) build. A release build MUST ignore it and report its real version. The decision MUST be testable on every change without a release build (all four combinations of build kind and switch), and the release workflow MUST also check its own binary end to end.
- **FR-009**: The 34 test documents are regenerated once, with the placeholder. That is the last version-driven change to them.

**The development version**

- **FR-010**: `Cargo.toml` holds the last released version from one release PR to the next. Nothing bumps it in between.
- **FR-011**: A build at a commit that is exactly a release tag MUST report that release's version and nothing more.
- **FR-012**: A build at any other commit MUST report the development version: the next patch after `Cargo.toml`'s version, as a pre-release named `dev` (`Cargo.toml` at `0.20.0` gives `0.20.1-dev`). It is valid SemVer, differs from every release, orders after the last release and before the next one whatever that turns out to be, and is the same for every commit between two releases.
- **FR-013**: A build with no version-control metadata of its own (a source archive, or a copy inside another repository whose top level is not this workspace) MUST succeed and MUST report the plain `Cargo.toml` version. Such a tree is almost always a release's own source; official binaries are built by the release workflow at the tag.
- **FR-014**: The build-time version override keeps working and takes precedence. Every published artifact of a release or nightly, the archives and the container image alike, MUST report that release's or nightly's version, and the release workflow MUST fail before publishing if one does not.
- **FR-015**: Working out the version MUST NOT make every commit rebuild the tool when the reported version is unchanged.
- **FR-015a**: Before the rule is built, it MUST be measured whether re-running the build script with an unchanged result recompiles the tool. The result decides which version-control files the rule watches; the choice and its consequence are recorded.

**The release process**

- **FR-016**: The release process MUST have one version-bump PR and one tag. The step that begins the next development version, the workflow that prepares it and the `release/begin-*` branches MUST be removed.
- **FR-017**: The bump script MUST change the version and the lockfiles and nothing else. What remains of the version-only check MUST be stated (it is removed, or reduced to what still needs checking), and no step may regenerate goldens for a version change.
- **FR-018**: The check that refuses a patch release with additions, and the nightly's base-version rule, MUST keep working.
- **FR-019**: The release process document MUST be rewritten for the new flow, including how a maintainer verifies a development build and a release build report the right versions.

**The changelog**

- **FR-020**: A check MUST fail when the unreleased section has two headings of the same name.

**Unchanged**

- **FR-021**: No emitted document changes for a real scan at a release tag. A build that is not a release reports the development version where it reported `Cargo.toml`'s before; that is the intended change. No flag or option an operator uses changes; the placeholder setting is for tests and is ignored by release builds.
- **FR-022**: No new dependency may be added.

### Key Entities

- **Effective version**: the one version a build reports everywhere. Decided once per build from the build-time override, the release tag, or the development rule; replaced by the placeholder only where FR-008 allows.
- **Placeholder version**: a fixed, obviously artificial version used by golden tests. Honoured by debug builds only.
- **Development version**: what a build that is not a release reports: the next patch as a `dev` pre-release.
- **Release tag**: the tag a stable release is built from.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Changing the version changes 3 tracked files (plus the changelog at release), and 0 test documents.
- **SC-002**: Regenerating every golden at two different versions gives identical files (0 differing).
- **SC-003**: A real scan's documents are byte-identical to the previous build's for the same version, in all three formats.
- **SC-004**: A release needs 1 PR and 1 tag; the process document names no second PR, and the workflow that prepared one is gone.
- **SC-005**: A build at a release tag reports the release version; a build one commit later reports a different version that orders after it and before the next release.
- **SC-006**: A nightly binary's reported version equals its tag's.
- **SC-007**: Every output of one build reports one version (0 disagreements among the places FR-001 lists).
- **SC-008**: The changelog check fails on a duplicated heading and passes on the committed file.
- **SC-009**: After merge, with the maintainer's agreement, 0 `release/begin-*` branches remain.
- **SC-010**: The first nightly after merge reports its tag's version from both its archive binary and its container image.

## Testing

- **The bump experiment as a test:** the goldens are unchanged when the version differs (through the build-time override, so no tracked file is edited).
- **The real version in real output**, all three formats, with no placeholder.
- **The placeholder's scope** (FR-008): honoured where the spec allows, ignored where it does not, each with a control.
- **One version per build:** every place FR-001 lists reports the same string.
- **Ordering:** release < development build < next release, compared by SemVer rules, with a control showing why a plain `-dev` suffix on the released version would fail.
- **No version-control metadata:** a build from an exported tree succeeds and reports the stated version.
- **Rebuild cost:** a second build after a commit that does not change the reported version does not recompile the tool.
- **The changelog check**, with a control (a duplicated heading fails).
- **The release gates** updated for the scripts that changed.
- **Mutations:** the placeholder gate; the development rule's ordering; the single source of the version.

## Assumptions

- **A1. The placeholder is one fixed string for every golden,** not per test.
- **A2. Golden tests are the only tests that need it,** and they run on debug builds. Tests that check the real version run without it.
- **A3. The one-time regeneration of the 34 documents is in this feature's PR,** and is verified to change them only where the version appeared.
- **A4. The corpus goldens are unaffected** (they do not carry the version); a corpus run confirms it.
- **A5. Tag push stays manual,** and #1136's bot identity is no longer needed for this flow.
- **A6. One gate, one PR.**
