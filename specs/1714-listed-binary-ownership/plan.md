# Implementation Plan: Listed binaries are contained, not orphans, and more of ROCm's unowned binaries get their owner

**Branch**: `1714-listed-binary-ownership` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1714-listed-binary-ownership/spec.md`

## Summary

Four changes:
- **Listed binaries are contained (US1).** A binary that a package or TheRock submodule lists in C227 becomes contained in its lister: `parent_purl`, emitted as CycloneDX nesting and SPDX `CONTAINS`/`contains`. So does a binary a record attributes: spec 1705's file → package edge becomes containment, under the same selection (clarification Q4, R10). Reachability already follows containment (spec 1541, research R1), so the 1,432 contradictory `unowned-binary` reasons disappear. C45 gains `contained-in-orphan` for a contained component whose container is itself unreachable (R3).
- **pkg-config `-l` names (US2).** The pkg-config reader learns `${pcfiledir}` and `Libs:`. Record matching adds the `-l` names, whatever the file's binary role (R4).
- **Vendored-tree builds (US3).** The binary reader records when all of a file's compiled paths lie in one vendored-tree chain. A file like that is contained in the vendoring project's record and keeps its nested tree identity (R5, revised at T018: tree components would share their PURL with spec 1534's nested copies).
- **Sysdeps names (US4).** TheRock's sysdeps libraries are named from their `third-party/sysdeps/linux/<name>/` build directory; the table stays as a fallback (R6).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only:
- `object` (unchanged) through the binary reader;
- the existing nesting machinery (`parent_purl`, CycloneDX builder, SPDX `CONTAINS`, `graph_completeness::add_containment_edges`);
- `serde_json`, `tracing`.

**Zero new Cargo dependencies** (FR-016).
**Storage**: N/A. All passes are in process, per scan.
**Testing**: `cargo nextest` (gate), plus a new test file `waybill-cli/tests/listed_binary_ownership.rs`:
- synthetic `waybill-fixture-*` trees;
- baselines saved at the base commit;
- `WAYBILL_UPDATE_LISTED_BINARY_OWNERSHIP` to regenerate.

The reader probe is an `#[ignore]` test (R9). Schema checks use the official CycloneDX 1.6/1.7 schemas, the vendored SPDX 2.3 schema and `spdx3-validate` 0.0.5.
**Target Platform**: Every platform waybill builds on; the inputs are ELF trees, readable on any host.
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**: No measurable change in SDK wall time (3 alternating rounds, base against branch). The new work is a per-file finding field and two passes over the entry list.
**Constraints**:
- byte-identical output where no input applies (FR-014);
- the formats' native containment only (Principle V);
- no attribution by install location or file name (FR-009, FR-013).

**Scale/Scope**: SDK: 1,432 listed binaries, 179 unowned, 11 pkg-config candidates, 11 vendored-tree builds, 23 sysdeps files. Corpus: 0 targets affected (R7).

## Constitution Check

| Principle | Assessment |
|---|---|
| I. Pure Rust, statically linked | Pass. No new crate. |
| III. Fail closed | Pass. An ambiguous chain, an unresolved pkg-config variable, two sysdeps directories, or an unmatched vendoring project attributes nothing, or attributes only as far as the evidence goes. |
| IV. Type-driven correctness | Pass. The new C45 values extend the closed `OrphanReasonCode` enum; matches stay exhaustive. `sole_tree` and `sysdeps_dir` are `Option`s, not sentinels. |
| V. Specification compliance | Pass. Containment uses the formats' own constructs: SPDX `CONTAINS`/`contains`, CycloneDX nested components (R2). No `waybill:*` row is added for it; C45's enum gains two values; C55's open enum gains `vendored-tree-build`. |
| VII. Test isolation | Pass. Synthetic `waybill-fixture-*` trees only. |
| VIII. Completeness | Pass. More shipped binaries get an owner, and nested children of reachable containers become reachable. |
| IX. Accuracy | Pass. Every rule reads the tree's own statements: C227 evidence, a `.pc` file's `-l`, a binary's compiled paths, TheRock's build paths. A name match alone is rejected (measured `rocr` → `rocrand`). |
| X. Transparency | Pass. C227 keeps the evidence for each containment. The two new orphan reasons say why a component stays unreachable. |
| II, VI, XI, XII | N/A or unchanged. |

