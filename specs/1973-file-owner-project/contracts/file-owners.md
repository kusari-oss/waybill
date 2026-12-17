# Contract: who owns a file found at a path, and where a flake's edges go

Observable in every format through `dependencies` (CycloneDX), `DEPENDS_ON` / `BUILD_DEPENDENCY_OF` (SPDX 2.3) and dependency relationships (SPDX 3).

## C1. A flake beside a project

- **Given** a `flake.lock` in a directory holding one or more main modules, of any ecosystem,
- **then** each of them depends on each input the lock's root node declares, with build scope.
- **Given** a directory holding only a git submodule, **then** the submodule does.

## C2. A flake with no project in its directory

- **Given** a `flake.lock` whose directory holds no project,
- **then** the owners are those of the nearest ancestor directory that holds one, by C1;
- **and if** no directory up to the scan root holds one, the document's subject depends on each root input, with build scope.

A project below the flake does not own it. A project above it does, when nothing nearer does (#961's "never above" is reversed).

## C3. A project's directory

- A cargo crate's directory is the directory of its `Cargo.toml`, whatever lockfile it records.
- An Erlang project's is the directory above its `src/`.
- A cargo virtual workspace's root directory holds no project, so a file there follows C2, or the requirements-file rule (C5) for no project.

## C4. Flake edges

Each edge from a flake input reaches the node its lock resolves the input to, with `follows` applied. Its revision is the one that lock pins, whatever other locks or nodes of the same name the scan holds.

## C5. Requirements files

- Every file the pip reader reads as a requirements file attaches to its owner by spec 1537's rule: the best-ranked project of the nearest directory holding one, else the subject.
- That covers `<scope>-requirements*.txt` and requirements files in listed dot-directories.

## Unchanged

- Every other owner-attached file (CMake fetches, searches and links) keeps spec 1537/1538's rule, with C3's directories.
- The classifier and every orphan label.
