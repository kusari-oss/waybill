# What each reader records as a project's location (FR-001)

At `main` `b3f0b0a0`. One probe tree with a minimal project of each ecosystem under `sub/<dir>/`, scanned once; the table is read from the CycloneDX document's `waybill:source-files` on each main module. Every row was run.

Inside the scan a path is either a root-relative file path or a `path+file://<absolute directory>` marker; the marker is made root-relative only when a document is written (`scan_fs/sbom_path.rs::relativize_path_file_marker`), which is why the document shows a bare directory for those readers. `scan_fs/workspace_root.rs::derive_workspace_root` already turns either form into the project's directory (`.` for the scan root), and is what this feature uses.

| Reader | Recorded in the document | Shape | Directory derived | Right? |
|---|---|---|---|---|
| cargo | `sub/rs/Cargo.lock` | file | `sub/rs` | right for a crate with its own lockfile; **wrong for a workspace member**, which records the workspace's shared lockfile |
| cocoapods | `sub/pod/Podfile` | file | `sub/pod` | right |
| composer | `sub/php/composer.json` | file | `sub/php` | right |
| cmake project | `sub/cm/CMakeLists.txt` | file | `sub/cm` | right |
| dart | `sub/dart/pubspec.yaml` | file | `sub/dart` | right |
| elixir | `sub/ex/mix.exs` | file | `sub/ex` | right |
| erlang | `sub/erl/src/waybill_fixture_erl.app.src` | file | `sub/erl/src` | **too deep**: the project is `sub/erl` |
| gem | `sub/rb/Gemfile.lock` | file | `sub/rb` | right |
| golang | `sub/go/go.mod` | file | `sub/go` | right |
| haskell | `sub/hs/waybill-fixture-hs.cabal` | file | `sub/hs` | right |
| maven | `sub/mvn` | directory marker | `sub/mvn` | right |
| npm | `sub/js` | directory marker | `sub/js` | right |
| nuget | `sub/cs/waybill-fixture-cs.csproj` | file | `sub/cs` | right |
| pip | `sub/py` | directory marker | `sub/py` | right |
| scala | `sub/sc/build.sbt` | file | `sub/sc` | right |

## Readers for which the derived directory is wrong

- **cargo workspace members**: the directory derived is the workspace's, which is larger than the crate's. Larger is the unsafe direction (the crate would be judged to contain what it does not). Fixed in this change with a hint the reader records and no document carries (plan research R3).
- **erlang**: the directory derived is `src/` inside the project, which is smaller than the project's. Smaller is the safe direction: an Erlang project is at worst not inferred as root when something beneath its real directory was lost. Left as is and listed for a follow-up.

## Found on the way

The longest-common-prefix tiebreaker (`root_selector.rs::pick_by_lcp`) takes the parent of each main module's first source path as its directory. For the three readers that record a directory marker (pip, npm, maven) that is the parent of the project's directory, and it is absolute while the other readers' paths are relative, so a tree mixing the two shapes has no common prefix and falls through to the placeholder. Not changed here; it is why this feature's prefix fixture uses two Go modules.
