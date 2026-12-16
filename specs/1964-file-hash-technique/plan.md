# Implementation Plan: File-level components name the technique that identified them (#2000)

**Branch**: `1964-file-hash-technique` | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1964-file-hash-technique/spec.md`

## Summary

A component whose package URL carries `?file-sha256=` is identified by its own hash, so its identity evidence should say `hash-comparison` (`HashMatch`) at confidence 1.0, as the file tier's components already do.

**The change is one rule in one place.**
- A helper beside `entry_technique` (`scan_fs/mod.rs`) gives `(HashMatch, 1.0)` to an entry whose package URL carries `?file-sha256=`, and today's rule otherwise.
- The scan's entry-to-component conversion uses it, and so does its mirror in the Nix closure's store contents.

**What it changes in documents.**
- **CycloneDX:** the identity method becomes `hash-comparison`, and the confidence 1.0.
- **SPDX 2.3 and SPDX 3:** the D1 annotation's technique becomes `hash-match`, and the confidence 1.0.

The goldens are predicted per file before they are regenerated, then checked with a diff that masks only those fields.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only. **Zero new Cargo dependencies.**
**Storage**: N/A (in process per scan).
**Testing**: `cargo nextest`:
- a new focused suite with a synthetic tree: a binary, an archive, a static library, and a banner-bearing binary as the control;
- unit tests for the helper;
- regenerated golden suites;
- the masked diff script under `measurements/`.

**Target Platform**: as waybill.
**Project Type**: CLI (`waybill-cli`).
**Performance Goals**: none; one string test per entry.
**Constraints**:
- documents change only in the predicted fields (FR-006);
- no new `waybill:` row (FR-008);
- the corpus run is dispatched with the PR, since corpus goldens hold file-level components.

**Scale/Scope**:
- 381 CycloneDX file-level components in 160 documents;
- 376 SPDX packages in 157 documents of each SPDX version;
- 30 fixture directories, including 5 corpus goldens (research R4).

## Constitution Check

| Principle | Result |
|---|---|
| IV. Type-driven correctness | Pass. The technique stays the existing `ResolutionTechnique` enum. The rule reads the package URL, the codebase's own marker for a file-level component (eight production uses). |
| V. Specification compliance | Pass. The values are CycloneDX's own `hash-comparison` technique, already emitted for the file tier, and SPDX's existing D1 annotation shape. Native fields only. |
| VII. Test isolation | Pass. A new suite with its own synthetic tree; no shared state. |
| IX. Accuracy | Pass. This is the fix: a hash-identified file stops claiming a manifest. |
| X. Transparency | Pass. The identity evidence states the real method. |

Re-checked after design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1964-file-hash-technique/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/output.md        # the technique and confidence per kind of component, per format
├── measurements/
│   ├── predict.py             # per committed document: which components change, which fields
│   ├── predicted.json
│   └── check_diff.py          # masked diff against the base; controls included
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/mod.rs                                 # the helper; the conversion uses it
waybill-cli/src/scan_fs/package_db/nix/closure/contents.rs     # the mirror uses it
waybill-cli/tests/file_hash_technique.rs                       # new suite
docs/reference/sbom-format-mapping.md                          # D1 row: file-level components are hash-comparison at 1.0
waybill-cli/tests/fixtures/**                                   # regenerated goldens (predicted fields only)
```

**Structure Decision**: the rule lives where the technique is already chosen (`entry_technique`), not in the builders. `PackageDbEntry` has no technique field, and adding one would touch every constructor (research R1).

## Sequencing

1. **Predict:** `predict.py` over the base's committed documents.
2. **Change the rule:** the helper and its two call sites, with unit tests.
3. **The new suite:** a binary, an archive, a static library and a banner control, checked in all formats.
4. **Regenerate** the golden suites, per fixture directory.
5. **Check:** `check_diff.py` shows no unpredicted difference, and the controls fire.
6. **Docs:** the D1 row.
7. **Gate, then push, corpus dispatch and PR together.**
8. **Mutations,** on the decision points after the PR opens.

## Complexity Tracking

None.
