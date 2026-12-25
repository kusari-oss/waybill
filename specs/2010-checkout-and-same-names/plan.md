# Implementation Plan: every checkout scan says what was scanned (#2073), and same-named projects keep both projects' evidence (#2150)

**Branch**: `2010-checkout-and-same-names` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

## Summary

**#2073:** `repository::decide` reads the checkout for every `--path` scan. The repository subject and `licence-files` keep their old condition, the placeholder case. The record gains `checkout_location`, `git+<url>@<commit>` for a clean checkout with a remote, with credentials removed. The three generators write it on a subject that is not the repository.

**#2150:** `package_db::fold_same_purl_project` unions a second same-PURL project's paths and dependencies into the first. npm, gem and cargo use it where they fold or dedup main modules. Cargo also uses it for a second manifest, told from a lock entry by the package URLs earlier manifests made, and Go's main-module insert uses `merge_shared_module_entry`.

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`. **Dependencies**: existing only. **Testing**: `cargo nextest run --workspace`; `waybill-cli/tests/checkout_and_same_names.rs`, a module of `it`. **Constraints**: documents change only as predicted (`measurements/predictions.md`); the regen run needs `-f nix_closures=always`.

## Design

| Piece | Where | Rule |
|---|---|---|
| C339 for every checkout | `scan_fs/repository/mod.rs` `decide` | the checkout is read unless `--repo` and `--git-ref` name it; the subject and `licence-files` only in the placeholder case |
| The native commit | `repository::checkout_location_of`; `generate/cyclonedx/metadata.rs`; `generate/spdx/document.rs`; `generate/spdx/v3_document.rs` | a CycloneDX `vcs` reference on `metadata.component`; the SPDX root's download location where it has none |
| The fold | `package_db/mod.rs` `fold_same_purl_project` | paths and `depends` |
| npm | `npm/mod.rs` main-module merge; `npm/walk.rs` dedup | fold |
| gem, cargo | `gem.rs`, `cargo.rs` dedups; `cargo.rs` branch (a) | fold; cargo's branch (a) folds paths only into an entry a manifest made, and records a lockless second manifest's declarations |
| go | `golang/legacy.rs` main-module insert | `merge_shared_module_entry` on `Occupied` |

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependencies |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: the commit is written in each format's native field (CycloneDX `externalReferences`, SPDX `downloadLocation`); C339 keeps its shape |
| VI. Three crates | Pass: `waybill-cli` only |
| VII. Test isolation | Pass: synthetic trees, `--offline`, fresh `HOME`, git with no system or global config |
| VIII. Completeness | Pass, strengthened: a second project's declarations are no longer lost |
| IX. Accuracy | Pass, strengthened: no project is dropped; one component per package URL is kept |
| X. Transparency | Pass, strengthened: the commit scanned is named |

## Phases

Research is the probe and `measurements/` (`classify.md`, `cost.md`). Tasks are in [tasks.md](tasks.md). `update-agent-context.sh` is not run, per the project's rule.
