# The probe on the head (T017)

`probe.sh` with the head binary (branch `1995-completeness-claims`, debug, macOS arm64, 2026-12-23) against main's documents from T002. Each document was compared whole after `jq -S`, with serial numbers, timestamps, creation info and content-addressed SPDX identifiers masked. 11 trees, 33 documents.

**The probe commits each tree afresh**, so a root named after its directory carries a new commit SHA on every run (`pkg:generic/vcpkg-alone@<sha>`), and the SPDX 3 root's content-addressed id with it. With the 40-hex SHA and the `pkg-root-…` id masked as well:

## Unchanged (SC-003)

`cargo-plain`, `fetch-alone`, `fetch-root`, `uv-c115`, `vcpkg-alone`, `conan-alone`: identical in every format.

## Changed, each by the contract

| Tree | Main | Head |
|---|---|---|
| `gem-c115` | C104 `complete` | `partial`, C105 `declared-dependencies-unresolved: 2 gem`; gem's `assemblies` and the gems' own claims lose `complete` (SPDX 3: `noAssertion` to `NoAssertionElement` for gems with no dependencies) |
| `cargo-scripts` | `complete` | `partial`, C105 `file-components-unattached: 2` |
| `vcpkg-root` | root → pypi only; port `orphan-reason=foreign-build-system`; C105 `multi-ecosystem-partial-root: vcpkg; …` | root → port and pypi; no orphan reason; `multi-ecosystem-partial-root` gone |
| `conan-root` | root → pypi only; package orphaned with no reason; C105 `multi-ecosystem-partial-root: conan; …` | root → Conan package and pypi; `multi-ecosystem-partial-root` gone |

Both `multi-ecosystem-partial-root` codes disappear because the root now reaches the ecosystem it did not.
