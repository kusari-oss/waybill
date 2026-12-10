# Research: listed binaries are contained, and more unowned binaries get their owner

All measurements are on the SDK scan described in `measurements/base.md` (production code of `main` `47599362`). Code references are to `main` at `b677be48`.

## R1. Containment already exists, so FR-002 sets a parent

**Measured in code:**
- `ResolvedComponent.parent_purl` (`waybill-common/src/resolution.rs`) is the existing containment field:
  - the CycloneDX builder nests a component under its parent, with a composite `bom-ref` `<child>#<parent>`, recursively (`builder.rs`, test `three_level_chain_nests_recursively_with_ancestor_chain_bom_refs`);
  - SPDX emits one package per PURL, and each container `CONTAINS` it (`spdx/packages.rs`, spec 1536 V4);
  - `dependencies.rs` maps edges that name a nested component's PURL to its nested `bom-ref`.
- Reachability follows containment: `graph_completeness::add_containment_edges` (spec 1541, FR-003) gives each container an edge to its child's node key. A nested component under a reachable container is reachable.
- Spec 1536 (`binary/owned.rs::attach`) set `parent_purl` for pip-owned binaries. It also added a package → binary dependency edge, because it predates spec 1541's containment edges.

**Decision.** For each binary file component that a component lists in C227, set `parent_purl` to the lister's PURL. There is no package → binary dependency edge, because containment already makes the binary reachable. The pass runs after `therock::join::join`, `installed_lib::resolve::join_bundled` and `owned::attach` (`scan_fs/mod.rs:901`, `:905`, `:909`), when the listings are final, and after the vendored-tree pass (R5), which adds listings of its own (order in R8).

**Several listers.** 1 of the 805 listed binaries on the SDK has two listers. Spec 1536's precedent is a copy of the binary under each container in CycloneDX, and one SPDX package that each container `CONTAINS`. That is followed here, and FR-002 is amended to match: "nests under each lister, as spec 1536".

**Alternatives.** A new orphan reason with the graph unchanged was rejected at clarify. A package → binary `dependsOn` edge was rejected: it states a dependency that does not exist, and containment is the native construct (Principle V).

## R2. FR-003 audit: the native constructs

- **SPDX 2.3:** `CONTAINS` / `CONTAINED_BY` relationships (spec §11) are the defined "A contains B" construct, already emitted for nested components.
- **SPDX 3.0.1:** the `contains` relationship type, already emitted the same way.
- **CycloneDX 1.6/1.7:** `component.components[]` is the nested-components construct ("assemblies"). It is already used for shaded jars, image layers, bundled trees and pip-owned binaries. `dependencies` is for dependency relationships and is not used for containment.
- **No `waybill:*` row is added for containment.** C227 stays as the evidence of why the lister contains the binary.

## R3. FR-017: two new orphan reasons in C45

- **Correction to the spec:** the row is **C45** `waybill:orphan-reason` (`docs/reference/sbom-format-mapping.md:97`), not C105, which is graph completeness's reason codes.
- **Today:** 645 nested components on the SDK carry `unowned-binary`. Their container is itself unreachable, and `orphan_reason.rs` gives the `analyzed`-tier fallback (`:787`) without looking at the container.
- **New code `contained-in-orphan`:** for a component whose container is unreachable. It is decided before the binary-derived fallback, so it wins over `unowned-binary`, `unowned-archive` and `test-data-binary`. Test data still wins when the component *and* its container are under test data: the existing `test-data-binary` rule is kept first for files under test data.
- **New code `unrecorded-vendoring-project`:** for a top-level vendored-tree component (R5) whose vendoring project has no installed record. Recognised from its emitted `waybill:source-mechanism` `vendored-tree-build` and the absence of a container; no internal key. **Revised at T018:** there is no tree component; the code is given to the uncontained build itself, recognised by the internal `waybill:vendoring-project` annotation.
- **I7** (every orphan has a reason) holds by construction. The C45 enum list in the mapping document gains both values.

## R4. pkg-config `-l`: what blocks the 11 files

`match_binaries` (`installed_lib/resolve.rs:1173`) only considers files whose binary role is `SharedLibrary`. It matches a record to a file only through the record's name (`names_library(file, lname)`: `lib<lname>.so`, `.so.<digits>`, `.dylib`). On the SDK the 11 files fall into three groups:

