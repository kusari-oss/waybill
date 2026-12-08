# FR-003: renamed system libraries

Measured in run 47978455943 (`baseline.md` f).

## What reaches each file

**SDK: 34 `librocm_sysdeps_*` files.**
- **23 are listed by an installed record of the upstream library.** pkg-config or CMake names the file, through its exported target or its link name. Spec 1681 resolves the link name.
  - **The records:** zlib@1.3.2, zstd@1.5.7, expat@2.7.5, libdrm@2.4.134, libdrm_amdgpu@2.4.134, libdw@0.195, libelf@0.195, ncurses@6.6.20251230, formw, menuw, panelw, gmp@6.3.0, mpfr@4.2.2, hwloc@1.11.13, liblzma@5.8.1, libmnl@1.0.5, numa@2.0.19, libblkid@2.42.1, libmount@2.42.1, pciaccess@0.18.1, sqlite3@3.51.3, libva@1.22.0, libva-drm@1.22.0.
  - **No new rule is needed for these:** US3's file → package edge versions all 23.
- **11 are listed by nothing:** asm, bz2, cap, psx, gallium_drv_video, and nl_3, nl_genl_3, nl_idiag_3, nl_nf_3, nl_route_3, nl_xfrm_3.

**Core wheel: 32 files, none listed.** The wheel ships no pkg-config or CMake files; those are inside the devel wheel's `_devel.tar`.

**Symbol versions.** Every file defines a version node starting `AMDROCM_SYSDEPS_1.0`. Some suffix the upstream's own node (`_ELFUTILS_1.0`, `_LIBCAP_2.69`, `_libnuma_1.1`). Those suffixes are symbol-version tags, not release versions (`LIBCAP_2.69` marks symbols added in 2.69), so they are not used as versions.

## Decision (T011)

A rule specific to the renamed libraries, applied only in a tree that has TheRock's manifest, to a file at `<…>/rocm_sysdeps/lib/librocm_sysdeps_<x>.so*` that no record lists:

- **The upstream name comes from a table**, and every row of it was measured: `<x>` maps to the name the SDK's own record for that file uses (the 23 above). The wheel and the SDK therefore name a library the same way.
- **No row, no component.** For a file whose `<x>` has no row (the 11 the SDK's records do not name), nothing changes. The name alone would be the only evidence.
- **What it emits:** a component `pkg:generic/<name>` with no version, because no artifact in the wheel states one. Versionless components get no synthesized CPE (`generate/cpe.rs:130`), so the name adds no scanner noise. The file gets a dependency edge to it, in the shape FR-010 uses. The evidence is recorded (`waybill:source-mechanism` = `therock-sysdeps`).

**Predicted effect:** in the SDK, 0 components from the rule (23 are reached by records, 11 have no row). In the core wheel, 21 to 23 versionless upstream components (the 32 files minus the 11 names without a row, merged per name).
