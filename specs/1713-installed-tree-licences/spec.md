# Feature Specification: Licences for installed trees, and the document root for a TheRock install

**Feature Branch**: `1713-installed-tree-licences`
**Created**: 2026-12-09
**Status**: Draft
**Input**: User description: "Licences for installed trees, and the document root for a TheRock install (#1900, #1923, #1541)". Measurements are in `measurements/base.md`; the probes are committed beside it.

## Context

An installed C/C++ tree ships each package's licence as a file, and waybill reads none of them. Measured on the ROCm SDK (gfx1150 `7.14.0a20260612`):
- **No component has a licence:** 0 of 3,983.
- **The tree ships them:** 54 `share/doc/<name>/` directories hold licence files. That directory is CMake's `DOCDIR`, `DATAROOTDIR/doc/PROJECT_NAME`.
- **They match packages by name:**
  - 34 directories carry exactly the name of a versioned package component (33 at the tree's root, 1 inside the bundled prefix `lib/rocm_sysdeps`);
  - 1 more differs only in letter case (`mxDataGenerator`);
  - 19 are project names that match nothing.

Homebrew has the same gap. The reader emits no licence, but 169 of 174 installed formulae on the measuring host declare one in `.brew/<formula>.rb`, written as SPDX identifiers.

The SDK document's root is a placeholder, `pkg:generic/sdk@0.0.0` at confidence 0.3. Yet waybill already reads TheRock's manifest, which names the commit the SDK was built from and its release, `7.14.0a20260612` (#1541).

BSI TR-03183-2 maps its required *distribution licences* to the formats' **concluded** licence fields, and its optional *original licences* to the **declared** ones (§8.2). A licence file a package ships is its creator's licence, a declared one. waybill already lets the operator assert declared licences as concluded (`--conclude-licenses`).

**Identification is out of reach for now.** A probe against SPDX licence texts misidentified the SDK's files (`measurements/licence_probe.txt`):
- files titled "MIT License" that append third-party notices matched `BSD-3-Clause-Open-MPI` or `BSD-1-Clause`;
- an Apache licence scored 0.99 against `Pixar`.

Naming a licence from its text needs SPDX's matching templates, which waybill does not have (#1667). This spec therefore carries a licence's text, without guessing its name, unless the file names its licence itself.

## Clarifications

### Session 2026-12-09

- Q: What is the document root's identity for a TheRock install? → A: `pkg:generic/rocm@<rocm_package_version>`, named `rocm`, with a `vcs` reference to TheRock at `the_rock_commit` and a dependency on TheRock's component.
- Q: Does `--profile bsi-tr-03183` turn the added declared licences into concluded ones? → A: No. They stay declared; the profile does not change this. BSI users who have reviewed them pass `--conclude-licenses`, as documented in US4.
- Q (implementation, T023): a `rocm` root mislabelled the shipped `amd_smi` library "development / excluded" through spec 1269's transitive scope pass. How should that be handled? → A: Exempt shipped packages: a package a runtime file component depends on is never given a non-runtime scope by propagation (FR-019).
- Q: What happens to `share/doc/NOTICES.txt`, which sits directly under `share/doc`? → A: It is reported in the unattributed-licence-files record (path and reason "not under a `<name>` directory") and attached to nothing, not even the root.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - An installed package carries the licence it ships (Priority: P1)

An operator scans an installed C/C++ tree, such as the ROCm SDK or any CMake install prefix. Each package whose `share/doc/<name>/` directory holds a licence file carries that licence in the SBOM, and the consumer can see which file it came from.
- **When the file states its licence** with an `SPDX-License-Identifier` header, or is a Debian machine-readable copyright file, the package carries that SPDX expression.
- **Otherwise** it carries the file's text as a licence the document does not name.

**Why this priority**: Licence is a minimum element for CISA and for BSI TR-03183-2. Today an installed SDK says nothing about any C/C++ component's licence, though each package's licence file sits beside its record.

**Independent Test**: Scan a synthetic installed tree with packages that each ship a licence file in each form (an SPDX header, a Debian machine-readable copyright file, plain text). Check that each package carries the expected licence in all three formats, with its source file, and that a package with no licence file is unchanged.

**Acceptance Scenarios**:

1. **Given** a tree with a versioned package `waybill-fixture-a` and `share/doc/waybill-fixture-a/LICENSE` containing licence text with no identifier, **When** it is scanned, **Then** the package carries one declared licence holding that text, unnamed:
   - an SPDX 2.3 `LicenseRef-…` with the text in `hasExtractedLicensingInfos`;
   - the SPDX 3 equivalent;
   - CycloneDX: a licence carrying the text.
   - The document records `share/doc/waybill-fixture-a/LICENSE` as its source.
2. **Given** a licence file whose header is `SPDX-License-Identifier: MIT`, **When** scanned, **Then** the package's declared licence is `MIT`.
3. **Given** a Debian machine-readable copyright file `share/doc/<name>/copyright` with `License: MIT`, **When** scanned, **Then** the package's declared licence is `MIT`, read the way waybill already reads Debian copyright files.
4. **Given** `share/doc/<name>/` whose name matches no package component, **When** scanned, **Then** no component gains a licence. The document reports the directory as unattributed, with the reason "no component of that name".
5. **Given** two different package components with the same name under the same prefix, **When** scanned, **Then** neither gains the licence, and the directory is reported with the reason "more than one component".
6. **Given** a bundled prefix `lib/<vendor>/share/doc/<lib>/LICENSE` whose package `<lib>` has its files under `lib/<vendor>/`, **When** scanned, **Then** that package carries the licence. A same-named package outside the prefix does not.
7. **Given** a package that already carries a declared licence from its own metadata (a dpkg package, a Python package's metadata, a Cargo manifest), **When** its tree also has `share/doc/<name>/LICENSE`, **Then** its licences are unchanged.
8. **Given** a tree with no licence-bearing `share/doc/<name>/` directory, **When** scanned, **Then** the documents are byte-identical to those before this feature.

---

### User Story 2 - A Homebrew keg carries its formula's licence (Priority: P1)

An operator scans a Homebrew prefix. Each installed formula carries the licence its formula source declares, as an SPDX expression, because Homebrew writes formula licences as SPDX identifiers.

**Why this priority**: It's the same element, and the identifiers need no classification: 169 of 174 kegs on the measuring host declare one. The reader has deferred this since it was written.

**Independent Test**: Scan synthetic kegs whose `.brew/<formula>.rb` declares a licence in each measured form, and check the expression each one gets.

**Acceptance Scenarios**:

1. **Given** `license "MIT"`, **Then** the formula's declared licence is `MIT`.
2. **Given** `license any_of: ["LGPL-3.0-or-later", "GPL-2.0-or-later"]`, **Then** it is `LGPL-3.0-or-later OR GPL-2.0-or-later`.
3. **Given** a multi-line `license all_of: [ { any_of: ["A", "B"] }, "C", any_of: ["D", "E"], ]` with `#` comments, **Then** it is `(A OR B) AND C AND (D OR E)`.
4. **Given** `license "GPL-3.0-or-later" => { with: "GCC-exception-3.1" }`, **Then** it is `GPL-3.0-or-later WITH GCC-exception-3.1`.
5. **Given** a formula with no `license` stanza, or one in a form this feature does not read (a symbol such as `:public_domain`, interpolation, a method call), **Then** the formula carries no licence, and the reason is recorded. No Ruby is evaluated.

---

### User Story 3 - A TheRock install has a real document root (Priority: P2)

An operator scans an installed ROCm SDK without naming a root. The document's root identifies the SDK release from TheRock's manifest, not a placeholder named after the directory.

**Why this priority**: The root is the first thing a consumer reads, and on an SDK it currently says `sdk@0.0.0`. The identity is already in a file the scan reads.

**Independent Test**: Scan a synthetic tree with `share/therock/therock_manifest.json` at its root and no `--root-name`, and check the root in all three formats. With `--root-name` the operator's root wins.

**Acceptance Scenarios**:

1. **Given** a manifest with `rocm_package_version` `7.14.0a20260612` and `the_rock_commit` `<sha>` at `<root>/share/therock/therock_manifest.json`, **When** scanned with no root named, **Then** the root is `pkg:generic/rocm@7.14.0a20260612`, named `rocm`, with a `vcs` reference to TheRock at `<sha>` and a dependency on TheRock's component. The root heuristic records the manifest as its evidence. TheRock's own component keeps its commit as its version, as spec 1705 decided.
2. **Given** the same tree scanned with `--root-name`, **Then** the operator's root is used. `rocm` stays in the inventory as a library under it, demoted as every main module is when the operator names a root (milestone 860).
3. **Given** a manifest that is not at the scan root (for example inside a nested wheel), **Then** it does not name the document root.
4. **Given** a manifest without `rocm_package_version`, **Then** the root is chosen as today.

---

### User Story 4 - The licence mapping against BSI TR-03183-2 is documented (Priority: P3)

A consumer reading waybill's format mapping can see:
- which of waybill's licence fields fill BSI's distribution, original and effective licences;
- that the licences this feature adds are declared, so they fill *original licences*;
- how an operator who has reviewed them makes them *distribution licences* (`--conclude-licenses`).

**Why this priority**: It closes #1923's second item with documentation, and it is needed to read the new licences correctly against BSI.

**Independent Test**: The mapping document states each BSI licence term's format field and waybill's source for it, citing the TR's sections.

**Acceptance Scenarios**:

1. **Given** the format mapping document, **Then** it maps BSI *distribution licences* to concluded, *original licences* to declared, and *effective licence* to not emitted, citing TR §3.2.8, §8.1.13 and §8.2. It names `--conclude-licenses` as the operator's way to assert concluded licences.

---

### Edge Cases

- **Several licence files in one directory** (`LICENSE` and `NOTICE`): each is read, and the package carries all of them.
- **One file, many packages:** a licence file is never attached to more than one package.
- **Third-party notices appended to a licence file:** the whole text is kept. No part is classified.
- **An `SPDX-License-Identifier` header whose value is not a valid SPDX expression:** treated as text with no identifier.
- **A Debian machine-readable copyright file that names several licences across `Files:` stanzas:** read as waybill reads Debian copyright files today.
- **Case:** a directory name that matches a package only when letter case is ignored (`mxDataGenerator` and `mxdatagenerator`). See FR-003.
- **`share/doc/NOTICES.txt` directly under `share/doc`,** belonging to no `<name>` directory: not a package's licence, and not the root's. It is reported as an unattributed licence file with the reason "not under a `<name>` directory".
- **Licence files nested deeper** (`share/doc/<name>/<sub>/LICENSE`): read only directly inside `share/doc/<name>/`.
- **Files claimed by an OS package database:** left to that reader. dpkg already reads `/usr/share/doc/<pkg>/copyright`.
- **Debian doc directories that are symlinks** (`usr/share/doc/<pkg>` → another package's directory): a file whose resolved path is claimed is also left alone (FR-010). Found at T026: the shared walker already reports such a file under its real path, and dpkg already claims each listed path with its canonical form. The resolution in this reader adds only an unlisted symlink *file* pointing at a claimed file.
- **A licence file that cannot be read, or is empty:** skipped and reported. The scan continues.
- **A very large licence file:** its text is carried up to a size limit that the plan sets from the measured largest file (15,014 bytes on the SDK). A larger file is reported, not carried.
- **A Homebrew `license` stanza inside a platform block** (`on_macos do … end`): not read in this feature (none measured on the host). It is reported as `unsupported-form`.
- **A Homebrew licence id missing from CycloneDX 1.6's licence list:** emitted as the formula declares it. The resulting schema exposure is #1928's (SC-007).
- **Flags:**
  - `--offline` makes no difference, because licence files are local.
  - With `--no-package-db`, or `licence_files` deselected with `--catalogers`, no licence files are read: the cataloger does not run, and the existing rules record that (C256 for a deselection).
  - `--no-hashes` does not affect licences.

## Requirements *(mandatory)*

### Functional Requirements

**Installed-tree licence files (US1)**

- **FR-001**: A scan MUST find each directory `<P>/share/doc/<name>/`, at any prefix `<P>`, that directly contains a file named like a licence: `LICENSE*`, `LICENCE*`, `COPYING*`, `NOTICE*` or `copyright`, matching case-insensitively.
- **FR-002**: Such a directory's licences MUST be attached to a package component only when exactly one package component has the name `<name>` and has at least one source file under `<P>/`. Otherwise nothing is attached. "One package component" is counted as the document has it, after de-duplication. Found at T023: the reader runs before de-duplication, where a CMake package's versionless `find_package` reference and its versioned record are two entries of one package URL. Candidates are therefore grouped by package URL without version, and one group with at most one version is one component.
- **FR-003**: Names MUST be compared exactly, except that ASCII letter case is ignored. No other normalisation or fuzzy matching is allowed: measured fuzzy matching attributes `rocr` to `rocrand`.
- **FR-004**: A file whose first 4 KiB carry `SPDX-License-Identifier: <expr>` with a valid SPDX expression MUST give that expression. A Debian machine-readable copyright file (`Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/`) MUST give the licences waybill's existing Debian copyright reading gives.
- **FR-005**: Any other licence file MUST be carried as text, without naming a licence:
  - SPDX 2.3: a `LicenseRef-<hash of the text>` with the text as `extractedText`;
  - SPDX 3: the equivalent custom licence;
  - CycloneDX: a licence carrying the text.

  The same text MUST give the same reference in every document.
- **FR-006**: Every licence this feature adds MUST be a **declared** licence: CycloneDX `acknowledgement: "declared"`, SPDX `licenseDeclared` / `hasDeclaredLicense`. It MUST NOT set a concluded licence, with or without `--profile bsi-tr-03183`. `--conclude-licenses` keeps its current behaviour.
- **FR-007**: The document MUST record, for each attached licence, the file it came from (scan-root relative), in all three formats.
  - **Principle V audit:** CycloneDX has a native field, the licence's `url` ("The URL to the license file"), which is used. SPDX 2.3 has only free-text `licenseComments`, and SPDX 3 has no per-package licence source field.
  - So the SPDX formats carry new row **C263 `waybill:licence-files`** (a sorted array of paths), documented as a parity bridge naming the missing native field.
- **FR-008**: A package component that already carries a declared licence from another source MUST keep its licences unchanged.
- **FR-009**: The document MUST report, once per scan, the licence-bearing directories and files not attached, each with its reason: no component of that name, more than one component, not under a `<name>` directory, unreadable, over the size limit, not UTF-8, or already licensed (FR-008: the one matching package already carries a declared licence). The report MUST be absent when there is nothing to report.
  - **Principle V audit:** neither CycloneDX 1.6/1.7 nor SPDX 2.3/3.0.1 has a construct for which input files a scan found and did not use. So this is new document-scope row **C264 `waybill:licence-coverage`**, which also carries FR-012's Homebrew counts and reasons.
- **FR-010**: Paths claimed by an OS package database MUST be left to that database's reader, compared both as found and after resolving symlinks.

**Homebrew (US2)**

- **FR-011**: The Homebrew reader MUST read the `license` stanza of each keg's `.brew/<formula>.rb` and set the formula's declared licence. It reads by pattern only and never evaluates Ruby (Principle I).
  - Forms read: a string; `any_of:` / `all_of:` lists, nested and split over lines with `#` comments; and `"<id>" => { with: "<exception>" }`.
  - Mapping: `any_of` → `OR`, `all_of` → `AND`, `with:` → `WITH`. Composite operands are bracketed.
- **FR-012**: A formula whose stanza is absent, in another form, or not a valid SPDX expression once built, MUST carry no licence, and the reason MUST be recorded.

**TheRock root (US3)**

- **FR-013**: When the scan root contains `share/therock/therock_manifest.json` with a `rocm_package_version`, and the operator names no root, the document root MUST be `pkg:generic/rocm@<rocm_package_version>`, named `rocm`, carrying a `vcs` reference to TheRock at `the_rock_commit`, and depending on TheRock's component. When the root-selection record is written (as for every rule, only when other main modules competed), it MUST name this rule (`therock-release`).
- **FR-014**: A TheRock manifest elsewhere in the tree MUST NOT name the document root. An operator-named root MUST take precedence, and `rocm` is then kept and demoted to a library (milestone 860). TheRock's own component MUST keep its commit as its version (spec 1705).

**BSI mapping (US4)**

- **FR-015**: The format mapping document MUST state the BSI TR-03183-2 licence mapping (distribution → concluded, original → declared, effective → not emitted). It MUST cite §3.2.8, §8.1.13 and §8.2, name `--conclude-licenses`, and state that `--profile bsi-tr-03183` does not conclude licences.

**General**

- **FR-016**: Output MUST be byte-identical for a tree with none of these inputs: no licence-bearing `share/doc/<name>/` directory, no Homebrew formula source, no TheRock manifest at the scan root. **Except** the records that list catalogers, which name the new reader as they name every reader (corrected at T028). C255 records it as `input-unavailable` when a claiming OS reader is lost, and the graph-completeness reason lists it, because it reads OS claims (FR-010). C256's `ran` list names it when the operator selects catalogers. This is spec 1699's rule for the binary tier, applied to a second reader of claims.
- **FR-019** (added at T023): spec 1269's transitive scope propagation MUST NOT give a non-runtime scope to a package that a runtime file component depends on (spec 1705's file-to-package edges, or a binary's link to a library). A package whose files ship is not development or test, whatever path a root takes to it. A test program's file grants no such protection.
- **FR-017**: No new Cargo dependency. The `spdx` crate's `text` feature stays off.
- **FR-018**: Every count in the success criteria MUST be predicted before the measuring run, and recorded with its method.

### Key Entities

- **Licence file**: a file directly inside `<P>/share/doc/<name>/`. It has its path, its text, and the SPDX expression it states, if any.
- **Licence attribution**: links a licence file to one package component, or gives the reason it was not linked.
- **Formula licence**: the SPDX expression built from a Homebrew `license` stanza, or a reason it was not read.
- **TheRock root**: the document root derived from a TheRock manifest at the scan root: `pkg:generic/rocm@<rocm_package_version>`, with a `vcs` reference to TheRock at its commit, and depending on TheRock's component.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001 (SDK)**: Exactly the packages FR-002 and FR-003 select carry a licence: predicted 35. These are the 33 exact-name directories at the root, `mxDataGenerator` (case only) and `mpfr` in `lib/rocm_sysdeps`; the final count is predicted from the plan's rule before the run. Every licence matches its file. The unattributed report lists the 19 project-name directories and `NOTICES.txt`. No other component changes.
- **SC-002 (SDK identifiers)**: `rocshmem`'s licence file states `SPDX-License-Identifier: MIT`, and its package carries `MIT`.
  - Two files that state a licence have no component and are reported `no-component`: `composablekernel`'s header file and `amd-smi-lib`'s Debian copyright file.
  - No licence file is given a name it does not state.
- **SC-003 (Homebrew)**: On synthetic kegs reproducing each measured form, every expression is the expected one. Any unread form yields no licence and a reason.
- **SC-004 (root)**: The SDK scanned without `--root-name` has `pkg:generic/rocm@7.14.0a20260612` as its root, with a `vcs` reference to TheRock at `4230b2b5…` and a dependency on TheRock's component, in all three formats.
- **SC-005 (corpus)**: Corpus goldens change only where an input applies, as predicted per target before the run. The harness names every root, so US3 changes no golden.
- **SC-006 (size)**: Document growth on the SDK is measured and stated per format.
- **SC-007**: On this spec's fixtures and the SDK, all three formats validate:
  - CycloneDX 1.6 and 1.7 against the official schemas, with their real SPDX licence lists;
  - SPDX 2.3;
  - SPDX 3, with `spdx3-validate`.

  Format parity holds for every new field. A licence id absent from a CycloneDX version's licence list is #1928's defect, not this spec's. On this Mac's Homebrew, 3 of 57 ids are absent from 1.6's list (`BSD-2-Clause-first-lines`, `HPND-export-US-acknowledgement`, `HPND-export2-US`). That exposure is measured and reported, not fixed here.

## Assumptions

These are defaults chosen for the open questions; confirm them in `/speckit-clarify`:

1. **Unidentified licence text is kept, not named** (FR-005). The probe shows naming from text misidentifies real files. Identification by SPDX templates is #1667.
2. **`share/doc/NOTICES.txt` is reported, not attached** (FR-009; clarified). It lists third-party notices for the whole SDK. It is not the root's licence.
3. **The root is `pkg:generic/rocm@<rocm_package_version>`** (FR-013; clarified). The manifest names the product only through its `rocm_*` keys, and spec 1705 rules out using the release as TheRock's version, so TheRock stays a separate component at its commit.
4. **Added licences are declared, under any profile** (FR-006; clarified). Only the operator asserts concluded licences, with the existing flag.
5. **Letter case is ignored in name matching, nothing else** (FR-003).

Out of scope:
- classifying licence text (#1667);
- licences in source trees;
- deps.dev licence enrichment (#1923 item 1);
- attributing the 19 project-name directories;
- licences nested below `share/doc/<name>/`;
- Homebrew licences inside platform blocks.
