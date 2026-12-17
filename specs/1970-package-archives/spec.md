# Feature Specification: Package archives are packages (#2008)

**Feature Branch**: `1970-package-archives`
**Created**: 2026-12-17
**Status**: Draft
**Input**: #2008. A `.gem` or `.crate` file is a package's archive, but both are tar files, so the archive descent (spec 1683) opens them and scans their contents as a project tree. Their own manifests then become main modules with unknown versions, and a crate's own `Cargo.lock` adds that crate's development dependencies to the document. This spec reads such an archive as the package it is, from the metadata it carries, and does not open it.

## Clarifications

### Session 2026-12-17 (design, before this spec)

- Q: How should waybill treat a `.gem` or `.crate` archive? → A: Read it as the package it holds: name and version from its metadata, one component, and the archive is not opened as a tree.
- Q: Should a main module found inside any other opened archive stop being a root candidate? → A: Not in this spec; that stays with #1829 and #1851.
- Q: Should the archive's component get dependency edges from its declared dependencies? → A: No. A cached archive is not installed, and its requirements are ranges, not resolved versions.
- Q: What becomes of a `.gem` or `.crate` whose metadata cannot be read? → A: It is opened as a tree, as today. No finding is lost, and `archives.rs::main_module_markers_inside_archives_name_the_archive` keeps passing.

### Plan-time findings (2026-12-17, measured; see research.md)

- **Licences:** today the versionless twins found inside cached gems carry the gem's declared licences (`debug@0.0.0-unknown`: `Ruby`, `BSD-2-Clause`), while the installed copies carry none. So the archive's component carries its declared licences, and gives them to an installed copy that has none (FR-008).
- **Hashes:** an archive's SHA-256 equals its registry checksum: `anyhow-1.0.102.crate` equals `Cargo.lock`'s `checksum`, and `debug-1.11.0.gem` equals rubygems.org's `sha`. So the component carries the archive's digests (FR-009).
- **Reach:** the change covers every place the archive descent opens a `.gem` or `.crate` today, `vendor/` and Ruby's gem homes included, and no place it does not open them except test-input directories, where such an archive was previously not reported at all (FR-010).

## Context

**Measured** (2026-12-17, main `e7f94d85`; to be re-derived at plan time).

**Ruby's gem cache (#2008).** The census-1963 Homebrew Cellar (run 49935696962, main `0ebb326`) has 27 main modules. 12 of them were found inside opened archives, all in Ruby's gem cache (`…/gems/3.4.0/cache/`):
- **10 gems at `0.0.0-unknown`:** `debug`, `drb`, `matrix`, `nkf`, `power_assert`, `prime`, `rake`, `rbs`, `syslog` and `typeprof`. The gemspec inside each archive sets its version from a Ruby constant, which waybill cannot evaluate.
- **Every one is a duplicate:** the same gem is already reported at its real version from the installed copy's specification (`specifications/<name>-<version>.gemspec`), for example `pkg:gem/debug@1.11.0`.
- **One gem with a literal version** (`resolv-replace@0.1.1`) merged with its installed copy, and so turned the installed package into a main module.
- **One more:** `pkg:generic/47@0.0.0-unknown`, found inside `repl_type_completor-0.1.9.gem`, which is #1829's case.
- **The document's root** is `pkg:gem/debug@0.0.0-unknown`.

**Cargo's crate cache.** Scanning three cached `anyhow-*.crate` files (local, waybill at `e7f94d85`) gave:
- 3 main modules, one per version;
- about 110 `pkg:cargo` components, read from the `Cargo.lock` inside each crate. These are anyhow's own development and test dependencies, none of them present in the scanned tree.

**What the archives carry:**
- **`.gem`:** its `metadata.gz` states `name`, `version` (in a `Gem::Version` object) and `platform`, and lists runtime dependencies. Checked on `debug-1.11.0.gem`.
- **`.crate`:** its `<name>-<version>/Cargo.toml` is the cargo-normalized manifest, with a literal package name and version. Checked on `anyhow-1.0.102.crate`.

