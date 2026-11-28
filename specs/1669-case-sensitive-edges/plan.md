# Implementation Plan: Dependency edges keep names that differ only in case

**Branch**: `1669-case-sensitive-edges` | **Date**: 2026-11-28 | **Spec**: [spec.md](spec.md)

## Summary

Edge resolution keys every non-pypi dependency name by `name.to_lowercase()` (`normalize_dep_name`, `waybill-cli/src/scan_fs/mod.rs:2572`), so case-differing names collide in `name_to_purl` / `scoped_name_to_purl` and the later insert wins (#1686). Replace the `_ =>` fallback with an exhaustive per-ecosystem case rule. Exact-case ecosystems key by the name as written and keep a folded secondary index, consulted only when the exact key misses, so a name that resolves today only by folding still resolves (FR-006). Fold ecosystems and pypi are unchanged.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only. **Zero new Cargo dependencies** (FR-009).
**Storage**: N/A, in process per scan.
**Testing**: cargo-nextest; integration test `waybill-cli/tests/case_sensitive_edges.rs`; unit tests in `scan_fs/mod.rs`; `common::parity::assert_parity`.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI.
**Constraints**: decision per ecosystem cites a source (FR-002); measurement before code (FR-001).
**Scale/Scope**: one function, two index builds, one lookup; ~60 readers feed `depends` but none change.

## Constitution Check

- **I. Pure Rust, Statically Linked**: no new crates. Pass.
- **IV. Type-Driven Correctness**: the rule is an enum with an exhaustive `match` over ecosystem strings, with an explicit default arm documented as "no recorded rule → Fold (today's behaviour)". Tests use the `#[cfg_attr(test, allow(clippy::unwrap_used))]` convention. Pass.
- **V. Specification Compliance**: rules come from purl-spec type definitions at a pinned commit (research R2). Pass.
- **VII. Test Isolation**: fixtures use `waybill-fixture-*` names in tempdirs. Pass.
- **VIII. Completeness / IX. Accuracy**: restores dropped edges; no edge is invented (exact hits only, fold fallback as today). Pass.

No violations; re-checked after design: unchanged.

## Project Structure

```text
specs/1669-case-sensitive-edges/
├── spec.md  plan.md  research.md  data-model.md  quickstart.md
├── contracts/edges.md
└── measurements/  (purl-spec/, fixture.sh, corpus.sh, probes/, main/, branch/)
waybill-cli/src/scan_fs/mod.rs              # CaseRule, normalize_dep_name, index build, lookup
waybill-cli/tests/case_sensitive_edges.rs   # new
```

**Structure Decision**: single-crate change in `scan_fs/mod.rs`. `generate/cross_ecosystem_edges/normalize.rs` delegates to `normalize_dep_name` and follows automatically; its tests are re-run unchanged.

## Complexity Tracking

None.