| Files | Today |
|---|---|
| 6 libnl libraries (`libnl-3.so` … `libnl-xfrm-3.so`) | The record is named `libnl-3.0` and the file is `libnl-3.so`, so no name match. Role is `SharedLibrary`. |
| `libcap.so`, `libpsx.so` (links to `librocm_sysdeps_cap.so.2`, `…_psx…`) | The names match, but the file components are typed `application`: libcap's shared object is executable (`ET_DYN` with an interpreter), so the role filter skips them. |
| `libcap.a`, `libpsx.a`, `lib/rdc/grpc/lib/libcares.a` | Static libraries (spec 1709). The role filter skips them, and `names_library` knows no `.a`. |

**Reader today.** `installed_lib/pkgconfig.rs` expands `${var}` in definition order and leaves undefined variables as written. It defines no `${pcfiledir}`, and the only field it reads is `Version`.

**Decision.**
- `pkgconfig.rs` defines `pcfiledir` as the `.pc` file's own directory before expanding, as pkg-config does.
- It reads `Libs:` into `-L` directories and `-l` names; `Libs.private` is not read.
- `match_binaries` gains a second match: a file whose path (or an alias path, spec 1681) is `<dir>/lib<x>.so`, `lib<x>.so.<digits>` or `lib<x>.a`, for a `-L` directory `<dir>` and an `-l<x>` of one record. **Whatever the file's binary role:** the record names the file itself, so the role filter, which exists to keep name-based matching to libraries, does not apply.
- Record-name matching keeps its role filter.
- Several records naming one file: each lists it, and spec 1705's one-version rule decides the edge, as for record-name matches (FR-006).

**Two constraints, measured at T004 (FR-004a).**
- A `Libs:` line can name libraries the package links against, not only its own: `mpfr.pc` has `Libs: -L${libdir} -lmpfr -lgmp`, and `gmp.pc` owns `libgmp`. Of the SDK's 143 `Libs:` lines, 139 name one library and 4 name two: `mpfr` (with gmp), `utf8_range` (`-lutf8_validity -lutf8_range`), `libpsx` (with `-lpthread`, not in the tree) and `absl_base` (with `-lrt`, not in the tree).
- So a line attributes only when it names exactly one library whose file is in the tree, and `-l` never overrides an attribution by record name or exported target.
- **Predicted, `pkgconfig_predict.py`:** 10 new attributions. They are the six libnl libraries, plus `libcap` and `libpsx` as `.so` and `.a`. Without constraint (b), `mpfr` would make `libgmp` ambiguous between versions 4.2.2 and 6.3.0, and `libgmp` would lose its owner.

## R5. Vendored-tree builds: the reader's data, and a containment cycle

- **The reader already has the trees.** `embedded_paths::extract_with` collects, for every path, each vendored directory, outermost first (spec 1687), into `bundled`. It does not record whether *every* compiled, non-toolchain path lies in a vendored tree, nor which tree is innermost per path, nor the segment before it.
- **New finding field `sole_tree`:** `Some(chain)` when every compiled non-toolchain path lies in a vendored tree, and all share one innermost-tree chain. The chain runs from the vendoring project segment through each tree, innermost last. Examples:
  - `…/rocprofiler-systems/external/dyninst/…` gives `[rocprofiler-systems, dyninst]`;
  - `…/rocprofiler-systems/external/timemory/external/gotcha/…` gives `[rocprofiler-systems, timemory, gotcha]`.
  - Otherwise `None`.
