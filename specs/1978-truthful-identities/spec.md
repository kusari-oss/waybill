# Feature Specification: A component's identity names a real package, or the document says it could not name one (#2049, #2036, #2045, #2037, #2038)

**Feature Branch**: `1978-truthful-identities`
**Created**: 2026-12-18
**Status**: Draft
**Input**: #2049, #2036, #2045, #2037, #2038. Five readers emit identities that look resolved and are not:
- **pip:** a requirements line becomes `pkg:pypi/unknown`, and several lines merge into it;
- **Gradle:** a version is a variable's name;
- **Dart:** an SDK package is `@0.0.0` beside a real version;
- **bun:** a `file:`/`github:` specifier becomes the version, with a registry URL that cannot exist;
- **templates:** a placeholder becomes a package name.

Each defeats vulnerability matching, which keys on these identities, while looking like data.

## Clarifications

### Session 2026-12-18 (clarify)

- Q: Should pip's named direct references (`name @ git+…@<sha>`, `git+…#egg=name`, `name @ <wheel URL>`), which make #2037's false registry claim today, follow the same rule? → A: Yes.
  - **What they do today:** `name @ git+https://…@<sha>` gives `pkg:pypi/<name>@<sha>`, with the commit as the version, a CPE built from it and a PyPI supplier. `name @ <wheel URL>` is versionless with a PyPI supplier, though its filename gives the version.
  - **Named VCS references:** `pkg:pypi/<name>?vcs_url=git+<url>@<ref>`. A commit or ref is never the version.
  - **Named and unnamed archive URLs:** name and version from the filename, plus a `download_url` qualifier.
  - **No registry claims:** none of them gets a PyPI supplier or a registry lookup.
- Q: Where does the document say a dependency could not be named at all? → A: One shared document-level record, for every reader.
  - **Its shape:** a list of `{file, declaration, reason}`, root-relative.
  - **Its first users:** pip requirement lines no rule can name, and Gradle coordinates whose group or artifact is an unresolved variable.
- Q: Does dropping a template take a lockfile beside it? → A: Yes. The template's project goes: its manifest and the same-ecosystem lockfile in its directory. Both are listed in the template record. A lockfile that a non-template manifest also uses stays.

### Session 2026-12-18 (analyze)

`/speckit-analyze` found six statements that contradicted the design or each other; each is corrected where it stands.
- **FR-004b, FR-013, SC-001 (I1):** a dependency that resolves to a scanned project *becomes* that project (FR-001, FR-014), and this spec leaves a project's own fields alone. pip and npm main modules carry a `PyPI`/`npmjs.com` supplier today. That claim about a scanned project is a separate issue (Out of Scope).
- **FR-002, FR-014 and the edge cases (I2):** a path or `file:` target outside the scan root is never read. A pip line then goes to the unnamed-declaration record, and a JavaScript dependency is versionless.
- **Edge cases (I3, I4):**
  - only an *unnamed* URL line whose filename fits no distribution form goes to the record;
  - a placeholder in a version alone does not make a template (research R7).
- **FR-001 (U1):** a requirements file's own project is the nearest directory at or above it that holds a `pyproject.toml`, so `requirements/base.txt` holding `..` names its own project.
- **SC-002:** bun's case is the lockfile bun itself wrote (research R0). bun's own root lockfile has no git dependency today.

### Session 2026-12-18 (plan)

Measurement at plan changed five statements; each is marked where it now reads differently (research R0–R10).
- **FR-007 (Gradle forms):** Groovy local variables (`def x = "…"`) are added. They gave 12 of the 13 variable versions in the measured Android repository; the spec had not listed the form.
- **FR-002 (path targets):** the pip reader names a project from its `pyproject.toml` only. `setup.cfg` is read for entry points and `setup.py` not at all, so a path target with neither is unnamed.
- **FR-012–FR-015 (yarn Berry):** `portal:` and `patch:` are named alongside `file:`, `link:` and `workspace:`.
  - **Measured on the committed protocol fixture:** yarn's `0.0.0-use.local` placeholder was emitted as a version with a registry URL, and a `patch:` entry carried its protocol in the purl.
  - **The rule:** `0.0.0-use.local` is never a version, and a patched package is named as the package it patches.
