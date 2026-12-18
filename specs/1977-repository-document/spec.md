# Feature Specification: A repository scan's document says what the repository is, under what licence, and who owns each file (#2053, #2050, #2023, #2015, #2016, #2051)

**Feature Branch**: `1977-repository-document`
**Created**: 2026-12-18
**Status**: Draft
**Input**: #2053, #2050, #2023, #2015, #2016, #2051.
- **The subject:** a default scan of a multi-project repository gets a placeholder at `0.0.0` with no licence.
- **Submodule files** are orphans.
- **A spreadsheet** counts as an archive the scan could not open.
- **Git-sourced crates** carry no licence.

## Clarifications

### Session 2026-12-18 (specify)

- Q: What is the subject of a repository scan with no single project? → A: Commit when clean.
  - **A clean checkout** is named from its remote: `pkg:github/<owner>/<repo>@<HEAD commit>` for a GitHub remote, `pkg:generic/<repo>@<commit>` otherwise. Without a remote, the scan directory's name is used, at the commit.
  - **A dirty tree** keeps `0.0.0` and records which commit it differs from.
  - **`--git-ref`** sets the version too.
  - **No writing:** the clean check never writes into the tree (spec 1975).
- Q: How is the repository's root licence file read? → A: As the subject's declared licence, by exact text.
  - **An SPDX header** gives the identifier.
  - **Otherwise exact text:** a file whose whole text matches a known licence's text exactly, with whitespace normalised, gives that identifier. The known licences are Apache-2.0, MIT, BSD-2-Clause, BSD-3-Clause, ISC and MPL-2.0.
  - **Anything else** is a `LicenseRef` with the text.
  - **Projects:** crates and other projects that declare no licence stay without one.
