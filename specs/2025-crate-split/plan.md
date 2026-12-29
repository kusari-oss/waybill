# Implementation Plan: split waybill-cli into crates whose dependencies point one way

**Branch**: `2025-crate-split` | **Spec**: `spec.md` | **Research**: `research.md`

## Technical context

- A Cargo workspace whose members today are `waybill` (`waybill-cli/`), `waybill-common` and `xtask`. `waybill-ebpf` builds outside it.
- Each crate MUST compile on stable with the pinned toolchain, on Linux, macOS and Windows, with and without `--features ebpf-tracing`.
- Moving a module to another crate changes paths and visibility, and nothing else (D2).

## Constitution check (4.3.0, amended to 5.0.0 here)

- **VI. Three-Crate Architecture:** violated by design. This plan's first phase amends it to 5.0.0, "Crates by Responsibility" (D7), in its own PR before any code moves (FR-008).
- **Pre-PR Verification:** unchanged. Every phase runs the full gate.
- **V. Specification Compliance:** every phase leaves each SBOM byte-identical (D2, SC-004).

## Phases, one pull request each

1. **Principle VI** (this PR): constitution 5.0.0, the map `docs/architecture/crates.md`, and the test `crate_layers::every_dependency_points_down` (FR-001, FR-007, FR-008). No code moves.
2. **Prototype one family.** The OS package databases can't move alone: everything they use from the rest of `waybill-cli` must sit below them, and the cataloger interface still reaches up (`measurements/os-family-deps.md`). So the prototype is two PRs:
   - **2a, `waybill-catalog` (layer 6):** the interface items the family uses (`Cataloger`, `CatalogOutput`, `Tag`, the facts and losses types, the walker registry, `safe_walk`, `PackageDbEntry`), re-exported from their old paths so their callers don't change. Two need an inversion first. `CatalogContext` carries per-reader settings, so it names readers. `SharedWalker` calls the census report directly.
   - **2a as built:** the whole cataloger interface moved, not only what the OS family uses. `CatalogContext` carries every reader's options, and its types reach `selection`, `inputs`, `document` and the binary identity. The maintainer chose one `&dyn Any` slot for the identity (2026-12-29), so that binary analysis stays out of layer 6. Source guards (`cataloger_reachability`, the walker audit) now cover every program crate, because a guard that walks only `waybill-cli/src` silently loses code moved out of it.
   - **2b, the family crate (layer 5):** the OS package databases (dpkg, opkg, ipk, rpm, apk, alpm, brew, Yocto, `control_file`), 17.6k lines. The modules that name it from outside (the reader registry, `file_hashes`, the binary predicates, one opkg key in `generate`, `installed_lib`) go through the registry or `waybill-common`. Measured against main per FR-003: the local clean build with 3 jobs and with all cores, each compile's peak memory, a one-line reader edit's rebuild time and recompiled units, and CI's part compile times. This phase decides whether family crates deliver SC-001 and SC-002 before the rest follow (D6).
3. **The cataloger interface:** the `Cataloger` trait, `CatalogOutput`, facts, losses, the walker registry, path exclusion, the walker, `PackageDbEntry`, and the helpers shared across families (R3). The reader-owned property keys move to `waybill-common`, which breaks the writers' upward edges.
4. **The remaining families,** one per PR, largest first.
5. **The scanner, then the document writers, then the features.** `waybill-cli` keeps only the command line.

Each phase re-measures the module graph before it starts (spec Assumptions), and updates `docs/architecture/crates.md`'s table and map.

## Decided against (research.md)

- **One crate per ecosystem,** about 60 (D6).
- **One crate for all readers:** 190k lines in one compile, which likely misses SC-002.
- **Grouping by size:** crates follow responsibility.
