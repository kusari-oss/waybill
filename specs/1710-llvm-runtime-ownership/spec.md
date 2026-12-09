# Feature Specification: LLVM toolchain runtimes owned by what ships them

**Feature Branch**: `1710-llvm-runtime-ownership`
**Created**: 2026-12-08
**Status**: Draft
**Input**: #1914 (LLVM's share), #1807 (device-library bitcode). LLVM's runtimes in an installed tree are tied to the package or source that ships them, by evidence in the tree, not by directory name.

## Context

Measured on the ROCm SDK nightly (gfx1150 `7.14.0a20260612`) at `main` `02d303b1`, after spec 1709 (`measurements/base.md`).

**Where `lib/llvm` stands.**
- There are 845 binary components under `lib/llvm`.
- **703 have an edge to an LLVM CMake record** (`mlir`, `llvm`, `clang`, `flang`, `lld`, all `23.0.0git`). This is mostly because spec 1709 made static libraries components, and the records list them.
- Of the 142 without an edge, **13 are already attributed**: OpenMP's four shared libraries and nine compiler-rt shared libraries carry `compiler/amd-llvm/` source paths. Spec 1705's join therefore lists them on the TheRock `llvm-project` submodule component.

**What remains, by the evidence each carries:**

1. **Device-library bitcode, 64 components (70 files).**
   - **The evidence:** `lib/llvm/lib/cmake/AMDDeviceLibs/AMDDeviceLibsConfig.cmake` names every one of the 70 files as `IMPORTED_LOCATION`, under its own prefix variable (`AMD_DEVICE_LIBS_PREFIX`, derived four directories up from the file).
   - **Why it doesn't count today:** the file is hand-written, not a CMake-generated exported-targets file, so spec 1532 does not read it. It also states no version.
   - **Nothing else:** the bitcode itself carries only the compiler stamp.
2. **Static runtimes, 60 components (61 files).**
   - **The evidence:** 54 of the files carry the same `compiler/amd-llvm/…` source-file paths in their bytes that attribute their shared counterparts: compiler-rt builtins and sanitizers, `libc++abi.a`, the OpenMP and device runtimes.
   - **Why it doesn't count today:** spec 1709 records a static library without reading its contents, so the path evidence is never read.
   - **The other 7 files** carry no source-file path.
3. **Five with no usable evidence:**
   - three programs (`clang-build-select-link`, `llvm-omp-kernel-replay`, `llvm-offload-device-info`): no paths;
   - `libunwind.so`: only source *headers*, which spec 1534 deliberately does not treat as attribution;
   - `libclang_rt.ubsan_minimal-x86_64.so`: its one source path is in `.debug_str`, outside the string region the rule reads, so it is correctly not attributed (research R3).