- Q: What does this batch do about non-dot CI directories (#2051)? → A: No new rule. A directory's name is a guess about its purpose and would rarely fire (1 of 18 corpus repositories). The documentation says how to exclude such a directory, and #2051 is closed with the measurement.

Decided by default, not asked:
- **#2016:** a recognised Office Open XML or OpenDocument file is a document, not an archive and not software. It gets no "archive not opened" record, and like every other document it is not listed. NuGet packages and EPUB books, which share the container layout, stay archives.
- **#2023:**
  - **Where:** a git-sourced crate's own manifest is read from the scanning host's cargo checkout cache, on directory scans only.
  - **Which checkout:** only one shown to be of the crate's recorded repository and commit.
  - **The record:** the facts read are marked as coming from the host's cache.
  - **No cache:** the crate is as today.

### Session 2026-12-18 (plan)

Measurement at plan changed three statements; each is marked where it now reads differently.
- **FR-001, FR-006, Assumptions (the clean check):** it cannot use `git status`. Hardened as spec 1530 hardens git, `git status` and `git diff-index` still run a filter program named in the scanned repository's configuration (research R1). The check is index-free.
- **FR-002, Assumptions (forges):** the subject is named by the forge rule submodule components already use, not GitHub only.
- **FR-011, SC-005 (#2023):** licence only, from 10 of the 19 crates. Descriptions have no field to go in, and the forks' manifests name their upstream repositories (research R6).

## Context

**Measured** on 2026-12-18 at main `786364723`.
- **Tree:** public `chipsalliance/caliptra-sw`, `caliptra-1.x` at `8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7`, cloned with submodules.
- **Scan:** online, default options.
- **The document:** 810 components, 48 orphan reasons, and graph completeness `partial` (`orphaned-components-detected: 48 …; transitive-edges-unresolvable: generic`). Spec 1976 has since changed scopes, not components; the plan re-measures.

**#2053, the subject.**
- **Today:** `pkg:generic/<checkout directory>@0.0.0` (`synthetic-placeholder`, confidence 0.3), the same in all three formats. The scan reads the `origin` remote: CycloneDX carries it as a `vcs` reference, while SPDX 2.3's `downloadLocation` is `NOASSERTION`.
- **`--repo <url> --git-ref <sha>`** changes the SPDX document name, not the subject.
- **Why:** spec 074 decided source scans are not commit-anchored because "a working tree may have uncommitted changes".
- **Reproduced:** a synthetic two-crate git repository shows all of it.

**#2050, the repository's licence.**
- **The file:** the root `LICENSE` is the Apache-2.0 text with no SPDX header.
- **The code:** 0 of 70 `Cargo.toml` files declare `license` or `license-file`, while 545 of 545 tracked `.rs` files begin `// Licensed under the Apache-2.0 license`.
- **Today:** the subject carries no licence. Spec 1713's licence-file reader reads only `<prefix>/share/doc/<name>/`, and it rejected identifying licence texts (`specs/1713-installed-tree-licences/measurements/licence_probe.txt`).

**#2023, git crates.**
- **Today:** 19 git-sourced crates carry no licence, description or repository from their own manifests. They come from 6 repositories at 8 commits.
- **The cache:** cargo's git checkout cache holds them all on the measuring host.
- **Workspace inheritance:** some manifests use `license.workspace = true`, so their licence is in their checkout's workspace root.
- **Same-named forks:** `korran/ufmt` and upstream `ufmt` are both cached as `ufmt-<hash>`.

**#2015, files inside git submodules.**
- **Binaries:** 38 ELF files under `hw/1.0/rtl` and `hw/latest/rtl` are `unowned-binary` orphans: 37 components, one of which holds the test bench found in both submodules. They are test firmware under `src/integration/test_suites/` and that test bench under `src/ecc/tb/`. A 38th `unowned-binary` orphan is `pkg:generic/libc.so.6`, the stand-in for a library the test bench links that the tree does not ship; no submodule lists it, so it is out of this batch's reach (checked at implement, `measurements/after.md`).
- **Scripts:** 11 file-tier script components there are unreachable, with no reason.
- **The submodules:** the two submodule components (`pkg:github/chipsalliance/caliptra-rtl@<pin>`) have no children.
- **Existing rules:** the file-owner index already treats a submodule as owning its directory, for declared requirements and CMake projects (spec 1973). Spec 1714 contains binaries in the packages that list them.

**#2016, Office documents.**
- **Today:** `Caliptra_TestPlan.xlsx`, in both submodules, is a `file` component with binary class `archive` and orphan reason `unowned-archive`. It also gives two "archive not opened" records (`not-supported-format`).
- **The effect:** that alone turns an otherwise complete tree's assembly completeness to `incomplete`, and graph completeness to `partial`.
- **Telling them apart:**
  - **The marker file is not enough:** the Open Packaging Conventions marker (`[Content_Types].xml`) also appears in NuGet packages.
  - **The main part may be far in:** an `.xlsx`'s main part may lie past the first kilobyte the archive detection reads.
  - **OpenDocument's `mimetype`** must be checked, because EPUB uses the same layout.

**#2051, non-dot CI directories.**
- **caliptra-sw:** `ci-tools/` holds two cargo workspaces and a Go module. Runtime from it: 136 crates pinned only by its lockfiles, 43 shared with the root lockfile, and 46 Go modules.
- **Today's rule:** spec 1613 scopes only listed dot-directories.
- **How common:** 1 of 18 cached corpus targets has a non-dot CI directory with manifests (`find`, caliptra-sw as positive control).

**Also seen, not in scope unless measured otherwise:** the two Go main modules are `v0.0.0-unknown`. The clone has no tags, so this is measured on a tagged clone at plan before it is treated as a defect.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The document names the repository and its commit (Priority: P1)

A team scans a clean checkout of a multi-project repository in CI. The document's subject names the repository and the commit it was scanned at, so a consumer can tell which source the document describes. When the checkout has local changes, the document does not claim a commit; it says which commit the tree differs from.

**Why this priority**: an SBOM whose subject is `<directory>@0.0.0` cannot be matched to anything: two scans of different commits have the same identity.

**Independent Test**: a synthetic git repository with two sibling crates and a GitHub-style `origin`: scan it clean, then with a modified tracked file, then with an untracked file. Compare the subject in all three formats.

**Acceptance Scenarios**:

1. **Given** a clean checkout whose `origin` is a GitHub URL, **When** it is scanned, **Then** the subject is `pkg:github/<owner>/<repo>@<HEAD commit>` in all three formats, and SPDX 2.3's `downloadLocation` names the repository at that commit.
2. **Given** a clean checkout whose remote is not GitHub, **When** it is scanned, **Then** the subject is `pkg:generic/<repo>@<HEAD commit>`.
3. **Given** a clean checkout with no remote, **When** it is scanned, **Then** the subject is `pkg:generic/<directory>@<HEAD commit>`.
4. **Given** a checkout with a modified tracked file, or an untracked file that is not ignored, **When** it is scanned, **Then** the subject's version is `0.0.0`, and the document records the commit the tree differs from.
5. **Given** `--repo <url> --git-ref <ref>`, **When** the tree is scanned, **Then** the subject is named from that URL at that ref, whatever the tree's state.
6. **Given** any of these scans, **When** the tree is compared before and after, **Then** nothing in it changed (spec 1975's check).

---

### User Story 2 - The document states the repository's licence (Priority: P1)

The same repository has one root licence file and crates that declare no licence. The document's subject carries the licence the root file states, identified where its text is a known licence's exact text, and the file it came from is recorded.

**Why this priority**: the repository's licence is the first thing a consumer of a source SBOM looks for, and it is in a file the scan already walks past.

**Independent Test**: the synthetic repository with each root licence file shape: SPDX header, exact Apache-2.0 text, exact MIT text with a copyright line, modified text, two licence files. Read the subject's declared licence in all three formats.

**Acceptance Scenarios**:

1. **Given** a root `LICENSE` that is the Apache-2.0 text exactly, apart from whitespace, **When** the repository is scanned, **Then** the subject's declared licence is `Apache-2.0` in all three formats, and the file is recorded as its source.
2. **Given** a root licence file with an SPDX header, **When** it is scanned, **Then** the header's identifier is the subject's declared licence.
3. **Given** a root licence file whose text differs from every known text, **When** it is scanned, **Then** the declared licence is a `LicenseRef` carrying the file's text.
4. **Given** projects (crates) that declare no licence, **When** the repository is scanned, **Then** those projects still carry none.
5. **Given** a subject that is a project with its own declared licence (a single-project repository), **When** it is scanned, **Then** its declared licence is its own, not the root file's.

---

### User Story 3 - Files inside a pinned submodule belong to it (Priority: P2)

A repository pins two git submodules holding test firmware binaries and scripts. Each file the submodule tracks is contained in that submodule's component, so the files have an owner and the document no longer lists them as orphans.

**Why this priority**: 37 binaries and 11 scripts read as unowned today, though the submodule that holds them is already in the document with its repository and commit.

**Independent Test**: a synthetic repository with two submodules, each tracking an ELF file and a script, one file identical in both, plus an untracked file inside a submodule.

**Acceptance Scenarios**:

1. **Given** a binary tracked by a pinned submodule, **When** the repository is scanned, **Then** it is contained in that submodule's component and carries no orphan reason.
2. **Given** one file identical in two submodules, **When** it is scanned, **Then** it is contained in both, by spec 1536's rule for files with several owners.
3. **Given** a script component inside a submodule, **When** it is scanned, **Then** it is contained in that submodule's component.
4. **Given** an untracked file inside a submodule's directory (build output), **When** it is scanned, **Then** it is not attributed to the submodule.

---

### User Story 4 - A spreadsheet is not an archive the scan failed to open (Priority: P2)

A repository holds a test plan spreadsheet. The document does not count it as an archive that could not be opened, and does not lower its completeness for it.

**Why this priority**: one spreadsheet turns an otherwise complete document `incomplete`, which says the scan missed something it did not.

**Independent Test**: an otherwise complete synthetic tree with an `.xlsx`, a `.docx` and an `.odt`, plus a NuGet `.nupkg` and an EPUB as controls.

**Acceptance Scenarios**:

1. **Given** an Office Open XML or OpenDocument file, **When** the tree is scanned, **Then** it has no "archive not opened" record and is not listed as a component.
2. **Given** an otherwise complete tree with only such a file added, **When** it is scanned, **Then** its completeness is what it is without the file.
3. **Given** a NuGet package or an EPUB book, **When** the tree is scanned, **Then** it is treated as today: an archive not opened.

---

### User Story 5 - A git-sourced crate states what its own manifest says (Priority: P3)

A project depends on crates fetched from git repositories. When cargo's checkout cache on the scanning host holds the pinned commit, the crate carries the licence its own manifest declares, and the document says the licence came from the host's cache.

**Why this priority**: 19 of caliptra-sw's crates carry no licence today. Without spec 1971's crates.io lookup, nothing else says what they are. But the facts depend on the host, so this comes after the tree-derived stories.

**Independent Test**: a synthetic cargo project with a git dependency, and a synthetic cargo home holding that commit's checkout, a checkout of a same-named fork, and a checkout of another commit.

**Acceptance Scenarios**:

1. **Given** a git crate whose pinned commit is in the cache, **When** the tree is scanned, **Then** the crate carries its manifest's licence, and is marked as read from the host's cache.
2. **Given** a manifest that inherits its licence from its workspace (`license.workspace = true`), **When** it is scanned, **Then** the crate carries the checkout's workspace licence.
3. **Given** only a checkout of a same-named fork, or of another commit, **When** it is scanned, **Then** the crate carries nothing from it.
4. **Given** no cache, or an image scan, **When** it is scanned, **Then** the crate is as today.

### Edge Cases

- **A scan root below the repository's top:** the remote describes the whole repository, not this directory. The subject keeps today's identity and records nothing about the repository's commit.
- **A detached HEAD or a shallow clone:** the commit is still `HEAD`'s. A repository with no commits keeps `0.0.0`.
- **Ignored files** (for example `target/`) do not make a tree dirty. They are not part of a commit, though the scan reads them.
- **Dirty submodules** make the tree dirty, as git reports them.
- **Several root licence files** (`LICENSE-MIT` and `LICENSE-APACHE`): each is identified and recorded, but how they combine (AND or OR) is not guessed. The subject's declared licence is left unstated, and the files are recorded.
- **A licence file under a subdirectory** is not the repository's; only files at the repository's top are read.
- **Two submodules that nest:** the innermost submodule owns its files.
- **An Office file inside a submodule** is still a document: not listed, not contained.
- **A git crate whose checkout has no `Cargo.toml` for it** (a crate in a subdirectory of a multi-crate repository): the checkout's manifests are searched for that package's name. If none matches, nothing is read.
- **An operator's `--root-*` overrides** win over every rule here, as today.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: When a directory scan's subject would be today's placeholder, the scan root is a git checkout's top, and the tree is clean, the subject's version MUST be the `HEAD` commit. "Clean" means the working tree's content equals `HEAD`'s and no untracked file is outside git's ignore rules, submodules included (plan research R1: content, executable bit and symlink target for each tracked file; each checked-out submodule at its pinned commit and itself clean).
- **FR-002**: That subject MUST be named from the checkout's remote (`origin`, else `upstream`, else the first listed, as the scan already chooses it), by the rule submodule components use (spec 1530): a forge's purl type for GitHub, GitLab, Bitbucket and Codeberg remotes, else `pkg:generic/<repository name>` with the remote as `vcs_url`, else the directory's name.
- **FR-003**: A dirty tree MUST keep version `0.0.0`, and the document MUST record the commit the tree differs from and that it differs.
- **FR-004**: `--repo` with `--git-ref` MUST name the subject from that URL at that ref.
- **FR-005**: SPDX 2.3's `downloadLocation` for the subject, and the equivalent in the other formats, MUST name the repository at the commit when the commit is known.
- **FR-006**: Determining the commit and the tree's state MUST NOT write anything into the tree (spec 1975), and MUST NOT run a git command that loads the index: research R1 measured `git status` and `git diff-index` running a filter program the scanned repository's configuration names, even with spec 1530's hardening.
- **FR-007**: When the subject stands for the repository (FR-001 to FR-004), a single licence file at the repository's top MUST be the subject's declared licence. Its identifier comes from:
  - an SPDX header; else
  - an exact match, whitespace normalised, against the known texts (Apache-2.0, MIT, BSD-2-Clause, BSD-3-Clause, ISC, MPL-2.0); else
  - a `LicenseRef` with the file's text.

  The file MUST be recorded as the licence's source. With several such files, the declared licence MUST stay unstated, and each file MUST be recorded.
- **FR-008**: Projects that declare no licence MUST stay without one. A subject that is a project keeps its own declared licence.
- **FR-009**: Each file a pinned submodule tracks MUST be contained in that submodule's component: binaries, archives and file-tier components. A file in several submodules is contained in each. Untracked files are not attributed.
- **FR-010**: A recognised Office Open XML or OpenDocument file MUST NOT be recorded as an archive not opened. It MUST NOT lower any completeness claim, and MUST NOT be listed as a component. Recognition MUST distinguish NuGet packages and EPUB books, which stay as today.
- **FR-011**: On a directory scan, a git-sourced crate whose pinned commit's checkout is in the scanning host's cargo cache, and is shown to be of the crate's recorded repository, MUST carry the licence its manifest declares (including workspace-inherited). The licence MUST be marked as read from the host's cache. A checkout counts as the crate's only when its `HEAD` is the pinned commit (research R6). Descriptions and the manifest's `repository` are not read (research R6: components have no description field, and the measured forks' manifests name the upstream repository, not the one the code came from).
- **FR-012**: The documentation MUST say how to keep a non-dot CI directory's projects out of a scan (`--exclude-path`), with the caliptra-sw measurement. #2051 is closed by it.
- **FR-013**: Documents MUST change only as predicted before regeneration, verified by a masked diff with controls.

### Key Entities

- **Repository identity:** the remote URL, the `HEAD` commit, and whether the tree is clean, read without writing and without loading the index.
- **Root licence file:** a licence file at the repository's top, with its identifier and how it was found (header, exact text, or `LicenseRef`).
- **Submodule ownership:** a submodule's directory, its pinned commit, and the files it tracks.
- **Document file:** an Office Open XML or OpenDocument container, told apart from NuGet and EPUB by its own parts.
- **Git crate checkout:** a cached checkout of a git crate's repository at its pinned commit, with the origin check.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A clean clone of caliptra-sw, scanned at its top, has the subject `pkg:github/chipsalliance/caliptra-sw@8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7` in all three formats. With one tracked file modified, the version is `0.0.0` and the commit is recorded.
- **SC-002**: That subject's declared licence is `Apache-2.0` in all three formats, sourced from the root `LICENSE`. 0 of its crates gain a licence they do not declare.
- **SC-003**: The 37 binary components and 11 script components under caliptra-sw's submodules are contained in their submodules' components, and none of them carries an orphan reason.
- **SC-004**: `Caliptra_TestPlan.xlsx` gives no component and no "archive not opened" record. A synthetic complete tree with only an `.xlsx` added stays complete, while the `.nupkg` and EPUB controls are unchanged.
- **SC-005**: With cargo's checkout cache present, the 10 of caliptra-sw's 19 git crates whose manifests declare a licence (cargo's own reading, research R6) carry it, marked as from the host's cache; the other 9 carry none. A crate whose cached checkout is of another repository or commit carries nothing from it. Without the cache, every git crate is as today.
- **SC-006**: Every committed document and corpus golden changes only as predicted, verified by a masked diff with controls.
- **SC-007**: Every scan in the suite leaves its tree unchanged (spec 1975's check), including the git and cache reads.

## Assumptions

- **The commit and the tree's state are read** with git commands that neither write nor load the index (`ls-tree`, `rev-parse`, `hash-object --no-filters`, `check-ignore --no-index`, `cat-file`), each measured not to run a program the repository names (research R1). The check costs 0.1 to 0.5 s on the measured trees.
- **Spec 074's reason stands:** a dirty tree is not a commit. Only a clean one is anchored.
- **Forges:** the subject uses the forge rule submodule components already use (spec 1530), so a repository and its submodules are named alike.
- **Exact licence texts** are embedded data, whitespace-normalised. Copyright lines are compared as text, so an MIT file with its own copyright line matches only when the known text's copyright line is a placeholder the rule names (decided at plan). Spec 1713's rejection was of approximate identification; exact matching is not that.
- **Submodule tracking** is read from the submodule's own git data without writing, and the plan measures how. When it cannot be read, the submodule's files are not attributed.
- **Host dependence (#2023):** documents differ between hosts with and without cargo's cache. That is accepted and recorded, as the registry-cache author lookup already is.
- **Out of scope:**
  - what a cargo artifact links (#2020, #2052, #2021: spec 1976);
  - opening zip archives (#1887);
  - the RTL's own hardware contents;
  - Go main-module versions in untagged clones, unless measured to be a defect.
- **Constraints:**
  - zero new Cargo dependencies;
  - synthetic `waybill-fixture-*` names in new fixtures;
  - documents change only as predicted, verified by a masked diff with controls;
  - corpus goldens only through `public-corpus.yml` `regen_goldens`, then a final read-only run with the PR;
  - a scan writes nothing into its tree.
- **Iteration:**
  - a build-time subset per step, the gate as the only full suite;
  - the PR opened with the corpus dispatch ("Closes #2053, #2050, #2023, #2015, #2016, #2051");
  - mutations on the decision points only after the PR opens: the subject rule, the licence identification and attachment, the cache lookup and its origin check, submodule containment, and the document detection.
