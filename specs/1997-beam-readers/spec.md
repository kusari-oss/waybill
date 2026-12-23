# Feature Specification: Erlang and Elixir projects are where they are, with what they declare (#1873, #1298, #1299)

**Feature Branch**: `1997-beam-readers`
**Created**: 2026-12-23
**Status**: Draft
**Input**: Batch 3 of the `agent-queue` (goal mode). Re-verified on main `9eac1c5`: #1866 was fixed by spec 1698 and closed; #1299's premise was contradicted by measurement and reframed with the maintainer.

## Measured on main `9eac1c5` (2026-12-23)

`measurements/probe.sh` (`measurements/specify-time.md`), and the tools' own lockfiles.

| Issue | Tree | Today |
|---|---|---|
| #1873 | `erl-umbrella` (`apps/one`, `apps/two`, each `src/<name>.app.src`) | `waybill:workspaces-detected` `["apps/one/src","apps/two/src"]`; each main module's `waybill:workspace-member` `["apps/one/src"]`; a `--split` manifest's `source_dir` `apps/one/src` |
| #1873 | `rebar-profile`, `rebar-nolock` (one project at the root) | the main module's `workspace-member` `["src"]`; `workspaces-detected` holds `src` |
| #1298 | `mix-edges` (`mix.exs`: `web`, and `lint` `only: [:dev, :test]`; `mix.lock`: `web` → `plug`, `json` (optional); `lint` → `lint_core`) | the lock entries have **no edges**: `plug`, `json` and `lint_core` are reached by nothing, and `lint_core` reads `required` though only the dev-only `lint` uses it |
| #1299 | `rebar-profile` (`rebar.config` with `waybill_fixture_runtime` and a `test` profile's `waybill_fixture_testdep`; `rebar.lock` as rebar3 writes it, runtime only) | **`waybill_fixture_testdep` is missing**, and C104 is `complete`. Control `rebar-nolock` (no lock): it is emitted, `scope: excluded`, depended on by the project |

**The tools, measured:**
- **rebar3 3.27.1** locks the default profile only. A test-profile dependency is absent from `rebar.lock` even after `rebar3 as test lock`. So the lock-tier entries' `Runtime` scope, which #1299 questioned, is right.
- **`rebar.lock`** records each package's depth, not its parent (`cowboy` at 0; `cowlib` and `ranch` at 1). So it cannot give edges in general, which #1299's other half asked for.
- **`mix.lock`** lists each package's dependencies with an `optional` flag. In Phoenix's lock, 23 of 40 entries list one or more. So #1298's edges are in the file.

## Clarifications

### Session 2026-12-23 (goal mode)

Decided by the maintainer:
- Q: #1299's premise is contradicted (rebar3 locks the default profile only; the lock records depth, not parents); the real defect is that profile dependencies are dropped when a lock exists. What does the batch do? → A: Reframe and fix: with a lock present, also emit `rebar.config`'s profile dependencies as the reader does without one; comment the measurement on #1299 (FR-005).

