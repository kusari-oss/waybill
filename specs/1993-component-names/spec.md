# Feature Specification: A document names each component by what its manifest, lockfile or archive says, and records what it could not read instead of inventing a name or losing a chart (#2109, #2107, #1211, #1781, #1829)

**Feature Branch**: `1993-component-names`
**Created**: 2026-12-23
**Status**: Draft
**Input**: User description: the helm, gem and pip readers, and main modules found inside opened archives.
- **helm:** `Chart.yaml` and templates, read without `--helm-render`.
- **gem:** `Gemfile.lock` platform variants, and a `Gemfile` application inside an archive.
- **pip:** `pyproject.toml` and `requirements.txt` declarations beside a `uv.lock`.

Out of scope:
- `--helm-render` (it renders templates, and #2109 does not occur there);
- the npm readers (spec 1992, #2145);
- #2108 (helm reads a `Chart.yaml` only at the scan root) and #2110 (pip `-e ../outside`).

## Measured starting point (main `24eb73c`, 2026-12-23)

Run on main before this spec was written. The probe is `measurements/probe.sh` over `measurements/trees/` and the archive trees `measurements/mkarchives.py` writes, and its output is in `measurements/specify-time.md`. Each tree is scanned `--offline --include-declared-deps` with a fresh `HOME`, in all three formats. The trees are synthetic (`waybill-fixture-*`), written from the reproductions on the five issues. Re-derive at plan time.

| Tree | What it holds | C104 | What the document says |
|---|---|---|---|
| `helm-placeholder` | a chart whose template has images `{{ .Values.a.registry }}/{{ .Values.a.repository }}:{{ .Values.a.tag }}`, the same shape for `b`, `{{ .Values.c.repository }}@sha256:{{ .Values.c.digest }}`, and one literal image; `values.yaml` holds all three | partial | **`a` and `b` become one component,** `pkg:generic/__PLACEHOLDER_0_____PLACEHOLDER_1_____PLACEHOLDER_2__`; `c` is `pkg:generic/__PLACEHOLDER_0__@sha256___PLACEHOLDER_1__`. Both are design tier and linked from the root |
| `helm-literal` (control) | the same chart with only the literal image | partial | `pkg:docker/docker.io/waybill-fixture/literal@3.0.0` and the chart `pkg:helm/local/waybill-fixture-chart@1.0.0` |
| `helm-nover` | a `Chart.yaml` with one dependency without `version`, one with `version: 2.0.0`, and the literal-image template | **unknown** (`cataloger-failed: helm`) | **no component at all:** not the chart, not the versioned dependency, not the template's image. The log: `dependencies[0]: missing field `version`` |
| `helm-withver` (control) | the same without the versionless dependency | partial | the chart, `pkg:helm/example.invalid/waybill-fixture-withver@2.0.0` and the literal image |
| `gem-platform` | `Gemfile.lock`: `waybill-fixture-native` at `1.17.2`, `1.17.2-arm64-darwin` and `1.17.2-x86_64-linux`; `waybill-fixture-user (1.0.0)` depends on `waybill-fixture-native (~> 1.17)` | partial (`multi-ecosystem-partial-root: gem`) | **three components with the platform in the version.** **`user -> native@1.17.2-x86_64-linux`,** the last listed; the other two carry orphan reason `dead-lockfile-entry`, though the lockfile resolved them for its `PLATFORMS` |
| `gem-plain` (control) | the same lock without the platform lines | complete | `user -> native@1.17.2` |
| `pip-pyproject` | `pyproject.toml` declares `waybill.fixture.dotted`, `Waybill_Fixture_Mixed`, `waybill-fixture-plain`; `uv.lock` locks `waybill-fixture-dotted` 5.0, `-mixed` 2.1, `-plain` 3.0 | partial (2 orphans) | the edges are right, but **two twins,** `pkg:pypi/waybill-fixture-mixed@unresolved` and `pkg:pypi/waybill.fixture.dotted@unresolved`, unreachable, each with unresolved reason `declared in pyproject.toml; no uv.lock / poetry.lock / Pipfile.lock fallback`, though a `uv.lock` beside it locks both |
| `pip-requirements` | the same `uv.lock`, and a `requirements.txt` pinning the three names as the pyproject spells them | partial | `mixed` and `plain` merge with their lock entries; **the dotted name does not:** `pkg:pypi/waybill.fixture.dotted@5.0` beside `pkg:pypi/waybill-fixture-dotted@5.0`, and the root's edge goes to the dotted twin |
| `pip-plain` (control) | the pyproject spelled as the lock spells it | complete | one component per package |
| `archive-gem-bare` | `pkg/waybill-fixture-app.gem`: a tar holding `data.tar.gz` with a `Gemfile`, and no gemspec or `metadata.gz` | partial | **`pkg:generic/2@0.0.0-unknown`** |
| `archive-two` | `waybill-fixture-a-1.0.0.tar.gz` and `waybill-fixture-b-2.0.0.tar.gz`, each with a `Gemfile` at its root | partial | **`pkg:generic/1@0.0.0-unknown`** and **`pkg:generic/2@0.0.0-unknown`**, and an edge `1 -> 2` |
| `archive-three` | `archive-two` plus `waybill-fixture-0-0.1.0.tar.gz`, which sorts first | partial | **`waybill-fixture-a`'s module is now `pkg:generic/2`:** adding an archive renames another archive's component |
| `archive-gem-meta` (control) | `archive-gem-bare` plus a `metadata.gz` naming the gem `waybill-fixture-app` 1.2.3 | partial | `pkg:gem/waybill-fixture-app@1.2.3`, and no numbered module |
| `archive-requirements`, `archive-npm-noname` (controls) | a tarball holding a `requirements.txt`; one holding a nameless `package.json` | partial | no numbered module: the pip and npm readers do not name a module after the extraction directory |

**Also seen in the helm trees, not in these issues:**
- In `helm-withver`, the versioned dependency's `waybill:source-files` is `[""]`, not `["Chart.yaml"]`.
- In every helm tree, the literal template image's unresolved reason is `unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable`, though the image is not a chart dependency.

**Corpus reach:** no committed corpus golden holds any of these shapes (`measurements/specify-time.md`; the filter finds each of them in the probe's documents). The quality targets' reach is measured at plan time with the base binary.

What the measurements and the code say:
- **#2109:** a templated image reference becomes a slug with each `{{ … }}` replaced by `__PLACEHOLDER_N__`, and the slug is the component's name. Two references of the same shape give the same slug, and so one component.
- **#2107:** a chart dependency's `version` is a required field, so one dependency without it fails the whole `Chart.yaml`. The failure is recorded (C104 `unknown`) for the helm, docker and oci ecosystems, and the chart's template images are lost with it.
- **#1211:** a `Gemfile.lock` spec line's parenthesised text is taken whole as the version, so `1.17.2-arm64-darwin` is a version. A dependent's edge resolves by the bare name to one of the three.
- **#1781:** a pyproject declaration is merged with a lock entry by its declared spelling, so `Waybill_Fixture_Mixed` and `waybill.fixture.dotted` miss. The pypi package URL lowercases and maps `_` to `-` but keeps dots (SC-004 of the spec that introduced it, to match the reference implementation), so a dotted `requirements.txt` pin is a second package URL.
- **#1829:** a gemspec-less `Gemfile` application is named after its directory; inside an archive that directory is the extraction directory, numbered in the order the scan opens archives.

## Clarifications

### Session 2026-12-23 (plan time)

- Q: Which rule should pypi package URLs follow? The current package-URL type definition requires PEP 503 (lowercase; runs of `-`, `_`, `.` to one `-`); the reference implementations still keep dots, which spec 002's SC-004 followed. → A: PEP 503 in the package URL (A4, FR-006).
- Q: Which identity should a platform-specific gem get, given that spec 1970 left platform out of gem identities so a platform `.gem` merges with its installed copy? → A: One component per gem name and version, carrying the lockfile's platforms for it (A3, FR-004, FR-005).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A chart is read, whatever its templates and dependencies hold (Priority: P1)

An operator scans a Helm chart without rendering it. One dependency in `Chart.yaml` has no `version`, and the document has no components at all. In another chart, two templated images of the same shape come out as one component named `__PLACEHOLDER_0_____PLACEHOLDER_1_____PLACEHOLDER_2__`.

**Why this priority**: A chart that loses everything over one optional field hides every image it deploys. A placeholder component is a name nobody can look up, and merging two images into it loses one of them without a word.

**Independent Test**: The probe's `helm-nover` and `helm-placeholder` trees, against `helm-withver` and `helm-literal`.

**Acceptance Scenarios**:

1. **Given** a `Chart.yaml` dependency without `version`, **When** the chart is scanned, **Then** the chart, its other dependencies and its template images are in the document, and that dependency is a versionless `pkg:helm/…` design-tier component (A2).
2. **Given** a template image reference that holds `{{ … }}`, **When** scanned without `--helm-render`, **Then** no component is named after the reference's placeholders; the reference is recorded in the document's list of declarations it could not name (C341), with the template it came from, and the document says the chart's images were not all read (A1).
3. **Given** two templated references of the same shape, **Then** both are recorded; neither is lost to the other.
4. **Given** a literal image reference, **Then** its component is as today.

---

### User Story 2 - A platform-specific gem keeps its upstream version (Priority: P1)

An operator scans a Ruby project whose `Gemfile.lock` resolves a native gem for three platforms. The document lists `1.17.2-arm64-darwin` and `1.17.2-x86_64-linux` as versions, which no advisory names; the dependent points at one of them, and the other two are called dead lockfile entries.

**Why this priority**: Vulnerability matching is version-exact, so two of the three copies are invisible to it. Calling a resolved variant dead is a false statement.

**Independent Test**: The probe's `gem-platform` tree, against `gem-plain`.

**Acceptance Scenarios**:

1. **Given** a gem locked at `1.17.2`, `1.17.2-arm64-darwin` and `1.17.2-x86_64-linux`, **When** scanned, **Then** it is one component, `pkg:gem/x@1.17.2`, carrying the platforms `ruby`, `arm64-darwin` and `x86_64-linux` as the lockfile writes them (A3).
2. **Given** a dependent of that gem, **Then** it has an edge to that component, and nothing carries `dead-lockfile-entry` for a platform the lockfile resolved.
3. **Given** a lock without platform variants (`gem-plain`), **Then** the document is as today.

---

### User Story 3 - A pip name spelled differently from its lock entry is one component (Priority: P1)

An operator scans a Python project that declares `waybill.fixture.dotted` and `Waybill_Fixture_Mixed`, with a `uv.lock` that locks them under their normalised names. The document lists each package twice: once from the lock, and once as `@unresolved` with a reason saying there is no lockfile. With a `requirements.txt`, the dotted name's twin carries a real version, and the root points at it.

**Why this priority**: A duplicate with a fake version is false inventory, and its reason is false. pip and uv accept all these spellings, and projects copy names from their import or display form.

**Independent Test**: The probe's `pip-pyproject` and `pip-requirements` trees, against `pip-plain`.

**Acceptance Scenarios**:

1. **Given** a declaration whose PEP 503 name matches a lock entry, **When** scanned, **Then** it is that lock entry's component, with no twin, and every pypi package URL is the PEP 503 name (`pkg:pypi/waybill-fixture-dotted`) (A4).
2. **Given** a `requirements.txt` pin whose PEP 503 name matches a lock entry, **Then** the root's edge goes to the lock entry's component, and no second component exists.
3. **Given** a declaration no lock entry matches, **Then** it is a design-tier component as today, and its unresolved reason does not say there is no lockfile when there is one.
4. **Given** names spelled as the lock spells them (`pip-plain`), **Then** the document is as today.

---

### User Story 4 - A module inside an archive is named after the archive (Priority: P2)

An operator scans a directory of source tarballs and packaged gems. A `Gemfile` at an archive's root becomes `pkg:generic/2@0.0.0-unknown`, named after the scratch directory the archive was extracted to, and adding another archive renames it.

**Why this priority**: A name that changes when an unrelated file is added cannot be compared across scans. It is narrower than US1–US3: it needs a gemspec-less `Gemfile` inside an archive.

**Independent Test**: The probe's `archive-gem-bare`, `archive-two` and `archive-three` trees, against `archive-gem-meta`.

**Acceptance Scenarios**:

1. **Given** a `Gemfile` at an opened archive's root with no gemspec, **When** scanned, **Then** its module is named after the outermost archive's file name (A5), not the extraction directory.
2. **Given** `archive-two` and `archive-three`, **Then** `waybill-fixture-a`'s module has the same name in both.
3. **Given** a `.gem` whose `metadata.gz` names it (`archive-gem-meta`), **Then** the document is as today.

---

### Edge Cases

- **A templated reference with a literal part** (`quay.io/{{ .Values.repo }}:1.0`): recorded like any other templated reference; no partial name is guessed (A1).
- **A chart dependency missing another field** (`name`): that dependency is not read and is recorded; the rest of the chart is read (A2).
- **A gem platform variant whose base version is not in the lock** (only `1.17.2-x86_64-linux`): still one component at version `1.17.2`, carrying `x86_64-linux` only.
- **A gem platform that contains a hyphen** (`x86_64-linux-musl`, `universal-darwin-23`): the version is the text before the first `-`, the platform the rest, as Bundler splits it (measured, research R3); the platform is recorded as the lockfile writes it.
- **A pypi name normalising to the same PEP 503 name as two lock entries:** cannot happen in one lock (the lock is keyed by that name); across two locks, each project matches its own lock, as today.
- **Nested archives** (`.gem` → `data.tar.gz` → `Gemfile`): named after the outermost archive.
- **Two archives with the same file name in different directories:** their modules get the same package URL, and so become one component, as two same-named projects do today. Measured on main at analyze time: two `Gemfile` applications at `x/app` and `y/app` give one `pkg:generic/app@0.0.0-unknown` whose `source-files` names `x/app` only, so the second project's evidence is lost. That loss predates this spec; it is drafted as a follow-up (T032), not fixed here.

## Requirements *(mandatory)*

### Functional Requirements

**helm (US1)**
- **FR-001**: A chart dependency without `version` MUST be a versionless `pkg:helm/…` design-tier component (A2). It MUST NOT stop the chart, its other dependencies or its templates being read.
- **FR-002**: A malformed entry of a `Chart.yaml` MUST lose only itself, and MUST be recorded.
- **FR-003**: A template image reference that holds a template expression MUST NOT be a component named after its placeholders. It MUST be recorded in the document (C341) with its template's path, and the document's completeness claim for the chart's images MUST NOT be `complete` while one is unread (A1).

**gem (US2)**
- **FR-004**: A `Gemfile.lock` gem's version MUST be the version without its platform, and the variants of one name and version MUST be one component carrying the platforms the lockfile resolved for it, as written there (A3). The package URL MUST carry no platform qualifier, as spec 1970's `.gem` and installed readers do not.
- **FR-005**: A dependent's edge to such a gem MUST go to that component, and no `dead-lockfile-entry` MUST remain for a platform variant the lockfile resolved.

**pip (US3)**
- **FR-006**: A pypi package URL MUST use the PEP 503 name (lowercase; each run of `-`, `_` and `.` one `-`), as the package-URL type definition requires (A4). A pyproject or `requirements.txt` declaration MUST be matched to a lock entry by that name, and a matched declaration MUST NOT be a second component. A component's display name keeps the declared spelling.
- **FR-007**: An unresolved reason MUST NOT say a lockfile is absent when one is beside the declaring manifest.

**Archives (US4)**
- **FR-008**: A main module found at an opened archive's root, which its reader would name after its directory, MUST be named after the outermost archive's file name without its archive extensions (A5), and the name MUST NOT depend on which other archives the scan opens. For a source tarball or zip (not a `.gem`), when the reader has no version, the stem MUST be split at the last `-` that is followed by a digit into name and version: `waybill-fixture-a-1.0.0` → `waybill-fixture-a` 1.0.0; `waybill-fixture-0-0.1.0` → `waybill-fixture-0` 0.1.0; `x-1.0-rc1` → `x` 1.0-rc1; `waybill-fixture-app` → no version.

**Scope and predictions**
- **FR-009**: Every committed document, corpus golden, quality-corpus band and bench number that changes MUST be predicted before the change, from the base binary's output against the head's, and verified by a whole-document comparison in every format.
- **FR-010**: The two helm observations above (a dependency's `source-files` `[""]`; a literal image's chart-dependency reason) MUST be corrected: the dependency's source is its `Chart.yaml`, and a template image's reason names templates, not chart dependencies (A6).

### Key Entities

- **A templated image reference:** an image string in a chart template that holds one or more template expressions, and so names no image until rendered.
- **A gem platform variant:** one `Gemfile.lock` spec line for a gem resolved for a specific platform, written `name (version-platform)`; the variants of one name and version are one component.
- **A PEP 503 name:** a Python distribution name lowercased, with each run of `-`, `_` and `.` replaced by one `-`.
- **An archive's main module:** a project a reader finds at the root of an opened archive and would otherwise name after the directory it sits in.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `helm-nover` gives the chart, `waybill-fixture-withver@2.0.0`, a versionless `waybill-fixture-nover` and the literal image, and C104 is not `unknown`. `helm-placeholder` has no component whose name holds `__PLACEHOLDER_`, and records three templated references.
- **SC-002**: `gem-platform` gives one `pkg:gem/waybill-fixture-native@1.17.2` carrying `ruby`, `arm64-darwin` and `x86_64-linux`, `user` with an edge to it, no `dead-lockfile-entry`, and the same C104 as `gem-plain`.
- **SC-003**: `pip-pyproject` and `pip-requirements` give one component per package, matching `pip-plain`'s package URLs, and no pypi package URL holds `.`, `_` or an upper-case letter.
- **SC-004**: `archive-two` and `archive-three` give `waybill-fixture-a`'s module the same name, and no document has a numbered `pkg:generic/<n>@` module.
- **SC-005**: The controls are unchanged as whole documents: `gem-plain`, `pip-plain`, `archive-gem-meta`, `archive-requirements` and `archive-npm-noname`; and `helm-literal` and `helm-withver` apart from FR-010's reason strings and dependency source.
- **SC-006**: Every changed committed document, corpus golden, quality band and bench number was predicted, and a whole-document diff in every format shows nothing else.

## Assumptions

Defaults for the input's questions, each for clarify to confirm or change.

- **A1 (templated image references):** no component; the reference is recorded on the chart with its template's path, and the chart's image completeness is not `complete`. Alternatives for clarify: a component named from the reference's literal parts; or substituting `values.yaml` defaults where every placeholder is a plain `.Values` path. The default renders nothing, since rendering is `--helm-render`'s job.
- **A2 (a chart dependency without `version`):** a versionless `pkg:helm/…` design-tier component, as spec 1984 FR-012 made other readers' undeclared versions. Helm 4.3.2 loads such a chart and lists the dependency with an empty version (measured at plan time, `measurements/helm-accepts.md`).
- **A3 (gem platform variants; decided at plan time):** one component per gem name and version, carrying the lockfile's platforms for it. Spec 1970 left platform out of gem identities so that a platform `.gem` merges with its installed copy; a qualifier on the lockfile alone would split one package. #1211's done-when ("a purl qualifier") is amended accordingly.
  - **Native-field audit (Principle V):** the package-URL `gem` type defines a `platform` qualifier (default `ruby`), and it names *one* platform per identity. This component stands for every platform the lockfile resolved for one name and version, unqualified per spec 1970, so the qualifier cannot carry the set. CycloneDX 1.6/1.7 and SPDX 2.3/3 have no package field for a platform list. The set is therefore a `waybill:gem-platforms` property, under Principle V's allowance for information the standard does not express.
- **A4 (pip names; decided at plan time):** the package URL is the PEP 503 name, as the current type definition requires (`purl-spec` `types/pypi-definition.json`); declarations match lock entries by it. This supersedes spec 002's SC-004 for pypi names, which followed the reference implementation (it keeps dots; measured, research R4).
- **A5 (an archive's main module):** named after the outermost archive's file name without its extensions; a trailing `-<version>` of a source tarball's name is the module's version. Alternatives for clarify: no module for a bare `Gemfile` inside a packaged `.gem`; or no module inside an archive at all.
- **A6 (the two helm observations):** in scope, since they are the same reader and the same documents FR-009 compares. Alternative for clarify: file them separately.
- **A7 (issues):** closes #2109, #2107, #1211, #1781 and #1829.

## Out of Scope

- **`--helm-render`.**
- **The npm readers** (spec 1992).
- **#2108** (a `Chart.yaml` below the scan root) and **#2110** (pip `-e ../outside`).
- **Advisory matching itself:** waybill emits identities; scanners match them.

## Constraints

- **Zero new Cargo dependencies.**
- **Fixtures:** synthetic `waybill-fixture-*` names in new fixtures.
- **What changes:** documents change only as predicted, verified by a whole-document masked diff, with controls, in every format.
- **Corpus goldens** change only through `public-corpus.yml` `regen_goldens` (dispatched with `-f branch`), followed by a final read-only run with the PR.
- **Dispatch `quality-corpus.yml` and `bench.yml`** on the branch before opening the PR.
- **Iteration:**
  - **per step:** a build-time subset plus clippy;
  - **per user story:** one full test-suite run;
  - **before the PR:** the local corpus diff and every quality-corpus target, base against head;
  - **at the end:** the gate, once.
- **Mutations** after the PR opens, on the decision points only:
  - the templated-reference rule;
  - the optional chart-dependency version;
  - the gem platform split, and the edge to each variant;
  - the PEP 503 match key;
  - the archive main module's name.