**Precedent:** waybill already refuses to open archives it reads as packages: `.ipk` files (the ipk reader) and Helm subchart archives. `.rpm` files are read by the rpm-file reader.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A cached gem is the gem, once (Priority: P1)

A team scans a machine where Ruby is installed. Its gem cache holds an archive for each installed gem. The document lists each gem once, at its real version, as an installed package, and the cached archive is one more place it was found. No cached gem is a main module, and none becomes the document's root.

**Why this priority**: today the document's subject is `debug 0.0.0-unknown`, a cached archive, so anyone reading the SBOM is told it describes the wrong thing. Ten more gems appear twice, once without a version.

**Independent Test**: scan a tree holding an installed gem's specification and its cached `.gem` archive. One component for the gem, at its version, listing both files; no main module; the root is not the gem.

**Acceptance Scenarios**:

1. **Given** a cached `debug-1.11.0.gem` and the installed `specifications/debug-1.11.0.gemspec`, **When** the tree is scanned, **Then** the document has exactly one `pkg:gem/debug@1.11.0`, whose source files include the `.gem` archive, and no `pkg:gem/debug@0.0.0-unknown`.
2. **Given** a cached `.gem` with no installed copy, **When** the tree is scanned, **Then** the gem is reported once at the version its metadata states, as an ordinary component, not a main module.
3. **Given** a gem archive whose contents include its own gemspec and Gemfile, **When** the tree is scanned, **Then** nothing inside the archive is reported: no main module, no component from its files.

---

### User Story 2 - A cached crate is the crate, without its lockfile (Priority: P1)

A team scans a machine or image holding Cargo's download cache. Each cached `.crate` is reported once, as `pkg:cargo/<name>@<version>`. Nothing from the crate's own `Cargo.lock`, its development dependencies, appears in the document.

**Why this priority**: three cached crates added about 110 components that are not in the tree. That is the larger of the two false inventories.

**Independent Test**: scan a directory holding three `.crate` files. Exactly three `pkg:cargo` components, at the crates' versions, with no main module and nothing from their lockfiles.

**Acceptance Scenarios**:

1. **Given** `anyhow-1.0.97.crate`, `anyhow-1.0.102.crate` and `anyhow-1.0.104.crate`, **When** the directory is scanned, **Then** the document has exactly `pkg:cargo/anyhow@1.0.97`, `@1.0.102` and `@1.0.104`, none a main module, and no other `pkg:cargo` component.
2. **Given** the same crates beside a project whose own `Cargo.lock` names some of the same packages, **When** the tree is scanned, **Then** the project's components keep their versions, tiers, scopes and edges. One the cache also holds lists the `.crate` as a further source, with its hashes and declared licence.

---

### Edge Cases

