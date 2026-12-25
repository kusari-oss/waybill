# Feature Specification: the last of #2156's readers say what they skip (#2180, #2181)

**Feature Branch**: `2009-last-reader-losses`
**Created**: 2026-12-25
**Status**: Draft
**Input**: Feature work, item 1 (the maintainer, 2026-12-25): finish #2156 with #2180 (scala) and #2181 (cmake, opkg). Specs 2005, 2007 and 2008 covered the other readers.

## Measured on the base (`main` at `4f04161`)

`measurements/probe.py <waybill> <dir> <repo>`: 11 synthetic trees, scanned `--offline` with an empty `HOME`; output in `measurements/base.txt`.
- 7 lose something, one tree per site.
- 4 are controls, one each for a scala lock, scala's design tier, cmake and opkg.

**None of the 7 records anything**, and 3 of them say `complete`:
- **`scala-lock-badpurl`** emits `pkg:maven/unknown/unknown@unknown` in place of the lock entry whose package URL fails. That component is in no input (#2180).
- **`opkg-nopackage`** drops a stanza with no `Package:` field with no warning at all.
- **`cmake-unreadable` and `cmake-unterminated`** are counted only in C231's `unparseable-files`, which makes nothing `partial`.

## Clarifications

### Session 2026-12-25 (with the maintainer)

- Q: what next → A: item 1, #2180 and #2181 together.
- Spec 2008's rule stands, by the maintainer's answer: a skip a coverage count already counts is recorded too when it is a loss.

### Decided by default (agent), for review in the PR

- **D1, scala's lock entry** whose package URL fails is dropped, and recorded as C341 `name-not-a-purl` with its own lockfile. The declaration is `org:name:version` as read. No `unknown` component is emitted, which removes the one production `expect` in that path.
- **D2, a CMake file that ends inside an open command** is C255 `unreadable-entry`: its last command is not read. The commands before it are read, and C231 still counts it. In `cmake-unterminated` the package-search pass still finds the open `find_package`, so nothing is missing from that tree's components. The record says the file was not fully read.
- **D3, a scala declared dependency** carries the file it was declared in, `build.sbt` or `project/Dependencies.scala`, and its record names that file. The declaration is `group:artifact:version` as written.
- **D4, an opkg stanza with no `Package:` field, or an empty one,** is C255 `unreadable-entry` naming the status file or control file.
- **D5, sites not recorded:**
  - cmake's `collect_find_package_targets` (`cmake.rs` 1045) collects `find_package` names for git-submodule's C57 annotation only, and the same file is recorded at 376 or by the fetch pass;
  - opkg's package URL (`opkg.rs` 244) is unreachable, since its name and version are percent-encoded and the name is non-empty.

| Reader | F | E | N |
|---|---|---|---|
| scala | | | a lock entry (`build_lockfile_component`), a declared dependency (`build_design_tier_component`) |
| cmake | a file not read (`cmake.rs` 376; `cmake/fetches.rs` 212) | a file ending inside a command (`cmake/fetches.rs` 217) | |
| opkg | | a stanza with no package name (`opkg.rs` 218) | |

## Requirements

- **FR-001**: Each F and E site MUST add a C255 `unreadable-entry` entry naming the file, for its reader.
- **FR-002**: Each N site MUST add a C341 `name-not-a-purl` item naming the file the declaration came from. `declarations-unread` counts it.
- **FR-003**: No component MAY be emitted for a lock entry whose package URL fails.
- **FR-004**: A document with such a record MUST NOT be `complete`.
- **FR-005**: C231 MUST count what it counts today.
- **FR-006**: No other document MAY change, except as predicted before the suite and the corpus run.

## Success Criteria

- **SC-001**: Each probe tree that loses something records it under its own reader and is not `complete` (`measurements/after.md`); the controls are unchanged.
- **SC-002**: Every committed document, corpus golden and quality target changes only as predicted.
- **SC-003**: Each site's recording fails a test when removed.

## Out of scope

- What C231 counts.
- Go's skip warnings, which are tooling or environment (spec 2005).
