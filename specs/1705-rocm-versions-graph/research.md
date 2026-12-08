# Research: ROCm's shipped components have versions, and the graph reaches them

Read at `0328ccb0`, plus the fixture repository's committed capture (`kusari-sandbox/waybill-fixture-therock-sdk`: `sdk/` metadata extracted from the pinned SDK tarball, read through the GitHub API; no ROCm artifact fetched). Phase 1 measures every count in CI.

## R1. TheRock's manifest (FR-002)

`sdk/share/therock/therock_manifest.json` (3,033 bytes) holds:
- `the_rock_commit`, `github_job`, `github_run_id`;
- `rocm_package_version` (`7.14.0a20260612`) and `rocm_version` (`7.14.0`);
- `flags` (`STAMP_LIBRARY_GIT_VERSIONS: true`, among others);
- **10 submodules**, each with `submodule_name`, `submodule_path`, `submodule_url`, `pin_sha` and `patches`: half, rocm-cmake, llvm-project (2 patches), HIPIFY, spirv-llvm-translator, rocgdb, libhipcxx, **rocm-libraries**, **rocm-systems** and amd-mesa (the mesa fork).

`sdk/share/therock/dist_info.json` holds only `dist_amdgpu_targets`.

**Consequence.** Almost every ROCm library comes from one of two monorepos. Its commit-pinned identity is therefore the monorepo at its pin (`pkg:github/rocm/rocm-libraries@<sha>`), not a per-library repository. The library's own release version, where an installed record gives one, stays its version (Clarification 1). The manifest does not list the fetched third-party tarballs or nested submodules (#1541).

## R2. Renamed system libraries mostly arrive versioned already (FR-003)

The SDK ships the renamed libraries' own install metadata under `lib/rocm_sysdeps/lib/`:
- pkg-config: `expat.pc` (`Version: 2.7.5`), `gmp.pc`, `hwloc.pc`, `libcap.pc`, `libdrm.pc`, `formw.pc`, `libbacktrace.pc`, …;
- CMake version files: `expat-2.7.5`, `zstd`, `liblzma`, `SQLite3`.

The exported targets name the renamed file. `zstdTargets-release.cmake` has `IMPORTED_LOCATION_RELEASE "${_IMPORT_PREFIX}/lib/librocm_sysdeps_zstd.so.1.5.7"`. So spec 1532 already attributes that file to `zstd@1.5.7`, and **US3's file → package edge gives the renamed library its upstream identity with no new rule** (Clarification 4's shape).

For a library known only through pkg-config (`-lexpat`), the record reaches the renamed file only through a link name such as `libexpat.so → librocm_sysdeps_expat.so.1`, which spec 1681 resolves. Phase 1 counts, per renamed library, which path reaches it:
- exported targets;
- pkg-config through a link name;
- neither, which leaves a gap for a sysdeps-specific rule.

**Decision**: US2 is delivered by US3 wherever a record reaches the file. A rule specific to the renamed libraries (the `librocm_sysdeps_<name>` prefix together with `AMDROCM_SYSDEPS_1.0` symbol versions) is added only for libraries phase 1 finds unreached. It names the upstream library and never gives a version. #1541 measured its 1-of-296 on the **wheels**, which may lack these records; phase 1 measures the wheels separately.

## R3. Where each piece lives

| Piece | Today | Change |
|---|---|---|
| Manifest | not read | A new `therock` cataloger reads `share/therock/therock_manifest.json` wherever the walk finds it (an SDK prefix, or a wheel's `_rocm_sdk_core/share/therock/`). It produces one component per submodule (forge PURL at `pin_sha`, built the way the git-submodule reader builds one) and internal facts: the submodule paths, and the release for the document. |
| Merge with installed records (Clarification 1) | — | A join in the scan's outer function, after installed-library resolution and attribution. An installed record's own files sit at `lib/cmake/…` and `lib/pkgconfig/…`, never under a source path, so the join reads the binaries instead. A submodule whose attributed binaries all belong to one record, and no other record's, is that record (merge: the record gains the repository and pin as its source). A submodule spanning several records (the monorepos) stays its own commit-pinned component, and each of those records gains its repository and pin as its source. Phase 1 counts each case. |
| Binary attribution (FR-008) | Spec 1534 attributes a binary to versioned components its embedded source paths name (C225 `attributed` / `no-versioned-match`). | The manifest's components, with their `submodule_path`s, join the set spec 1534 matches against. An embedded path matches when it contains `/<submodule_path>/` as whole segments, anywhere: the paths are absolute build paths such as `/__w/TheRock/TheRock/rocm-libraries/projects/…`. The longest matching `submodule_path` wins. So a binary whose paths lie under `rocm-libraries/` is attributed to `rocm-libraries@<pin>` (or to the record FR-007 made it). Phase 1 predicts the fall in `no-versioned-match`, and counts paths that match no submodule. |
| File → package edge (FR-010) | `installed_lib::resolve` attaches a file to its package (occurrences); spec 1681 makes the binary → file edge. | The same resolution adds a `DependsOn` from the file component to the package, when exactly one package attributes the file. |
| Bundled join (FR-011) | Spec 1534 and 1687 give versionless bundled trees; `library_identity::reconcile` merges records with curated matches. | Phase 1 measures, per bundled tree beside a same-named record, the evidence beyond the name. The join rule is decided from it; otherwise a candidate annotation is recorded. |
| Inherited scope (FR-012) | Spec 1533's test-scope pass scopes binaries; nested components keep none. | A pass after the CI- and test-scope passes (spec 1704's `ResolvedPhase` side) gives each nested component its container's scope, lifecycle scope and an `inherited` derivation, unless the nested component is scoped already. |

## R4. Native fields (FR-005), read

- **Source of a component** (Clarification 1): CycloneDX `externalReferences[type=vcs]` (url, with the commit in the url fragment or a `comment`), or `pedigree.commits[{uid, url}]`. SPDX 2.3: `sourceInfo` and `downloadLocation` (`git+https://…@<sha>`). SPDX 3: `software_sourceInfo` and `software_downloadLocation`. Phase 1 picks and cites one per format, and the parity extractors check it.
- **File depends on package** (Clarification 2): `dependencies[].dependsOn`, SPDX 2.3 `DEPENDS_ON`, SPDX 3 `dependsOn`, all native.
- **Inherited scope:** CycloneDX `scope` and SPDX relationship types are native; the derivation uses the existing C62 `waybill:lifecycle-scope-derivation` value `inherited`.
- **Release version** (Clarification 3): a document-scope property (CycloneDX `metadata.properties`, SPDX 2.3 document `comment` or annotation, SPDX 3 `SpdxDocument` annotation) and a property of the TheRock component. Never a `version` field: not `metadata.component.version`, not a package's `versionInfo`. Phase 1 cites the fields.

## R5. The split (FR-006)

Prediction before measuring: one PR.
- US3 delivers most of US2 (R2).
- US1 is one cataloger and one join.
- US5 is one pass.

US4 is the uncertain story: if phase 1 finds no evidence beyond the name that is good enough, it is a candidate annotation only. **If phase 1 finds US4 needs a new kind of evidence** (symbol tables of statically linked copies, for example), US4 moves to a second PR. Phase 1 reports.
