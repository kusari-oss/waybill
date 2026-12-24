# Feature Specification: a reader that skips part of an input says so (#2156, the most-used readers)

**Feature Branch**: `2005-reader-partial-losses`
**Created**: 2026-12-24
**Status**: Draft
**Input**: Batch 11 of the `agent-queue`. One spec, one PR. #2156 for npm, pip, golang, gradle, nuget, composer, cocoapods and dart; the other readers follow in a later spec.

## Measured on the base (`main` at `c0145aa`)

`measurements/probe.sh <waybill> <dir>`, output in `measurements/base.txt`; `--offline`, an empty `HOME`.

**`complete`, though part of an input was lost:**

| Tree | Lost |
|---|---|
| `pip-uvlock-entry-noname` | a `uv.lock` entry with no `name` |
| `pip-dynamic-missing` | a `[tool.setuptools.dynamic]` requirements file that is not there; the project emits no dependency |
| `nuget-depsjson-broken` | a `.deps.json` that does not parse |
| `composer-json-broken` | a `composer.json` that does not parse; no project |
| `cocoapods-lock-badentry` | a malformed `PODS` entry |
| `dart-pubspec-broken` | a `pubspec.yaml` that does not parse; no project |

**`partial` for another reason, with the lost file named nowhere:**
- npm: a broken `bun.lock`, `pnpm-lock.yaml` or Berry `yarn.lock`;
- a broken `uv.lock`;
- Gradle lockfile lines that do not parse;
- a broken `packages.lock.json`;
- a `<PackageReference>` with no `Include`;
- a broken `installed.json`, `Podfile.lock`, `composer.lock` or `pubspec.lock`.

Each reader falls back to its manifest, so `transitive-edges-unresolvable` is the only signal.

**Control:** a good npm lockfile is `complete`.

**Census** (`measurements/sites.txt`): 173 `warn!` sites in `scan_fs/package_db` whose message says something was skipped, could not be parsed or read, or was malformed; 69 in this spec's eight readers. A text search: the classification below is by reading each site.

## Clarifications

### Session 2026-12-24 (with the maintainer)

- Q: scope → A: the most-used readers first: npm, pip, golang, gradle, nuget, composer, cocoapods, dart.
- Q: how to record a lost file or entry → A: C255 `unreadable-entry` (spec 1994), for both; no new reason.
- Q: a declaration whose name can't be a package URL → A: a C341 item, counted by `declarations-unread`.
- Q: #2157 → A: its own spec (2006).
- Q: a lockfile that fails to parse when the reader falls back to the manifest → A: record the lockfile. Its pinned versions and transitive dependencies are lost, even though the document was already `partial`.

### Decided by default (agent), for review in the PR

- **D1, the site classes:** each site is classified by what the document loses (table below):
  - **F**, a file the reader could not read: C255 `unreadable-entry` naming the file;
  - **E**, an entry of a file it read: C255 `unreadable-entry` naming that file;
  - **N**, a declaration whose name or coordinate cannot be a package URL: a C341 item with the declaration, its file, and `name-not-a-purl`;
  - **X**, not a loss.
- **D2, X sites:**
  - Go's sites in this census are tooling or environment, not inputs: `go-mod-why` budgets and memory, the proxy HTTP client, `$GOPROXY`, `$GOPRIVATE`. Go has nothing to record here.
  - nuget's assembly licence canonicalisation (`pe_clr.rs:1234`) drops a licence, not a component, so it is spec 1979's concern.
  - pip's `[tool.setuptools.dynamic]` file outside the project root is already the C341 reason `path-outside-scan-root`; it is recorded there.
  - gradle's `--gradle-resolve` tier: a line of `gradle dependencies` output it cannot parse (`subprocess.rs:351`) comes from gradle's own output, not an input file, so there is no file to name. The subprocess tier's own outcome records belong to its spec (m235).