**Post-design re-check:** Pass. The design adds no new output construct beyond two enum values, and reuses spec 1536's nesting and spec 1541's reachability.

## Project Structure

### Documentation

```text
specs/1714-listed-binary-ownership/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/{containment.md, pkgconfig-link-names.md, vendored-tree-builds.md, sysdeps-naming.md}
├── checklists/requirements.md
├── measurements/
│   ├── base.md                 # SDK facts at the base
│   ├── unowned.jq              # 179 unowned (walks nested components)
│   ├── listed_unowned.jq       # 1,432 listed yet unowned-binary
│   └── probe.md                # (task) the reader probe's SDK output
└── tasks.md                    # /speckit-tasks
```

### Source code

```text
waybill-cli/src/scan_fs/binary/embedded_paths.rs   # sole_tree, sysdeps_dir on EmbeddedPathFinding (R5, R6)
waybill-cli/src/scan_fs/binary/probe_1714.rs      # s1714 probe (R9); registered in binary/mod.rs under cfg(test)
waybill-cli/src/scan_fs/package_db/installed_lib/pkgconfig.rs  # ${pcfiledir}, Libs: -L/-l (R4)
waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs    # Live.link_names; match by -l, any role (R4); add_file_package_edges -> file_package_owners (R10)
waybill-cli/src/resolve/scope_propagation.rs       # shipped_packages also takes containers (R10)
waybill-cli/src/scan_fs/package_db/installed_lib/vendored.rs   # new: a qualifying build's project record as its owner, or the internal no-record marker (R5, revised at T018)
waybill-cli/src/scan_fs/package_db/installed_lib/contain.rs    # new: C227 listings -> parent_purl (R1)
waybill-cli/src/scan_fs/package_db/therock/join.rs # sysdeps name from the build path; stem from any path (R6)
waybill-cli/src/scan_fs/mod.rs                     # call the two passes after owned::attach (R8)
waybill-cli/src/generate/orphan_reason.rs          # contained-in-orphan, unrecorded-vendoring-project (R3)
waybill-cli/src/parity/extractors/*                # C45 values (catalogued strings)
docs/reference/sbom-format-mapping.md               # C45 enum
waybill-cli/tests/listed_binary_ownership.rs (+ fixtures/listed_binary_ownership/)
```

**Structure Decision**: Two new joins beside the existing installed-library joins in `installed_lib/`. Both need the records and the reader's findings, which exist together only after installed-library resolution, as with spec 1705's joins.

## Predictions to make before the measuring run (FR-015)

1. **SC-001:** per lister, how many listed binaries become reachable, and how many become `contained-in-orphan`. Method: the current document's dependency graph plus containment, by `unowned.jq`'s walk.
2. **SC-002:** the exact pkg-config list, from the new reader's `(dir, -l)` pairs over the SDK's `.pc` files.
3. **SC-003:** the 11 builds and their chains, from the probe's `sole_tree`; the nested children dropped (11, R5).
4. **SC-004:** sysdeps names per file, from the probe's `sysdeps_dir`, and the FR-012 measurement (R6).
5. **SC-005:** 179 → N, per group.
6. **SC-006:** committed baselines:
   - `llvm_runtime_ownership` and `rocm_versions_graph` change, by containment;
   - the pkgconfig suites change by `-l`, listed per file;
   - corpus 0.
7. **SC-008:** sizes. CycloneDX nesting moves components but adds little; SPDX adds one `CONTAINS` per contained file (about 1,450).

## Complexity Tracking

None. No constitution violation to justify.