- **An archive whose metadata cannot be read:** a `.gem` with no `metadata.gz`, an empty or malformed one, or a `.crate` with no `<name>-<version>/Cargo.toml`. It is opened as a tree, as today. A file named `.gem` that is not a valid gem is evidence of nothing in particular, and the fallback loses no finding.
- **A `.gem` whose metadata names a platform** (`x86_64-linux`): the gem is reported at its name and version. A platform-specific gem is the same package as the plain-Ruby one.
- **A `.crate` whose file name disagrees with its manifest:** the manifest's name and version decide.
- **The same gem cached twice** (two Ruby versions' caches): one component per name and version, listing both archives.
- **A `.gem` or `.crate` inside another opened archive** (a cache inside an image tarball): read as a package there too, never opened.
- **Files ending `.gem` or `.crate` that are not tar archives:** not archives, unaffected.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A `.gem` file MUST be read as the gem its `metadata.gz` describes: one `pkg:gem/<name>@<version>` component.
- **FR-002**: A `.crate` file MUST be read as the crate its `<name>-<version>/Cargo.toml` describes: one `pkg:cargo/<name>@<version>` component.
- **FR-003**: A `.gem` or `.crate` whose metadata was read MUST NOT be opened as a tree. Nothing inside it is reported: no main module, and no component from its manifest, lockfile or files.
- **FR-004**: The component of a package archive MUST NOT be a main module or a root candidate. When the same package is also found installed, the two MUST be one component, which lists the archive as one of its sources.
- **FR-005**: The component of a package archive MUST carry no dependency edges taken from the archive's declared dependencies.
- **FR-006**: An archive whose metadata cannot be read MUST be opened as a tree, exactly as today: what it gives is unchanged.
- **FR-007**: Every document change MUST be predicted per component before regeneration, and verified by a masked diff with controls.
- **FR-008**: The component of a package archive MUST carry the licences its metadata declares. When it merges with an installed or locked copy that declares none, the merged component MUST carry them.
- **FR-009**: The component of a package archive MUST carry the archive's SHA-256 and SHA-512.
- **FR-010**: Every `.gem` or `.crate` the archive descent would open MUST be read as a package (unless its metadata cannot be read), except under a dot-directory other than Ruby's gem homes (`.gem`, `.local`, `.rbenv`, `.rvm`, `.asdf`, `.bundle`), where it is opened as today (research R12: reading every dot-directory measured 5% slower). One in a directory the descent skips (`.cargo/`, `.git/`, `.venv/`, `node_modules/`, `target/`, `__pycache__/`) MUST stay unreported. One place the descent skips is read, where nothing was reported before: test-input directories (`test`, `tests`, `unittests`, `Inputs`) (research R2; the depth limit is the same 16 for both, measured).

### Key Entities

- **Package archive**: a `.gem` or `.crate` file. Its package's name and version are read from the metadata it carries.
- **Installed package**: the same package as installed, for example a gem's specification under `specifications/`, or locked, as a `Cargo.lock` entry. A package archive and its installed copy are one component, which keeps the installed copy's fields and adds the archive's path, hashes and, where it has none, licences.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In the census Homebrew Cellar, no main module comes from Ruby's gem cache (before: 11), and the document's root is not a cached gem.
- **SC-002**: Every gem in the Cellar's cache is reported exactly once, at the version its installed copy states (before: 10 also at `0.0.0-unknown`), with the cached archive among its sources and its metadata's declared licences.
- **SC-003**: A tree of three cached crates gives exactly three cargo components (before: 3 main modules and about 110 more components).
- **SC-004**: No committed document changes except as predicted per component, and no other census document changes.

## Assumptions

- **The archive's own metadata is authoritative** for its name and version. It is what RubyGems and Cargo themselves read.
- **Recognised by content, with the name as a hint:** an archive is a gem only if it holds a gem's members (`metadata.gz` among them), and a crate only if it holds a `<name>-<version>/Cargo.toml`.
- **Scope is the two measured formats.** Other package tarballs (npm, Python sdists) may need the same treatment; they are not measured here.

## Out of Scope

- #1829 and #1851: a generic rule for main modules found inside other opened archives.
- Other package tarballs (npm `.tgz`, Python sdists).
- Zip-based package archives (`.whl`, `.nupkg`, `.jar`), which the descent does not open.
- Dependency edges from archive metadata.

## Constraints

- Zero new Cargo dependencies. Members are read in place, without extracting.
- Synthetic `waybill-fixture-*` names in new fixtures.
- Documents change only as predicted, verified by a masked diff with controls.
- Corpus goldens only through `public-corpus.yml` `regen_goldens` (none predicted to change), then a final read-only run with the PR.
- Iteration: build-time subset per step, the gate as the only full suite, the PR opened with the corpus dispatch ("Closes #2008").
- Mutations only on the decision points, after the PR opens:
  - recognising a `.gem` and a `.crate`;
  - reading the name and version;
  - not opening a recognised archive;
  - the fallback for unreadable metadata;
  - no dependency edges.
