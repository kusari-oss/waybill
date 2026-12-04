# Implementation Plan: Vendored trees nested inside another vendored tree get their own identity

**Branch**: `1687-nested-vendored-trees` | **Date**: 2026-12-04 | **Spec**: [spec.md](spec.md)
**Input**: `specs/1687-nested-vendored-trees/spec.md` (#1819).

## Summary

**The defect:** spec 1534's `embedded_paths::extract` stops at the first vendored directory in a path, so gRPC's bundled BoringSSL is reported only as gRPC. It is statically linked into the SDK's `bin/rdcd` and `lib/librdc_client.so.1.3`.

**The change:**
- **Every tree:** read every vendored directory in a path (research R2). Exclusions apply to each tree.
- **Naming:** a bundled tree's component is named through a measured alias table, `BUNDLED_ALIASES` (one entry, `boringssl-with-bazel` → `boringssl`, R3). The directory name is kept in the new C254 row (R4).
- **Already-identified trees:** nested trees that also have versioned records stay separate versionless components, as top-level trees do (R5).

**Golden prediction:** 0 changes. No golden carries a bundled tree today (R1).

## Technical Context

- **Language/version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only: spec 1534's `embedded_paths` and `entry::bundled_tree_to_entry`, the parity extractors, `serde_json`. **Zero new Cargo dependencies** (FR-009).
- **Measurement only:** Python 3 stdlib (`-I -B`) in the fixture repository's CI; `docker` plus `debian:bookworm-slim` locally for the image.
- **Storage:** N/A, in process per scan.
- **Testing:** `cargo nextest` plus doctests via `scripts/pre-pr.sh`; unit tests in `embedded_paths.rs`; integration tests through `assert_parity`; mutations M1–M3.
- **Target platform:** all hosts; string reading only.
- **Performance:** the same string region, read once. The loop continues past the first marker, at a cost proportional to path depth.
- **Constraints:** no version from paths; the exclusion and stop lists unchanged; no archive opening.
- **Scale:** on the SDK, 2 binaries gain nested trees (`rdcd`, `librdc_client.so.1.3`: boringssl, protobuf, abseil-cpp, re2), plus `libgotcha.so.2.4.2` (gotcha).

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass. A name with no alias keeps its directory name, and an unknown structure yields nothing new. |
| IV. Type-driven correctness | Pass. The alias table is typed `const` data with tests asserting it is sorted, unique and non-identity. |
| V. Specification compliance | Pass, with C254 added after an audit (R4): CycloneDX's `methods[].value` is a partial native fit, but SPDX has no slot and D1's parity is presence-only. |
| VII. Test isolation | Pass. Synthetic `waybill-fixture-*` paths, and no SDK bytes in the repository. The SDK is measured in fixture CI only. |
| VIII. Completeness | Improved. BoringSSL, protobuf, abseil-cpp and re2 inside two shipped binaries are named. |
| IX. Accuracy | Guarded. No version is claimed, and each alias is backed by a measurement. |
| X. Transparency | Pass. C254 keeps the directory a name came from. |

No violations. Complexity tracking: none. **Re-check after design:** unchanged.

## Project Structure

```text
specs/1687-nested-vendored-trees/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── measurements/     # nested_vendored.py, nested.json, census.md, join_before.py, after.md, mutations.md
└── checklists/requirements.md

waybill-cli/src/scan_fs/binary/embedded_paths.rs   # every tree; BUNDLED_ALIASES
waybill-cli/src/scan_fs/binary/entry.rs            # bundled_tree_to_entry: alias name + C254
waybill-cli/src/scan_fs/binary/mod.rs              # group kept trees by component name
waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs   # C254
waybill-cli/tests/nested_vendored_trees.rs         # NEW
docs/reference/sbom-format-mapping.md              # C228, C254
```

## Phase order

1. **Measure:** commit the census; compute per-file before and after (FR-001b); run the corpus probe and confirm 0 golden changes (FR-001c).
2. **Foundation:** every tree in `extract`, and `BUNDLED_ALIASES`.
3. **US1:** alias naming and C254 at emission.
4. **US2:** exclusion, stoplist and single-level tests.
5. **Polish:** docs, CHANGELOG and CLAUDE.md; mutations; the gate; the `measure-full` re-measure; the corpus dispatch; the follow-up issue (FR-004); the PR.

## Complexity Tracking

None.
