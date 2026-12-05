# Behaviour with the input absent (FR-003)

Measured at `03af5fe5` with the trees of `waybill-cli/tests/cataloger_inputs.rs`; the documents and warnings are the baselines under `waybill-cli/tests/fixtures/cataloger_inputs/`.

| Case | C222 `git-submodule-coverage` | C231 `merged.existing-component` | Components | Warnings |
|---|---|---|---|---|
| with a submodule, host `git` | `pinned: 1` | 1 (the guarded fetch is recorded on the submodule's component) | 8 | none |
| no `.gitmodules`, no gitlink | absent | 0 (the guarded fetch is its own component, `conditional: 1`) | 8 | none |
| submodule, no `git` on `PATH` | `pinned: 0`, `git-unavailable: 1` | 0 | 8 | `git is unavailable; no submodule is pinned` |
| submodule, a `git` that exits 1 | `pinned: 0`, `git-unavailable: 1` | 0 | 8 | `git could not read the repository` |

- **git_submodule never returns an error.** Without `git`, or with one that fails, it returns no entries, an empty directory set and coverage counts. The document says so through C222. This feature keeps that: it is not a cataloger error.
- **cmake with an empty directory set** behaves as on a tree with no submodule. Nothing distinguishes "no submodules" from "the submodule reader could not run" inside cmake today; C222 is where the reader of the document learns it.
- **A failing `git` is counted as `git-unavailable`**, not `git-refused`: the fixture's `git` fails its first command. Recorded as measured; not this feature's subject.
- **pip and installed_lib take no input from another reader**, so there is no absent-input case for them.
- **The registry-build fallback**: see `consumers.md`.
