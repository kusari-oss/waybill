# Data Model: Which project a file belongs to

No type is emitted that is not emitted today. The entities are in-process, per scan.

## Owner candidate (existing, `declared_attach::OwnerIndex`)

| Field | Meaning |
|---|---|
| directory | Root-relative; `""` is the scan root. From `project_dir` (below) for a main module, or the submodule's directory. |
| rank | `0` a pip main module, `1` any other main module, `2` a CMake project, `3` a git submodule (spec 1537, 1618). |
| package URL | The owner's identity, held as `Purl`. |

## `project_dir(component)` (new, replaces two copies)

The first that applies wins:

1. The component came from an opened archive (a source path containing `!/`): its first source path, as recorded.
2. The reader's directory hint, `waybill:manifest-dir` (internal; cargo, Erlang).
3. The first source path that names a directory in the tree.
4. The first source path.

The result goes through `derive_workspace_root` (a manifest file gives its directory, and a directory gives itself). `None` when nothing locates it.

## Owners of a file

| File | Owners |
|---|---|
| pip requirements file (the pip reader's own test) | The best-ranked candidate of the nearest directory holding one; else the document's subject (anchor). Unchanged rule, new test and directories. |
| `flake.lock` | Every main-module candidate (rank 0–2) of the nearest directory holding any candidate; if it holds only a submodule, the submodule; else the document's subject (anchor). Returned as `Purl`s. |

"Nearest directory" walks up from the file's own directory to the scan root inclusive.

## Flake root anchors (new state, `ComponentPassState.flake_root_anchors`)

- **What:** the package URLs (`Vec<Purl>`, sorted by `as_str`, de-duplicated) of root inputs of flakes with no owner.
- **Writer:** `pass:nix-flake-inputs`, before de-duplication.
- **Reader:** `pass:root-anchors`. It adds them to the document's anchors and to the non-runtime anchors (spec 1642: they shield nothing from build scope).

## Flake input dependencies

`PackageDbEntry.depends` of a flake input holds each target node's package URL, which the edge pass resolves exactly. It used to hold the target's bare name.
