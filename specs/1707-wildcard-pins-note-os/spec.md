# Feature Specification: Wildcard pins and package-note OS, emitted truthfully

**Feature Branch**: `1707-wildcard-pins-note-os`
**Created**: 2026-12-08
**Status**: Draft
**Input**: #1898 and #1891. Two identity defects that put wrong data in front of a scanner, fixed together: a `requirements.txt` wildcard pin emitted as a version, and an ELF package note's OS read from a key its specification does not define.

## Context

Both defects produce a package URL that a vulnerability scanner reads with full confidence, and that is wrong.

**Wildcard pins (#1898).** PEP 440 gives `==` two meanings:
- `==2.0` is an exact version;
- `==2.*` is a prefix match, meaning any `2.x`. It names no single version.

`===` is a third operator ("arbitrary equality"), not an `==` pin. Today a `requirements.txt` line `aiohttp==3.13.*` becomes `pkg:pypi/aiohttp@3.13.*`, and the component looks pinned. #1767 fixed the same declaration in `pyproject.toml`, where it stays `unresolved`, but did so at that one caller. Two readers of one language now disagree on one declaration.

**Package-note OS (#1891).** An ELF `.note.package` names the package a binary came from. Its specification, UAPI.8 "Package Metadata for Executable Files", defines the OS as `os` ("typically corresponding to ID in os-release") and `osVersion` ("typically corresponding to VERSION_ID"). It defines no `distro` key, and says producers may add keys and parsers must not assume a fixed list. waybill reads `distro` and ignores `os`, so a Ubuntu note `{"type":"deb","os":"ubuntu",...}` becomes `pkg:deb/debian/...`. The namespace selects the advisory feed, so a Ubuntu package gets Debian's answers. The specification's own apk example writes `"os":"wolfi"`.

**Seen in a public tree** (a C++ monorepo's vendored files):
- 16 components such as `pkg:pypi/aiohttp@3.13.*`, `pkg:pypi/pandas@2.*` and `pkg:pypi/torch@2.10.*`, from three `requirements.txt` files;
- one `pkg:deb/debian/glibc@2.41-6ubuntu1.2`, from statically linked test executables whose version string itself says Ubuntu.

**Committed documents carry neither defect.** Measured on this branch's base: across 237 committed CycloneDX documents (format, regression and corpus goldens), 0 components have a version containing `*` or starting with `=`, and 0 come from an ELF package note. The same query finds 16 and 1 on the public-tree document above, so the query works. The fix is therefore predicted to change no committed document.

## Clarifications

### Session 2026-12-08

- Q: When a note names its OS but has no `osVersion`, what `distro` qualifier does the package get? → A: The scan's `os-release` `VERSION_ID`, only when its `ID` matches the note's OS; otherwise no `distro` qualifier.
- Q: Does the same qualifier rule apply when the note's OS comes from the non-standard `distro` key? → A: Yes. The rule applies to the note's OS whichever key named it; a `distro`-only note keeps today's namespace, and its qualifier follows FR-005.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A wildcard declaration is not reported as a version (Priority: P1)

A consumer scanning a project that declares `name==2.*` in `requirements.txt` sees the package as unpinned. It is versionless and carries its declared range, as a ranged line (`>=2,<3`) in the same file already is. It is never reported at a version that does not exist.

**Why this priority**: A wildcard in the version field either fails to match anything or is read as a literal version. Both are wrong, silently.

**Independent Test**: Scan a synthetic `requirements.txt` holding each declaration shape and its `pyproject.toml` twin. Compare the emitted versions.

**Acceptance Scenarios**:

1. **Given** `waybill-fixture-a==3.13.*`, **When** scanned, **Then** the component has no version and no version in its package URL, and `waybill:requirement-ranges` records the declaration, as for `waybill-fixture-r>=2,<3` today (measured: `pkg:pypi/waybill-fixture-r`, empty version).
2. **Given** `waybill-fixture-d == 1.*` (spaces around the operator), **When** scanned, **Then** the same.
3. **Given** `waybill-fixture-e==1.0.*,!=1.0.3`, **When** scanned, **Then** the same.
4. **Given** `waybill-fixture-b===1.0`, **When** scanned, **Then** it is not treated as an `==` pin.
5. **Given** `waybill-fixture-c==2.0` (control), **When** scanned, **Then** the version is `2.0`, unchanged.
6. **Given** the same declarations in `requirements.txt` and in `pyproject.toml`, **When** both are scanned, **Then** both readers agree on which are exact pins: the same exact versions, and no version for every other shape.

---

### User Story 2 - A package note's OS names its namespace (Priority: P1)

A consumer scanning binaries that carry a `.note.package` gets each package under the OS the note names, so it is matched against that OS's advisories.

**Why this priority**: A wrong namespace sends the package to the wrong advisory feed. The answers look authoritative and are wrong.

**Independent Test**: Scan synthetic ELF files whose notes vary only in their OS keys. Read the namespace and the `distro` qualifier in all three formats.

**Acceptance Scenarios**:

1. **Given** a deb note with `"os":"ubuntu"`, **When** scanned, **Then** the package is `pkg:deb/ubuntu/...` in all three formats.
2. **Given** a note with `distro` only (no `os`), **When** scanned, **Then** `distro` names the namespace, as today, and its `distro` qualifier follows the same rule as for `os` (scenarios 5–7).
3. **Given** a note with both, disagreeing (`"os":"ubuntu"`, `"distro":"debian"`), **When** scanned, **Then** `os` wins.
4. **Given** a note with neither, **When** scanned, **Then** the result is what it is today: the scan's own `os-release`, then the per-type default.
5. **Given** a note with `os` and `osVersion`, **When** scanned, **Then** the `distro` qualifier is `<os>-<osVersion>`, taken from the note.
6. **Given** a note with `os` but no `osVersion`, scanned inside a tree whose `os-release` names a different OS, **When** scanned, **Then** the package has no `distro` qualifier.
7. **Given** a note with `os` but no `osVersion`, scanned inside a tree whose `os-release` `ID` is the same OS, **When** scanned, **Then** the qualifier is `<os>-<os-release VERSION_ID>`.
8. **Given** rpm and apk notes with `os` (e.g. `"os":"wolfi"`), **When** scanned, **Then** the same rules apply, with rpm's existing vendor normalisation.

### Edge Cases

- **Case and spacing:** `os` is matched as os-release `ID` is: trimmed and lowercased, as `distro` is today.
- **Empty values:** an empty `os` or `osVersion` is treated as absent.
- **Unknown keys** in the note (`appCpe`, `debugInfoUrl`, vendor keys) are ignored, as today.
- **Alpm notes:** the namespace stays `arch`. This spec does not change alpm.
- **Other wildcard callers:** every caller that asks whether a declaration is an `==` pin gets the same answer. No reader keeps its own filter.
- **A `*` anywhere else** (an extras marker, an environment marker after `;`) is not the version. Only the text after `==` decides.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A `requirements.txt` declaration whose `==` operand contains `*` MUST NOT produce a version. The component is versionless with its declared range recorded, as a ranged declaration is today.
- **FR-002**: `===` MUST NOT be treated as an `==` pin.
- **FR-003**: The rule deciding whether a declaration is an exact `==` pin MUST be one rule, shared by every caller (`requirements.txt` and `pyproject.toml` today). No caller may filter its result on its own.
- **FR-004**: An ELF package note's OS MUST be read from `os`. `distro` is read only when `os` is absent or empty.
- **FR-005**: When the note names its OS (from `os`, or from `distro` under FR-004), the `distro` qualifier MUST be `<os>-<osVersion>` from the note when `osVersion` is present. Without `osVersion`, it MUST be `<os>-<VERSION_ID>` from the scan's `os-release` only when that file's `ID` matches the note's OS (compared after the same normalisation as the namespace), and absent otherwise.
- **FR-006**: A note with neither `os` nor `distro` MUST keep today's behaviour exactly. A `distro`-only note keeps today's namespace; only its qualifier may change, and only when the scan's `os-release` names a different OS.
- **FR-007**: The change MUST apply to deb, rpm and apk notes alike, and leave alpm and other types unchanged.
- **FR-008**: The resulting package URL MUST be identical in CycloneDX, SPDX 2.3 and SPDX 3.
- **FR-009**: A document with neither defect MUST be byte-identical.
- **FR-010**: Fixtures MUST be synthetic (`waybill-fixture-*` names). No third-party binaries or files are committed.
- **FR-011**: No new Cargo dependencies.

### Key Entities

- **Exact pin**: a PEP 440 `==` operand naming one version, with no `*`. Everything else is a range.
- **Package note**: the JSON payload of an ELF `.note.package`, keyed as UAPI.8 defines it. `os` and `osVersion` identify the OS; `distro` is a non-standard key some producers may write.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Across every synthetic fixture and every committed document, no emitted version contains `*` or starts with `=`.
- **SC-002**: A note with `os` gets that OS as its namespace, in all three formats, for deb, rpm and apk.
- **SC-003**: Every committed golden is byte-identical, as measured above (predicted: no document carries either defect). A corpus run confirms it on all targets.
- **SC-004**: `requirements.txt` and `pyproject.toml` agree, for every declaration shape, on whether it is an exact pin and on the version when it is.
- **SC-005**: A mutation that restores either defect is caught by a test.

## Assumptions

- **Range treatment:** the versionless form is whatever `requirements.txt` already does for a range (`>=2,<3`). This spec adds no new annotation.
- **Versionless convention:** measured on this branch's base, a range is emitted as an empty version by `requirements.txt` (`pkg:pypi/waybill-fixture-r`) and as `unresolved` by `pyproject.toml` (`pkg:pypi/waybill-fixture-f@unresolved`). Each reader keeps its own convention, and a wildcard follows it. Whether the two should agree is a separate question.
- **Existing reason text:** a ranged `requirements.txt` line carries `waybill:unresolved-reason` reading "no version specifier in requirements.txt", which is inaccurate for a range. A wildcard will carry the same text. Correcting it is out of scope.
- **`osCpe` is out of scope.** The UAPI.8 page's own `readelf` example of a Fedora note carries `osCpe` (`cpe:/o:fedoraproject:fedora:40`) and no `os`. Deriving the OS from `osCpe` would help such notes, but is not part of #1891 and is not measured here. Filed as #1901.
- **`distro` stays as a fallback** because waybill's existing tests and possibly some producers use it. No producer writing it has been found.
- **No ROCm-specific behaviour.** Both defects are general, and the fix names no project.