- **FR-011a (Dart git, added):** a Dart git package's purl carries the lock's version, with the commit in `vcs_url`. This applies clarify Q1 and Q2's rule (a commit is never a version) to the one other reader in this batch whose purl breaks it (R9a).
- **FR-021a (credentials, added):** every URL placed in a new `vcs_url` or `download_url` qualifier is stripped of credentials, as spec 1640 requires of every declared URL.

### Session 2026-12-18 (specify)

- Q: What does a `requirements.txt` VCS line with no `#egg=` give, when its distribution name is not in the line? → A: A repository identity.
  - **The identity:** its own component, named for the repository by the forge rule submodule components already use: `pkg:github/<owner>/<repo>@<ref>` on a forge, `pkg:generic/<repo>?vcs_url=…` elsewhere.
  - **The reason:** an unresolved reason says the distribution name is not in the requirement.
  - **Never a guess:** it is not given a PyPI name guessed from the repository.
- Q: What identity does a git dependency in an npm, yarn, pnpm or bun lockfile get? → A: The lock's version plus `vcs_url`, spec 1971's rule for cargo git crates.
  - **The identity:** `pkg:npm/<name>@<version the lock records>?vcs_url=git+<url>@<commit>`, versionless when the lock records no version.
  - **No registry claims:** no registry download URL, no registry supplier, no registry lookup.
  - **The repository:** a `vcs` reference names it.
- Q: What happens to a template manifest, one whose names hold placeholders such as `{{project-name}}` or `<%= name %>`? → A: Drop the manifest.
  - **The check:** one check every reader's entries pass through.
  - **What goes:** the manifest's main module and every entry read only from that manifest.
  - **The record:** a WARN names the file, and one document record lists the template files.

Decided by default, not asked:
- **#2049, the other line kinds:**
  - **A path line to a project the scan reads** becomes an edge from the requirements file's owner to that project's main module, not a component of its own. A path naming the requirements file's own project (OctoPrint's bare `.`) gives nothing.
  - **A path line to anything else under the scan root** takes its name and version from the target's manifest when it is readable. A target outside the scan root is never read.
  - **Wheel and sdist URLs** take name and version from the filename (PEP 427 and the sdist convention).
  - **A line that still cannot be named** gives no component, and the unnamed-declaration record lists it.
- **#2036:**
  - **Which definitions:** a variable is resolved from literal definitions only, nearest first:
    - the declaring file (`ext.x =`, `ext { x = }`, Kotlin `val x =`, `extra["x"] =`);
    - that project's `gradle.properties`;
    - the root's `gradle.properties`;
    - the root project's build file (`ext`, `buildscript { ext }`).
    - *(Root order corrected at implementation: Gradle 8.10.2 gives a subproject the root's `gradle.properties` before the root build file's `ext`, `measurements/gradle_order_probe.sh`.)*
  - **Property reads:** `property("x")` and `findProperty("x")` read the `gradle.properties` files.
  - **Unresolved:** an unresolvable version gives a versionless component whose unresolved reason names the variable.
  - **The one-line block:** a one-line `dependencies { … }` block is read like a multi-line one, since the parser being changed is the same.
- **#2045:** an SDK entry's purl carries the version the lock records.
- **#2037, `file:` entries:** a `file:` (and `link:`, `portal:`, `workspace:`) entry inside the scan that is a project the scan reads becomes an edge to that project. Otherwise it takes its version from the target's `package.json` when the target is under the scan root and readable, else none. A target outside the scan root is never read. The specifier is never a version.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Each requirements line names its own package (Priority: P1)

A team scans a Python repository whose `requirements.txt` installs local packages by path, packages from git repositories (named or not), and wheels by URL. Each line appears as its own dependency with the identity the line supports. Distinct requirements never collapse into one invented package, and none claims to come from PyPI.

**Why this priority**: today several unrelated requirements merge into one `pkg:pypi/unknown`, so the document both loses dependencies and invents one. It is the only defect here that destroys information.

**Independent Test**: scan a tree whose `requirements.txt` holds two path lines to projects in the tree, a git line without `#egg=` and a wheel URL. It gives two edges to the projects, one repository-identity component and one `pkg:pypi/<name>@<version>?download_url=…` from the filename, and no `unknown`. None of them carries a PyPI supplier.

