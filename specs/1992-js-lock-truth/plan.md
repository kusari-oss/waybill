# Implementation Plan: JavaScript lockfile truth (#2111, #1874, #1773, #1875)

**Branch**: `1992-js-lock-truth` | **Date**: 2026-12-22 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1992-js-lock-truth/spec.md`

## Summary

Four defects in the npm reader family, one change each:

- **US1 (#2111):** a new `Grammar::Npm` in `version_requirement.rs`. The lockfile-less path in `npm/walk.rs` gives a design-tier component the declared exact version (R1).
- **US2 (#1874, #1875):**
  - A lockfile-less project resolves through a lockfile only as a declared workspace member of that lockfile's project. The rule comes from the lockfile's own workspace record or the root's `workspaces` patterns (R2).
  - Members are read after every project with a lockfile, against their own root's entries, so the read order no longer matters (R3).
  - An npm component's C115 names make C104 `partial`, through a new C105 code, and the npm composition `incomplete` (R4).
  - A project's `package.json` is claimed, so the file tier does not also emit it (R5).
- **US3 (#1773):**
  - yarn v1 and Berry entries resolve each dependency's descriptor (`name@range`) to the version the lock gives it;
  - a pnpm project root takes its importer's `version`;
  - a workspace member takes the version its root's lock gives it (importer, `packages/<member>` walk-up, or descriptor), and the root loses an edge to a version only a member's path holds (FR-010, added at analyze);
  - in both cases, only for a name the lock holds at two or more versions, written as the `name version` key npm already uses (#262). Everything else stays a bare name (R6).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`
**Primary Dependencies**: existing only (`serde_json`, `serde_yaml`, `globset`). Zero new crates.
**Storage**: N/A
**Testing**: `cargo nextest run --workspace`; new integration suite `waybill-cli/tests/js_lock_truth.rs` over the probe trees, plus unit tests in each reader
**Target Platform**: Linux, macOS and Windows (CI lanes)
**Project Type**: CLI (`waybill-cli`)
**Performance Goals**: none new. Members are read in a second pass over the same parsed data; the descriptor index is one map per lockfile.
**Constraints**:
- documents change only as predicted, verified by a whole-document masked diff in every format;
- corpus goldens change only through `regen_goldens`.
**Scale/Scope**: about 6 source files, one new C105 code, one integration suite

## Code confirmed at plan time (main `a24256a45`)

| Concern | Where | What it does today |
|---|---|---|
| Project loop | `npm/mod.rs` 347–440 | Tier A lockfile, then B `node_modules`, then C `package.json`, per project in path order |
| Read-order dependence | `npm/mod.rs` ~412–426 | Tier C cross-resolves when `build_cross_workspace_index(&entries)` (`walk.rs` 72) is non-empty, i.e. when *any* earlier project had a lockfile; the index keeps the first version of each name |
| Dropped declarations | `walk.rs` 384–395 | in the cross-resolve path, an unresolved name goes to C115 and no component is emitted |
| Versionless declarations | `walk.rs` 398–449 | `build_npm_purl(&emit_name, "")`, `version: String::new()` |
| No npm grammar | `version_requirement.rs` 7–17 | `Grammar` has Composer, CocoaPods, Hex, Maven, Nuget, Pub, Helm |
| Root depends versioned | `walk.rs` ~600–688 | `name version` from `package-lock.json` only; yarn and pnpm roots get bare names |
| Berry deps | `yarn_lock.rs` 259–266 | `dependencies` keys only; values (`npm:1.0.0`) dropped |
| v1 deps | `yarn_lock.rs` ~729–740 | first token of `name range`; range dropped |
| v1 workspace patterns | `yarn_lock.rs` 1192, ~1290 | `yarn_workspace_patterns`, `yarn_member_pattern_set` (`globset`, `literal_separator`) |
| `name version` key | `scan_fs/mod.rs` ~938 | inserted for every npm, cargo and golang entry; a `name version` dependency resolves to it |
| Lone manifest | `file_tier/content_shape.rs` 143–156, `walker.rs` ~347 | a `package.json` with no sibling lockfile is a file-tier candidate unless claimed |
| Claims | `file_tier/dedupe.rs` 97–141 | component occurrences, plus `with_claimed_paths` |
| C105 vocabulary | `graph_completeness/reason_codes.rs` | closed set; `declarations-unread: N reader` is the nearest format |
| Composition degradation | `cyclonedx/compositions.rs` ~180–215 | codes naming ecosystems make that ecosystem `incomplete` |

