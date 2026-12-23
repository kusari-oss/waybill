# Research: completeness claims II (spec 1995)

Main `7168698`. Code read at plan time; measurements in `measurements/`.

## R1. C115 counts for gem (#2146; FR-001, FR-002; D1)

- **Today:** `graph_completeness::UNRESOLVED_COUNTED = ["npm"]` (`graph_completeness/mod.rs` 650); `unresolved_declared_counts` (655) is the only C115 reader on the C104 path; `apply_unresolved_declarations` (680) pushes `ReasonCode::DeclaredDependenciesUnresolved` and lowers a non-empty `complete` to `partial`. The compositions read the code explicitly (`compositions.rs` 198, 424), so a counted ecosystem loses its `complete` claims (FR-002 holds once gem is counted).
- **What C115 names are (measured, `spec.md`):** gem names are real misses; pypi names are marker-excluded (the pants targets' `python-default.lock`); deb and opkg names are virtual packages. So widening to every ecosystem would turn a false C115 into a false `partial`.
- **Decision:** `UNRESOLVED_COUNTED = ["gem", "npm"]` (sorted). The other ecosystems wait for C115 to say only what is missing: filed as a follow-up.

## R2. File-tier components with no edge (#1207; FR-003, FR-004; D2)

- **Today:** `compute_graph_completeness` (`graph_completeness/mod.rs` 227-246) drops every file-tier component before counting, on the premise that they have no edges. Image scans give them edges (m194 US1); source scans do not.
- **Decision:** before the filter, count the file-tier components whose `node_key` is neither the source nor the target of any edge the classifier sees (its `relationships`, after `for_document`'s anchoring). When the count is non-zero, push `ReasonCode::FileComponentsUnattached { count }` (rendered `file-components-unattached: <n>`) and lower a `complete` value to `partial` (`unknown` stays). The filter itself stays, so the orphan count is unchanged. The comment is rewritten to say both.
- **The count must equal the emitted graph's** (A1): verified by the probe (`cargo-scripts` 2, `cargo-plain` 0) and against `image-postgres16`'s golden (117 file-tier components, all with edges, so 0). If the classifier's relationships miss root edges the emitter adds later, the count would be too high on images; that case is a unit test with an anchored file component.
- **Compositions:** the new code names no ecosystem, so it lowers no `assemblies` record; it is named explicitly in the inventory-signal and `degraded_ecosystems` matches (#892), as a no-op arm.

## R3. Native manifests belong to the project beside them (#1584; FR-005, FR-006; D3)

- **Today:** `scan_fs/component_passes.rs` `owner_edges` (177) runs spec 1537's `declared_attach::attach` (pip requirements) and `cmake_fetch_attach::attach` (CMake fetches and package searches) over one `OwnerIndex`. vcpkg (`SourceMechanism::VcpkgManifest`) and Conan (`SourceMechanism::ConanRecipe`) components are on neither, so beside another ecosystem's project they reach nothing; alone they reach the root through the graph-top fallback.
- **Decision:** `cmake_fetch_attach::attach`'s predicate becomes `is_native_declaration`, which also takes `VcpkgManifest` and `ConanRecipe`; the provenance `data_type` names the kind (`vcpkg-manifest-declaration`, `conan-recipe-declaration`). A file with no owner is a declared root anchor, as for CMake.
- **Controls:** `vcpkg-alone` and `conan-alone` must stay unchanged; `fetch-root` and `fetch-alone` are already attached. If an anchored native manifest emits differently from the graph-top fallback, that is a prediction failure to resolve before the PR.
- **The wrong orphan reason** (`foreign-build-system` on `vcpkg-root`) goes with the orphan.

## R4. The corpus check's reader table (#2126; FR-007; D4)

- **Today:** `tests/corpus_harness_195/invariants/checks/compositions_honesty.rs` 89 maps `gradle` only; `generate/cyclonedx/compositions.rs` 373 `unread_reader_ecosystem` maps `gradle` and `pip`. `generate::` is not exported by the lib, so a test cannot call it.
- **Decision:** move the table to `waybill-common` (`types::vocab::reader_ecosystem`), used by both. A unit test in the harness's module covers `pip`.

## R5. Predictions' population

- **Suite:** tests whose documents carry gem C115 under `complete` (the gem golden, `cdx_regression` and the parity tests reading it), file-tier components with no edge under `complete` (`sbom_edit/full.cdx.json` and its tests), and vcpkg/Conan beside a project (to list at T004).
- **Corpus:** `rust-ripgrep` (D2). The pants goldens are not affected (D1 is gem only). No golden holds a vcpkg or Conan component beside another ecosystem's project (to confirm at T003).
- **Quality:** `rust-ripgrep`, `rust-zizmor` (D2); no gem C115 (ruby-rails has none).
- **Bench:** to list at T003.
