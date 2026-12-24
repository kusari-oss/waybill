# Feature Specification: npm's document says what its manifests and lockfiles say, II (#2151, #2147, #2031, #1323)

**Feature Branch**: `1998-npm-truth-ii`
**Created**: 2026-12-23
**Status**: Draft
**Input**: Batch 4 of the `agent-queue` (goal mode).

## Measured on main `a1e1f7d` (2026-12-23)

`measurements/probe.sh` (`measurements/specify-time.md`).

| Issue | Tree | Today |
|---|---|---|
| #2151 | `standalone` (one `package.json`, no lockfile, no `workspaces`) | `waybill-fixture-dep`'s `waybill:unresolved-reason` is `workspace member; no lockfile-resolved version`, though no workspace holds the project |
| #2147 | `alias` (`"waybill-fixture-x": "npm:waybill-fixture-y@1.0.0"`, `"waybill-fixture-r": "npm:waybill-fixture-z@^2.0.0"`, control `"waybill-fixture-exact": "1.4.0"`) | `pkg:npm/waybill-fixture-y` is **versionless** though the alias names exactly `1.0.0`; the control is `@1.4.0`; the ranged alias is versionless |
| #2031 | `two-locks` (`package-lock.json` pins `waybill-fixture-pad` 1.3.0, `yarn.lock` pins 1.2.0) | only `pkg:npm/waybill-fixture-pad@1.3.0`; nothing records `yarn.lock`; **C104 `complete`**. Control `yarn-only`: `@1.2.0` |
| #1323 | (code) | `package_lock.rs` and `pnpm_lock.rs` drop dev and optional entries when `include_dev` is false, and `walk.rs` drops `devDependencies`; `yarn_lock.rs` and `bun_lock.rs` take `_include_dev` and ignore it. Every production caller passes `true` (`scan_cmd.rs`, `report/mod.rs`): the gates are unreachable from the binary |

**The lockfile order:** `package-lock.json`, `pnpm-lock.yaml`, `bun.lock`, then `yarn.lock` (`npm/mod.rs`). The first present is read and the rest are passed over.

## Clarifications

### Session 2026-12-23 (goal mode)

Decided by the maintainer:
- Q: When two npm-family lockfiles share a directory, does the batch read both, or record the one passed over? → A: Record the passed-over lockfile: the first is still read; each other is a C255 record (`lockfile-not-read`, naming the file), so C104 is `partial`. Reading both is a follow-up (FR-003).

Decided by default (agent), for review in the PR:
- **D1 (#2151):** a standalone project's design-tier dependency gets the reason `standalone project; no lockfile-resolved version`; a declared workspace member keeps `workspace member; no lockfile-resolved version` (FR-001).
- **D2 (#2147):** an alias whose own version is exact (`npm:y@1.0.0`) is versioned as an exact plain declaration is, with `Grammar::Npm`; a ranged alias stays versionless (FR-002).
- **D3 (#2031):** `lockfile-not-read` is a known gap, as `unsupported-lockfile-version` is (spec 1698): C104 `partial`, C105 `cataloger-input-unsupported: npm`, npm's `complete` compositions go (FR-003).
- **D4 (#1323):** the npm readers lose the `include_dev` parameter and their gates; behaviour is unchanged because every caller passed `true`. The scan-wide `include_dev` stays for the other readers that read it (FR-004).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A lockfile passed over is recorded (Priority: P1)

A repository with two lockfiles states two resolutions. The document reads one of them, and must say it did not read the other.

**Independent Test**: scan `two-locks`: `@1.3.0` as today, plus a C255 `lockfile-not-read` record naming `yarn.lock`; C104 `partial`.

**Acceptance Scenarios**:

1. **Given** `two-locks`, **When** scanned, **Then** C255 holds `{"cataloger":"npm","file":"yarn.lock","reason":"lockfile-not-read"}`, and C104 is `partial` with `cataloger-input-unsupported: npm`, in all three formats.
2. **Given** `yarn-only`, **When** scanned, **Then** the document is unchanged.

---

### User Story 2 - A dependency's reason fits its project (Priority: P2)

**Independent Test**: scan `standalone`: the reason names a standalone project.

**Acceptance Scenarios**:

1. **Given** `standalone`, **When** scanned, **Then** `waybill-fixture-dep`'s reason is `standalone project; no lockfile-resolved version`.
2. **Given** a declared workspace member's design-tier dependency, **Then** the reason is `workspace member; no lockfile-resolved version`, as today (a unit test: measured at implement time, both member trees built, a named and a nameless workspace root, take the C115 path instead, on main and on this branch; research R2).

---

### User Story 3 - An exact alias is versioned (Priority: P2)

**Independent Test**: scan `alias`: `pkg:npm/waybill-fixture-y@1.0.0`; `waybill-fixture-z` versionless.

**Acceptance Scenarios**:

1. **Given** `alias`, **When** scanned, **Then** `pkg:npm/waybill-fixture-y@1.0.0`, still carrying `waybill:declared-as: ["waybill-fixture-x"]`.
2. **Given** `alias`, **When** scanned, **Then** `pkg:npm/waybill-fixture-z` stays versionless.

---

### User Story 4 - The npm readers have no dead parameter (Priority: P3)

**Independent Test**: the whole suite and every committed document are unchanged by the removal.

**Acceptance Scenarios**:

1. **Given** any npm tree, **When** scanned, **Then** the document is the same as before the removal.

---

### Edge Cases

- **A v1 `package-lock.json` beside a `yarn.lock`:** the v1 lock is recorded `unsupported-lockfile-version` (spec 1698), `yarn.lock` is read; nothing is passed over.
- **Three lockfiles:** each one not read is its own record.
- **`bun.lockb` (binary):** not a lockfile waybill reads; not recorded.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A design-tier npm dependency's `waybill:unresolved-reason` MUST name its project's role: `standalone project; …` or `workspace member; …` (D1).
- **FR-002**: An `npm:<name>@<version>` alias whose version is exact MUST be versioned; a ranged one MUST NOT (D2).
- **FR-003**: Each npm-family lockfile in a project's directory that the reader did not read MUST be a C255 `lockfile-not-read` known-gap record naming it (D3).
- **FR-004**: The npm readers MUST NOT take an `include_dev` parameter; no document MAY change because of its removal (D4).
- **FR-005**: No other document MAY change, except as predicted before the change.

New wire value: C255 reason `lockfile-not-read` (Principle V: no native field records that an input was not read; the lowered claim is carried by CycloneDX `compositions` and the SPDX 3 completeness fields, as for spec 1698's known gaps).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `two-locks` records `yarn.lock` in C255 and is not `complete`; `yarn-only` unchanged.
- **SC-002**: `standalone` and `alias` read as decided; a member keeps its string.
- **SC-003**: every committed document changes only as predicted; the removal of `include_dev` changes none.
- **SC-004**: each decision point fails a test when mutated.

## Assumptions

- **A1**: reading every lockfile is a separate change (#2162).
- **A2**: "lockfile" means the four the npm reader reads: `package-lock.json` (v2/v3), `pnpm-lock.yaml`, `bun.lock`, `yarn.lock`.
