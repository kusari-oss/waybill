# Implementation Plan: Which project a file belongs to (#2026, #2027, #2028 in part)

**Branch**: `1973-file-owner-project` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1973-file-owner-project/spec.md`

## Summary

One owner rule for every file found at a path, and exact flake edges:
- **US1 (#2026):** a `flake.lock` is owned through spec 1537's owner index: every main module of the nearest directory holding a project, else a submodule there, else the document's subject. Any ecosystem's main module qualifies.
- **US2 (#2027):** a flake input's dependencies are written as their targets' package URLs, so they resolve exactly.
- **US3 (#2028, requirements half):** the owner index uses the pip reader's own test for a requirements file.
- **US4:** a main module's directory comes from one function. It uses the reader's directory hint (cargo, Erlang), so a crate is placed by its own `Cargo.toml`, not the workspace's lock.

Research: [research.md](research.md).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `serde_json`, `tracing`. **Zero new Cargo dependencies.**
**Storage**: N/A. All state is in process per scan.
**Testing**: cargo-nextest (the gate), integration suites under `waybill-cli/tests`, the corpus through `public-corpus.yml`.
**Target Platform**: Linux, macOS, Windows (the gate's three lanes).
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**: none new. `pass:nix-flake-inputs` builds one owner index, which is linear in the components, and only when the scan has flake inputs.
**Constraints**: documents change only as predicted (FR-010); corpus goldens only through `regen_goldens`.
**Scale/Scope**:
- committed documents: 6 CycloneDX documents and their SPDX twins (research R5);
- corpus: one golden target, `haskell-security-advisories`;
- outside the committed documents: the census `/usr/lib` and caliptra-sw.

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No dependency. |
| III. Fail Closed | Pass. Nothing new can fail. |
| IV. Type-Driven Correctness | Pass. The new boundaries carry package URLs as `Purl`: flake owners and flake root anchors. They become strings only where they join the anchor state that is already string-typed, in `pass:root-anchors`. Retyping that state, and the owner index's existing `&str` queries, is out of scope. A project's directory becomes one function, and a requirements file one test, where each had two copies that disagreed. |
| V. Specification Compliance | Pass. No new key. Root edges to flake inputs are typed by scope, as the formats already type anchors. |
| VII. Test Isolation | Pass. New fixtures use synthetic `waybill-fixture-*` names. |
| VIII. Completeness | Pass, improved. 15 census packages and every caliptra-sw flake input gain their place in the graph. |
| IX. Accuracy | Pass, improved. No edge names another lock's revision, and no file is given to one arbitrary crate. |
| X. Transparency | Pass. Flake inputs a project does not own are build dependencies of the subject, not unexplained orphans. |

Re-checked after Phase 1: no change.

## Design

### US2: exact flake edges (`scan_fs/package_db/nix/mod.rs`)

- In `emit_for_lockfile`, each entry's `depends` holds `identify(target).purl.as_str()`, not `.name`.
- The edge pass's `resolve_exact_purl_dep` already resolves these. A target with no identity is skipped, as today.

### A project's directory (`scan_fs/declared_attach.rs`, `generate/root_selector.rs`)

- New `pub(crate) fn project_dir(c, scan_root, canonical_root, mode) -> Option<PathBuf>`, root-relative, in `declared_attach.rs`, beside `project_path`. It tries, in order (research R3):
  - a component from an opened archive: its rewritten source path;
  - otherwise `root_selector::MANIFEST_DIR_KEY`;
  - otherwise `project_path` (the first source path naming a directory, else the first).

  The result goes through `derive_workspace_root`.
- **Callers:**
  - `OwnerIndex::build` uses it instead of its inline `project_path` + `derive_workspace_root`.
  - `root_selector::own_directory` calls it (with its scan-root forms) and keeps returning a `/`-separated `String`.

### US1: owners of a flake

- **The owner index's candidates hold `Purl`** (a submodule's package URL is parsed once at build; an unparsable one is skipped with a DEBUG line). `owner_of` and `enclosing` keep returning `&str` through `as_str`, so their callers do not change.
- **`OwnerIndex::flake_owners(rel_file) -> FlakeOwners<'_>`:**
  - `Projects(Vec<&Purl>)`: every main-module candidate (rank below `RANK_SUBMODULE`) of the nearest directory, walking up from the file's own, that holds any candidate;
  - `Projects(vec![submodule])` when that directory holds only a submodule;
  - `Subject` when no directory up to the scan root holds one.
