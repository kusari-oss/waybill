# Predictions (T004, before any production change)

**What these rest on:**
- T001's base document (`base.md`);
- `predict_reachability.py`, which models containment on that document and is seeded with waybill's own reachable set;
- `pkgconfig_predict.py`, the pkg-config contract with FR-004a;
- the reader probe (`probe.md`).

A prediction may model; the SDK after-run (T025) measures with the binary.

## Corrections T004 made first

- **1,432 was three things.** The "listed yet `unowned-binary`" count holds 794 binary files that a C227 lister lists, 630 bundled-tree identities nested inside them (they record the container's path as their source), and 8 linkage stand-ins. The spec counts the 794 as binaries.
- **Record attributions have the same defect.** 964 binary files that a record lists, with spec 1705's file → record edge, carry `unowned-binary`; 6 files are in both groups. Clarification Q4: these become contained too, and the edge goes (FR-018).
- **`.C` was invisible.** Dyninst's `.C` sources are not compiled sources to the reader (R11). Without FR-010a, US3 would reach none of the ten Dyninst libraries.
- **`-l` can name a dependency.** `mpfr.pc` names `-lgmp` (FR-004a). Without the constraints, `libgmp` would lose its owner.

## SC-001 (US1, with FR-018)

`predict_reachability.py` on T001's document, seeded with waybill's own reachable set (debug line; corrected after T008, see `base.md`). 7 of the 31 C227 listers are reachable, and 24 are not.

| | Predicted |
|---|---:|
| Record-attributed binary files that become reachable | 332 |
| C227-listed binary files that become reachable | 168 |
| Nested components that become reachable | 192 |
| Others reachable by an edge | 5 |
| Become `contained-in-orphan` (owner or container unreachable) | 1,711 |
| `unowned-binary`, after US1 | 885 (from 3,293) |

The first version of this table seeded with "no orphan reason means reachable" and predicted 2,342 reachable. That was wrong, for the reason recorded in `base.md`: an orphan matching no classifier rule has no reason.
| File → record `dependsOn` edges | 0 (none remain) |
| Shipped packages changing scope | 0 (spec 1713 FR-019 reads containment, T009b) |

Per lister, the largest: `rocthrust` 333, `rocm-systems` 84, `rocprim` 71, `rocrand` 54, `hipcub` 47, `llvm-project` 44, `hipblaslt` 43, `rocm-libraries` 34. The binary with two listers (`share/amd_smi/tests/amdsmitst`) appears under both `amd_smi` and `rocm_smi`.

## SC-002 (US2)

`pkgconfig_predict.py`: **10 new attributions**:
- `libnl-3.0`, `-genl-3.0`, `-idiag-3.0`, `-nf-3.0`, `-route-3.0`, `-xfrm-3.0` (3.12.0), each its `lib<x>.so` link to the renamed file;
- `libcap` (2.69): `libcap.so` and `libcap.a`;
- `libpsx` (2.69): `libpsx.so` and `libpsx.a`.

Each record states one version, so each record contains its files. The other 119 `-l` pairs reach files a record already lists by name or target (unchanged). `mpfr`'s `-lgmp` and `utf8_range`'s two names attribute nothing (FR-004a).

## SC-003 (US3)

Revised at T018 (clarification): no tree components (research R5's revision).

- **11 builds qualify:**
  - ten Dyninst libraries (`libcommon`, `libdynDwarf`, `libdynElf`, `libdyninstAPI`, `libinstructionAPI`, `libparseAPI`, `libpatchAPI`, `libpcontrol`, `libstackwalk`, `libsymtabAPI`), chain `[rocprofiler-systems, dyninst]`;
  - `lib/rocprofiler-systems/libgotcha.so.2.4.2`, chain `[rocprofiler-systems, timemory, gotcha]`.
- **Not a qualifying build:** `lib/rocprofiler-sdk/libgotcha.so.3.0.0`. A record attributes it, so it gets record containment.
- **Containment:** all 11 in `rocprofiler-systems@1.7.0`'s record (spec 1711's version record). 0 tree components created, 0 nested children removed.
- **Nested children:** `dyninst` stays under the 8 Dyninst libraries that nest it today. With FR-010a, `libdynElf` and `libpatchAPI` gain compiled paths, so spec 1534 gives them a nested `dyninst` too: 8 → 10. `gotcha` and `timemory` stay under `libgotcha.so.2.4.2`.
- **Reachability:** follows the record's. The 11 are reachable if the record is, else `contained-in-orphan`; read at T025.
- **Not attributed:** libpfm, TBB and libunwind and `librocprof-sys-dl` (no paths, or none in one tree).

## SC-004 (US4)

- **Candidates:** renamed sysdeps libraries that no record lists after US2, and whose stem has no table row: `asm`, `bz2`, `gallium_drv_video`.
- **Named:** only `librocm_sysdeps_asm.so.1` has `third-party/sysdeps/linux/<name>/` paths (`elfutils`). No record is named `elfutils`, so it becomes a versionless `pkg:generic/elfutils` that contains the file.
- **Its reachability:** nothing depends on `elfutils`, so it is predicted unreachable (its reason is to be read at T025, prediction: `unowned-binary`, the fallback for an unreachable binary-derived identity). `libasm` is then `contained-in-orphan`.
- **Counts:** `sysdeps_named` 2 → 3. No table-named library changes its name (R6, F1).

## SC-005: 179 → 157 unowned runtime host binaries

| Group (`base.md`) | Base | After | Why |
|---|---:|---:|---|
| `lib/rocprofiler-systems` | 20 | 9 | 11 vendored-tree builds (the 10 Dyninst libraries, and the gotcha build counted in that group by its first path) |
| `lib/rocm_sysdeps` | 23 | 12 | 10 by `-l`, 1 by sysdeps path (`libasm`) |
| everything else | 136 | 136 | `lib/llvm` 37, payload, no evidence: unchanged |
| **Total** | **179** | **157** | |

## SC-006: what changes outside the SDK

- **Corpus: 0 goldens** (research R7). No target has C227 listings, record-attributed binary files, nested components, `.C` paths or TheRock sysdeps.
- **Committed baselines that change,** by containment replacing spec 1705's edge, or by C227 containment:
  - `binary_hashes_version_files` (14 scans);
  - `llvm_runtime_ownership` (8);
  - `rocm_versions_graph` (5);
  - `binary_tier_cataloger` (1);
  - `installed_record_scope/ctl-golden` (1);
  - `shipped_binaries_complete` (1).

  Each in three formats. Plus the C227 suites (`llvm_runtime_ownership`, `rocm_versions_graph`, already listed).
- **Committed tests that assert spec 1705's edge** change to containment, by design. The full suite after T013 lists them.
- **`.C` (FR-010a):** no committed fixture has such paths (predicted; checked at T020).
- **Anything else is unpredicted** and is investigated before regenerating.

## SC-008: sizes (rough expectation, not measured)

- **CycloneDX:** about 1,760 binary files move under their owners, and their `bom-ref`s and every dependency reference to them grow by `#<owner PURL>`. Expect +1% to +3%.
- **SPDX 2.3:** about 1,760 `CONTAINS` relationships added, about 970 `DEPENDS_ON` removed. Expect under +1%.
- **SPDX 3:** about 1,760 `contains` relationship elements added, the `dependsOn` ones removed. Expect +1% to +2%.

## This spec's trees (T007)

**When the baselines were saved.** At `b677be48`'s production code, with only the test file and the `#[cfg(test)]` probe added; `git diff b677be48 -- waybill-cli/src waybill-common` shows `binary/mod.rs` (+3 lines, the probe's `mod`) and `binary/probe_1714.rs`. Every feature tree is an install prefix at the scan root with a TheRock manifest there, as on the SDK, so the root is `rocm` with an edge of its own and unattributed binaries are orphans.

