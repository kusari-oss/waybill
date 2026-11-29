# Implementation Plan: Scope for GHC boot libraries in closure documents

**Branch**: `1671-boot-library-scope-closure` | **Date**: 2026-11-29 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1671-boot-library-scope-closure/spec.md`

## Summary

Measured on current main (research R1): 244 boot libraries across the five
closure goldens, 74 of them the bootstrap compiler's, none scoped. The
project compiler's are unscoped on purpose (milestones 1276/1277, invariant
I9, research R2) and stay so. The bootstrap compiler's are never linked into
the project, so they are marked not-in-artifact by compiler role, through the
existing `ArtifactPresence::NotInArtifact` native mapping (CycloneDX
`excluded`, SPDX 2.3 `BUILD_TOOL_OF` to the root, SPDX 3 `usesTool` with `scope: build`). Each records C203
`bootstrap-compiler`. I9 narrows to the project compiler, I10 learns the new
value, and a new invariant asserts every bootstrap boot library is marked.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only: `waybill_common::resolution::{ArtifactPresence, ScopeEvidence}`, `ClosureCompilers`/`GhcRelease.bootstrap`, `resolve::boot_library_edges`. **Zero new Cargo dependencies** (FR-011).
**Storage**: N/A. In-process per scan.
**Testing**: cargo-nextest via the gate; a stub-nix closure fixture test in all three formats with `assert_parity`; corpus invariants I9, I10 and a new one; mutation test on the assignment.
**Target Platform**: all waybill hosts; tests use the existing stub-nix fixtures.
**Project Type**: CLI (single Rust workspace).
**Performance Goals**: none. One pass over components.
**Constraints**: non-closure documents and closures with no GHC byte-identical (FR-010). No purl, version, C218/C219 or edge changes (FR-009).
**Scale/Scope**: 74 components across 5 closure goldens × 3 formats, plus SPDX edge typing for their incoming edges.

## Constitution Check

| Principle | Check | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new crate | pass |
| IV. Type-driven correctness | new `ScopeEvidence` variant in an exhaustive match; compiler role from `GhcRelease.bootstrap` | pass |
| V. Specification compliance | native scope/lifecycle carriers (R4); C203 gains a value, no new row | pass |
| IX. Accuracy | marks only what is never linked; project boot libraries keep their exemption | pass |
| X. Transparency | C203 says why each is marked | pass |

No violations.

## Design

1. **`ScopeEvidence::BootstrapCompiler`** in `waybill-common/src/resolution.rs`,
   wire value `bootstrap-compiler`, added to the exhaustive `as_str`.
2. **New pass** `resolve/bootstrap_boot_scope.rs::apply(&mut components,
   Option<&ClosureCompilers>) -> usize`. For each component whose C218 label
   is a `GhcRelease` with `bootstrap == true` in `ClosureCompilers.seen` and
   whose `artifact_presence` is `None`: set `NotInArtifact` and
   `scope_evidence = Some(BootstrapCompiler)`. Called in `cli/scan_cmd.rs`
   immediately after `boot_library_edges::apply` (which adds spec 1655's
   libraries), under the same `nix_closure` guard, with one INFO line.
3. **Emitters**: none expected to change; verify the existing
   `artifact_presence` → native mapping and C203 emission handle a component
   with no closure role. If C203 emission is gated on C182, widen the gate to
   `scope_evidence.is_some()`.
4. **Catalog**: C203 row in `docs/reference/sbom-format-mapping.md` lists the
   new value. C203's parity extractors read the value generically; confirm.
5. **Invariants** (`waybill-cli/tests/corpus_harness_195/invariants/checks/`):
   I9 excludes C218 labels starting `ghc-binary-`; I10 `decided()` maps
   `bootstrap-compiler` to a decided-not-in-artifact state; new
   `bootstrap_boot_scope.rs` check: every C218 `ghc-binary-*` component is
   non-runtime.

## Project Structure

```text
waybill-common/src/resolution.rs                         ScopeEvidence variant
waybill-cli/src/resolve/bootstrap_boot_scope.rs          new pass + unit tests
waybill-cli/src/resolve/mod.rs                           module
waybill-cli/src/cli/scan_cmd.rs                          call site
waybill-cli/tests/bootstrap_boot_scope.rs                fixture test, 3 formats
waybill-cli/tests/corpus_harness_195/invariants/checks/  I9, I10, new check
docs/reference/sbom-format-mapping.md                    C203 value
waybill-cli/tests/fixtures/public_corpus/nix-closure-*   15 goldens (dispatch)
```

## Phase outputs

- research.md (R1–R5), data-model.md, contracts/c203-bootstrap-compiler.md,
  quickstart.md, measurements/.