Measured on main at `a24256a45` (`order-a`, `order-b`, `workspace`):
- `order-a` gives C104 `partial` with C105 `transitive-edges-unresolvable: npm`, and C159 0;
- `order-b` gives `complete` with C159 1.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | out of scope | N/A |
| IV. Type-driven, no production `.unwrap()` | project role is an enum; the grammar is a `Grammar` variant | Pass |
| V. Specification compliance | the version is a PURL version, the CycloneDX `version` and SPDX `versionInfo`; no format field added. The C105 code is a waybill row, documented | Pass |
| VI. Three-crate architecture | all in `waybill-cli` | Pass |
| VII. Test isolation | the new suite scans synthetic trees with a fresh `HOME`, `--offline` | Pass |
| VIII. Completeness | a dropped declaration (`order-b`) is kept or flagged; no component is removed except the duplicate file-tier `package.json` | Pass, strengthened |
| IX. Accuracy | wrong-version edges and a false `complete` are corrected | Pass, strengthened |
| X. Transparency | an unresolved declaration lowers C104 with a reason that counts it | Pass, strengthened |
| XI/XII. Enrichment | unchanged | N/A |

Post-design re-check: unchanged, all pass. One trade-off is recorded: R6 writes a versioned key only where the lock holds a name at two or more versions. That matches #262, so single-version edges are byte-identical.

## Project Structure

### Documentation (this feature)

```text
specs/1992-js-lock-truth/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
└── measurements/
    ├── js-probe.sh, trees/, specify-time.md
    ├── baselines.md        # T001–T004: suite census, corpus/quality/bench, real two-version locks
    ├── predictions.md      # per-target predicted changes, base binary
    └── after.md, corpus-local.md, quality-bench.md, mutations/
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/
├── version_requirement.rs        # Grammar::Npm (US1)
├── npm/
│   ├── mod.rs                    # two-pass project loop, member detection (US2)
│   ├── walk.rs                   # exact versions; root depends from yarn/pnpm locks (US1, US3)
│   ├── workspace_members.rs      # NEW: which projects a lockfile's project declares as members (US2)
│   ├── yarn_lock.rs              # descriptor index, versioned deps for ambiguous names (US3)
│   └── pnpm_lock.rs              # importer versions for the root (US3)
├── ../file_tier/ (claims)        # npm project manifests claimed (US2, #1875)
waybill-cli/src/generate/
├── graph_completeness/reason_codes.rs, document.rs   # declared-dependencies-unresolved (US2)
└── cyclonedx/compositions.rs     # the code names its ecosystem (US2)
waybill-cli/tests/js_lock_truth.rs # NEW: the probe trees as tests, all formats
docs/reference/sbom-format-mapping.md (C105), docs/ecosystems.md, CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision**: all changes are in the existing npm reader family and the document generators. One new module (`workspace_members.rs`) keeps the member rule in one place, where the mutation can find it.

## Phases

- **Phase 0, research:** [research.md](research.md), R1–R8.
- **Phase 1, design:**
  - [data-model.md](data-model.md);
  - [contracts/wire.md](contracts/wire.md);
  - [quickstart.md](quickstart.md).
- **Agent context:** `update-agent-context.sh` is not run, per the project's rule. The spec note goes in `docs/development/spec-notes.md` at close-out.

## Complexity Tracking

None. No principle is violated.
