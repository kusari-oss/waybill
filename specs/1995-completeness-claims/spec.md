# Feature Specification: A completeness claim covers every component (#2146, #1207, #1584, #2126)

**Feature Branch**: `1995-completeness-claims`
**Created**: 2026-12-23
**Status**: Draft
**Input**: Batch 1 of the `agent-queue` (goal mode): "Completeness claims II". #1642 was taken out at re-verification: it is #1214 (the orphan-reason classifier covers Go and npm only), which needs new vocabulary per ecosystem and is held for the maintainer.

## Measured on main `7168698` (2026-12-23)

`measurements/probe.sh` over 11 synthetic trees (`measurements/specify-time.md`), the committed documents, the corpus goldens and today's quality scan.

| Issue | Case | Today |
|---|---|---|
| #2146 | `gem-c115` (the fixtures cache's `gem/simple-bundle`) | two gems name `diff-lcs`, which the lock does not hold (C115); **C104 `complete`** |
| #2146 | `uv-c115` (a `uv.lock` entry depending on a name the lock lacks) | C115 on `pkg:pypi/waybill-fixture-a`; **C104 `complete`** |
| #2146 | committed and corpus documents | `golden/cyclonedx/gem.cdx.json`; corpus goldens `pants-example-python` (1 pypi C115), `pants-example-django` (5), `pants-clojure-polyglot` (2): all **`complete`**. C115 in golang, opkg, rpm and deb documents is under `partial` already |
| #2146 | what the C115 names are (plan time) | **gem:** `diff-lcs`, which `rspec-expectations` and `rspec-mocks` require unconditionally and the lock lacks: a real miss. **pypi (the three pants goldens):** `colorama`, `tomli`, `exceptiongroup`, `importlib-metadata`, each declared under an environment marker the resolution excludes (`colorama; platform_system == "Windows"`, `tomli; python_version < "3.11"`, in the target's `lockfiles/python-default.lock`): not misses. **deb (`image-postgres16`):** `debconf-2.0`, `perlapi-5.40.0`, virtual packages others provide; **opkg:** `libc`, `librt`. C115 is not yet a reliable signal outside npm and gem |
| #1207 | `cargo-scripts` (a cargo project with `ci/utils.sh` and `scripts/copy-examples`) | 2 file-tier components with no edge; **C104 `complete`**. Control `cargo-plain`: no file-tier component, `complete` |
| #1207 | quality and corpus | `rust-ripgrep` 7 and `rust-zizmor` 1 file-tier components with no edge, **`complete`**. Image scans give file-tier components edges (`image-postgres16`: 117, none without an edge) |
| #1207 | committed documents | of 448 CycloneDX documents, 2 read `complete` with file-tier components that have no edge (`public_corpus/rust-ripgrep`, 7; `sbom_edit/full.cdx.json`, 2); 15 have them under `partial` |
| #1584 | `vcpkg-root` (`pyproject.toml` + `vcpkg.json`) | root `pkg:pypi/waybill-fixture-app@1.0.0` depends on its pypi dependency only; `pkg:vcpkg/waybill-fixture-port` is unreachable, **`orphan-reason=foreign-build-system`**. Control `vcpkg-alone`: the root depends on the port, `complete` |
| #1584 | `conan-root` (`pyproject.toml` + `conanfile.txt`) | the same: the root does not depend on `pkg:conan/waybill-fixture-conan@1.2.3`, which is unreachable **with no orphan reason**. Control `conan-alone`: attached |
| #1584 | `fetch-root` (`pyproject.toml` + `CMakeLists.txt` with `FetchContent`) | already attached: the root depends on the CMake project and its fetch. No change |
| #2126 | the corpus check `compositions_honesty` | maps a `declarations-unread` reader to its ecosystem for `gradle` only; the document's producer maps `pip` → `pypi` too. Read from the code |

"No edge" counts real edges: named in another component's `dependsOn`, or a non-empty `dependsOn` of its own.

## Clarifications

