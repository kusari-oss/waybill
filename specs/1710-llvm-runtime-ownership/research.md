# Research: LLVM toolchain runtimes owned by what ships them

All code facts are at `main` `02d303b1`. SDK facts are from the local sha256-verified copy (`measurements/base.md`).

## R1. Why an export set with no version record owns nothing

**Measured:** `installed_lib/resolve.rs::attach_exported_targets` groups exported-targets files by directory and finds the owning record with `package_record`:
1. a CMake version record (`<Pkg>ConfigVersion.cmake`) in the same directory;
2. otherwise a same-prefix record whose name is the directory's lowercased name.

With neither, every shipped location counts as `no-package-version` (C225; 7 on the SDK), and nothing is attributed. OpenMP's `lib/llvm/lib/cmake/openmp` (`openmpTargets*.cmake`, no version file) is one such set.

**Decision (clarification Q1, answer A):** when an export set has no record, and at least one of its locations ships, make a **versionless package** for it:
- **Name:** the directory's lowercased name, the same name `package_record`'s second rule looks for. Here that gives `openmp`.
- **PURL:** `pkg:generic/<name>`, with no version.
- **C197:** `waybill:version-absence` = `not-declared`, spec 1618's value for a CMake package that declares no version.
- **C55:** `waybill:source-mechanism` = a new value `cmake-package-config` (R5).
- **Attribution:** its shipped locations attribute to it as a record's do.
- **Counting:** `no-package-version` keeps counting locations with no package of either kind (now zero where a versionless one is made), plus a new count of locations attached to versionless packages (R6).

**Two guards, measured on the SDK at T005** (the seven `no-package-version` locations are in five directories):
- **A version file the reader does not recognise.** `lib/cmake/mxDataGenerator` has `mxDataGeneratorConfig-version.cmake` (0.1.0), a name CMake reads for `mxDataGeneratorConfig.cmake`. `lib/cmake/rocprofiler-systems` has `rocprofiler-systems-version.cmake` (1.7.0). Both declare a version that `classify_name` does not read. Making them versionless would replace a declared version with "not declared". **Rule:** no versionless package in a directory holding any file whose name ends `version.cmake` (case-insensitive); such locations count as `version-file-present` (renamed at T017 from `unread-version-file`: the guard also covers a recognised version file whose version is computed, `installed_lib_targets.rs` `waybill-fixture-c`). Recognising those names is a separate fix.
- **A versioned record of the same name elsewhere.** `amd-dbgapi` and `utf8_range` have versioned pkg-config records (`amd-dbgapi@0.80.0`, `utf8_range@1.0`) that already own the same files. A versionless twin would duplicate a known package. **Rule:** no versionless package when a versioned record of the same lowercase name exists anywhere in the scan; such locations count as `named-by-versioned-record`.

**On the SDK that leaves `openmp`** (`libomp.so`). Plus `amddevicelibs` from R2.

**Alternatives rejected** (clarification Q1): versioning it from the neighbouring `llvm` record, or attributing it to the TheRock submodule by install location.

## R2. Hand-written configs that name their files

**Measured:** `lib/llvm/lib/cmake/AMDDeviceLibs/AMDDeviceLibsConfig.cmake` (232 lines):
- it derives `AMD_DEVICE_LIBS_PREFIX` with `get_filename_component(<VAR> "${CMAKE_CURRENT_LIST_FILE}" PATH)` and three `get_filename_component(<VAR> "${<VAR>}" PATH)`;
- it then declares 70 `add_library(<t> STATIC IMPORTED)` with `IMPORTED_LOCATION "${AMD_DEVICE_LIBS_PREFIX}/amdgcn/bitcode/<f>.bc"`.

All 70 files ship. The second copy at `lib/cmake/AMDDeviceLibs/AMDDeviceLibsConfig.cmake` differs and names no location. `targets::parse` recognises only the variable `_IMPORT_PREFIX`, and `targets::classify` only `*Targets*`/`*Exports*` file names, so neither file is read.

**Decision:**
- **Files:** the walker also matches `<Pkg>Config.cmake` and `<pkg>-config.cmake` (`installed_lib::wanted_metadata`).
- **Parsing:** `targets::parse` generalises from `_IMPORT_PREFIX` to the variable whose derivation starts from `${CMAKE_CURRENT_LIST_FILE}` with `PATH`, counting its raises. A location resolves only when it begins `${<that variable>}/`. A location using any other variable is `unresolved-location`, as today.
- **Generated config files** (`configure_package_config_file`) use `PACKAGE_PREFIX_DIR` with `${CMAKE_CURRENT_LIST_DIR}/../..` and `ABSOLUTE`, a different form, and normally contain no `IMPORTED_LOCATION`. They yield nothing, so they cost one bounded read each (`MAX_FILE_BYTES` 1 MiB, as today).
- **Ownership:** a config's locations go through the same per-directory path as exported targets (R1). `AMDDeviceLibs` has no version record, so it becomes the versionless package `pkg:generic/amddevicelibs`. A config beside a version record attributes to that record, as an export set does.
- **The test** is the text form, never the file's name alone. A `Config.cmake` without the derivation reads as nothing.

## R3. Reading a static library's paths: which bytes

