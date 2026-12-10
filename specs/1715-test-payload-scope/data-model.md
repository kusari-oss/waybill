# Data model: spec 1715

All state is in process, per scan.

## Binary tier

| Item | Where | What |
|---|---|---|
| `Discovered.tree_names: HashSet<String>` | `binary/discover.rs` | Base names of every regular file the walk visits, claimed files excluded (R5). |
| `file_names::Strength { Whole, PathSegment }` | `binary/file_names.rs` (new) | How a name was found (R1). |
| `file_names::named(region, &tree_names, own_name) -> BTreeMap<String, Strength>` | same | `contracts/naming-rule.md`. Pure; unit-tested on byte strings. |
| `EmbeddedPathFinding.compiled_source_dirs: BTreeSet<String>` | `binary/embedded_paths.rs` | Directory segments of compiled, non-toolchain source paths (R5). |
| `NAMES_FILES_KEY = "waybill:names-files"`, `COMPILED_SOURCE_DIRS_KEY = "waybill:compiled-source-dirs"` | `binary/file_names.rs` | Internal annotations, written only when the binary names a tree file; listed in `is_internal_emission_key`. |

## Test-scope pass

| Item | Where | What |
|---|---|---|
| `TestRule::{NamedByTest, InstalledExampleDirectory, NamedByExample}` | `scan_fs/test_scope.rs` | New variants. `c62()` gives the wire values. A new `scope()` returns `Test` for every variant except the two Development ones. |
| `TestRule::NAMING: [TestRule; 3]` | same | Listed in C226 `scoped` only when non-zero (R9). |
| `naming::Index` | `scan_fs/test_scope/naming.rs` (new) | Base name → candidate component indices, with their root-relative paths. |
| `naming::closure(components, relationships, namers, scope, rule, roots) -> NamingOutcome` | same | The fixed point (`contracts/naming-rule.md`). |
| `NamingOutcome { scoped: usize, not_named: BTreeSet<String>, kept_runtime: BTreeSet<(String, String)> }` | same | Its counts and lists for C226. |
| `TestScopeCoverage.{not_named, kept_runtime}` | `scan_fs/test_scope.rs` | Serialised only when non-empty. |
| `apply(components, relationships, inputs, roots)` | same | Gains `relationships` (FR-004). One call site, `cli/scan_cmd.rs`. |

## Relationships

- A test-scoped namer passes Test to what it names; an FR-006 component passes Development (step 4).
- `kept-runtime.by` is the runtime evidence: a namer's root-relative path, or a dependent's PURL.
- Nothing is added to the graph: scope only (FR-008). Reachability, containment and orphan reasons are unchanged (R8).

## Validation

- A component is scoped at most once, and never loses a scope.
- Components sharing a PURL are scoped together or not at all (`contracts/naming-rule.md`, all copies).
- Every component scoped by step 2 or 4 has a namer whose names include each of its source paths' base names.
- `not-named` and the scoped components are disjoint, as are `kept-runtime` and the scoped components.
