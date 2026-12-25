# Implementation Plan: C115 names only what is missing, for pypi, deb and opkg (#2157)

**Branch**: `2006-honest-unresolved-deps` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

## Summary

Three readers tell the edge loop (`scan_fs/mod.rs`, the `for dep_name in &entry.depends` loop) what it cannot know from a name alone:
- what each deb/opkg package provides;
- which dpkg names form one alternative group;
- which pypi requirements are behind an environment marker.

They do it through internal annotations, as the cargo reader passes its dependency kinds (spec 1976). The loop then:
- resolves a provided name to its providers;
- treats a group as one dependency;
- moves a marker-gated miss from C115 to a new C349.

`UNRESOLVED_COUNTED` gains the three ecosystems.

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`. **Dependencies**: existing only. **Testing**: `cargo nextest run --workspace`; `waybill-cli/tests/honest_unresolved_deps.rs` (a module of `it`). **Constraints**: documents change only as predicted (`measurements/predictions.md`).

## Design

| Piece | Where | Rule |
|---|---|---|
| Provides | `dpkg.rs`, `opkg.rs`, `ipk_file.rs` | internal `waybill:package-provides`: the `Provides:` names, version constraint and `:arch` stripped, sorted, unique |
| dpkg groups | `dpkg.rs` | internal `waybill:depends-alternatives`: each `a \| b` group of two or more names, as a list in declared order. `depends` is unchanged, so every member is still looked up (D4) |
| opkg groups | `opkg.rs`, `ipk_file.rs` | nothing new: C116 `waybill:dep-alternative-alternates` already maps a group's first member to the rest. The loop reads it |
| Marker-gated | `pants/lockfile.rs`, `pip/dist_info.rs` | internal `waybill:marker-gated-depends`: `{depends name: requirement as written}` for each kept requirement whose marker has a clause other than `extra == …` (D1). `pip::extras::has_environment_marker` decides |
| Provides index | `scan_fs/mod.rs`, beside `name_to_purl` | `(ecosystem, normalized name) → [provider PURLs]`, built from every entry's `waybill:package-provides`, sorted |
| Lookup | the edge loop | after scoped, lock and flat lookup miss, the provides index: an edge to each provider (D3), never a self-loop. An edge that repeats one the entry has is collapsed by the emitters, as any repeated edge is (mutation L8, `mutations/README.md`) |
| Groups | the edge loop, after the names | a group resolves when any member does. A missed member of a resolved group leaves C115. An opkg group's later members are looked up only when its first missed, and the first that resolves gets the edge (D5). A group none of whose members resolve is one C115 entry, `a \| b` (FR-004) |
| C349 | the edge loop | a missed name in `waybill:marker-gated-depends` goes to `waybill:marker-excluded-deps`, the requirements as written, sorted; the same value shape as C115 (a string for one, a JSON-encoded array for several) |
| Counted | `generate/graph_completeness/mod.rs` | `UNRESOLVED_COUNTED = ["deb", "gem", "npm", "opkg", "pypi"]` |
| Keys | `waybill-common` `annotation_keys.rs` `COMPONENT_KEYS` (and `root_selector.rs`'s test list) | the three internal keys as `Internal`, C349 as emitted |
| Mapping | `docs/reference/sbom-format-mapping.md`; `parity/extractors/{cdx,spdx2,spdx3,mod}.rs` | a C349 row and its extractors, as C115's; C115's and C105's rows name the new rules |

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependencies |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: C349 is a `waybill:` property. Its audit: no format has a field for a declared dependency an environment excludes (CycloneDX `dependencies` and SPDX relationships name only present components) |
| VI. Three crates | Pass: `waybill-cli` only |
| VII. Test isolation | Pass: synthetic trees with `waybill-fixture-*` names, `--offline`, fresh `HOME` |
| VIII. Completeness | Pass, strengthened: a missing pypi, deb or opkg dependency makes a document `partial` |
| IX. Accuracy | Pass, strengthened: edges to providers are real dependencies; no component is added or removed |
| X. Transparency | Pass, strengthened: an excluded requirement is named in C349, with its marker |

## Phases

Research is the spec's tables and `measurements/`. Tasks are in [tasks.md](tasks.md). `update-agent-context.sh` is not run, per the project's rule.
