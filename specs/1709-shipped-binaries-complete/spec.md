# Feature Specification: Shipped binaries and libraries, present, linked and listed once

**Feature Branch**: `1709-shipped-binaries-complete`
**Created**: 2026-12-08
**Status**: Draft
**Input**: #1915, #1916, #1917. Every shipped binary and library is present in the SBOM, linked to what it loads, and listed once.

## Context

An installed C/C++ tree's SBOM is mostly its binaries. Measured on the ROCm SDK nightly (gfx1150 `7.14.0a20260612`, 39,732 files) at `main` `3d943fbc`, every ELF file in the tree is already a component. Three things around them are wrong.

**1. Stand-ins for shipped libraries (#1915).**
- **What happens:** when spec 1681's in-tree resolution misses a needed library, waybill emits a versionless, name-only stand-in, even when the library ships. That resolution looks in the standard library directories, then in the binary's own RUNPATH/RPATH with `$ORIGIN`.
- **Measured:** 24 components carry `waybill:evidence-kind = dynamic-linkage`.
  - **12 of them ship in the tree:** `libLLVM.so.23.0git`, `libomp.so` and `libomptarget.so.23.0git` in `lib/llvm/lib/`, and nine `librocm_sysdeps_*` in `lib/rocm_sysdeps/lib/` (12, not 11, as first written: re-measured in T002). Each appears twice (the file, and the stand-in), and the 25 binaries linking them have no edge to the real file.
  - **The other 12 are genuinely external** (`libc`, `libstdc++`, `libgcc_s`, `libnuma`, `libgfortran`, …).
- **Why the RUNPATH misses** (from `waybill:elf-runpath`):
  - **The wrong directory:** `bin/hipify-clang` has `$ORIGIN/../lib`, but the library is in `lib/llvm/lib`; the `rocpd` Python modules have the same problem.
  - **A path that doesn't exist** from the binary's directory: `rocprofiler-sdk` unit tests.
  - **Build-machine paths:** `/home/runner/_work/TheRock/…`.
- **The loader still finds them:** once any loaded object provides a soname, later `DT_NEEDED` entries for that soname are satisfied by it.

**2. Static archives no package lists (#1916).**
- **What happens:** a static archive appears only as a source file of an installed package's record (CMake exported targets, pkg-config) that lists it.
- **Measured:** of 822 archives (4.58 GB), 758 are listed, and **64 (0.11 GB) appear in no form**:
  - 61 are LLVM's runtimes in `lib/llvm`: compiler-rt builtins, `libc++`, `libc++abi`, LLVM `libc`/`libm`, and the OpenMP device runtime;
  - 3 are in `lib/rocm_sysdeps/lib`.
- **A control:** scanning a single archive on its own, including one the full SBOM lists, gives no component.
- **#1534 does not apply:** it decided not to *open* archives, because their contents are identified elsewhere. This spec is about the archives themselves.

**3. Identical copies (#1917).**
- **What happens:** spec 1681 folds **symlinks** into one component with several paths. Copies with identical bytes, but separate inodes, are separate components.
- **Measured:** **36 file hashes appear as 79 components.** Examples are libunwind's version-name chains in `lib/rocprofiler-systems/`, and `bzip2`/`bunzip2`/`bzcat`.
- **All in one directory:** in all 36 groups, every copy is in the same directory (measured; 0 groups span directories). Same-named copies in different directories are already one component today, because they share a package URL (found at T004), so they never appear as shared hashes.

**Out of scope:**
- **Who owns the LLVM runtimes,** and the LLVM toolchain's ownership generally (#1914). The pinned `llvm-project` commit inside them is a compiler stamp, also present in `librocblas.so`, `libamdhip64.so` and `librocsparse.so`, so it is not ownership evidence.
- **Opening archives** (#1534).

## Clarifications

### Session 2026-12-08

- Q: Do static archives a package record already lists also become components? → A: Yes. Every archive is a file component, and a listed one also gets an edge to its package, as ELF files a record lists do.
- Q: When several shipped files carry one `DT_SONAME`, do identical copies count as one? → A: Yes. Ambiguity counts distinct contents: identical copies with one `DT_SONAME` are one candidate. Only different files with one soname are ambiguous.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A shipped library is one component, linked from what loads it (Priority: P1)

A consumer reading the SDK's SBOM finds each shipped library once, and an edge to it from every binary that loads it. A name-only stand-in remains only when the library truly is not in the tree.

**Why this priority**: A stand-in duplicates a real component and hides the dependency. A vulnerability in `libLLVM.so.23.0git` reaches `bin/hipify-clang` only through an edge.

**Independent Test**: Synthetic trees whose binaries' RUNPATHs miss a shipped library, and others where the library is absent or ambiguous. Read the edges and the stand-ins.

**Acceptance Scenarios**:

1. **Given** a binary needing `libwaybill-fixture.so.1`, whose RUNPATH does not lead to it, and one shipped file whose own `DT_SONAME` is `libwaybill-fixture.so.1`, **When** scanned, **Then** the binary has a runtime edge to that file's component, and no stand-in exists.
2. **Given** a needed soname that no shipped file carries, **When** scanned, **Then** the stand-in remains as today.
3. **Given** two shipped files with the same `DT_SONAME` and different bytes (an ambiguous soname), **When** scanned, **Then** the stand-in remains, and the reason (ambiguous) is recorded.
6. **Given** identical copies of one library, each declaring the same `DT_SONAME`, **When** a binary needs that soname and its RUNPATH misses, **Then** it resolves to the one folded component (US3), not to "ambiguous".
4. **Given** a binary whose RUNPATH does find the library, **When** scanned, **Then** nothing changes (spec 1681's resolution is unchanged).
5. **Given** a build-machine RUNPATH (`/home/…`), **When** scanned, **Then** it is never followed outside the scan root, and the soname rule applies.

---

### User Story 2 - Every static archive is present (Priority: P1)

A consumer finds every static archive the tree ships as a component with its hash, whether or not a package record lists it.

**Why this priority**: Archives no record lists, such as LLVM's C++ runtime and compiler-rt, are linked into programs built with this tree. With no component, nothing can be matched to them.

**Independent Test**: A synthetic tree with an archive no record lists, and one a record lists.

**Acceptance Scenarios**:

1. **Given** an archive no record lists, **When** scanned, **Then** it is a file component with its SHA-256, path and archive role, like an unowned ELF file.
2. **Given** an archive a package record lists, **When** scanned, **Then** it is a file component too, with an edge to that record's package (as spec 1705 gives the ELF files a record lists), and the record still lists it.
3. **Given** a tree with no static archive, **When** scanned, **Then** the document is byte-identical.
4. **Given** an archive inside an opened outer archive (spec 1683), **When** scanned, **Then** it is treated the same way, under its `<archive>!/<member>` path.

---

### User Story 3 - One file, one component (Priority: P2)

A consumer finds a file shipped under several names, as separate copies with identical bytes, once, with all its paths. This is what spec 1681 already does for symlinks.

**Why this priority**: 43 extra components inflate counts and any per-component work (scanning, review), but hide nothing.

**Independent Test**: Synthetic copies in one directory, and in two.

**Acceptance Scenarios**:

1. **Given** three copies with identical bytes in one directory, **When** scanned, **Then** there is one component listing all three paths, named as spec 1681 names a symlink chain.
2. **Given** identical copies in **different** directories, **When** scanned, **Then** same-named ones are one component, as today (one package URL), and differently named ones stay separate (none measured; see Assumptions).
3. **Given** a copy and a symlink to it in one directory, **When** scanned, **Then** one component holds every path.

### Edge Cases

- **A soname shared by a shipped library and a different test build** (two files with one `DT_SONAME` and different bytes): ambiguous, so not resolved. The count of ambiguous sonames is recorded. Identical copies are not ambiguous (clarified).
- **A file whose `DT_SONAME` differs from its file name:** resolution uses the `DT_SONAME`, never the file name.
- **A needed library already resolved by RUNPATH to a different file than the soname rule would pick:** RUNPATH wins, because it is the loader's first choice.
- **A static archive that is actually a thin archive or empty:** it is still a file component, with its hash. It is not opened.
- **Copies that differ only in executable bits:** fold if the bytes are identical (the content is the same).
- **An archive also opened as a nested archive (spec 1683, `.tar` family):** unchanged. `ar` archives are not opened (#1534).
- **Debian and opkg packages are `ar` files too** (`.deb`, `.ipk`: an `ar` with a `debian-binary` member, found while implementing). They are not static libraries, and keep today's handling by their own readers. The test is the `debian-binary` member inside the file, never the extension.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: When the standard directories and the binary's own RUNPATH/RPATH do not resolve a `DT_NEEDED` entry, it MUST resolve to the one shipped content whose own `DT_SONAME` equals it, counting identical copies as one. When none, or several different contents, do, it MUST stay unresolved, as today. An `ambiguous` stand-in MUST say so on the component. A `not-shipped` stand-in keeps today's form, with no annotation, so external-library stand-ins stay byte-identical (FR-008). Both outcomes are counted in the scan's summary (FR-009).
- **FR-002**: A resolved entry MUST give the same runtime edge as spec 1681's resolution, and MUST NOT leave a stand-in for that soname when every binary needing it is resolved.
- **FR-003**: RUNPATH entries outside the scan root (absolute build-machine paths) MUST NOT be followed.
- **FR-004**: Every static archive in the tree MUST be a file component with its SHA-256, path and an archive role. One that a package record lists MUST carry the same file-to-package edge as an ELF file the record lists.
- **FR-005**: Archives MUST NOT be opened (#1534 stands).
- **FR-006**: Differently named copies with identical bytes in one directory MUST be one component listing every path, as symlink aliases are (spec 1681). Same-named copies are already one component wherever they are, because they share a package URL (measured at T004), and stay so. Differently named copies in different directories stay separate.
- **FR-007**: Every change MUST be identical in CycloneDX, SPDX 2.3 and SPDX 3.
- **FR-008**: A tree with none of these shapes MUST be byte-identical.
- **FR-009**: Counts MUST be recorded in a document-scope or log record, so the effect is observable: sonames resolved, sonames ambiguous, archives added and copies folded. The plan decides which record, by the native-fields audit (Principle V).
- **FR-010**: Measurement on the SDK runs on the local, sha256-verified copy (approved 2026-12-08) or in the fixture repository's CI. Only counts are committed. Tests use synthetic `waybill-fixture-*` ELF and archive fixtures.
- **FR-011**: No new Cargo dependencies.
- **FR-012**: Native-fields audit (Principle V):
  - **Native fields:** archives and edges use native fields, namely the component type (`library`), hashes, and dependency relationships. Copies use the existing multi-path form.
  - **The only `waybill:` addition** is `waybill:soname-resolution`, on ambiguous stand-ins, because no format has a field for why a dependency is unresolved.
  - **Counts** go to the scan's log summary, not the document.

### Key Entities

- **Needed library:** a `DT_NEEDED` entry of a binary.
- **Shipped soname:** the `DT_SONAME` a shipped ELF file declares about itself.
- **Static archive:** a file beginning with the `ar` magic (`!<arch>\n` or `!<thin>\n`) that holds no `debian-binary` member. It is recognised by content, never by its `.a` name. An `ar` with a `debian-binary` member is a package file (`.deb`, `.ipk`), not a library.
- **Identical copies:** files in one directory with identical bytes and separate inodes.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the ROCm SDK, the 12 shipped libraries have no stand-in, and the 25 binaries have an edge to the shipped file, unless a soname is measured ambiguous. Predicted before the run, then measured.
- **SC-002**: On the ROCm SDK, all 822 static archives are components: 64 newly present, and 758 that become components. Each listed archive whose records meet spec 1705's single-version rule gets an edge to its package. The number with an edge is predicted, then measured.
- **SC-003**: On the ROCm SDK, the 79 components sharing 36 hashes become 36.
- **SC-004**: Genuinely external libraries (the 12 not shipped) are unchanged.
- **SC-005**: Committed goldens: only predicted documents change (any corpus target shipping static archives, stand-ins or copies), with the change predicted per file before regenerating.
- **SC-006**: A mutation that restores any of the three defects is caught by a test.

## Assumptions

- **Same-directory folding:** chosen because every measured copy group is in one directory. Copies across directories may belong to different packages, and none was measured, so they stay separate until measured.
- **Listed archives become components too** (US2 scenario 2; clarified). This gives them an edge to their package, which they lack as source files. The SDK document grows by about 822 components. The plan measures the size cost before implementing.
- **Soname matching is the loader's own rule:** a loaded object's `DT_SONAME` satisfies a later `DT_NEEDED`. It is evidence inside the file, not a name guess.
- **No ownership of the LLVM runtimes or toolchain here** (#1914).
