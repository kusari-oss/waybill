# Spec 2019: under the BSI profile, every executable file a package owns is a component

**Feature branch**: `2019-bsi-executable-components`
**Created**: 2026-12-26
**Status**: Draft
**Issue**: #1926 (BSI TR-03183-2 §3.2.1, §8.1.4); refs #1903

## The problem, measured

BSI TR-03183-2 v2.1.0 (2025-08-20):

- **§3.2.1:** a component "is a logical component (see section 3.2.2), a single executable file or an archive file, hence they MUST be represented as components in the SBOM".
- **§8.1.4:** "Examples for executable files include compiled binaries ("executables"), interpreted code (e.g. Python, Shell, Java) and shared libraries. Not covered by the term are, e.g. configuration files, graphic files, documentation."
- **§3.2.2, §8.1.3:** an installed package is a logical component, which combines the components it delivers.

waybill lists a file an installed package owns only as evidence of the package (`evidence.occurrences`, and only with deep hashing), never as a component.

| `image-postgres16` (the pinned image) | Measured |
|---|---|
| Components in the committed golden (main `4824a71`) | 264 |
| Paths its 142 dpkg file lists name | 13,040, of which 6,858 are regular files |
| Of those, executable by content | 909 ELF, 247 `#!` |
| Executable by an interpreted-code extension | 1,181 `.pl`, 832 `.pm`, 5 `.py`, 3 `.sh`, 1 `.bash` |
| Total executable | 3,178 files in 130 packages, 348.7 MB to hash |
| Largest owners | `perl-modules-5.40` 1,288, `perl-base` 616, `libc6` 273 |

The counts come from `measurements/probe.py`, run on the image's rootfs, flattened with `crane export` (`measurements/base-postgres16.txt`).

How main builds them today (read from the code; `plan.md` research):

- No component keeps its package's file list.
- dpkg, apk and rpm file lists are read only for deep hashing, and the alpm and opkg ones never.
- The binary tier never reads a file an OS package owns.
- An image's files are still on disk when the documents are written, except under `--fast-container-extract`.

## Clarifications

### Session 2026-12-26 (maintainer)

- Q: Where does it apply? → A: **only under `--profile bsi-tr-03183`, and only on installed-tree and image scans.** A source tree is not a delivery item. Default output is unchanged.
- Q: How is a file judged executable? → A: **by content, then by extension.** ELF, Mach-O or PE magic, or a `#!` first line, is executable. Otherwise an interpreted-code extension is. Anything else is not: configuration, data, documentation, graphics.

### Decided by default (agent), for review in the PR

- **D1, which scans:**
  - an image scan;
  - a path scan of an installed tree, one where an OS package database or an installed-library record was found (waybill's existing *installed tree* test).

  A tree of language packages alone, such as a virtualenv, is not an installed tree by that test, so its pip files are not added. In an OS image they are.
- **D2, which owners:** the packages whose readers know their files:
  - dpkg (`info/*.list`), apk (`F:`/`R:`), rpm (the file list), alpm (`files`), opkg (`info/*.list`);
  - pip (`RECORD`).

  gem, npm `node_modules` and Homebrew record no owned files today; that's a follow-up issue.
- **D3, the extension list:** `.py`, `.pyc`, `.pl`, `.pm`, `.sh`, `.bash`, `.rb`, `.js`, `.mjs`, `.cjs`, `.php`, `.tcl`, `.lua`, `.awk`, `.sed`, `.ps1`. These are interpreted code by §8.1.4's examples and their kin; the probe's list.
- **D4, the component:** the shape waybill already gives a file-level binary.
  - Named for the file.
  - PURL `pkg:generic/<name>?file-sha256=<sha256>`.
  - SHA-256 and SHA-512, and the path as its source.
  - Contained in its owner's component: nested in CycloneDX, `CONTAINS` / `contains` in SPDX. It's contained, not a dependency.
  - As a deployable file under the profile, it gets spec 1712's filename and distribution reference, spec 2017's three properties (executable, no archive, structured only with an embedded package record) and spec 2017's modification-time version.
- **D5, one component per file:**
  - A file that is already a component is not added again: the binary tier's pip-owned binary, or a file-tier component with the same path or hash.
  - A file-tier component for an owned file, which a scan without deep hashing or an alpm or opkg tree produces today, becomes the nested one, so the file is no longer reported unowned.
  - Hard links, and a file two packages list, give one component, under the first owner by PURL.
- **D6, what is skipped:**
  - symlinks and directories;
  - listed files that are not in the tree;
  - files over the file tier's size limit;
  - a listed path that leaves the scan root, by a `..` segment or through a directory symlink. An image's absolute symlink would resolve on the host, so such a file is never read (SECURITY.md: path traversal from operator-controlled input).

  The scan log reports the skipped counts.
- **D7, `--fast-container-extract`:** it keeps no file contents, so nothing is added, and the log says so once.

## User scenarios

### US1: A BSI-conformant SBOM of a container image (P1)

A supplier scans a delivered image with the profile. Each executable file an installed package delivers is a component nested in that package, with its filename and SHA-512.

**Acceptance:**
1. An image (or installed tree) with a dpkg package owning an ELF, a `#!` script, a `.pm` module and a configuration file → the first three are components nested in the package, with SHA-256, SHA-512 and the BSI filename. The configuration file is not.
2. The same scan without the profile → byte-identical to main.
3. A source tree with the profile → no change from spec 2017's profile output.

### US2: Each OS reader, and pip (P1)

1. apk, rpm, alpm, opkg and pip `RECORD` owners each give their executable files as nested components, as dpkg does.

### US3: No duplicates, nothing left unowned (P2)

1. A pip `RECORD`-owned binary stays the single component it is today.
2. An owned file that was a file-tier orphan (no deep hashing) becomes the nested component; no file-tier copy remains.
3. A hard link to an owned executable gives one component.

## Requirements

- **FR-001** (clarification, D1): Under the profile, on installed-tree and image scans, every regular file a D2 owner lists that is executable by content or extension MUST be a component (D4), contained in its owner.
- **FR-002**: Without the profile, or on a source tree, output MUST be unchanged.
- **FR-003** (D5): No file MUST be represented by more than one component.
- **FR-004** (D6, D7): Skipped files MUST be counted in the scan log.
- **FR-005**: The new components MUST NOT be reported as unowned or orphaned. They MUST validate against the CycloneDX 1.6/1.7 and SPDX 2.3/3.0.1 schemas.
- **Standards-native audit (Principle V):** no new `waybill:` key. Containment, hashes, filename and the three properties are existing native fields or the profile's own (spec 1712, 2017).

## Success criteria

- **SC-001**: On the synthetic installed tree and image of US1 and US2, each owned executable is a nested component, each non-executable owned file is not, and the plain scan is byte-identical to main.
- **SC-002**: On `image-postgres16` under the profile, the number of nested file components equals the probe's executable count (3,178) less the D5 and D6 exclusions, each named in `after.md`.
- **SC-003**: No committed golden of a scan without the profile changes. The public corpus scans without the profile.

## Out of scope

- gem, npm `node_modules` and Homebrew owned files (no owned list today; follow-up).
- Archive members' owned files.
- A dependency edge from a package to its files: containment only.
