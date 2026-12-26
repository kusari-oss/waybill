# Feature Specification: Helm charts below the root, `.deps.json` targets and `maven_install.json` (#2108, #2123, #2124)

**Feature Branch**: `2013-silent-reader-gaps`
**Created**: 2026-12-26
**Status**: Draft
**Input**: Feature work, item 4, first half (the maintainer, 2026-12-26): the inputs main passes over without a record. Deno (#2075) is spec 2014.

## Measured on the base (`main` at `2ff74fa`)

`measurements/probe.py <waybill> <dir> <deno-proj> <maven_install.json>`: synthetic trees, scanned `--offline` (`base.txt`).

- **Helm below the root** (`helm-nested`): three charts, at `stable/waybill-fixture-s/`, `charts/waybill-fixture-c/` and `waybill-fixture-top/`, each with one dependency. No component at all, and the document says **`complete`**.
  - Scanned at `waybill-fixture-top/`, the chart and its dependency are read, but the Helm reader emits no edges. Both hang off the generic subject as siblings.
  - From #2108: prometheus-community/helm-charts at `79b0dfc` (44 charts under `charts/`), scanned from its root, gives 4 components, none of them Helm.
- **`.deps.json`** (`nuget-deps`): `app/waybill-fixture-app.deps.json`, where the project depends on `Waybill.Fixture.A`, and A depends on `Waybill.Fixture.B`. Both packages are emitted with no edges. Both hang off the subject, and both are in the compositions' `unknown` aggregate (spec 1986). The document says `partial`.
- **`maven_install.json`** (`bazel-maven`): rules_jvm_external's lock, beside a `MODULE.bazel`. It holds 16 artifacts and 8 dependency lists, and none of it is read. No `inputs-without-reader` row and no C255 entry say so; only the `MODULE.bazel` `bazel_dep` is a component.
- **`MODULE.bazel.lock`** (`bazel-lock`): not read; see the clarifications.

Census of 40 public `maven_install.json` files (GitHub code search, first 40 results, `dl/mi/`):

| `version` | files |
|---|---|
| 3 | 20 |
| 2 | 18 |
| 1 (`dependency_tree`, no `version` key) | 1 |
| 4 | 1 |

13 of the 40 are below their repository's root.

## Clarifications

### Session 2026-12-26 (with the maintainer)

- Q: item 4's split → A: silent gaps first, in this spec (Helm below the root, `.deps.json` targets, `maven_install.json`). The Deno reader is spec 2014.
- Q: `MODULE.bazel.lock` → A: not read. Bazel's own lock (`lockFileVersion` 28) holds no resolved module graph. Its `registryFileHashes` lists 410 `MODULE.bazel` URLs over 90 modules, every module at more than one version, so it doesn't say which version was selected or what depends on what. The measurement goes on #2124 as a comment, and Bazel module edges stay unresolved (C105).
- Q: how Helm charts attach → A: every chart, the root's and those below it, depends on the charts it declares and the images its templates name. Only the charts hang off the subject. Every existing Helm document changes this way.

### Decided by default (agent), for review in the PR

- **D1, which charts:**
  - Every `Chart.yaml` below the scan root is a chart, read as the root's is, subcharts included (spec 1996).
  - A chart's own `charts/` directory is read as its subcharts, not again as a chart of the repository.
  - Excluded directories (`--exclude-path` and the default skips) are not entered, and nothing outside the scan root is read.
- **D2, chart edges (the maintainer's answer above):** a chart depends on each chart its `Chart.yaml` or `Chart.lock` declares, each subchart, and each image its templates name. The repository's charts are what the subject depends on.
  - Two charts with the same name and version are one component, with both paths (spec 2010).
  - A chart no other chart depends on is a root anchor, as a top-level git submodule is (spec 1530), so it reaches the subject in a tree with projects too. It is not a main module, so it is never the document's subject (found by the fixture diff; `measurements/after.md`).
- **D3, chart losses:**
  - A `Chart.yaml` below the root that cannot be read or parsed is C255 `unreadable-entry` at its path, and the other charts are still read. The root chart's error is unchanged.
  - The images' C123 `waybill:image-extraction-completeness` is `full` only when every chart was rendered; otherwise it is `partial`.
- **D4, `.deps.json` targets:**
  - The target read is `targets[runtimeTarget.name]`, or the only target when there is no `runtimeTarget`.
  - Each package's `dependencies` there are its edges, by name and version, to the `libraries` entries they name. A package so read no longer claims its dependencies unread.
  - A dependency on a `project` or `referenceassembly` library is not an edge, because neither is emitted (FR-009 of milestone 129).
  - A dependency naming no library leaves its package's dependencies claimed unread.
  - With no target to read (none named, or several and no `runtimeTarget`), every package keeps today's claim.
  - The application's own `project` entry is still not a component. What it depends on reaches the subject as orphans do today.
- **D5, `maven_install.json`, which files:** any file named `maven_install.json` below the scan root, outside the directories every reader skips (D1). cpp-mongo's, under `src/third_party/protobuf/dist/`, is in one (`dist`), and is not read.
  - A lock that rules_jvm_external writes under another name (the `lock_file` attribute) is not read here, and goes in a follow-up issue.
- **D6, `maven_install.json` contents:**
  - Versions 1 (`dependency_tree`), 2, 3 and 4 are read. Another version is C255 `unsupported-lockfile-version`, and a file that does not parse is C255 `unreadable-entry`.
  - Each artifact is `pkg:maven/<group>/<artifact>@<version>`, with a `type` qualifier for packaging other than `jar`. A classifier jar of an artifact the lock also lists without one is that artifact, as main's deduplicator already makes such variants (it keeps only cargo's qualifiers apart); one listed only with a classifier has the `classifier` qualifier. `sources` and `javadoc` jars are not components. `repository_url` is set when the artifact's only repository is not Maven Central. A `jar` sha256 is the component's hash.
  - The `dependencies` map is the edges, each key's list resolved to the artifacts of those keys. An artifact so read claims its dependencies complete.
  - A key or name that cannot be a PURL is C341 `name-not-a-purl` (spec 2007).
  - The artifacts no other artifact depends on reach the subject as other graph roots do.
  - Lifecycle scope is unset, because the lock does not record one.

## Requirements

- **FR-001 (#2108)**: Every Helm chart below the scan root MUST be read under D1 and D3.
- **FR-002**: Each chart, at the root or below it, MUST depend on what it declares and names (D2).
- **FR-003 (#2123)**: A `.deps.json` package's dependencies MUST be read from its target under D4.
- **FR-004 (#2124)**: A `maven_install.json` MUST be read under D5 and D6.
- **FR-005**: What a reader could not read MUST be recorded (C255 or C341), and the document MUST NOT say `complete` because of it.
- **FR-006**: `MODULE.bazel.lock` MUST stay unread, and Bazel modules' claims MUST be unchanged.
- **FR-007**: No other document MAY change, except as predicted before the suite and the corpus run.

## Success Criteria

- **SC-001**: Each probe tree behaves as FR-001 to FR-006 say (`measurements/after.md`). On `helm-nested`, all three charts and their dependencies are present, each dependency under its own chart. On `nuget-deps`, A depends on B and B is no longer an orphan. `bazel-maven` has its 16 artifacts and its lock's edges. `bazel-lock` is unchanged.
- **SC-002**: Every committed document, corpus golden and quality target changes only as predicted, its bands included.
- **SC-003**: Each decision point fails a test when it is removed.

## Assumptions

- A chart's declared dependencies are named by `Chart.yaml` and `Chart.lock` as on main; this spec adds edges, not new ways of naming.
- The version 4 `maven_install.json` shape (`artifacts` as a list of `[coordinate, sha256, …]`) is read from the one sample in the census, rules_jvm_external's own lock.

## Out of scope

- `MODULE.bazel.lock`, and resolving Bazel's module graph online.
- `maven_install.json` under a custom `lock_file` name (D5).
- Deno (#2075), spec 2014.
- The `.deps.json` application project as a component.
