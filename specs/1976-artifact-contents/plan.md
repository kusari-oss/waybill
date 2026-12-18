# Implementation Plan: A crate's document holds what its artifact links (#2020, #2052, #2021)

**Branch**: `1976-artifact-contents` | **Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1976-artifact-contents/spec.md`

## Summary

A cargo crate's `--split` document lists every crate its workspace's lockfiles reach, as runtime. Measured on caliptra-rom (research R0): 318 crates besides itself, where cargo's image holds 28.

Three changes, one walk.
- **Edges carry the manifest section that declares them** (R4). The cargo reader keeps each member's sections and records its dependencies' kinds in an internal annotation, and the edge loop emits `DevDependsOn`/`BuildDependsOn`. Proc-macro crates are marked from `cargo metadata` (already run online) and in-tree manifests.
- **Scope is derived per document from where its walk starts** (R5), by one function, `cargo_scope::derive`:
  - **The whole document** runs it from every member, in a component pass before edge typing. It replaces the reader's closure, which leaks members' dev dependencies into the runtime set.
  - **Each `--split` document** runs it from its subject.
  - **The walk carries a lockfile context** (R6), read from each edge's existing `provenance.source`, so a project never walks into another lockfile's edges (#2052).
- **An operator's per-crate configuration** (`--cargo-build-args`, R9) is applied with `cargo tree -p` (R1; `cargo metadata` unifies features, measured). It runs offline with `RUSTUP_AUTO_INSTALL=0`, so nothing is fetched or installed (R2).
  - **The record:** the outcome goes into C338. Crates the configuration leaves out are C60 `not-needed` with C61 `cargo-configuration` (R7).
  - **Not applied:** a configuration that cannot run is recorded as not applied and changes nothing else.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only. `serde`/`serde_json` (metadata, annotations, the record), `toml` (member manifests, already parsed), `clap` (the option), `tracing`, `anyhow`/`thiserror`, `std::process::Command` with the m205 timeout pattern. **Zero new Cargo dependencies.**
**Storage**: N/A: in-process per scan.
**Testing**:
- **Suite:** cargo-nextest (the gate) and a new integration suite, `waybill-cli/tests/artifact_contents.rs`. It uses synthetic trees: hand-written lockfiles for the edge and leak cases, and path-only workspaces with a generated lockfile for the configuration cases, so `cargo tree --offline` needs no registry cache.
- **Unit tests** for the derivation, the argument parser and the `cargo tree` line parser.
- **Ground truth:** caliptra-sw, measured by hand against cargo (`measurements/`).

**Target Platform**: Linux, macOS, Windows (the gate's three lanes). The configuration tests need `cargo` on `PATH`, which every lane has.
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**:
- **No configuration:** no new subprocess. `cargo metadata`'s output is already read; only two more fields are parsed.
- **With a configuration:** four `cargo tree` calls per configured crate, 0.16–0.41 s each, measured.
- **The derivation:** linear in components plus edges, once per document.

**Constraints**:
- documents change only as predicted (FR-013, T002, T017);
- a scan writes nothing into its tree (spec 1975's debug check runs in every test);
- corpus goldens only through `regen_goldens`.

**Scale/Scope**:
- the cargo reader (`scan_fs/package_db/cargo.rs`, about 5,300 lines), the edge loop (`scan_fs/mod.rs`) and one new component pass;
- `generate/split.rs` and a new `resolve/cargo_scope.rs`;
- the option (`cli/scan_cmd.rs`) and one new document row;
- the B2 parity extractor.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status |
|---|---|
| I. Pure Rust | Pass. No new crate. `cargo` is run as a subprocess, as m205 already does. |
| III. Fail closed (scan mode → X) | Pass. A configuration that cannot be applied is recorded (C338), never guessed. Without evidence, a proc-macro is not assumed. |
| IV. Type-driven | Pass. `CargoBuildConfig`, `NotAppliedReason` and a derived-scope result type. Package URLs stay `Purl`. No `unwrap` outside `#[cfg(test)]`. |
| V. Specification compliance | Pass. Scopes use native fields: CycloneDX `scope`, SPDX 2.3 typed relationships, SPDX 3 `LifecycleScopedRelationship`. The new record and values go through the catalog with extractors. CycloneDX cannot type an edge (#1701), so B2 compares what both formats can state (R7). |
| VII. Test isolation | Pass. The configuration tests use path-only workspaces and `--offline`. The not-applied tests use a fake `cargo` on `PATH`. |
| VIII. Completeness | Pass. Nothing is dropped: dev, build and out-of-configuration crates stay in the document, scoped (FR-004). |
| IX. Accuracy | This feature's point. The ROM's runtime set goes from 318 crates to cargo's 28 (with a configuration). |
| X. Transparency | Pass. C338 states the configuration, its outcome and its reason. C61 `cargo-configuration` and C62 `proc-macro` name the evidence. |
| XI/XII. Enrichment | Not touched. |

No violations, so Complexity Tracking is empty. Re-checked after Phase 1: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1976-artifact-contents/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/
│   ├── cargo-build-args.md
│   ├── configuration-record.md
│   └── scope-derivation.md
├── checklists/requirements.md
└── measurements/
    ├── cargo_reach.sh, classify.py, rustup_probe.sh
    ├── caliptra.md, cases2020.md
    └── predict.py, check.py, goldens.md, after.md   (at implement)
```

### Source Code (repository root)

```text
waybill-common/src/types/annotation_keys.rs     # two internal keys
waybill-cli/src/
├── cli/scan_cmd.rs                             # --cargo-build-args (CargoCliFlags), parse, ScanRequest
├── scan_fs/
│   ├── catalog/{mod.rs,context.rs}             # CatalogContext.cargo: &CargoOptions
│   ├── mod.rs                                  # edge loop types edges; pass-2 typing limited to go-mod-why
│   ├── component_passes.rs                     # pass:cargo-scopes before pass:lifecycle-scope-edges
│   └── package_db/cargo.rs, cargo/
│       ├── sections.rs  (new)                  # per-member sections, dependency kinds, proc-macro marks
│       ├── configured.rs (new)                 # parse --cargo-build-args, run cargo tree, map lines, C338 fact
│       └── source.rs                           # unchanged
├── resolve/cargo_scope.rs (new)                # derive(): R5 + R6
├── generate/split.rs                           # project_for_root: lockfile context + derive per subject
├── generate/{cyclonedx/metadata.rs,spdx/annotations.rs,spdx/v3_annotations.rs}   # C338 rows
└── parity/extractors/                          # C338 extractors, B2's CycloneDX rule
waybill-cli/tests/artifact_contents.rs (new) + tests/fixtures/artifact_contents/
docs/reference/sbom-format-mapping.md          # C338; C61, C62 values; B2 note
docs/user-guide/cli-reference.md, CHANGELOG.md, CLAUDE.md
```

**Structure Decision**: the existing three-crate workspace. The cargo reader gains two submodules beside `cargo/source.rs` rather than growing `cargo.rs` further. The derivation lives in `resolve/`, next to spec 1269's propagation, because both the scan and `--split` call it.

## Complexity Tracking

No constitution violations.