- **A containment cycle to avoid.** spec 1534 nests a `pkg:generic/dyninst` bundled-tree component *inside* each of 8 Dyninst libraries, and `gotcha` and `timemory` inside `libgotcha.so.2.4.2` (measured). US3 puts the library *inside* the tree. Keeping both is a cycle. For a sole-tree build *that qualifies* (FR-007: unlisted, no edge, not contained), the nested bundled children for the trees on its own chain are dropped in the same pass that contains it in its tree (`vendored.rs`): the file is that tree, it does not contain it. A binary with `sole_tree` that does not qualify (listed, or with an edge) keeps its nested children, since it gets no tree containment. The binary tier is not changed for this, because qualification is only known after installed-library resolution.
- **Revised at T018 (clarification): the tree components below were not built.** A tree component is `pkg:generic/<tree>`, the PURL spec 1534 gives the same tree nested inside other binaries, and CycloneDX nesting (`children_indices_by_parent`, keyed by parent PURL, test V4) and SPDX (one package per PURL) both key containers by PURL. Measured on T001's document: `dyninst` is nested only in the 8 Dyninst libraries, but `timemory` is nested in 10 other rocprofiler-systems binaries (`rocprof-sys-*`, `librocprof-sys.so.1.7.0`, four `libpyrocprofsys` modules) and `gotcha` in `libgotcha.so.3.0.0`. So `libgotcha.so.2.4.2` would have been emitted under all 11 `timemory` copies and under `libgotcha.so.3.0.0`'s `gotcha`, and SPDX's one `timemory` package would have implied those binaries contain it. The project's record contains the build instead, and the build keeps its nested children; with nothing removed and no tree inside a build's container chain, there is no cycle. The three bullets below record the first design.
- **Nested trees (spec SC-003's open point).** The chain gives `gotcha` ⊂ `timemory` ⊂ `rocprofiler-systems`. One tree component per tree name is created, each contained in the next outer one, and the outermost in the vendoring project's record. A `timemory` tree component therefore exists to hold `gotcha`; it is true that the gotcha source tree lies inside timemory's.
- **The vendoring project.** The chain's first element, matched against installed records' names exactly as spec 1534 matches a path segment (`names.contains(&low)`, `STOPLIST` excluded). It is the same lowercase versioned name set passed to the reader. No match gives the outermost tree component C45 `unrecorded-vendoring-project` (R3).
- **Identity.** The tree component is `pkg:generic/<name>` after spec 1687's aliases (`entry::bundled_tree_to_entry`'s identity), versionless with `waybill:version-absence` `not-declared`, its source paths the builds'. Several builds of one tree share one tree component.
- **Scope (clarification Q3).** Every marker in `VENDOR_MARKERS` and `_deps/<x>-src`.

## R6. TheRock sysdeps naming (US4, FR-011, FR-012)

- **The paths name the upstream.** In the renamed libraries' own paths, the segment after `third-party/sysdeps/linux/` is the upstream directory: `libnl`, `elfutils`, … (`base.md`). FR-011 takes that name only for a stem the table has no row for, and only when exactly one such directory appears among the file's compiled paths.
- **The table stays first.** Its rows were measured against the names the tree's own records use, and a build directory can differ: libdw, libelf and libasm are all built in `elfutils/`, while the records are `libdw` and `libelf`. Build-path-first would name an unlisted `librocm_sysdeps_dw` copy `elfutils` and lose its edge to `libdw@0.195` (found by `/speckit-analyze`, F1).
- **The stem read (FR-012): measured, not needed (T003, `base.md`); the documents are identical with the stem read from any path.** Before measuring, it read: On the SDK, almost every renamed file component's first source path is its link (`libdrm.so`, `libnl-3.so`, …), because spec 1681's aliases sort first. `sysdeps_stem(&e.source_path)` then finds no stem. Whether that drops a row matters only for a renamed file that no record lists and that has a row. To be measured precisely (task): list file components whose paths include a `librocm_sysdeps_*` path, with the stem from that path, the row, whether a record lists the file, and what `name_sysdeps` does today. Expected from the measured figures: the second copies under `lib/rdc/grpc/lib/rocm_sysdeps/` are the candidates (spec 1705 found the zlib one there).

## R7. Corpus and committed baselines

- **Corpus:** no target's golden has a C227 listing, a nested component, or an `unowned-binary` orphan (all 28 checked). **Predicted: 0 goldens change.** No target has TheRock sysdeps or vendored-tree builds of this shape. `image-postgres16`'s `.pc` files sit under dpkg-claimed paths, so their libraries are never file components.
- **Committed fixtures with C227:** `llvm_runtime_ownership` and `rocm_versions_graph` (3 files each). Their listed binaries become nested and contained. Predicted per file at the baseline task.
- **No committed CycloneDX fixture** has a nested component carrying `unowned-binary` (318 checked), so `contained-in-orphan` changes no fixture by itself.
- **To list at the baseline task:** fixtures whose `.pc` files have a `-l` naming a file the record name does not (pkgconfig and sysdeps suites), and any with sole-tree builds.