**Traps found while measuring** (they must not become evidence):
- **The compiler stamp:** "AMD clang version 23.0.0git (…llvm-project.git 52226beb…)" is in every LLVM runtime and in non-LLVM libraries such as `librocblas.so`. It names the compiler, not the owner (#1914).
- **The OpenMP interface version:** `libomp.so` says "LLVM OMP version: 5.0.20140926", the interface version, not a release.
- **A directory name:** clang's resource directory (`lib/clang/23/`) is not needed as evidence, because the compiler-rt files carry source paths of their own. Using the directory name would be a guess.

## Clarifications

### Session 2026-12-08

- Q: A CMake package that names its files but states no version (`AMDDeviceLibs`; also OpenMP's `openmp`, which names `libomp.so`): what owns those files? → A: (a) a versionless package for that CMake package name, owning the files it names, with its missing version explained. No version is taken from a neighbouring record or the compiler stamp, and nothing is attributed to a submodule by install location.
- Q: Reading a static library's embedded paths: attribution only, or also spec 1534's bundled-tree components for vendored code it carries? → A: All of spec 1534's rules, bundled-tree components included, exactly as for a shared library.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Device-library bitcode has an owner (Priority: P1)

A consumer of the SDK's SBOM sees the 70 device-library bitcode files tied to the package that declares them, instead of 64 unowned components.

**Why this priority**: These files are about half of what remains unowned under `lib/llvm`. Their owner declares them file by file in a file the tree ships.

**Independent Test**: A synthetic tree with a hand-written CMake config that names bitcode files under its own prefix variable. Each named, shipped file gets the owner. A file it doesn't name gets none.

**Acceptance Scenarios**:

1. **Given** a hand-written CMake config that derives a prefix from its own location and names files as `IMPORTED_LOCATION` under that prefix, **When** scanned, **Then** a versionless package for it exists, and each named file that ships depends on it, in all three formats.
2. **Given** a named file that does not ship, **When** scanned, **Then** it is counted as not shipped, as spec 1532 does, and nothing is invented.
3. **Given** a location using a variable the file never sets, **When** scanned, **Then** that location is unresolved and counted, never guessed.
4. **Given** a tree without such a file, **When** scanned, **Then** output is byte-identical to the base.

---

### User Story 2 - Static runtimes are attributed by the source paths they carry (Priority: P1)

A static runtime that carries the same source-path evidence as its shared counterpart gets the same attribution: compiler-rt, `libc++abi`, and the OpenMP and device runtimes, to the `llvm-project` submodule component.

**Why this priority**: 54 files, about 40% of what remains. The evidence is already accepted for shared libraries; only the reading is missing.

**Independent Test**: A synthetic static library whose bytes carry source-file paths under a TheRock submodule path is attributed to that submodule. One carrying only header paths, or none, is not.

**Acceptance Scenarios**:

1. **Given** a static library whose bytes contain source-file paths under a submodule's path, **When** scanned with a TheRock manifest, **Then** it is attributed to that submodule exactly as a shared library with the same paths is.
2. **Given** a static library carrying only header paths, or no paths, **When** scanned, **Then** it is not attributed.
3. **Given** any static library, **When** scanned, **Then** no member is extracted, and no component is made for a member (#1534 unchanged).
4. **Given** a static library whose paths name vendored code (for example `third_party/<x>/…`), **When** scanned, **Then** a bundled-tree component for it is nested under the static library, exactly as under a shared library with the same paths.
5. **Given** a tree without TheRock's manifest, **When** scanned, **Then** spec 1534's rules apply to static libraries as they do to shared ones. The change is predicted per committed golden before regenerating.

---

### User Story 3 - What has no evidence says so (Priority: P3)

The five LLVM files with no usable evidence stay unowned, and the document already says why (`unowned-binary`). No directory-name or compiler-stamp rule is added for them.

**Why this priority**: It prevents a guess from filling the gap. It needs only a test that pins the traps.

**Independent Test**: Synthetic files carrying only the compiler stamp, only an interface version, or sitting in a `lib/clang/<n>/` directory are not attributed by any of those.

**Acceptance Scenarios**:

1. **Given** a library whose only LLVM evidence is the compiler stamp, **When** scanned, **Then** it is not attributed to LLVM.
2. **Given** a file in `lib/clang/<major>/lib/<target>/` with no source paths, **When** scanned, **Then** the directory does not attribute it.

---

### Edge Cases

- **The same file named by a hand-written config and by an exported-targets file:** both name the same file; one owner per spec 1705's single-version rule, or none if they disagree.
- **A hand-written config whose prefix climbs out of the scan root:** its locations are unresolved, never resolved outside the root.
- **Identical bitcode copies** (6 pairs on the SDK, folded by spec 1709): the folded component is attributed once, with all its paths.
- **A static library whose paths name two submodules:** spec 1705's rule for shared libraries applies unchanged (one owner or none).
- **A very large static library** (the largest on the SDK is 1.76 GB, `lib/libdevice_conv_operations.a`): only member headers and the read sections are touched, through a read cache, and the region is capped at 16 MB as a binary's is (research R3). The 500 MB binary size limit does not apply, since the library is not loaded whole. The cost is measured.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The scan MUST read `IMPORTED_LOCATION` entries in CMake package config files that derive their own prefix from their location (`get_filename_component(<VAR> "${CMAKE_CURRENT_LIST_FILE}" PATH)`, repeated), not only in generated exported-targets files. A location using any other variable is unresolved and counted.
- **FR-002**: Each shipped file such a config names MUST be tied to the declaring CMake package:
  - **The package:** a versionless component named after the directory holding the declaring files, lowercased, which is the name `find_package` and spec 1532's record lookup already use (`pkg:generic/<name>`). Its missing version is explained by C197 (`waybill:version-absence` `not-declared`).
  - **The tie:** an edge from each named file's component to it. Spec 1705's single-version rule gains its versionless case: a file all of whose declaring records are this one versionless package depends on it. A file also listed by a versioned record keeps today's rule.
  - **No version is inferred:** none is taken from a neighbouring record, a soname or the compiler stamp.
  - **Unversioned exported targets:** the same applies to an exported-targets package with no version file (OpenMP's `openmp`, which names `libomp.so`). Today those locations count in C225 `exported-targets.no-package-version`.
- **FR-003**: Static libraries MUST be read for embedded source paths, the evidence spec 1534 reads in shared libraries and programs. What is read is each ELF member's read-only string sections (`.rodata*`, `.data.rel.ro*`), the sections a linked library's string region is made of, never debug sections (research R3). No member is extracted, and no member becomes a component (#1534).
- **FR-004**: A static library's path evidence MUST be judged by the same rules as a binary's: source files attribute; headers alone (`header-only`) and toolchain paths do not. Every consequence those rules have for a shared library applies unchanged:
  - spec 1705's TheRock join (submodule attribution);
  - spec 1534's attribution to installed records;
  - spec 1534's bundled-tree components for vendored code the library carries, nested under the static library as under a shared one (clarified).
- **FR-005**: The compiler stamp, the OpenMP interface version and a resource-directory name MUST NOT attribute a file (FR-005 is pinned by tests).
- **FR-006**: Counts MUST be recorded where the existing coverage rows record them: configs read, locations resolved, unresolved and not shipped (C225's exported-targets counts or a sibling key), and static libraries read for paths and attributed (C225 `embedded-paths`).
- **FR-007**: Trees without a hand-written config, and without static libraries carrying paths, MUST produce byte-identical output. Every committed golden that changes MUST be predicted per file before regenerating.
- **FR-008**: No new Cargo dependency.
- **FR-009**: The SDK is measured on the local sha256-verified copy or in fixture CI. Only counts are committed.
- **FR-010**: Standards-native fields first (Principle V): ownership uses the existing native forms (dependency edges, or spec 1705's attribution listing). A new `waybill:` annotation is added only if the clarification needs one, with its C-row and extractors.

### Key Entities

- **Declaring config:** a hand-written CMake package config naming shipped files under a prefix derived from its own location. It has a package name and, possibly, no version.
- **Static library path evidence:** the source-file paths in a static library's members' read-only string sections, judged as spec 1534 judges a binary's.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the ROCm SDK, the 64 device-library bitcode components (70 files) depend on a versionless `amddevicelibs` package, and `libomp.so` also depends on a versionless `openmp` package. The predictions are recorded before the run.
- **SC-002**: On the ROCm SDK, the static runtimes whose members' read-only string sections carry source-file paths are attributed to `llvm-project`, and the others are not. At most 54: that count is over raw bytes, debug sections included, which the rule does not read (research R3). The count under the rule is predicted before the run. The bundled-tree components the SDK's static libraries newly yield (across all 820, not only LLVM's) are predicted and counted before the run.
- **SC-003**: The five LLVM files with no usable evidence stay unowned. No file is attributed by the compiler stamp, the interface version or a directory name (tests, and the SDK count).
- **SC-004**: Output is byte-identical on trees with none of these shapes; the corpus run confirms it, or matches per-file predictions.
- **SC-005**: Scan time on the SDK stays within the base's own run-to-run spread (3 runs each), or the added cost is measured and stated.

## Assumptions

- **Reading a static library's members in place does not open it** in #1534's sense. #1534 decided not to extract archive members and identify their contents as components. Reading a member's read-only string sections where they lie, as a binary's sections are read, extracts nothing.
- **Existing rules reach the new packages** (research R5): a `find_package(<Name>)` in the tree pairs with a versionless package as with a record (spec 1543's search pairing), so the tree's consumers gain edges to it. Its files are test-scoped when it is a test package (spec 1533), and link attachment reaches it. Library-identity reconciliation (it needs a version) and the TheRock join (no source-path evidence ties a config to a submodule) do not. On the SDK, the tree's in-tree searches for `AMDDeviceLibs` and `openmp` are predicted to pair.
- **Attribution keeps spec 1705's representation:** a submodule lists the binaries attributed to it. Turning those listings into dependency edges is a separate question.
- **The 7 static files and 5 others without evidence** stay as they are. Who owns LLVM's toolchain programs that no record lists is a later batch.
- **Out of scope:** the about 27 product programs in `bin/`; other packages' GPU code objects (#1807's remainder: rocBLAS, hipBLASLt, rocrtst); the about 219 test, example and benchmark programs in `bin/` (#1913).