### Session 2026-12-23 (goal mode)

Decided by default (agent), for review in the PR:
- **D1 (#2146):** a C115 name lowers C104 for **gem** as for npm, with C105 `declared-dependencies-unresolved: <n> gem`. Not for pypi, deb or opkg, whose C115 names are marker-excluded or virtual packages (plan-time measurement): widening there would add a false `partial` to a false C115. That C115 is filed as a follow-up; the issue's own proposal was one ecosystem at a time (FR-001).
- **D2 (#1207):** a file-tier component with no edge stops C104 being `complete`: C104 `partial`, C105 `file-components-unattached: <n>`. The orphan count still leaves file-tier components out; the new code says how many it left out (FR-003).
- **D3 (#1584):** a `vcpkg.json` or a Conan manifest in a project's directory declares that project's dependencies, as spec 1537's rule does for pip requirements files. CMake `FetchContent` needs nothing (FR-005).
- **D4 (#2126):** the corpus check reads the producer's reader-to-ecosystem table (FR-007).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - An unresolved declared name is not hidden by `complete` (Priority: P1)

A consumer reads C104 `complete` and trusts that every declared dependency is in the graph. When a gem or a pypi package names a dependency the scan could not find, the document must not say `complete`.

**Why this priority**: the claim is false today in committed goldens and in three corpus targets.

**Independent Test**: scan `gem-c115`: C104 is `partial`, and C105 names the count.

**Acceptance Scenarios**:

1. **Given** `gem-c115`, **When** scanned, **Then** C104 is `partial` and C105 contains `declared-dependencies-unresolved: 2 gem`.
2. **Given** `uv-c115`, **When** scanned, **Then** its document is unchanged: pypi C115 is not counted until it says only what is missing (D1).
3. **Given** an npm case spec 1992 pinned, **When** scanned, **Then** its document is unchanged.

---

### User Story 2 - Components the graph does not account for are counted (Priority: P1)

A consumer reads `complete` and expects every component to be accounted for in the graph. Scripts the scan inventories as file-tier components but relates to nothing must be counted.

**Why this priority**: two quality targets and a corpus golden read `complete` over such components.

**Independent Test**: scan `cargo-scripts`: C104 `partial`, C105 `file-components-unattached: 2`; `cargo-plain` unchanged.

**Acceptance Scenarios**:

1. **Given** `cargo-scripts`, **When** scanned, **Then** C104 is `partial` and C105 contains `file-components-unattached: 2`, in all three formats.
2. **Given** `cargo-plain`, **When** scanned, **Then** the document is unchanged.
3. **Given** an image whose file-tier components have edges, **When** scanned, **Then** no `file-components-unattached` code is written.

---

### User Story 3 - A native manifest belongs to the project beside it (Priority: P2)

A Python project with a `vcpkg.json` or a Conan manifest in its directory depends on the native packages they declare. Today the packages are orphaned, one with a reason that is wrong (`foreign-build-system`) and one with none.

**Why this priority**: the dependencies are lost from the graph; the fix extends an existing rule.

**Independent Test**: scan `vcpkg-root` and `conan-root`: the root depends on the port or package directly, and it is reachable.

**Acceptance Scenarios**:

1. **Given** `vcpkg-root`, **When** scanned, **Then** the root depends on `pkg:vcpkg/waybill-fixture-port` and the port has no orphan reason.
2. **Given** `conan-root`, **When** scanned, **Then** the root depends on `pkg:conan/waybill-fixture-conan@1.2.3`.
3. **Given** `vcpkg-alone`, `conan-alone`, `fetch-root` and `fetch-alone`, **When** scanned, **Then** their documents are unchanged.

---

### User Story 4 - The corpus check reads ecosystems as the producer writes them (Priority: P3)

The corpus invariant that compares compositions with C105 must map a pip `declarations-unread` gap to `pypi`, as the document's producer does, so the check checks the right ecosystem.

**Why this priority**: a test-harness defect; no document changes.

**Independent Test**: a unit test of the check with a `declarations-unread: 1 pip` reason and pypi components.

**Acceptance Scenarios**:

1. **Given** a document whose C105 names `declarations-unread: N pip`, **When** the check runs, **Then** it compares the `pypi` compositions.
2. **Given** the same for `gradle`, **When** the check runs, **Then** it compares `maven`, as today.

---

### Edge Cases

- **C115 on a component that is already `partial` or `unknown`:** the code is added; `unknown` stays `unknown`.
- **A file-tier component with an edge** (an image, or a file a package claims): not counted.
- **A document with no file-tier component:** no code.
- **A native manifest with no project in its directory:** unchanged; it attaches to the root as today (`vcpkg-alone`).
- **A native manifest in a subdirectory project:** it belongs to that project, as a pip requirements file does.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A C115 `waybill:unresolved-declared-dep` name on a gem component MUST lower a `complete` C104 to `partial`, and C105 MUST count it as `declared-dependencies-unresolved: <n> gem`, beside npm (D1). Other ecosystems' C115 MUST NOT change C104 in this spec.
- **FR-002**: An ecosystem whose C115 names are counted MUST lose its `complete` claims in CycloneDX `compositions`, as npm's do since spec 1992.
- **FR-003**: A file-tier component with no edge MUST lower a `complete` C104 to `partial`, and C105 MUST say `file-components-unattached: <n>` (D2). A file-tier component with an edge MUST NOT be counted.
- **FR-004**: The classifier's comment on file-tier components MUST state what the code does.
- **FR-005**: A `vcpkg.json`, `conanfile.txt` or `conanfile.py` in a project's directory MUST make its packages direct dependencies of that project in all three formats (D3).
- **FR-006**: A vcpkg or Conan manifest with no project in its directory MUST attach as today.
- **FR-007**: The corpus check `compositions_honesty` MUST map a reader to its ecosystem with the producer's table (D4).
- **FR-008**: No other document MAY change, except as predicted before the change, in the suite, the corpus, the quality targets and the bench.

No new `waybill:*` field. FR-001 and FR-003 add values to existing rows (C105). The lowered claims are carried by the native constructs: CycloneDX `compositions` and the SPDX 3 completeness fields (Principle V).

### Key Entities

- **C104 / C105**: the document's completeness value and its reason codes. Two codes change: `declared-dependencies-unresolved` covers every ecosystem; `file-components-unattached` is new.
- **Declaring-project rule** (spec 1537): attaches a declaration file to the project in its directory. Gains vcpkg and Conan.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `gem-c115` and `cargo-scripts` read C104 `partial` with their codes in all three formats; on main they read `complete`. `uv-c115` is unchanged.
- **SC-002**: In `vcpkg-root` and `conan-root` the native package is a direct dependency of the root; 0 orphans of the two.
- **SC-003**: The controls (`uv-c115`, `cargo-plain`, `vcpkg-alone`, `conan-alone`, `fetch-root`, `fetch-alone`) are identical, whole document, in every format.
- **SC-004**: Committed documents change only as predicted: predicted are the gem golden, `sbom_edit/full.cdx.json` and their tests. Corpus goldens change only as predicted: `rust-ripgrep` (D2); the pants goldens do not change (D1 is gem only). Quality targets change only as predicted: `rust-ripgrep` and `rust-zizmor` (D2), plus any found at plan.
- **SC-005**: Each decision point fails a test when mutated.

## Assumptions

- **A1**: the count in `file-components-unattached` is of file-tier components with no in- or out-edge in the emitted graph, the same population the probe counts.
- **A2**: the corpus goldens change only through `public-corpus.yml`'s `regen_goldens` on this branch.
- **A3**: #1642 and #1214 (orphan reasons beyond Go and npm) are out of scope.
- **A4**: a C115 that names marker-excluded pypi dependencies and virtual deb/opkg packages is a separate defect, filed as a follow-up; it is what keeps D1 to gem.
