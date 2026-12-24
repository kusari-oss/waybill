# Feature Specification: archives and paths (#1881, #1880, #1979, #1977, #1856)

**Feature Branch**: `2003-archive-paths` (stacked on #2171 → #2169 → #2168 → #2167)
**Created**: 2026-12-24
**Status**: Draft
**Input**: Batch 9 of the `agent-queue` (goal mode, overnight stack).

## Measured on the base (spec 2002's `640f6eb`)

`measurements/probe.sh`, output in `measurements/specify-time.md`.

| Issue | Tree | Today |
|---|---|---|
| #1881 | `vendor-tools/` in the tree and in a `.tar`, `--exclude-path '**/vendor-tools'` | the tree's is excluded; the archive's tool is listed |
| #1880 | `build/` in the tree and in a `.tar` | C168 is 1: the member's skipped `build/` is not counted |
| #1979 | a `find_package` in the tree and in a `.tar` | C237 `read: 1`; `summaries_not_merged=1` (the member's coverage dropped) |
| #1977 | a crate in a `.tar`, scanned through a symlink to its directory | both crates lack `waybill:workspace-member`; the canonical scan has them |
| #1856 | a Yocto layer with a `.bbappend` | `waybill:bbappend-applied` holds the absolute path |

#1979's first half (a member re-reading `--cmake-build-tree` trees, which it inherits through `WAYBILL_CMAKE_BUILD_TREES`) was found by reading `cmake.rs`, and is tested by `declared_document_rows::s2003_a_member_does_not_read_the_operators_build_tree`.

## Clarifications

### Session 2026-12-24 (goal mode, overnight)

Decided by default (agent), for review in the PR:
- **D1 (#1881):** a member is scanned with the `--exclude-path` patterns. Literals are not applied: each names a path relative to the scan root, which can name nothing inside an archive. `waybill:exclude-path` (C63) is unchanged.
- **D2 (#1880):** the counters C93–C95 and C168 report (oversize, special, unreadable, build directories) add the members' walks. The walker's other counters (dedupe, shape, emitted) describe one walk and aren't reported, so they aren't added.
- **D3 (#1979):** C237 sums typed: counts add, name sets and per-name counts combine. A member doesn't read the operator's build trees; the scan reads them once (C246 unchanged).
- **D4 (#1977):** the workspace-member pass finds a member's workspace from the canonical root, then from the root as given.
- **D5 (#1856):** appends are named relative to the scan root, with `/` separators, as every other path in the document.

## Requirements

- **FR-001**: An exclusion pattern MUST apply inside an opened archive; a literal MUST NOT.
- **FR-002**: C93–C95 and C168 MUST count what the file tier skipped inside opened archives.
- **FR-003**: C237 MUST count a member's package searches; a member MUST NOT read the operator's build trees.
- **FR-004**: A linked scan root MUST give the same workspace members as its canonical path.
- **FR-005**: `waybill:bbappend-applied` MUST name scan-root-relative paths.
- **FR-006**: No other document MAY change, except as predicted.

## Success Criteria

- **SC-001**: Each row of the probe gives the head's value in `measurements/after.md`.
- **SC-002**: Every committed document, corpus golden and quality target changes only as predicted.
- **SC-003**: Each decision point fails a test when mutated.