- **D3, how a loss reaches the document:** a reader records it where it skips, `catalog::losses::record(…)`, beside its `warn!`. The dispatcher opens a sink around each cataloger's finalize and adds what was recorded to that cataloger's output, as `with_partial_loss` and C341 items. Finalize runs one cataloger at a time, on one thread (archive member scans nest on it), so a thread-local stack of sinks is exact. A record made outside any sink is a bug, and debug builds assert it.
- **D4, a declaration with no name:** nuget's `<PackageReference>` with no `Include` is N, not E. It is a declared dependency the reader cannot name.

| Reader | F | E | N | X |
|---|---|---|---|---|
| cocoapods | `Podfile.lock` (312), `Pods/Manifest.lock` (391), `Podfile` (449) | a `PODS` entry (753) | a lock entry (767), a manifest entry (869) | |
| composer | `composer.json` (320), `composer.lock` (339), `installed.json` (400) | the project's `name` (572) | a lock entry (762), a manifest entry (867) | |
| dart | `pubspec.yaml` (268); `pubspec.lock` (288); a `pubspec.yaml` with no `name` (261) | | a lock entry (508), a manifest entry (633) | |
| golang | | | | all (D2) |
| gradle | a lockfile not readable (76) | a line with no `=` (101), fewer than 3 segments (114), an empty part (126) | a coordinate (135) | a `--gradle-resolve` output line (`subprocess` 351, D2) |
| npm | `bun.lock` (487), `pnpm-lock.yaml` (390), Berry `yarn.lock` (178) | an alias (`alias_mapping` 213, 308, 339), a `bun.lock` edge (918), a workspaces pattern (`yarn_lock` 1421) | a bun workspace member (593), a bun package (757) | |
| nuget | a project file (`csproj` 51, 127), `.deps.json` (143, 154), `Directory.Packages.props` (29, 73), an MSBuild property file (66, 128), `packages.lock.json` (49, 60), an assembly (`pe_clr` 78) | a `.deps.json` library of unknown type (179), an assembly's package (`pe_clr` 1169) | a `.deps.json` library (200), a reference (`mod` 536), a `<PackageReference>` with no `Include` (`mod` 398, D4) | licence (`pe_clr` 1234) |
| pip | a `uv.lock` (254, 290), a uv member's `pyproject.toml` (1023, 1035), a dynamic requirements file (`mod` 1024), a `pyproject.toml` whose name fails PEP 508 (`mod` 907) | a `uv.lock` entry with no `name` (654), no `version` (671) | a `uv.lock` entry (758) | outside the root (`mod` 1016, already C341) |

## Requirements

- **FR-001**: Each F and E site MUST add a C255 `unreadable-entry` entry naming the file, for its reader.
- **FR-002**: Each N site MUST add a C341 item, reason `name-not-a-purl`, with the declaration as written, its file and its reader. `declarations-unread` MUST count it.
- **FR-003**: A document with such a record MUST NOT be `complete`: `cataloger-input-partial` (C255) and `declarations-unread` (C341), as today.
- **FR-004**: An X site MUST NOT add a record.
- **FR-005**: `name-not-a-purl` is a new value of C341's `reason`. Principle V: C341's audit holds (no format has a field for a declaration no rule could name).
- **FR-006**: No other document MAY change, except as predicted before the suite and the corpus run.

## Success Criteria

- **SC-001**: Each probe row is no longer `complete` where a part was lost, and names the file in C255 or C341 (`measurements/after.md`); the control is unchanged.
- **SC-002**: Every committed document, corpus golden and quality target changes only as predicted.
- **SC-003**: Each class's recording, for each reader, fails a test when removed.

## Out of scope

- The other readers' sites: pants, haskell, scala, erlang, elixir, yocto, brew, ipk, bazel, therock, installed-lib, git-submodule, helm's remaining ones, kotlin-dsl, swift, vcpkg and cargo. They go in a later spec, listed on #2156.
- #2157: spec 2006.