**Acceptance Scenarios**:

1. **Given** a requirements line `./libs/alpha` naming a project the scan reads, **When** scanned, **Then** the requirements file's owner depends on that project's main module, and no separate component is emitted for the line.
2. **Given** `git+https://github.com/example/waybill-fixture-gitpkg.git@v1.0` with no `#egg=`, **When** scanned, **Then** one component `pkg:github/example/waybill-fixture-gitpkg@v1.0` is emitted, with an unresolved reason saying the distribution name is not in the requirement.
3. **Given** `https://example.com/dist/waybill_fixture_wheel-2.1.0-py3-none-any.whl`, **When** scanned, **Then** the component is `pkg:pypi/waybill-fixture-wheel@2.1.0?download_url=<the URL>`, with no PyPI supplier.
4. **Given** a root `requirements.txt` that is a bare `.`, **When** scanned, **Then** no component and no self-edge is emitted for it.
5. **Given** a line whose target cannot be read or named, **When** scanned, **Then** no component is emitted, and the document records the file and the line.
6. **Given** `git+https://…@v1.0#egg=<name>` or `<name> @ git+https://…@<sha>`, **When** scanned, **Then** the component is `pkg:pypi/<name>?vcs_url=git+<url>@<ref>`. It has no version, no CPE built from a ref, and no PyPI supplier.
7. **Given** `<name> @ https://…/<name>-3.0.0-py3-none-any.whl`, **When** scanned, **Then** the component is `pkg:pypi/<name>@3.0.0?download_url=<the URL>`, with no PyPI supplier.

---

### User Story 2 - A git or local dependency is not presented as a registry package (Priority: P1)

A team scans a JavaScript project whose lockfile pins a dependency to a git commit and another to a local directory. The document says where each came from. It claims no npm registry package, registry URL or registry supplier for either.

**Why this priority**: today the git dependency is named as a registry package at the lock's version. A different registry package of the same name would then be matched against it, so the false claim can attach another package's vulnerabilities.

**Independent Test**: scan the #2037 fixture (bun) and a `package-lock.json` v3 with a `git+ssh` dependency. Each git dependency is `pkg:npm/<name>[@<version>]?vcs_url=git+<url>@<commit>` with a `vcs` reference and no registry URL or supplier. The `file:` dependency is an edge to its project or named from its `package.json`.

**Acceptance Scenarios**:

1. **Given** a bun entry `bun-tracestrings@github:oven-sh/bun.report#912ca63`, **When** scanned, **Then** the purl has no `github:` or `#` in its version, carries `vcs_url` naming the repository and commit, and has no registry URL or supplier.
2. **Given** a `package-lock.json` v3 entry with `resolved: git+ssh://…#<sha>` and `version: 1.0.0`, **When** scanned, **Then** the purl is `pkg:npm/<name>@1.0.0?vcs_url=git+…@<sha>`, with no registry URL or supplier.
3. **Given** a `file:../local-thing` entry whose target is a project the scan reads, **When** scanned, **Then** it is an edge to that project, with no registry URL.
4. **Given** the same git dependency in yarn and pnpm lockfiles, **When** scanned, **Then** it gets the same identity.

---

### User Story 3 - A Gradle version is a version, not a variable's name (Priority: P2)

A team scans an Android or JVM repository that declares versions through variables. Each dependency carries the variable's value where the build files define it literally. Otherwise it carries no version, and the reason names the variable.

