# Feature Specification: a reader that skips part of an input says so, for the source and lock readers (#2156)

**Feature Branch**: `2007-source-reader-losses`
**Created**: 2026-12-25
**Status**: Draft
**Input**: Batch 13 of the `agent-queue`. One spec, one PR. #2156 for the pants family, haskell, scala, erlang, elixir, swift, kotlin-dsl, bazel, helm, vcpkg and maven. Spec 2005 did npm, pip, golang, gradle, nuget, composer, cocoapods and dart. Spec 2008 takes the installed, image and repository readers (brew, yocto, ipk, installed-lib, therock, git-submodule).

## Measured on the base (`main` at `0999cde`)

`measurements/probe.py <waybill> <dir> <repo>`: 43 synthetic trees, one per (reader, kind of loss), plus a control. Each is scanned `--offline` with an empty `HOME`; output is in `measurements/base.txt`. Each tree's own warning shows it reached the site it was built for.

**Of the 42 trees that lose something, one records it, and that one names the wrong reader.** `pex-lock-corrupt` gets C255 `unreadable-entry` from **pip**: pants's uv fallback calls pip's parser, which records under its own name. The other 41 record nothing:
- 26 say `complete`;
- 15 are `partial` only for another reason (`transitive-edges-unresolvable`, orphans).

The control is `complete`.

**Census** (`measurements/sites.txt`, regenerated on this base with spec 2005's method): 110 `warn!` sites in these readers whose message says something was skipped or could not be read or parsed. 82 are this spec's; 28 are spec 2008's. A text search. The classification below comes from reading each site (`measurements/classify-pants.md`, `classify-rest.md`, both read, not run), and the probe checks it for one site per (reader, class).

## Clarifications

### Session 2026-12-24 and 2026-12-25 (with the maintainer)

- Q: scope → A: two specs, by kind. This one covers the source and lock readers (82 sites); 2008 covers the installed, image and repository readers.
- Q: content skipped deliberately at a limit (maven's nested-archive depth and 1 GB caps, helm's subchart depth cap) → A: a new C255 partial-loss reason, `limit-reached`, naming the archive or chart.
- Q: a declaration in a form the reader does not support → A: a C341 item with a new reason, `form-not-read`, counted by `declarations-unread`. A whole file skipped by a rule uses C255's existing known gap `lockfile-not-read`.
- Q: a root `pants.toml` that does not parse or read hits all four pants readers → A: each records it only when it found inputs of its own, so a reader with nothing to read loses nothing.
- Spec 2005's rules stand:
  - a file or entry not read is C255 `unreadable-entry`;
  - a name that cannot be a package URL is C341 `name-not-a-purl`;
  - a lockfile that fails where the reader falls back to the manifest is recorded.

### Decided by default (agent), for review in the PR

- **D1, the classes:** spec 2005's F, E, N and X, plus:
  - **L**, a limit → C255 `limit-reached`;
  - **U**, an unsupported form → C341 `form-not-read`;
  - **K**, a file skipped by rule → C255 `lockfile-not-read`;
  - **V**, a lockfile at a format version the reader does not read → C255's existing known gap `unsupported-lockfile-version`, where the reader can tell that case apart.
- **D2, a declared input that is not there.** A `[python.resolves]` or `[python].lockfile` path, a `[jvm.resolves]` path, or a `shell_source(source=…)` file that does not exist is F, naming the declared path. Spec 2005 did the same for a missing `[tool.setuptools.dynamic]` requirements file: the declaration says something exists that the document does not list.
- **D3, pants's lockfile fallback names pants.** When a pants lockfile is neither Pex JSON nor a uv lock, pants records it (`pants/mod.rs` 627). The record pip makes from inside that fallback is dropped. Spec 2005's sink recorded it under pip, a reader that did not read the file.
- **D4, sites not recorded:**
  - **pants_go's ownership pass** (373, 400, `ownership_index` 51): it adds only `waybill:pants-target` annotations to components another reader emitted, and runs after the scan's sink has closed.
  - **Unreachable:**
    - bazel's regex compile (197);
    - maven's depth check at 2835 (its one caller passes depth 1);
    - pants_shell's empty tool pin (150) and glob-set build (86).
  - **Pex's own JSON and version checks** (304, 311): covered by 627.
  - **Already recorded:**
    - haskell's unreadable `package.yaml` (1378, milestone 1273's `manifests-unread`);
    - helm's five `HelmLoss::UnreadableEntry` sites (663, 672, 831, 845, 1100);
    - maven's shade-relocation licence (2366), a licence and not a component.
- **D5, two scala sites and a scala bug, for a follow-up issue:**
  - 1245: a lock entry whose package URL fails has no file in scope. The directory's locks are merged, and a fake `pkg:maven/unknown/unknown@unknown` component is emitted in its place.
  - 1459: a declared dependency names `build.sbt` even when it came from `project/Dependencies.scala`.

  Recording either would name the wrong file, or none.
