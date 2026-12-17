# The three-crate tree after (T017)

The release build of the branch, on T003's tree (`anyhow` 1.0.97, 1.0.102 and 1.0.104 from the local Cargo cache), against `crate_tree_before.json`'s prediction.

| | predicted | observed |
|---|---|---|
| components | three `pkg:cargo/anyhow@<v>`, nothing from the crates' `Cargo.lock`, no `.crate` file component | the same (124 before) |
| each | no role, `crate-file`, `analyzed`, `MIT OR Apache-2.0`, SHA-256 and SHA-512, no edges, no C45 | the same; `anyhow@1.0.102`'s SHA-256 `7f202df86484…` equals the Cargo index checksum |
| root | the synthetic placeholder, depending on exactly the three | the same |
| cargo composition | `assemblies` not `complete` | `assemblies` `incomplete`, `dependencies` `unknown` |
| C104 | `complete` | **`partial`, `transitive-edges-unresolvable: cargo`** |

**The miss:** milestone 177's rule marks an ecosystem whose `analyzed`-tier components have no `source`-tier counterpart. A cached crate's own dependencies are not in the document, so `partial` is correct. Before the change the same rule fired for `generic` (the archive `file` components), so the verdict is `partial` either way and only the ecosystem it names moved.