| Tree | Base | Predicted after |
|---|---|---|
| `listed_by_record` | 5 `unowned-binary`: `pkg-tool`, `pkgcore` (both C227-listed by `waybill-fixture-pkg`), `expimpl` (edge to `waybill-fixture-exp`), `both`, `stray`. The records themselves are unreachable (no reason). | `waybill-fixture-pkg` contains `pkg-tool` and `pkgcore`; `pkg-tool`'s link edge resolves to the nested `pkgcore`. `waybill-fixture-exp` contains `expimpl`, and `expimpl`'s `dependsOn` edge is gone. The three are `contained-in-orphan`, because their records are unreachable. `both` (two records, two versions) and `stray` keep `unowned-binary`. C225: `file-package-containment`. |
| `listed_by_submodule` | 1 `unowned-binary`: `libwaybill-fixture-mono` | contained in the submodule component; 0 orphans |
| `listed_twice` | `abtst`, `test-data-binary`, listed by records `a` and `b` | one copy under each record in CycloneDX; one SPDX package with two `CONTAINS`; reachable, so no reason |
| `listed_under_orphan` | 2 `unowned-binary`: the holder and its nested `waybill-fixture-bt` | holder unchanged; `waybill-fixture-bt` is `contained-in-orphan` |
| `pc_link_names` | 7 `unowned-binary`; `two` and `priv` have an edge to their record by record name | `nl-3.0` contains the renamed library (`-l`, two-variable `libdir`); `cap` contains `libwaybill-fixture-cap.so` (application) and `.a`; `two` and `priv` contain their libraries (record name; FR-018). `-ldep` from `two`'s two-library line attributes nothing (FR-004a). `Libs.private`, `Requires`, the absent name and `-L/opt/outside` add nothing. `dep` and `req` keep `unowned-binary`. |
| `vendored` | 12 `unowned-binary`; `walk` nests `waybill-fixture-dyn`; `inner` nests `inner` and `outer`; `z` nests `waybill-fixture-z`; `mixed` is C227-listed by `proj` | Revised at T018: `api`, `parse`, `elf`, `common` (`.C`, FR-010a) and `walk` are contained in `waybill-fixture-proj@1.7.0`'s record and keep (or, for the `.C` ones, gain) a nested `waybill-fixture-dyn`. `inner` is contained in `proj` and keeps its nested `inner` and `outer`. `mixed` is contained in `proj` by its C227 listing (US1). `z` stays top-level with `unrecorded-vendoring-project` and keeps its nested `waybill-fixture-z`. No component is created or removed. |
| `sysdeps_paths` | 2 `unowned-binary` | `waybill_fixture_up` (no table row; one sysdeps directory) is contained in a versionless `pkg:generic/waybill-fixture-up`; that component is unreachable (prediction: `unowned-binary`, the fallback), and the file is `contained-in-orphan`. `waybill_fixture_two` (two directories) is unchanged. |
| `no_inputs` | no orphans | byte-identical |