- **D6, precedent picks:**
  - A scala main module whose package URL fails (1352) is E, as composer's project name was in spec 2005.
  - A scala lock that fails spec 1654's shape gate stays "not an sbt lock", so only read and JSON failures are F (423).
  - haskell's git extra-dep URL is sanitized (spec 1640) before it is recorded.
- **D7, helm's depth cap** records only when the chart at the cap has subcharts, so a skip actually happened. Today the warning fires for every chart at that depth.

| Reader | F | E | N | U | K / V / L | X |
|---|---|---|---|---|---|---|
| pants (pex) | `pants.toml` (186, 193); a lockfile (305, 589, 627); a declared path absent (150, 171) | an entry with no name (513), no version (521) | an entry (575) | a table-shaped `[python.resolves]` value (161) | | 304, 311 |
| pants_jvm | `pants.toml` (112, 119); a lockfile (351, 380, and 371 for bad metadata); a declared path absent (85) | an entry with empty coordinates (306); a dependency coordinate (389, 403) | an entry (364) | | V: metadata version not 1 (371) | |
| pants_go | `pants.toml` (242, 253) | | the `[golang]` toolchain pin (270) | | | 373, 400, `ownership_index` 51 |
| pants_shell | `pants.toml` (375, 382); a BUILD file (270); a script (`component_emit` 41); a declared `source=` absent (`target_resolver` 145) | a target (315); a glob (`target_resolver` 72) | a script (`component_emit` 67); a tool pin (164); a basename (53) | a target whose `source=` is not a string literal (315) | | 86, 150 |
| bazel | `MODULE.bazel` (182); `WORKSPACE` (216) | | | | | 197 |
| elixir | `mix.lock` (298, and one that yields no entries); `mix.exs` (384) | | a lock entry (1242); a `mix.exs` dependency (1407) | | | |
| erlang | `rebar.lock` (433); `rebar.config` (452); `*.app.src` (467) | | a lock entry (515); a `rebar.config` dependency (1871) | | | |
| haskell | `cabal.project.freeze` (1185, and one with no constraints); `stack.yaml.lock` (1227); a `*.cabal` (1267) | a hackage coordinate (2048) | | a git extra-dep (2038) | K: a second `*.cabal` in a directory (1255) | 1378 |
| kotlin_dsl | `build.gradle.kts` (`mod` 370); `libs.versions.toml` (`mod` 355) | | a dependency (`build_script` 393) | a `group:name` or `libs.` alias that does not resolve (`build_script` 378) | | |
| scala | `*.sbt.lock` (423, read or JSON); `build.sbt` (456); `Dependencies.scala` (1019) | the main module (1352, D6) | | | | 1245, 1459 (D5) |
| swift | `Package.resolved` (`mod` 196) | a pin with a bad revision (`lockfile` 181) | a pin location (`lockfile` 196) | | V: an unknown `Package.resolved` version (`mod` 196) | |
| vcpkg | an overlay port's manifest (275); a `vcpkg.json` (335, 346) | | | | | |
| helm | | | | | L: the subchart depth cap (861, D7) | 663, 672, 831, 845, 1100 |
| maven | | a nested archive that is not a zip (2918) | | | L: nesting depth (2909); 1 GB (2866, 2967) | 2366, 2835 |

## Requirements

- **FR-001**: Each F and E site MUST add a C255 `unreadable-entry` entry naming the file, for its reader.
- **FR-002**: Each N site MUST add a C341 `name-not-a-purl` item; each U site a C341 `form-not-read` item. Each item carries the declaration, its file and its reader. `declarations-unread` MUST count both.
- **FR-003**: Each L site MUST add a C255 `limit-reached` entry naming the archive or chart; K and V sites add their known gap naming the file.
- **FR-004**: A document with such a record MUST NOT be `complete`.
- **FR-005**: `limit-reached` is a new C255 reason and `form-not-read` a new C341 reason. Principle V: no format has a field for content a producer saw and did not read, as C255's and C341's audits already record.
- **FR-006**: A broken root `pants.toml` MUST be recorded only by a pants reader that found inputs of its own.
- **FR-007**: An X site MUST NOT add a record; pip MUST NOT record a pants lockfile.
- **FR-008**: No other document MAY change, except as predicted before the suite and the corpus run.

## Success Criteria

- **SC-001**: Each probe tree that loses something records it under its own reader and is not `complete` (`measurements/after.md`); the control is unchanged.
- **SC-002**: Every committed document, corpus golden and quality target changes only as predicted.
- **SC-003**: Each class's recording, for each reader, fails a test when removed. A site no test can reach is named in the PR.

## Out of scope

- spec 2008's readers (brew, yocto, ipk, installed-lib, therock, git-submodule).
- The D5 scala sites and scala's fake component (follow-up issue).
- Silent drops with no warning, listed in `classify-*.md`.