## R8. Order of passes

In `scan_fs/mod.rs` after installed-library resolution:
1. `resolve` (C227 on records);
2. `reconcile_fingerprints`;
3. `add_file_package_edges`;
4. `therock::join::join` (C227 on submodules; FR-011's naming inside `name_sysdeps`);
5. `join_bundled`;
6. `owned::attach` (spec 1536). Pip `RECORD` ownership is the strongest evidence, so it is placed first, as today;
7. **new: vendored-tree builds (R5, revised at T018)**: the project record as the build's owner, or the internal no-record marker. Skips binaries already contained;
8. **new: containment of listed binaries (R1)**. Skips binaries already contained (a pip-owned binary keeps its owner, whether or not some C227 also lists it; to be counted on the SDK, expected 0 because the SDK has no `dist-info`);
9. licence attach.

The `-l` matching (R4) is inside `resolve` (step 1), so spec 1705's edges (step 3) see it.

## R11. C++'s upper-case suffixes (T004)

- **Measured.** The reader's `COMPILED` list (`embedded_paths.rs:54`) is lower-case only: `c`, `cc`, `cpp`, `cxx`, `c++`, `hip`, `cu`. Dyninst's sources are `.C`. In the reader's own region, `libdynElf` and `libpatchAPI` have no path at all, and the other eight Dyninst libraries only headers and other files (probe).
- **Apple clang 21** treats `.C`, `.cp` and `.CPP` as C++ (`clang -### -c x.<ext>` gives `-x c++` for each).
- **On the SDK** the probe's `upper_cxx_paths` column finds such paths in exactly the ten Dyninst libraries, and in no other of the 2,692 binary files.
- **Decision (FR-010a).** Add `C`, `cp` and `CPP`, case-sensitive.

## R10. Record attributions become containment (clarification, T004)

- **Measured (T004).** 964 binary files that a record lists are tied to it only by spec 1705's file → package `dependsOn` edge (`installed_lib::resolve::add_file_package_edges`, `scan_fs/mod.rs:892`), and carry `unowned-binary`: 752 static libraries, 148 ELF, 64 LLVM bitcode. 6 more are also in C227.
- **Decision (clarification).** The same rule chooses a file's owners: versioned owners stating one version, else one versionless owner; `ambiguous` otherwise. What it produces changes: containment of the file in each owner instead of `dependsOn` edges.
- **Placement.** The selection keeps running where it runs today, after reconciliation, so a rewritten record PURL is found by its record file. It returns the decisions instead of adding edges: file PURL plus source path → owner PURLs. `contain_listed` applies them with the C227 listings after `owned::attach` (R8), skipping already-contained files. Nothing between those steps reads the edges:
  - `therock::join` and `join_bundled` read records' listed paths;
  - `owned::attach` needs `parent_purl` unset, which it still is.
- **C225.** `file-package-edges` becomes `file-package-containment`, same fields, documented.
- **Readers of the old edges.**
  - **Spec 1713's `scope_propagation::shipped_packages`** follows edges from runtime file components to find shipped packages. It now also takes each runtime file component's containers: a component with `parent_purl` gives its container. Without this, `amd_smi` and the five ROCm libraries 1713 fixed would return to development/test scope.
  - **`cmake_link_attach::depended_on`** (specs 1543 and 1614) left edges from a component's own files out of its "anything points into the record" checks. With no such edges there is nothing to leave out, and containment adds no edge into the record. Its unit tests are to be re-checked.
  - **Spec 1709 and 1710's tests** assert these edges. Their assertions change to containment, by design.

## R9. Probe

**Decision.** The throwaway probe becomes a committed `#[ignore]` test in `binary/` that prints the reader's finding per file: `submodule`, `has_paths`, `toolchain_only`, `header_only`, and the new `sole_tree`. It takes a file list and submodule paths from environment variables, as the measurement did. `measurements/probe.md` documents its use.
