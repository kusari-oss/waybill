# Feature Specification: one subject across formats, and its name and warnings agree with it (#1634, #1507, #2059, #2060, #1804)

**Feature Branch**: `2001-one-subject` (stacked on #2168, which is stacked on #2167)
**Created**: 2026-12-24
**Status**: Draft
**Input**: Batch 7 of the `agent-queue` (goal mode, overnight stack).

## Measured on the base (spec 2000's head `ac836de`)

`measurements/probe.sh` (`measurements/specify-time.md`).

| Issue | Tree | Today |
|---|---|---|
| #1634, #1507 | `cmake-zlib` (only `find_package(ZLIB REQUIRED)`), `dpkg` (one dpkg package) | all three formats describe the placeholder: spec 1654 removed the `1 =>` arm the issues describe. **One case remains:** in a directory named `zlib`, CycloneDX describes `pkg:generic/zlib@0.0.0` while SPDX 2.3 and SPDX 3 describe the component `pkg:generic/zlib` (the requirement), by a target-name match. Spec 1654's research R8 said CycloneDX has the same match; its code (`cyclonedx/metadata.rs`) has none |
| #2059 | a clean checkout (remote `github.com/example/waybill-fixture-repo`) with Go modules in `a/` and `b/` | subject `pkg:github/example/waybill-fixture-repo@<commit>`, yet `WARN … root-component selected via heuristic … selected=pkg:generic/repo@0.0.0` |
| #2060 | the same | SPDX 2.3 and 3 names `example/waybill-fixture-repo`, with no commit, and `WARN … without a revision; supply --git-ref …` |
| #1804 | a docker-save tarball with no `RepoTags` | named `image@sha256:<hash of its manifest.json>`. For a registry pull by digest (the `image-postgres16` corpus target), that manifest is the one waybill wrote while saving |

## Clarifications

### Session 2026-12-24 (goal mode, overnight)

Decided by default (agent), for review in the PR:
- **D1 (#1634, #1507):** SPDX 2.3 and SPDX 3 take no component for the subject by its name. Where the selector says placeholder, they describe the placeholder, as CycloneDX does. Spec 1654's control test, which held the target-named case, now asserts the opposite (FR-001).
- **D2 (#2059):** the heuristic warning on a `--path` scan whose subject would be the placeholder is decided after `pass:repository-subject`, and is not logged when the repository is the subject. Every other case warns where it did (FR-002).
- **D3 (#2060):** when the document names a repository without a revision and its subject is that repository at a commit, the name carries the commit and nothing warns. Where the warning still applies, it names `--repo` and `--git-ref` (FR-003).
- **D4 (#1804):** an image with no `RepoTags` is named by the reference it was asked for, when one was given (a registry or daemon reference). A local tarball keeps its own manifest's hash: that file is the user's, and the hash is deterministic (FR-004).

## Requirements

- **FR-001**: Where the selector chooses the placeholder, every format MUST describe it.
- **FR-002**: The root-heuristic warning MUST name the subject the document carries, and MUST NOT be logged for a repository subject.
- **FR-003**: A clean checkout's SPDX name MUST carry its commit.
- **FR-004**: An untagged image pulled by reference MUST be named by that reference.
- **FR-005**: No other document MAY change, except as predicted.

## Success Criteria

- **SC-001**: In the `zlib` tree, 3 formats name one subject, where today 1 does.
- **SC-002**: A clean checkout logs 0 of today's 2 warnings, and its 2 SPDX names carry the commit.
- **SC-003**: The `image-postgres16` corpus golden's SPDX name is its pinned reference.
- **SC-004**: Every committed document, corpus golden and quality target changes only as predicted.
- **SC-005**: Each decision point fails a test when mutated.
