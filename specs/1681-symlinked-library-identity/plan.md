# Implementation Plan: One component per shipped library file, and linkage that resolves to it

**Branch**: `1681-symlinked-library-identity` | **Date**: 2026-12-03 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1681-symlinked-library-identity/spec.md`. Refs #1805, #1543, #1056.

## Summary

**The problem.** On an installed tree, a shared library ships as a symlink chain, and the binary tier makes a component for each link. Separately, each `DT_NEEDED` soname becomes a versionless `pkg:generic/<soname>` component, even when the library ships in the same tree.

**Measured on the ROCm SDK** (research R1–R2, census run 47019031051 joined with `measure-full` run 47001054898):
- **Symlinks:** 274 links lead to in-root binaries. 265 components exist only through them, and they account for 265 of the 302 extra components that share a file hash.
- **Sonames:** 25 of the 49 soname components resolve in the tree for every binary that needs them, 17 of those only through `RUNPATH`.

**Two changes, both inside the binary tier:**
1. **Link folding** (`binary/discover.rs`): a file link whose canonical target is an in-root regular file is recorded as an alias of that target and is not analysed on its own. The target's file-level component lists its aliases in `extra_source_paths`, which is already emitted as occurrences and C18 (#1060).
2. **Soname resolution** (`binary/mod.rs`, `binary/linkage.rs`): before a linkage observation is added, the soname is tried against an index of discovered binaries and their aliases:
   - the standard library directories first, then the binary's `RUNPATH`/`RPATH` with `$ORIGIN` (research R2: 29% of resolved pairs);
   - a hit becomes a runtime `DependsOn` edge to the target's file PURL, through the existing exact-PURL `depends` path;
   - a miss, or a target that analysis skipped, keeps today's soname component.

**What stays as it is** (research R4, R5):
- **Filename versions:** not used. They disagree with the release version in 12 of 40 comparable cases, because the name carries the ABI version.
- **File-tier walker:** untouched. It shares `ResolvedPaths`, where a link is its own file entry.

## Technical Context

- **Language/version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies** (all existing):
  - `scan_fs::walk::{safe_walk, ResolvedPaths}`;
  - `binary::scan::BinaryScan` (`imports`, `runpath`);
  - `binary::linkage::LinkageAggregator`;
  - `binary::owned` (spec 1536);
  - `scan_fs::resolve_exact_purl_dep`;
  - `std::fs::{symlink_metadata, canonicalize}`;
  - `tracing`.

  **Zero new Cargo dependencies** (FR-012).
- **Storage**: N/A. Everything is in process per scan.
- **Testing**:
  - **Integration fixture** (`tests/binary_symlink_identity.rs`): a synthetic `waybill-fixture-*` tree built at test time with real ELF bytes, covering:
    - a three-link chain;
    - links out of the root, dangling and looping;
    - a link to a claimed file;
    - a binary needing a sibling library through `$ORIGIN` `RUNPATH`;
    - a soname resolving for one needing binary and not another.

    It asserts components, C18/occurrences and edges in all three formats with `assert_parity`, over three scans.
  - **Unit tests** for alias classification and soname resolution.
  - **Mutation tests:** no folding, no `RUNPATH` route, edge-not-drawn and order-dependent aliasing.
  - **SDK re-measurement** through `measure-full` and `analyze.py`.
  - **Corpus goldens** through the `public-corpus.yml` dispatch, against research R3's prediction of no change.
- **Target platform**: all hosts.
  - Symlink folding is Unix-only in effect: on Windows, `symlink_metadata` reports links that `canonicalize` may not follow, and those keep today's behaviour.
  - The integration test file is `#![cfg(unix)]`.
- **Project type**: CLI (`waybill sbom scan --path` and image scans, binary tier).
- **Performance**:
  - one `symlink_metadata` per walked file the walk already visits;
  - one `canonicalize` per link (302 on the SDK);
  - at most 8 + `|RUNPATH|` map lookups per needed soname.

  Expected within noise on the SDK's 26.9 s scan; `measure-full` reports the ratio.
- **Constraints**:
  - directory symlinks keep #1056's handling;
  - images' OS-managed skip is unchanged;
  - documents with no file links and no in-tree soname resolution are byte-identical (SC-005).
- **Scale**: the SDK has 1,708 ELF files, 302 links and 8,805 needed pairs.

## Constitution Check

| Principle | Check | Status |
|---|---|---|
| I. Pure Rust, statically linked | No new dependency; std filesystem calls only. | Pass |
| III. Fail closed | A link or soname is folded only when it resolves to a binary under the root. Everything else keeps today's component. A target analysis skipped falls back to today's linkage component. | Pass |
| IV. Type-driven | Aliases and resolved pairs are typed maps of paths. No new string-encoded state. No `.unwrap()` in production. | Pass |
| V. Specification compliance | Native constructs: CycloneDX `evidence.occurrences` and `dependsOn`, SPDX 2.3 `DEPENDS_ON`, the SPDX 3 `dependsOn` relationship. No new catalog row; C18 carries the paths. | Pass |
| VII. Test isolation | Synthetic fixtures built at test time. The SDK is measured only in the fixture repository's CI. | Pass |
| VIII. Completeness | Needed libraries that ship in the tree become edges instead of disconnected versionless components. | Pass |
| IX. Accuracy | 265 phantom components removed on the SDK. Filename versions deliberately not used (R4: wrong in 12 of 40). | Pass |
| X. Transparency | Link paths are kept as occurrences. The binary tier's INFO summary gains `aliases_folded`, `sonames_resolved_standard`, `sonames_resolved_runpath` and `sonames_unresolved`. | Pass |
| XII. External data | None at scan time. | Pass |

No violations. **Post-design re-check:** unchanged. The design adds no rows, no flags and no dependencies.

## Project Structure

### Documentation (this feature)

```text
specs/1681-symlinked-library-identity/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/binary-identity.md
├── checklists/requirements.md
└── measurements/
    ├── linkage.py            # census (copy of the fixture's census/linkage.py, b15d51a)
    ├── analyze.py            # join census × waybill output (FR-001 a, b, d)
    ├── sdk-join.md           # its output, inputs pinned by sha256
    ├── corpus_predict.py     # FR-001c proxy over the corpus goldens
    └── corpus-predict.md     # its output
```

### Source Code

```text
waybill-cli/src/scan_fs/binary/discover.rs
    discover_binaries → Discovered { paths, aliases }      (link folding, FR-002–FR-005)
waybill-cli/src/scan_fs/binary/mod.rs
    read: in-tree index; soname resolution before add_with_claim_check;
          post-loop edges and owned-link rewrite; aliases → extra_source_paths
waybill-cli/src/scan_fs/binary/linkage.rs
    resolve_in_tree(soname, binary, runpath, index) → Option<PathBuf>   (FR-006–FR-008)
waybill-cli/tests/binary_symlink_identity.rs               (new, #![cfg(unix)])
docs/reference/ (binary-tier section): links as occurrences; needed libraries as edges
CHANGELOG.md, CLAUDE.md (Recent Changes, by hand)
```

**Structure decision**: the folding lives in discovery and the resolution in the binary read loop, so every other tier, including the file tier and its `ResolvedPaths` use, is untouched (research R5).

## Complexity Tracking

None.
