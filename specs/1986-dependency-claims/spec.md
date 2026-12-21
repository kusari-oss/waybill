# Feature Specification: A document claims only the dependency information the scan read, and says where what it holds came from (#2115, #2116, #2117)

**Feature Branch**: `1986-dependency-claims`
**Created**: 2026-12-21
**Status**: Draft
**Input**: User description: a component whose own dependencies the scan never read is claimed to have complete dependencies (#2115); a manifest with no lockfile emits nothing and the document says `complete` (found); an absent imported BOM leaves no record of why a dependency is versionless (#2116); a hash read from the host's repository is not recorded as the host's (#2117).

## Measured starting point (main `21bf784`, 2026-12-21, `--offline`, an empty `HOME`)

Each case was run on current `main` before this spec was written, on synthetic `waybill-fixture-*` trees, one exact dependency per tree (`measurements/claims-probe.sh`; output in `measurements/specify-time.md`). Re-derive at plan time.

| Ecosystem | Declaration | The dependency | Its dependencies record | C104 |
|---|---|---|---|---|
| maven | `pom.xml` | source tier, no edges | `complete` | `complete` |
| pypi | `requirements.txt` `==` (not compiled) | source tier, no edges | `complete` | `complete` |
| pypi | `pyproject.toml` `==` | source tier, no edges | `complete` | `complete` |
| nuget | `PackageReference` | source tier, no edges | `complete` | `complete` |
| bazel | `bazel_dep` | source tier, no edges | `complete` | `complete` |
| gradle, sbt, npm, composer, pub, hex, conan, cocoapods, cabal, helm, go (no `go.sum`) | manifest only | design tier | `unknown` | `partial`, `transitive-edges-unresolvable` |
| cargo, gem (no lockfile) | manifest only | not emitted; the project is (cargo: the document's subject; gem: `pkg:generic/<dir>`), with no edges | the project's and the root's: `complete` | `complete` |
| swift (no `Package.resolved`) | manifest only | nothing emitted | — | `complete` |
| controls: `package-lock.json`, `Cargo.lock`, `Gemfile.lock` | lockfile | source tier, no edges | `complete`: the lock records that it has none | `complete` |

- **The cargo and gem rows, corrected at plan time:** the specify-time probe matched only the dependency's package URL. Its documents show the project emitted with no edges, and both the project and the root claimed `complete` (`measurements/clarify-time.md` has the probe; the plan's research R5 has the reader code).
- **Flat lockfiles** (measured at clarify time; `measurements/lockfile-probe.sh`, output in `measurements/clarify-time.md`): six lockfile formats list packages without each package's own dependencies, and their components are source tier, with no edges, in a `complete` record, with C104 `complete`: `Pipfile.lock` (pypi), `pubspec.lock` (pub), `gradle.lockfile` (maven), `conan.lock` (conan), `cabal.project.freeze` (hackage) and `Package.resolved` (swift). `go.sum` is already `unknown` (`go-transitive-coverage-degraded`), and `Chart.lock` gives a design-tier component. Lockfiles that record each package's dependencies (`uv.lock`, `poetry.lock`, `yarn.lock`, `composer.lock`, `Podfile.lock`, `mix.lock`) are `complete`, truly. No public-corpus golden cites the six; 8 other committed JSON files do (5 `gradle.lockfile`, 3 `pubspec.lock`).
- **Cause (#2115):** milestone 866's rule claims an ecosystem's dependencies `complete` when every member is reached and no completeness reason degrades it, all or nothing per ecosystem. The reason that marks unresolvable transitive edges fires only for design- or analyzed-tier components; the five rows above are source tier. SPDX 3 follows the same claims: an unknown leaf gets a "cannot determine" (`NoAssertionElement`) dependency, and a `complete` one gets nothing.
- **Online:** with deps.dev reachable, `guava@31.0.1-jre` in a `pom.xml` gains its six dependencies from deps.dev's graph, so its `complete` is then true. `requests==2.31.0` in a `requirements.txt` gains none and stays `complete`; it has four dependencies.
- **The public corpus** (committed goldens; `measurements/corpus-reach.sh`):
  - **maven-guice:** 30 Maven leaves claimed complete come from `pom.xml` declarations whose POM was never read. Its other 3 (`bom`, `jmx`, `jndi`) are in-tree modules whose POMs were read.
  - **go-opentelemetry:** 1, `codespell==2.4.3` in a one-line `requirements.txt`.
  - **True claims:** the Pants targets (lockfiles); python-flask (`uv.lock`, and `examples/celery/requirements.txt`, compiled: 21 pins, 11 with `# via` edges); rust-ripgrep (`Cargo.lock`); image-postgres16 (dpkg); the nix flake inputs.
- **Committed fixtures:** 44 of the 406 CycloneDX documents outside the corpus have a Maven, pypi, NuGet or Bazel leaf in a `complete` record. Which were read (lockfiles, installed `dist-info`) is measured by the base-against-head census at implementation (tasks T015, T021, T027), not counted by hand.
- **#2116:** the committed fixture `maven_resolution_rules/online-bom` gives `waybill-fixture-starter-a`, versionless and design tier, with C151 `no <version> in pom.xml; no dependency-reduced-pom.xml or effective-pom fallback`. The absent-parent fixture `parent-in-host` gives `… managed versions beyond org.waybill.fixture:waybill-fixture-corp-parent:3.0.0 are unknown (the parent POM is not in the scan root; deps.dev was not asked)`.
- **#2117:** a declared dependency whose POM, JAR and `.jar.sha1` exist only in the host's repository:
  - **without the flag:** no hashes;
  - **with `--maven-host-repository`:** SHA-1 (the host's sidecar) and SHA-256, equal to the host JAR's own. `waybill:source-files` is still `["pom.xml"]`, there is no C345, and the evidence cites only `pom.xml`. SPDX 2.3 carries the same two checksums.

## Clarifications

### Session 2026-12-21 (specify)

The input's questions have informed defaults, recorded under Assumptions (A1 to A5), for `/speckit-clarify` to confirm or change. A1 (granularity) and A2 (what counts as read) decide User Story 1's shape and how many documents change, so clarify should take them first.

- Q: What does one component whose dependency list was not read mark `unknown`? → A: That component only. The other components of its ecosystem keep the claim they have today, and every existing reason that degrades a whole ecosystem keeps doing so (A1).
- Q: Which C105 reason names an ecosystem with a component whose dependency list was not read? → A: `transitive-edges-unresolvable`, extended to that cause, with its detail template unchanged, so reachability tools following milestone 177's documented contract skip the ecosystem (A3).
- Q: Are components from lockfiles that list packages without their own dependencies (`Pipfile.lock`, `pubspec.lock`, `gradle.lockfile`, `conan.lock`, `cabal.project.freeze`, `Package.resolved`) in scope? → A: Yes. "Read" means the source recorded that component's own dependency list, so these components are `unknown` (A2; measured in `measurements/clarify-time.md`).
- Q: How is a lockless `Cargo.toml` or `Gemfile`, or a `Package.swift` without `Package.resolved`, recorded? → A: One C341 record per declared dependency, with a new reason per reader, counted by C105's `declarations-unread` (A4).
- Q: What does a scan do with hashes from the host's Maven repository under `--maven-host-repository` (#2117)? → A: Keep them and record their source in C345, with `decided: ["hashes"]` and the JAR's repository-relative path (A5).
- Q (plan time, after the Maven survey showed one C345 object has one `from` and cannot name both a host parent POM and the host JAR): how is a component with more than one outside source recorded? → A: C345 becomes a sorted array of `{source, from, decided}` records, one per source file. C345 is in no release or nightly yet (no tag contains `21bf784`), so no consumer has its object form (A5).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A dependency's dependencies are claimed complete only when they were read (Priority: P1)

A consumer of the document, or a tool that walks its graph, relies on a `complete` dependencies claim to mean that nothing is missing below a component. Today a declared Maven, pip, NuGet or Bazel dependency whose own dependency list the scan never read is claimed complete. guava, with six dependencies, is presented as having none, and a vulnerability in those dependencies cannot be reached from the document.

**Why this priority**: it is a false statement in every format, in a public-corpus golden, and in every Maven tree without in-tree POMs.

**Independent Test**: the probe's maven, pip, NuGet and Bazel trees, `lockfile-probe.sh`'s flat-lockfile trees, the lockfile controls of both probes, and maven-guice's and go-opentelemetry's corpus documents.

**Acceptance Scenarios**:

1. **Given** a `pom.xml` declaring `waybill-fixture-dep:1.0.0` whose POM is not in the tree, **When** it is scanned offline, **Then** the dependency's dependencies are `unknown` in CycloneDX `compositions[]`, SPDX 3 gives it a "cannot determine" dependency, and C104 is `partial` with C105 `transitive-edges-unresolvable: maven`.
2. **Given** the same for a `requirements.txt` pin without `# via`, a `pyproject.toml` pin, a `PackageReference` and a `bazel_dep`, **When** each is scanned, **Then** each dependency's dependencies are `unknown` in the same way.
3. **Given** a dependency listed in a `Pipfile.lock`, `pubspec.lock`, `gradle.lockfile`, `conan.lock`, `cabal.project.freeze`, `stack.yaml.lock` or `Package.resolved`, **When** each is scanned, **Then** its dependencies are `unknown` in the same way, and C105 names its ecosystem.
4. **Given** the lockfile controls (`package-lock.json`, `Cargo.lock`, `Gemfile.lock`, `uv.lock`, `poetry.lock`, `yarn.lock`, `composer.lock`, `Podfile.lock`, `mix.lock`), a compiled `requirements.txt`, and an in-tree Maven module, **When** each is scanned, **Then** the claims are unchanged: `complete`.
5. **Given** guava declared in a `pom.xml`, **When** it is scanned online and deps.dev supplies its graph, **Then** guava's dependencies are `complete`; **When** offline, **Then** `unknown`.

---

### User Story 2 - A manifest whose dependencies were not emitted is not claimed complete (Priority: P2)

A `Cargo.toml` or `Gemfile` without a lockfile, or a `Package.swift` without `Package.resolved`, contributes no component, and the document says `complete`. The reader cannot tell that the project's dependencies are missing.

**Why this priority**: the same false claim, for a whole manifest, found while measuring #2115.

**Independent Test**: the probe's cargo, gem and swift trees, and the same trees with their lockfiles.

**Acceptance Scenarios**:

1. **Given** a `Cargo.toml` with one dependency and no `Cargo.lock`, **When** it is scanned, **Then** the document is `partial`, C341 records the dependency as written with `file` `Cargo.toml` and reason `cargo-lock-absent`, C105 says `declarations-unread: 1 cargo`, and the project, which is the document's root, is no longer claimed to have complete dependencies.
2. **Given** the same for a `Gemfile` without `Gemfile.lock` (or a `*.gemspec` whose runtime dependencies no `Gemfile.lock` resolves) and a `Package.swift` without `Package.resolved`, **Then** the same, with reasons `gem-lock-absent` and `swift-resolved-absent`. Swift emits no project, so only C341 and C105 change, and C104 is `unknown`: spec 1981's `declarations-unread` gives `unknown` when the document has no components.
3. **Given** each with its lockfile, **Then** no unread declaration is recorded. cargo's and gem's claims are unchanged; swift's components are `unknown`, since `Package.resolved` lists pins without their dependencies (User Story 1).

---

### User Story 3 - An absent imported BOM is named (Priority: P3)

A versionless dependency whose version an absent imported BOM would manage says, as an absent parent's does, which BOM and why it stayed unresolved (#2116).

**Why this priority**: a record, not a claim; offline only, since online the BOM is already resolved.

**Independent Test**: `maven_resolution_rules/online-bom`, offline; and online with deps.dev answering 404 or failing.

**Acceptance Scenarios**:

1. **Given** `online-bom` scanned offline, **Then** `waybill-fixture-starter-a`'s C151 names `org.waybill.fixture:waybill-fixture-bom:2.0.0` as an imported BOM and says deps.dev was not asked.
2. **Given** the same online with deps.dev not knowing the BOM, or failing, **Then** C151 says so.

---

### User Story 4 - A hash from the host's repository is recorded as the host's (Priority: P3)

With `--maven-host-repository`, a component whose hashes come from the host's repository records that, as a management decision from a host POM already is (#2117).

**Why this priority**: only under an opt-in flag.

**Independent Test**: the #2117 tree with and without the flag.

**Acceptance Scenarios**:

1. **Given** a dependency whose JAR and sidecar are only in the host's repository, **When** it is scanned with the flag, **Then** the component keeps its SHA-1 and SHA-256 and carries C345 `[{"source":"host-repository","from":"<the JAR's repository-relative path>","decided":["hashes"]}]`, in all three formats, with no absolute host path (A5).
2. **Given** the same without the flag, **Then** no hashes and no record, as today.
3. **Given** the JAR in a repository inside the tree, **Then** its hashes carry no such record.

---

### Edge Cases

- **A dependency both declared and locked:** for example a `pyproject.toml` pin also in `uv.lock`, merged into one component. Its dependencies were read, so it stays `complete`. In general, a component merged from several sources counts as read if any of them recorded its dependency list; a `Pipfile` pin also in `Pipfile.lock` is therefore `unknown`.
- **A dependency whose POM is in a repository inside the tree:** its dependencies were read, so it stays `complete`.
- **A JAR's embedded POM:** read, so it stays `complete` when every dependency the walk follows from it has an edge. When the reader drops one, because that dependency has no JAR on disk, the JAR is `unknown` (A2).
- **A compiled requirements file:** a pin with no `# via` children is a leaf of a closure, so it stays `complete`. A file without any `# via` line is not compiled.
- **An installed `dist-info`:** its `Requires-Dist` was read, so it stays `complete`.
- **An ecosystem with both read and unread components:** under A1, the unread component is `unknown` and the read ones keep their claims; C104 is `partial`. If an existing reason also degrades the ecosystem, all of its components are `unknown`, as today.
- **Online, deps.dev knows a Maven dependency but not its graph (404):** it stays `unknown`.
- **Under `--maven-host-repository`, a dependency whose POM is only in the host's repository:** `unknown`. The walk reads that POM, but its edges are not emitted (research R2).
- **cargo with a `Cargo.lock` in a parent directory outside the scan root:** the scan does not read it, so it is recorded as unread.

## Requirements *(mandatory)*

### Functional Requirements

**Dependency claims (User Story 1)**
- **FR-001**: A component's dependencies MUST be claimed complete only when the scan read its own dependency list (A2). Otherwise its claim is `unknown`, in CycloneDX `compositions[]` and in SPDX 3. Only that component's claim changes; the other components of its ecosystem keep theirs (A1).
- **FR-002**: A document with any component whose own dependency list was not read MUST NOT have C104 `complete`. Its C105 MUST name that component's ecosystem under `transitive-edges-unresolvable`, with that code's detail template unchanged (A3). A project whose declared dependencies were not emitted (User Story 2) is explained by `declarations-unread` instead (FR-004).
- **FR-003**: The claims of components whose dependency lists were read (lockfiles that record each package's dependencies, compiled requirements files, in-tree modules, POMs read, installed package metadata, deps.dev's graph online) MUST NOT change. A lockfile that lists packages without their own dependencies is not a read source (A2).

**Unread manifests (User Story 2)**
- **FR-004**: A `Cargo.toml` or `Gemfile` without its lockfile, or a `Package.swift` without `Package.resolved`, that declares dependencies the scan did not emit MUST have each such declaration recorded in C341, naming its file and the reason `cargo-lock-absent`, `gem-lock-absent` or `swift-resolved-absent`, and counted by C105's `declarations-unread`. The document MUST NOT be `complete`, and the project that declared them, the document's root included, MUST NOT be claimed to have complete dependencies (A1, A4). A `*.gemspec`'s runtime dependencies that no `Gemfile.lock` resolves are recorded the same way, with `file` the gemspec.

**The absent BOM (User Story 3)**
- **FR-005**: A versionless dependency whose management an absent imported BOM would decide MUST have a C151 naming the BOM's coordinate as an imported BOM, and why it stayed unresolved: not in the scan root (nor the host's repository, when read), and deps.dev not asked, not knowing it, or failing. This follows spec 1985's FR-013 form.

**The host's hashes (User Story 4)**
- **FR-006**: A component whose hashes came from the host's repository MUST carry, in its C345 array, a record with `source` `host-repository`, `from` the JAR's path relative to the repository root, and `decided` `["hashes"]`, in all three formats, with no absolute host path. The hashes are kept, and its sidecar and JAR come from one repository. C345 is an array of records, one per source file (A5).

**Predictions**
- **FR-007**: Every committed document, corpus golden, invariant declaration, quality-corpus band and bench number that changes MUST be predicted before the change, from the base binary's output against the head's. It MUST be verified by a whole-document comparison in every format.

### Key Entities

- **A dependency claim:** per component, whether its own dependency list was read: `complete` or `unknown`.
- **A read source:** what supplied a component's dependency list: a lockfile that records each package's dependencies, a compiled requirements file, an in-tree module, a POM read (in the tree, a JAR's embedded POM, the host's repository with the flag), installed package metadata, or deps.dev's graph.
- **An unread declaration:** a manifest's declaration the scan saw and did not turn into a component. C341 (`waybill:unnamed-declarations`, spec 1978) records it with its file and a reason (new here: `cargo-lock-absent`, `gem-lock-absent`, `swift-resolved-absent`), and C105's `declarations-unread` (spec 1981) counts it, as spec 1984 did for pip.
- **The host hash record:** a C345 array element with `source` `host-repository`, `from` the JAR's repository-relative path, and `decided` `["hashes"]`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In the probe's maven, pip-requirements, pip-pyproject, NuGet and Bazel trees, and in the six flat-lockfile trees of `lockfile-probe.sh`, the dependency's claim goes from `complete` to `unknown`, and C104 from `complete` to `partial`. In the lockfile controls of both probes, nothing changes.
- **SC-002**: In maven-guice's corpus document, the 30 `pom.xml` leaves are `unknown`, and `bom`, `jmx` and `jndi` stay `complete`. In go-opentelemetry's, `codespell` is `unknown`. In python-flask, the Pants targets, rust-ripgrep, image-postgres16 and the nix targets, the claims are unchanged.
- **SC-003**: Online, guava declared in a `pom.xml` is `complete` with its six dependencies; offline, `unknown`.
- **SC-004**: The probe's cargo and gem trees are `partial` and its swift tree `unknown` (no components), each with one C341 record for its declared dependency (reasons `cargo-lock-absent`, `gem-lock-absent`, `swift-resolved-absent`) counted by C105's `declarations-unread`; in the cargo and gem trees, neither the project nor the root is in a `complete` dependencies record. With their lockfiles, nothing is recorded as unread; cargo and gem are unchanged, and swift's component is `unknown` (SC-001).
- **SC-005**: `online-bom` offline gives a C151 naming the BOM and `deps.dev was not asked`.
- **SC-006**: The #2117 tree with the flag keeps both hashes and carries a C345 record with `decided` `["hashes"]` and the JAR's repository-relative path, in all three formats, with no absolute host path; without the flag, the document is unchanged. Spec 1985's host-decided version and scope records keep their content, now as array elements.
- **SC-007**: Every changed committed document, corpus golden, invariant declaration, quality band and bench number was predicted, and a whole-document diff in every format shows nothing else.

## Assumptions

Clarify confirmed A1, A3, A4, A5 and A2's rule for flat lockfiles. The plan checked A2's read sources against the readers' code (research R2) and corrected them below, by the confirmed rule: a source is read when it records the component's own dependencies and the reader emits them as edges.

- **A1 (granularity; confirmed in clarify):** per component, for this case only. A component whose own dependency list was not read is `unknown`: in CycloneDX it joins the shared `{unknown, dependencies}` record, and in SPDX 3 it gets the "cannot determine" dependency. The other components of its ecosystem keep the claim they have today. Every existing reason that degrades an ecosystem (design or analyzed tier, an unread manifest, unread declarations, a lost or deselected cataloger, project-discovery scope) still makes the whole ecosystem's claims `unknown`, as milestone 866 decides, so no claim moves from `unknown` to `complete`. maven-guice's golden has 46 Maven components in its `complete` dependencies record: 13 with edges and 33 leaves. The 30 leaves from `pom.xml` declarations go `unknown`; the 13 and `bom`, `jmx` and `jndi` stay `complete`.
- **A2 (what counts as read):**
  - **Maven:** the dependency's POM read and its edges emitted: an in-tree module, a repository inside the tree, a JAR's embedded POM when every dependency the walk follows has an edge; or deps.dev's graph online. Not read: a POM from the host's repository (the walk reads it but its edges never reach the document), a JAR identified only by `pom.properties` or a distribution sidecar, and a walked dependency whose POM was not found;
  - **pip:** a lockfile that records each package's dependencies (`uv.lock`, `poetry.lock`, Pants), a compiled requirements file (one with `# via` lines), or an installed `dist-info`'s `Requires-Dist`. Not `Pipfile.lock`;
  - **NuGet:** `packages.lock.json`, which the reader reads and turns into edges (the probe's component cited only `App.csproj` because `waybill:source-files` names the first of its sorted sources). Not read: a `PackageReference` the lock does not list, a `.deps.json` package (the reader ignores its `targets`) and a DLL. `project.assets.json` is not read by any reader;
  - **Bazel:** nothing. The reader reads neither `MODULE.bazel.lock` nor `maven_install.json` and emits no edges, so every `bazel_dep` and `WORKSPACE` archive is unread;
  - **Gradle:** `--gradle-resolve`'s dependency tree, or a POM in the Gradle cache. Not read: `gradle.lockfile`, and a cache-tier coordinate whose POM is not cached;
  - **a lockfile that lists packages without their own dependencies is not read (confirmed in clarify):** `Pipfile.lock`, `pubspec.lock`, `gradle.lockfile`, `conan.lock`, `cabal.project.freeze` and `Package.resolved`, so their components are `unknown`. `stack.yaml.lock` is one too: the plan's reader survey found it (`haskell.rs`, empty `depends`), though the clarify-time probe did not cover it. `go.sum` already is;
  - **every other ecosystem:** unchanged. Its manifest-only components are already design tier, and the lockfiles the probes cover record each package's dependencies. Installed-package databases outside pip (dpkg, rpm, apk, `node_modules`, installed gems) were not surveyed and are out of scope.
- **A3 (the C105 reason; confirmed in clarify):** `transitive-edges-unresolvable` also names an ecosystem with a source-tier component whose dependency list was not read. Its detail template (`transitive-edges-unresolvable: <sorted ecosystems>`) and meaning are unchanged: the ecosystem's transitive edges cannot be walked from what was read. `docs/reference/reading-a-mikebom-sbom.md` tells reachability tools to skip or flag an ecosystem this reason names, so they then skip `maven` in maven-guice with no change of their own. Its effect on CycloneDX `compositions[]` depends on the cause: a design- or analyzed-tier component degrades the whole ecosystem, as today; an unread dependency list makes only that component `unknown` (A1). C105's row in `docs/reference/sbom-format-mapping.md` and the reachability-consumer section say so. The corpus composition check counts this reason against `assemblies` only for its design-tier cause, so the new cause does not trip it.
- **A4 (cargo, gem, swift; confirmed in clarify):** in scope. Each dependency that a lockless `Cargo.toml` or `Gemfile`, or a `Package.swift` without `Package.resolved`, declares is one C341 record: `declaration` is the dependency as written, `file` the manifest, and `reason` `cargo-lock-absent`, `gem-lock-absent` or `swift-resolved-absent`. C105's `declarations-unread` counts them under `cargo`, `gem` and `swift`, so the document is `partial`, as spec 1981 does for Gradle, Maven and conan and spec 1984 for pip. `manifest-unread` is not used: it means a manifest that could not be read at all (milestone 1273, hpack), and it names no file. Emitting components from the manifests is out of scope.
- **A5 (#2117; confirmed in clarify, shape settled at plan time):** recorded. The hashes are kept. C345 `waybill:management-source` becomes a sorted array of `{source, from, decided}` records, one per source file; the hashes' record is `{"source":"host-repository","from":"<the JAR's repository-relative path>","decided":["hashes"]}`. A host parent POM that decided the version is its own record, and a scope decided by a different source than the version is no longer dropped. The SHA-1 sidecar sits beside the JAR, so `from` names the JAR only, and the sidecar and the JAR must come from the same repository.

## Out of Scope

- **Making a claim true by reading more:** fetching POMs or package metadata, emitting components from a lockless `Cargo.toml`, `Gemfile` or `Package.swift`, or adding pypi edges from deps.dev.
- **#2077's no-reader cases:** `deno`, `environment.yml`, `configure.ac`, compose files, and `setup.py` (#2076).
- **Design-tier components,** whose claims are already `unknown`.