**Measured:**
- `binary/scan.rs::collect_string_region` reads an ELF binary's `.rodata` and `.data.rel.ro`, capped at 16 MB. That is the "string region" spec 1534's paths come from, never debug sections.
- `strings` finds `compiler/amd-llvm/…` source paths in 54 of the unowned static runtimes' bytes, but raw bytes include debug sections, which a shared library's rule never reads. Example: `libclang_rt.ubsan_minimal-x86_64.so` is not attributed because its one path is in `.debug_str`, outside its string region.
- A hand probe of where those paths sit per section was unreliable: an `objdump` hex dump splits strings across lines. The count comes from the implementation instead (task T00x).

**Decision:**
- **What is read:** a static library is read **member by member**, taking each ELF member's `.rodata*` sections (object files keep strings in `.rodata.str1.1` and similar, which the linker merges into `.rodata`) and `.data.rel.ro*`. That is exactly what the linked library's string region would hold. Debug sections are never read.
- **How:** with `object::read::archive::ArchiveFile` over `object::ReadCache<File>`, so a 1.76 GB archive (`lib/libdevice_conv_operations.a`) is read only where member headers and those sections are, not whole. Total region capped as for a binary.
- **#1534 is kept:** no member is extracted and no member becomes a component. Members are read in place for their strings, as a binary's sections are.
- **Thin archives** (`!<thin>`) store no member data and yield no region.

**SC-002's 54 is an upper bound** (raw bytes). The count under this rule is predicted, then measured, in tasks.

**Alternatives rejected:** raw-byte scanning of the archive. It sees debug-info paths a shared library's rule never sees, so the same code would be attributed differently as `.a` and `.so`, against FR-004.

## R4. One pass over each static library

**Measured:** spec 1709 hashes each static library in parallel (`binary/mod.rs::hash_files`, up to 8 threads). That is 4.26 GiB on the SDK, about 4.7 s of discovery time.

**Decision:** the same per-file worker hashes the file (streamed) and reads its region (R3), reusing the thread pool. The region read seeks within the already-open file. The cost is measured with spec 1709's `sdk_timing.sh` (3 runs each, alternating).

## R5a. A search the tree makes for a versionless package (found at T004)

An in-tree `find_package(<Name>)` that nothing answers already yields a versionless `pkg:generic/<name>` component (C55 `cmake-find-package`) with the searching project's edge to it. A versionless package for the same name has the same PURL, so the two are one component after deduplication: the search's edge, and the files' edges, meet on it. Test-package export sets already declare their files test payload before any record is found (`attach_exported_targets`), so only the new package component's own scope is new.

## R5. Where `cmake-package-version` is matched

A versionless package needs a C55 value. `cmake-package-version` would be untrue, because the record comes from a config or targets file, not a version file. A new value, **`cmake-package-config`**, is added, and every production site matching the old value is decided:

| Site | What it does | Includes `cmake-package-config`? |
|---|---|---|
| `installed_lib/mod.rs:44` (`RecordKind::source_mechanism`) | the value's single writer | a new kind, `RecordKind::CmakeConfig` |
| `installed_lib/resolve.rs::add_file_package_edges` (`record_purl` filter) | which components can be a file's owner | **yes** (the edge, FR-002) |
| `test_scope.rs:237` | records named as test packages scope their files | **yes**: a test package is one whatever its version |
| `cmake_search_pair.rs:179` | pairs a `find_package` with an installed record | **yes**: the SDK's in-tree searches for `AMDDeviceLibs` and `openmp` (C243 `in-tree`) then pair. Each change is predicted. |
| `cmake_link_attach.rs:56` | maps the mechanism to a record kind for link attachment | **yes**, to the new kind |
| `library_identity.rs:29` (`RECORD_MECHANISMS`) | reconciles a library's identity with a same-named record's `name@version` | **no**: it needs a version |
| `therock/join.rs:87` | merges a submodule into the one record that owns all its binaries, and gives records a source | **no**: the config carries no source-path evidence tying it to a submodule (clarification Q1 rejected attribution by install location) |

Every match is exhaustive on `RecordKind` in Rust (Principle IV). The string comparisons above are listed so that none is missed.

## R6. Recording the counts (FR-006)

- **C225 `exported-targets`** gains `versionless` (locations attached to a versionless package). `no-package-version` keeps its meaning: shipped locations with no package of either kind.
- **C225** gains a sibling key **`package-config`**: `{read, locations, attached, versionless, not-shipped, unresolved-location}` for hand-written configs. It is present only when at least one config with a self-derived prefix was read, so trees without one keep C225 byte-identical (`image-postgres16`, the only corpus golden carrying C225, reads two OS-owned CMake files and no export sets).
- **C225 `embedded-paths`** already counts `read`, `with-paths`, `attributed`, `submodule`, … over binaries. Static libraries join those counts. A new key, `static-libraries`, gives how many of `read` were static libraries.

No new C-row: all of these live inside C225's existing JSON value. The mapping doc's C225 text is extended.

## R7. Bundled trees from static libraries (clarification Q2)

Spec 1534's bundled-tree components (`entry::bundled_tree_to_entry`) are emitted for a static library exactly as for a shared one, nested under it (`parent_purl`). Spec 1687's nested trees and aliases apply unchanged. On the SDK, the static libraries are predicted to yield a number of new bundled-tree components, counted before the run (rdc's gRPC archives are the likely source).

## R8. Agent context

CLAUDE.md is written by hand at close-out.
