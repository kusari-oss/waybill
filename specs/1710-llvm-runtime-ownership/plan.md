# Implementation Plan: LLVM toolchain runtimes owned by what ships them

**Branch**: `1710-llvm-runtime-ownership` | **Date**: 2026-12-08 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1710-llvm-runtime-ownership/spec.md`

## Summary

Three changes. The first two are in the installed-library reader, the third in the binary tier:

1. **Versionless CMake packages** (R1, clarification Q1). An export set or hand-written config that names shipped files, with no version record beside it, becomes `pkg:generic/<name>` with C197 `not-declared` and C55 `cmake-package-config`. Its files depend on it.
2. **Hand-written configs** (R2). `<Pkg>Config.cmake` / `<pkg>-config.cmake` files that derive their own prefix from `${CMAKE_CURRENT_LIST_FILE}` are read for `IMPORTED_LOCATION`, as exported-targets files are. This reaches `AMDDeviceLibs`' 70 bitcode files.
3. **Static libraries' paths** (R3, R4, R7, clarification Q2). Each static library's ELF members are read in place for the same read-only string sections a linked library's region holds. The finding goes through spec 1534's and 1705's rules unchanged, bundled trees included. This happens in the same pass that hashes the file.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only: `object` 0.36 (`read` already includes `archive`; `std` gives `ReadCache`), `serde_json`, `tracing`. **Zero new Cargo dependencies.**
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest`. A new `tests/llvm_runtime_ownership.rs` with synthetic `waybill-fixture-*` CMake configs, export sets, bitcode and `ar` archives whose ELF members carry `.rodata.str1.1` paths. Baselines are saved at the base commit. The SDK is measured on the local copy.
**Target Platform**: All three host OSes.
**Project Type**: CLI.
**Performance Goals**: Static-library region reading adds only seeks within files already opened for hashing. Measured: 3 runs each, alternating base and branch (`sdk_timing.sh`).
**Constraints**:
- Byte-identical on trees without these shapes (FR-007).
- C225's new keys appear only when something was read.
- #1534 kept: no member is extracted or becomes a component.
**Scale/Scope**:
- `installed_lib/{mod,targets,resolve}.rs`;
- `binary/{mod,static_lib,entry}.rs`;
- the six `cmake-package-version` sites (R5);
- one new C55 value and extended C225 text in the mapping doc.

## Constitution Check

| Principle | Gate | Status |
|---|---|---|
| I. Pure Rust / static linkage | No new dependency | Pass |
| IV. Type-driven | `RecordKind::CmakeConfig` is matched exhaustively; the six string sites are listed in R5 | Pass |
| V. Specification compliance | **Native fields first:** ownership is a native dependency edge, and the package a native component. The absent version uses existing C197. The source mechanism is a new value of existing C55, not a new row. Counts go in existing C225. | Pass |
| VII. Test isolation | Synthetic fixtures only; the SDK is not committed | Pass |
| VIII/IX. Completeness, accuracy | No version inferred; no directory-name or stamp evidence (FR-005, tested) | Pass |
| X. Transparency | Versionless packages carry C197; counts in C225 | Pass |

Post-design re-check: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1710-llvm-runtime-ownership/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/document.md
├── measurements/        # base.md, predictions, SDK after, timing, mutations, goldens
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/installed_lib/mod.rs      # RecordKind::CmakeConfig; walker matches *Config.cmake
waybill-cli/src/scan_fs/package_db/installed_lib/targets.rs  # parse: any self-derived prefix variable
waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs  # versionless packages; edges; C225 keys
waybill-cli/src/scan_fs/binary/static_lib.rs                 # member string region (object archive, ReadCache)
waybill-cli/src/scan_fs/binary/mod.rs                        # hash + region in one pass; findings; bundled trees
waybill-cli/src/scan_fs/{test_scope,cmake_search_pair,cmake_link_attach}.rs  # R5 inclusions
docs/reference/sbom-format-mapping.md                        # C55 value, C225 keys, C197 note
waybill-cli/tests/llvm_runtime_ownership.rs                  # new
```

**Structure Decision**: Single workspace. The installed-library reader already owns records, export sets and file attribution; the binary tier owns binary evidence.

## Complexity Tracking

None.