**Why this priority**: `@$kotlin_version` can match nothing, yet looks resolved, with a CPE built from it. The pattern is common in Android repositories (Android Studio's old project template).

**Independent Test**: scan fixtures for each definition form; each component carries the defined version. A fixture with an undefined variable gives a versionless component whose reason names it.

**Acceptance Scenarios**:

1. **Given** `ext.kotlin_version = "1.5.31"` and `"…:kotlin-stdlib:$kotlin_version"` in one file, **When** scanned, **Then** the component is `…/kotlin-stdlib@1.5.31`.
2. **Given** `buildscript { ext.x = "4.5.6" }` in the root and `$x` in a subproject, **When** scanned, **Then** the subproject's component carries `4.5.6`.
3. **Given** `x=3.4.5` in `gradle.properties` and `$x` or `${property("x")}` in the build file, **When** scanned, **Then** the component carries `3.4.5`.
4. **Given** a Kotlin DSL `val v = "3.4.5"` and `"…:$v"`, **When** scanned, **Then** the component carries `3.4.5`.
5. **Given** a variable defined nowhere literally, **When** scanned, **Then** the component has no version, and its unresolved reason names the variable. No `$` appears in its version, purl or CPE.
6. **Given** a one-line `dependencies { implementation "g:a:1.0" }`, **When** scanned, **Then** the component is emitted as from a multi-line block.

---

### User Story 4 - A template is not a project (Priority: P2)

A team scans a repository that ships project templates: a cargo-generate template, an npm starter, a Go module template, a gem skeleton, a templated Podfile. No component is named after a placeholder, and the document lists the template files it set aside.

**Why this priority**: a placeholder-named main module can become the document's subject (measured for cargo, npm, Go, gem and CocoaPods), which misnames the whole document.

**Independent Test**: scan one template manifest per reader. None contributes a component. Each is listed in the document's template record and named in a WARN. A non-template project beside them is unaffected.

**Acceptance Scenarios**:

1. **Given** a `Cargo.toml` with `name = "{{project-name}}"`, **When** scanned, **Then** no component comes from it, and the document's template record lists it.
2. **Given** a templated `Podfile` with `target '{{app.name}}_iOS'` and `pod '{{this.name}}'`, **When** scanned, **Then** neither the target nor the pod is a component.
3. **Given** a gemspec with `s.name = '<%= name %>'`, **When** scanned, **Then** no component comes from it.
4. **Given** a real project and a template in one repository, **When** scanned, **Then** the real project and its dependencies are unchanged, and the subject is not the template.

---

### User Story 5 - A Dart SDK package carries its locked version (Priority: P3)

A team scans a Flutter application. SDK packages whose lockfile records a version other than `0.0.0` carry that version in their purl as well as in their version field.

**Why this priority**: the purl and the version field disagree, so two consumers of one document disagree about what is installed. It affects only SDK entries with a non-zero version.

**Independent Test**: scan the #2045 fixture: `_macros` is `pkg:pub/_macros@0.3.2`, `sky_engine` is `@0.0.99`, `flutter` stays `@0.0.0`.

**Acceptance Scenarios**:

1. **Given** a `source: sdk` entry with `version: "0.3.2"`, **When** scanned, **Then** its purl version is `0.3.2`.
2. **Given** a `source: sdk` entry with `version: "0.0.0"`, **When** scanned, **Then** its purl is unchanged.

### Edge Cases

- **A path line naming the requirements file's own project** (`.` in the project root): no component and no self-edge.
- **A path line to a directory with no readable manifest, or to anything outside the scan root** (never read): no component; the line is recorded.
- **A VCS line with no ref:** the repository identity is versionless.
- **A VCS line with `#egg=`,** with or without `subdirectory=`: a named VCS reference (FR-004a). `subdirectory=` does not change the identity.
- **Wheel filenames with a build tag,** and sdists as `.tar.gz` or `.zip`, are named. An *unnamed* URL line whose filename fits neither form gives no component and is recorded. A *named* one keeps its name, versionless, with the URL as `download_url`. A query string or fragment is ignored when reading the filename.
- **Two lines naming the same package** (same name, or same repository and ref) give one component, as two pins of one package do today. Lines naming different packages never share one.
- **A Gradle variable defined twice in one file:** the last literal assignment before the end of the file wins. A nearer scope beats a farther one.
- **A Gradle variable whose value is an expression,** not a literal: unresolved, with a reason.
- **A variable in a group or artifact:** resolved the same way. If it stays unresolved, no component is emitted, since no identity can be named. The declaration is listed in the unnamed-declaration record.
- **A git dependency whose lock records no version:** versionless purl with `vcs_url`.
- **A bun tarball-URL entry:** named from the lock entry's name, with the lock's version if any. The specifier is never the version, and the download location is the URL.
- **A template manifest's entries also declared by a non-template manifest** stay, from the other manifest.
- **A template with a lockfile beside it** (a starter's `package-lock.json`, a `uv.lock`): the lockfile's entries go with it, though their names are real, because the lock records the template's resolution, not anything built.
- **A placeholder in a version but not a name** (a template that pins `{{version}}`): not a template. Only names and namespaces are checked (research R7): no committed name carries a marker, and a real name with a templated version is a different claim.
- **A Dart SDK entry with no version in the lock:** unchanged.

## Requirements *(mandatory)*

### Functional Requirements

**pip requirement lines (#2049)**
- **FR-001**: A path requirement whose target is a project the scan reads MUST become a dependency edge from the requirements file's owner to that project's main module, with no component of its own. A path naming the requirements file's own project MUST give neither a component nor an edge. That project is the nearest directory at or above the file that holds a `pyproject.toml`, so `.` in the project root and `..` in `requirements/base.txt` both name it.
- **FR-002**: A path requirement whose target lies under the scan root but is not such a project MUST take its name and version from the target's `pyproject.toml` when readable. A target outside the scan root MUST NOT be read; it goes to the unnamed-declaration record (FR-005), by the function the pip reader uses for main modules. *(Amended at plan: that function reads no `setup.cfg` or `setup.py`.)*
- **FR-003**: An archive URL requirement, named or not, MUST take its version, and its name (PEP 503 normalised) when the line names none, from a wheel (PEP 427) or sdist filename. It MUST carry the URL as a `download_url` qualifier and as its download location.
- **FR-004**: A VCS requirement with no `#egg=` MUST become a repository identity. It is named by the forge rule submodule components use, at the line's ref, versionless without one. It MUST carry an unresolved reason stating that the distribution name is not in the requirement.
- **FR-004a**: A named VCS requirement (`#egg=<name>`, or `<name> @ git+…`) MUST be `pkg:pypi/<name>?vcs_url=git+<url>@<ref>`. A commit or ref MUST NOT be its version, and no CPE MUST be built from one.
- **FR-004b**: No direct-reference requirement (path, VCS or URL; FR-001 to FR-004a) MUST carry a PyPI supplier or be queried against PyPI or registry-backed enrichment. The exception is a path requirement that resolves to a scanned project (FR-001): it becomes that project, whose own fields this spec does not change.
- **FR-005**: A requirement that none of FR-001–FR-004a can name MUST give no component. It MUST be listed in the unnamed-declaration record (FR-009a) with its requirements file (root-relative), the line and the reason.
- **FR-006**: No requirement MUST ever be given a fallback name, so requirements naming different packages can never merge.

**Gradle variable references (#2036)**
- **FR-007**: A `$x` or `${x}` reference in a Gradle coordinate MUST resolve against literal definitions, nearest first:
  1. the declaring file: Groovy `def x`, `ext.x`, `ext { x }`, Kotlin `val x`, `extra["x"]` *(`def` added at plan)*;
  2. that project's `gradle.properties`;
  3. the root's `gradle.properties`;
  4. the root project's build file: `ext`, `buildscript { ext }` *(3 and 4 swapped at implementation, as Gradle 8.10.2 resolves them: `measurements/gradle_order_probe.sh`)*.

  `property("x")` and `findProperty("x")` read the `gradle.properties` files.
- **FR-008**: An unresolved version MUST give a component with no version. Its unresolved reason MUST name the variable. The reference text MUST NOT appear in any version, purl or CPE.
- **FR-009**: An unresolved group or artifact MUST give no component. It MUST be listed in the unnamed-declaration record (FR-009a), naming the variable.
- **FR-009a**: The document MUST carry one document-level unnamed-declaration record, shared by every reader, in all three formats. It lists each declaration no rule could name as `{file, declaration, reason}`: root-relative file, the declaration as written, and a reason. It is sorted, and absent when empty.
- **FR-010**: A one-line `dependencies { … }` block MUST be read as the same declarations on separate lines.

**Dart SDK packages (#2045)**
- **FR-011**: A `source: sdk` lock entry's purl MUST carry the version the lock records.
- **FR-011a**: A `source: git` lock entry's purl MUST be `pkg:pub/<name>@<lock version>?vcs_url=git+<url>@<resolved-ref>`. The ref MUST NOT be its version. *(Added at plan.)*

**JavaScript non-registry dependencies (#2037)**
- **FR-012**: A git dependency in an npm, yarn, pnpm or bun lockfile MUST be `pkg:npm/<name>[@<lock version>]?vcs_url=git+<url>@<commit>`, versionless when the lock records no version, with a `vcs` reference to the repository.
- **FR-013**: A git, `file:`, `link:`, `portal:`, `workspace:` or tarball-URL dependency MUST NOT carry an npm registry download URL or registry supplier, and MUST NOT be queried against the registry or registry-backed enrichment. The exception is a local dependency that resolves to a scanned project (FR-014): it becomes that project, whose own fields this spec does not change.
- **FR-014**: A `file:`, `link:`, `portal:` or `workspace:` dependency whose target is a project the scan reads MUST become an edge to that project. Otherwise, a target under the scan root MUST give its version from its `package.json` when readable. A target outside the scan root MUST NOT be read, and the dependency is versionless.
- **FR-015**: No dependency specifier MUST ever be emitted as a version or inside a purl, and yarn's `0.0.0-use.local` MUST NOT be a version. A `patch:` entry MUST be named as the package it patches. *(Berry protocols added at plan.)*

**Template manifests (#2038)**
- **FR-016**: Every reader's entries MUST pass one placeholder check. A name or namespace containing a template marker marks its manifest as a template. The markers are `{{`…`}}` and `<%`…`%>`. They were confirmed at plan: none of the 42,344 names in 1,269 committed documents contains either (research R0).
- **FR-017**: A template manifest's main module, every entry read only from that manifest, and every entry read only from the same-ecosystem lockfile in its directory MUST be dropped. An entry another manifest or lockfile also declares stays. A lockfile a non-template manifest also uses is not dropped.
- **FR-018**: Each template manifest, and each lockfile dropped with it, MUST be named in a WARN, and listed (root-relative, sorted) in one document-level template record present in all three formats.

**Across the batch**
- **FR-019**: Each new document record MUST have a row in the format mapping, with extractors for all three formats.
- **FR-020**: Committed documents and corpus goldens MUST change only as predicted, verified by a masked diff with controls. The nightly quality corpus's bands MUST be predicted, and any that move re-authored with the measurement in the same change.
- **FR-021a**: Every URL placed in a `vcs_url` or `download_url` qualifier, or a download location, MUST be stripped of credentials, as spec 1640 requires of declared URLs. *(Added at plan.)*
- **FR-021**: The scan MUST still write nothing into the tree it scans, and the change MUST add no new dependency.

### Key Entities

- **Requirement line:** one line of a requirements file. It may name a package, a path, a VCS URL or an archive URL; it gives at most one identity, never a shared fallback.
- **Repository identity:** a component named for the repository a VCS line names, at its ref, by the forge rule.
- **Variable definition:** a literal `name = value` in a Gradle build file or `gradle.properties`, with a scope: declaring file, project, root.
- **Non-registry dependency:** a JavaScript lock entry resolved from git, a local path or a tarball URL; it is named without claiming the registry.
- **Template manifest:** a manifest whose name fields hold a template marker. It and the same-ecosystem lockfile beside it contribute nothing, and both are listed in the template record.
- **Unnamed-declaration record:** the document's one list, shared by every reader, of declarations no rule could name. Each item is `{file, declaration, reason}`. Its first users are pip requirement lines and Gradle coordinates.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the five issue fixtures (and the `package-lock.json` git fixture), in all three formats, there are:
  - 0 components named `unknown`;
  - 0 versions, purls or CPEs containing `$`, a specifier prefix (`file:`, `github:`, `git+`) or a placeholder marker;
  - 0 SDK purls whose version differs from the lock;
  - 0 registry URLs or suppliers on non-registry dependencies, other than those that resolve to a scanned project (FR-004b, FR-013).
- **SC-002**: On each real tree measured at plan, every misnamed component counted before is either named truthfully or recorded as unnamed after:
  - OctoPrint;
  - an Android repository using the old `buildscript ext` template;
  - the `bun.lock` bun itself writes for a git and a `file:` dependency. bun's own root lockfile is measured too, but has no git dependency today;
  - a Flutter application;
  - tauri's templates;
  - a cargo-generate template repository.
- **SC-003**: The placeholder check rejects 0 names that appear in any committed document or reader fixture as a real package.
- **SC-004**: Every committed document and corpus golden is byte-identical, unless predicted otherwise and checked with a masked diff and controls. All 18 quality-corpus targets are inside their bands on the branch.
- **SC-005**: Each new document record validates in all three formats: the CycloneDX schema and `spdx3-validate`.

## Assumptions

- **Static Gradle only:** variable resolution reads literal assignments only. Groovy or Kotlin is never evaluated, and nothing is fetched. Only files under the scan root are read, never the host's `~/.gradle/gradle.properties`, so a scan depends on the tree alone. The subprocess and cache tiers (milestone 235), which already see resolved versions, are unchanged.
- **Repository identity:** the forge rule is the one the git-submodule reader uses (spec 1530), so a VCS requirement and a submodule of the same repository at the same ref share an identity.
- **Precedent:** spec 1971's rule for cargo git crates (`vcs_url` = `git+<url>@<commit>`, no registry facts) is followed for JavaScript git dependencies.
- **What counts as a project the scan reads:** a main module emitted by any reader in the same scan. Spec 1973's ownership rules say which project owns a requirements file.
- **Exclusions:** templates are recognised only by markers in name fields. Directory names such as `templates/` are not used, because a template directory can hold real projects.
- **Committed documents:** none of the 1,531 committed JSON files carries any of the five patterns (measured, with positive controls), so no committed document is expected to change.

## Out of Scope

- Licences (#2043, #2044, #2056, #2057: the next batch).
- Reader coverage gaps that lose no identity (#2039, #2041, #2047, #2031, #2040).
- Gradle subprocess and cache tiers (milestone 235).
- #1892 (`==3.13.*` pins): already fixed on main by spec 1707. It is closed separately, with that evidence.
- A scanned project's own registry claims. pip and npm main modules carry a `PyPI`/`npmjs.com` supplier today, though the project is the one being scanned. This is filed as its own issue, since fixing it changes every pip and npm main module in the committed documents.

## Measurements (2026-12-18, main `b0999a0d`, `--offline`)

Synthetic fixtures in the issues' shapes, scanned with the main binary; re-derived at plan.
- **#2049:** `./libs/alpha`, `./libs/beta`, a `git+https://…@v1.0` line and a wheel URL, none with `#egg=`, give one `pkg:pypi/unknown`:
  - `requirement-ranges` lists all four lines;
  - `source-type` is the first line's;
  - `direct-url-source` is the git line's.

  The two local projects are main modules, and no line links to them. Cause: `pip/requirements_txt.rs` sets `name = egg_fragment(body).unwrap_or("unknown")` in its path and URL branches.
- **#2036:** every definition form listed in FR-007 that was tried gives the literal variable in version, purl and CPE. Kotlin `${property("x")}` gives no component. A one-line `dependencies { … }` block gives no component, even with a literal version.
- **#2045:** `pkg:pub/_macros@0.0.0` with version `0.3.2`; `pkg:pub/sky_engine@0.0.0` with `0.0.99`.
- **#2037:**
  - **bun:** `pkg:npm/local-thing@file:../local-thing` and `pkg:npm/bun-tracestrings@github:oven-sh/bun.report#912ca63`, each with a CPE, supplier `npmjs.com` and a registry tarball URL.
  - **`package-lock.json` v3:** a `git+ssh` dependency gives `pkg:npm/<name>@1.0.0` with a registry URL and supplier, and no `vcs` reference.
- **#2038:** template manifests become the subject in five readers: cargo `{{project-name}}`, npm `{{name}}`, Go `{{.ModulePath}}`, gem `<%= name %>`, CocoaPods `{{app.name}}_iOS` (plus a pod `{{this.name}}`).
- **Committed documents:** 0 of 1,531 committed JSON files under `waybill-cli/tests/fixtures` carry any of the five patterns. Each pattern matches its own fixture's output, which is the positive control.
