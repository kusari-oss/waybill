# Feature Specification: BSI TR-03183-2 profile fields: a versionless file's modification time, and the executable, archive and structured properties (#1924, #1907)

**Feature Branch**: `2017-bsi-profile-fields`
**Created**: 2026-12-26
**Status**: Draft
**Input**: Feature work, item 5 (BSI TR-03183-2, #1903), first spec (the maintainer, 2026-12-26). The guideline's clauses are in `measurements/tr-03183-2-excerpts.md`.

## Measured on the base (`main` at `059a74a`)

`measurements/probe.py <waybill> <dir>`: six synthetic trees, each scanned `--offline` with and without `--profile bsi-tr-03183` (`base.txt`). The trees are a C binary, a Go binary, a tar archive, interpreted code and a configuration file, an npm lockfile package, and a `Cargo.toml` declaration.

- **The profile writes only `bsi:component:filename`** (spec 1712), on components with a deployable file. No component carries `bsi:component:executable`, `archive` or `structured`.
- **A versionless file component keeps an empty version** under the profile. This covers the C and Go binaries, the tar archive and the file-tier script. The archive carries C197 `waybill:version-absence: by-construction`; the binaries carry no C197.
- **A package from a lockfile** (`pkg:npm/waybill-fixture-dep@1.2.3`) gets no `bsi:` property at all.
- **The issues' larger measurements:** #1924 counts 3,570 of 3,981 ROCm SDK components with no version, and 119 of 264 in `image-postgres16`.

## Clarifications

### Session 2026-12-26 (with the maintainer)

- Q: #1924, a component with no version → A: option 1, a BSI profile. Default documents are unchanged. Under `--profile bsi-tr-03183`, a component with no version takes its file's modification time (RFC 3339 §5.6) as its version, marked as derived from file metadata, not assigned by its producer.
- Q: #1907, the three properties on components with no inspected file → A: by kind, from the deployable form, under the profile only.
  - An inspected binary is `executable`, `no archive`, and `structured` only if it embeds a package record (Go BuildInfo, cargo-auditable), `unstructured` otherwise.
  - An archive file is `archive`, `structured`.
  - A file-tier file is `executable` only when it is interpreted code.
  - A package or declaration takes its ecosystem's distribution form: `non-executable`, `archive`, `structured` (Table 7's rpm example).
  - Logical components (the subject, synthesized project roots) get none (§8.1.2).
- Q: item 5's split → A: this spec is #1924 and #1907; #1921 (VEX) is spec 2018.

### Decided by default (agent), for review in the PR

- **D1, scope:** everything here is written only under `--profile bsi-tr-03183`. A scan without the profile writes exactly what it writes today.
- **D2, which components take a modification time:**
  - A component with no version whose deployable file the scan read: a file-level binary, a static library, an archive, a file-tier file, or a package identified from an artifact file. That's the set spec 1712's `bsi:component:filename` covers.
  - A package with no version and no file (from a database, lockfile or manifest) keeps an empty version: TR Table 3 asks for "the modification date of the file", and there is none.
- **D3, the time:**
  - For a file on the scanned filesystem, its modification time from the file's metadata.
  - For a file of an image layer, its time on the extracted root, where extraction keeps the layer header's time (`docker_image.rs`, `set_preserve_mtime`).
  - A member of an archive the scan opened (a path holding `!/`) keeps an empty version. Extraction doesn't keep the header's time, and the scratch copy is gone by the time the document is written (`archive/extract.rs`). *Amended from the plan's map: recording a member's header time is a follow-up issue.*
  - Written in UTC, to the second, as `YYYY-MM-DDTHH:MM:SSZ` (RFC 3339 §5.6 `date-time`).
  - A file whose time cannot be read keeps an empty version, and so does a time before 1970 or after the scan.