- **`nix::attach_inputs_to_projects`:** it takes the root, the scan mode and the submodule directories, and builds an index.
  - For each emitted root input (the internal root-input marker), the owners are found by its lock path.
  - `Projects`: an edge from each owner except the input itself, as today.
  - `Subject`: the input's `Purl` goes into the returned flake root anchors, a `Vec<Purl>` sorted by `as_str` and de-duplicated (`Purl` has no `Ord`).
  - With no root input in the scan, it returns before building the index, so scans without flakes do no new work.
  - `owners_of` and the source-type filter are removed.
- **`pass:nix-flake-inputs`:**
  - It moves after `pass:cmake-mark-vendored` (T007's finding, below), and relationships are still appended at the same point relative to every other relationship.
  - It reads `SubmoduleDirs`, `Root`, `ScanMode`, and writes `Relationships` and a new `FlakeRootAnchors` resource (`ComponentPassState.flake_root_anchors: Vec<Purl>`).
  - Its index is built before `pass:cmake-search-pair` and `pass:cmake-mark-vendored` edit components; `pass:owner-edges` builds its own afterwards. They agree only if those two passes change no main module and no main module's paths. **Checked (T007): they do not agree.** `pass:cmake-search-pair` removes a CMake project that an installed record or a submodule absorbs (spec 1618 FR-005), so an index built before it could give a flake to a removed project. `pass:nix-flake-inputs` therefore moves to just after the two CMake passes, still before `pass:owner-edges` and de-duplication. Neither CMake pass appends relationships, so the relationship order is unchanged.
- **`pass:root-anchors`:** it reads `FlakeRootAnchors`, converts them to strings, and adds them to the anchors and to `non_runtime_root_anchors` (research R5).

### US3: the requirements-file test

- `declared_attach::is_requirements_file` is removed. `members_by_file` calls `pip::requirements_txt::is_requirements_file(&rel, None)`.

### What does not change

- The classifier, and the flake reader's markers (spec 1972).
- The lifecycle scope rewrite: edges to flake inputs become build edges in `pass:lifecycle-scope-edges`, after this pass, as today.
- Every other owner index consumer (CMake fetch, compile, link and search attachment), apart from US4's directories.

### Documentation

- **CHANGELOG:**
  - flake ownership;
  - exact flake edges;
  - requirements file names;
  - virtual-workspace roots.
- **CLAUDE.md:** "Recent Changes".
- **`docs/ecosystems.md`, Nix section:** who a flake belongs to.

## Project Structure

### Documentation (this feature)

```text
specs/1973-file-owner-project/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── file-owners.md
├── measurements/
│   ├── fetch_locks.sh
│   ├── flake_edges.py
│   ├── predict.py          (T003)
│   └── check_diff.py       (T004, spec 1972's shape)
└── tasks.md
```

### Source Code (repository root)

```text
waybill-cli/src/
├── scan_fs/declared_attach.rs        project_dir, flake_owners, the requirements test
├── scan_fs/package_db/nix/mod.rs     exact depends, owners through the index
├── scan_fs/component_passes.rs       FlakeRootAnchors, the two passes
├── generate/root_selector.rs         own_directory through project_dir
waybill-cli/tests/file_owners.rs      new suite (all stories)
```

**Structure Decision**: existing modules only. One new integration suite, `file_owners.rs`, with baselines saved at the base commit under `tests/fixtures/file_owners/` (`WAYBILL_UPDATE_FILE_OWNERS`).

## Complexity Tracking

None.
