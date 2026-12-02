# Data model: spec 1679

No new types. The step works on existing ones.

- **`ClosureCompilers`** (`haskell_packages/closure_compilers.rs`)
  - `seen: Vec<GhcRelease>`: every GHC store path in the closure. `GhcRelease.bootstrap` is true for `ghc-binary-*`.
  - `project: Option<GhcRelease>`: the project compiler. A bootstrap release equal to it is not treated as bootstrap (spec 1671's rule).
  - `system: String`: selects the boot table's platform rows.
- **`GhcRelease`**: `{ version, bootstrap, label }`. The label is C218's value (`ghc-binary-9.8.4`).
- **Boot table** (`boot_table::table()`, milestone 966): `version_of(release, name, system) -> Option<&str>`. `None` means the library is not shipped on that system, or the release is absent.
- **Dependency table** (`boot_dependencies::table()`, spec 1653): `libraries(release)` gives the names. Measured equal to the boot table's linux rows for 9.8.4 and 9.2.4 (research R5).
- **`ResolvedComponent`** added via `closure_identity::compiler_supplied_component(name, Some((&release, &version)))`:
  - purl `pkg:hackage/<name>@<version>`;
  - C218 = `release.label`;
  - `sbom_tier = "build"`;
  - `artifact_presence: None` and `scope_evidence: None` when created. Spec 1671's pass then sets `NotInArtifact` and `BootstrapCompiler`.
- **`BootEdgeSummary`**: gains `bootstrap_set: usize`, the number of components the step added, for the INFO line.

## Order of operations (closure-only, `cli/scan_cmd.rs`)

1. `boot_library_edges::apply`:
   1. `close_reachable_set` (spec 1655);
   2. `add_whole_set` (spec 1674);
   3. **`add_bootstrap_sets` (new)**;
   4. edge drawing and C247 (spec 1653).
2. `bootstrap_boot_scope::apply` (spec 1671): marks every bootstrap-labelled component with no presence, so the added ones too.
3. `scan_fs::type_artifact_absent_edges`: edges into them become build dependencies.

## Invariants

- One purl, one component: the step inserts only purls not already held.
- A present component is never modified by the step (FR-003).