- **D4, the marker:**
  - A version the profile derived carries a new component property, `waybill:version-derivation` with the value `file-mtime`, in all three formats. It's a new mapping row with its extractors, like C197.
  - C197 stays where it was: no version was assigned, and the marker says where the written one came from.
  - The document is then not reproducible across copies of the same bytes, by the guideline's own rule. That's why the time is never written outside the profile.
- **D4a, SPDX 3 file-tier files:** a file-tier component is a `software_File` in SPDX 3, and `software_File` has no version property (§8.2 maps the version to `software_Package` only). So its derived version is not written there; its C350 annotation still records the derivation. *Found by the schema check while building.*
- **D5, the three properties, CycloneDX:** `bsi:component:executable` (`executable` / `non-executable`), `bsi:component:archive` (`archive` / `no archive`) and `bsi:component:structured` (`structured` / `unstructured`), as §8.2 maps them, by the maintainer's rule above. Specifically:
  - **A file-level binary or shared library:** `executable`, `no archive`. It's `structured` when the scan read a package record embedded in it, and `unstructured` otherwise. A record counts as read when the document holds a component the binary contains: a cargo-auditable or ELF-note package nested under it, or a Go module whose source file is the binary's own path (BuildInfo).
  - **An archive** (A13, C10 `archive`): `non-executable`, `archive`, `structured`. Being an archive is decided by the magic the scan already reads (spec 1683).
  - **A file-tier file:** `executable` when it is interpreted code (a `#!` first line, or a script extension: `.sh`, `.bash`, `.py`, `.rb`, `.pl`, `.php`, `.js`, `.mjs`, `.cjs`, `.ts`, `.lua`, `.ps1`), `non-executable` otherwise. Always `no archive` and `unstructured`.
  - **A package, from a database, lockfile, manifest or artifact file, and a design-tier declaration:** `non-executable`, `archive`, `structured`.
  - **The subject, a synthesized project or workspace root, and a main module:** none.
- **D6, the three properties, SPDX 3:**
  - On the `software_File` that spec 1712's `hasDistributionArtifact` links, `software_additionalPurpose` gains `executable` when executable, `archive` when an archive, and `container` when structured or `firmware` when not. The file's `comment` is §8.2's sentence.
  - A package with no distribution file carries the same purposes on itself. §8.2 shows only the file, and a package with no file has nowhere else to carry them.
  - SPDX 2.3 has no mapping in the guideline and gets nothing.

## Requirements

- **FR-001 (#1924)**: Under the profile, a component of D2 with no version MUST carry its file's modification time as its version (D3), marked by D4.
  - **Standards-native audit (Principle V), for C350:** the version itself is written natively (CycloneDX `version`, SPDX 2.3 `versionInfo`, SPDX 3 `software_packageVersion`). No format has a field saying how a version was determined, so the marker is a `waybill:` parity bridge, KEEP-NO-NATIVE. The audit is in `docs/reference/sbom-format-mapping.md`'s C350 row.
  - **The three properties need no `waybill:` key:** CycloneDX `bsi:component:*` are the guideline's own names (§8.2), and SPDX 3 `software_additionalPurpose` is native.
- **FR-002 (#1907)**: Under the profile, every component of D5 MUST carry the three properties, in CycloneDX (D5) and SPDX 3 (D6).
- **FR-003**: Without the profile, no document MAY change.
- **FR-004**: No other document MAY change, except as predicted before the suite and the corpus run.

## Success Criteria

- **SC-001**: Each probe tree behaves as FR-001 and FR-002 say under the profile (`measurements/after.md`), and is byte-identical to the base without it.
- **SC-002**: Every committed document, corpus golden and quality target changes only as predicted, and no document scanned without the profile changes.
- **SC-003**: Each decision point fails a test when it is removed.

## Assumptions

- A Go binary's BuildInfo, a cargo-auditable section and an ELF package note are the embedded package records the scan reads today. A binary from which none was read is `unstructured`, even if it holds metadata waybill does not read.

## Out of scope

- #1921 (VEX statements), spec 2018. #1926 (every delivered executable file as a component), #1922, #1923 and #1908.
- A version for a package with no file (D2).