Decided by default (agent), for review in the PR:
- **D1 (#1873):** an Erlang project's directory is the parent of `src/` (the directory spec 1698 already records for root selection), in `waybill:workspaces-detected`, `waybill:workspace-member` and a `--split` manifest's `source_dir` (FR-001).
- **D2 (#1298):** each `mix.lock` entry's listed dependency that is itself in the lock is an ordinary dependency edge, `optional: true` or not: mix locks an optional dependency only when the project resolves it, so a locked one is installed. A listed **non-optional** name the lock lacks gives no edge and is a C115 name (a real miss); an optional one the lock lacks is legitimately absent and is not named, so C115 does not repeat #2157's false names (FR-002, FR-003).
- **D3 (#1299):** with a `rebar.lock` present, a dependency `rebar.config` declares only under a profile, and the lock lacks, is emitted as it is without a lock: design tier, the profile's scope, a dependency of the project. A name the lock holds keeps the lock's entry (FR-005).
- **D4:** the committed fixture `scope_propagation/rebar/rebar.lock`, which locks a test-profile dependency, is a shape rebar3 does not write; its test keeps its assertion about the lock entry (a locked entry is runtime), and a note says so (FR-006).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - An Erlang project is at its own directory (Priority: P1)

A consumer, or `--split`, reads where each Erlang project is. Today it reads `<project>/src`, one level too deep, so a split document's `source_dir` and the workspace listings name a directory that is not the project.

**Independent Test**: scan `erl-umbrella`: `apps/one`, `apps/two` everywhere; a root project is `.`.

**Acceptance Scenarios**:

1. **Given** `erl-umbrella`, **When** scanned, **Then** `workspaces-detected` lists `apps/one` and `apps/two`, and each main module's `workspace-member` is its application's directory.
2. **Given** `erl-umbrella` with `--split`, **When** scanned, **Then** the manifest's `source_dir`s are `apps/one`, `apps/two`.
3. **Given** `rebar-nolock`, **When** scanned, **Then** the main module's `workspace-member` is `["."]`.

---

### User Story 2 - A mix dependency's own dependencies are edges (Priority: P1)

A consumer follows the graph from a mix project to everything it pulls in, and a dev-only dependency's own dependencies are dev-only too.

**Independent Test**: scan `mix-edges`: `web` → `plug`, `web` → `json` (optional), `lint` → `lint_core`; `lint_core` is not `required`.

**Acceptance Scenarios**:

1. **Given** `mix-edges`, **When** scanned, **Then** the three edges are in all three formats.
2. **Given** `mix-edges`, **When** scanned, **Then** `lint_core`'s scope follows `lint`'s, as scope propagation does for other ecosystems.
3. **Given** a lock entry listing a non-optional name the lock lacks, **When** scanned, **Then** no edge, and the name is C115 on that entry; an optional name the lock lacks is not.

---

### User Story 3 - A rebar profile dependency is not dropped by a lock (Priority: P2)

A project with a `rebar.lock` and a `test` profile dependency in `rebar.config` documents that dependency, as the same project without a lock does.

**Independent Test**: scan `rebar-profile`: `waybill_fixture_testdep` present, `scope: excluded`, a dependency of the project.

**Acceptance Scenarios**:

1. **Given** `rebar-profile`, **When** scanned, **Then** `pkg:hex/waybill_fixture_testdep@0.9.2` is there with the scope `rebar-nolock` gives it.
2. **Given** `rebar-profile`, **When** scanned, **Then** `waybill_fixture_runtime` is still the lock's entry, `required`.

---

### Edge Cases

- **A `.app.src` not under `src/`:** its own directory, as today.
- **A mix lock entry with no dependency list (`[]`):** no edges, as today.
- **A non-hex mix lock entry (git, path):** unchanged.
- **A profile dependency the lock also holds:** the lock's entry wins (D3).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: An Erlang project's directory in `waybill:workspaces-detected`, `waybill:workspace-member` and a `--split` manifest's `source_dir` MUST be the parent of `src/` when its descriptor is `<dir>/src/<name>.app.src` (D1).
- **FR-002**: Each `mix.lock` hex entry's listed dependency that the lock holds MUST be a dependency edge from that entry, in all three formats (D2).
- **FR-003**: A listed dependency the lock does not hold MUST NOT give an edge. A non-optional one MUST be a C115 name on the entry; an optional one MUST NOT (D2).
- **FR-004**: Scope propagation MUST follow the new edges as it does other readers' (a dependency reached only from a dev-only one is not `required`).
- **FR-005**: With a `rebar.lock` present, a dependency `rebar.config` declares only under a profile and the lock lacks MUST be emitted as it is without a lock (D3).
- **FR-006**: No other document MAY change, except as predicted before the change.

No new `waybill:*` field or value (Principle V): the edges use the native dependency relationships; the directories are values of existing rows.

### Key Entities

- **Erlang project**: an OTP application, `<dir>/src/<name>.app.src` with `<dir>/rebar.config`; its directory is `<dir>`.
- **mix.lock entry**: a hex package with a list of `(name, optional)` dependencies.
- **rebar profile dependency**: a dependency `rebar.config` declares under `{profiles, [{<profile>, [{deps, …}]}]}`; never in `rebar.lock`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In `erl-umbrella`, 0 fields name a `src` directory as a project's.
- **SC-002**: In `mix-edges`, 3 edges between lock entries where there are 0, and no lock entry reached by nothing.
- **SC-003**: `rebar-profile` holds the test-profile dependency, with `rebar-nolock`'s scope.
- **SC-004**: Every other committed document, corpus golden, quality target and bench fixture changes only as predicted.
- **SC-005**: Each decision point fails a test when mutated.

## Assumptions

- **A1**: the mix reader's lock parse is extended, not replaced; non-hex entries are out of scope.
- **A2**: rebar lock-tier edges stay out of scope: the lock records no parents (measured), and the package metadata that would is not in the scanned tree.
