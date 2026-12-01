# Implementation Plan: Haskell versions from repository overlay pins

**Branch**: `1675-cabal2nix-overlay-versions` | **Date**: 2026-11-30 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1675-cabal2nix-overlay-versions/spec.md`

## Summary

Without `--nix-closure`, waybill reports a Nix-built Haskell dependency at the pinned package set's version even when the repository's own overlay replaces it (#1763). The fix reads overlay pins under the scan root and applies them to the parsed package set before resolution. The pins come in four forms:
- cabal2nix files reached by `callPackage`;
- cabal2nix files reached by `packagesFromDirectory`;
- inline `callHackage` and `callHackageDirect`;
- string-valued `packageSourceOverrides`.

This is the same place `--nix-eval`'s versions enter. The declared resolution, the transitive walk and the closure-identity pass all then see the overlay's version and its own dependency list. C169 records the provenance: overlay source, form, file, superseded version, and `confidence: static-read` under outcome A′. A pin that can't be read statically never yields a version.

US1's probe decides A, A′ or B first. The preliminary sighting (research R0) has 2 of 2 public pins agreeing with what was built, both in `nix-closure-slacklinker`, which also shows the defect in a public golden.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only:
- `regex` (as `package_set.rs`);
- `serde_json` (C169);
- `tracing`;
- spec 1664's `haskell::nix_refs::{strip_comments, resolve}`;
- `scan_fs::walk::safe_walk`;
- the closure tier's `VcsSource`;
- `nix_base32`.

The probe is Python 3 stdlib, run with `-I -B`. **Zero new Cargo dependencies** (FR-013).
**Storage**: N/A. In-process per scan; the existing per-revision nixpkgs cache is unchanged.
**Testing**: cargo-nextest unit and integration tests, stub package-set cache (m926 `seed_cache` pattern), `common::parity::assert_parity`, mutation tests; corpus goldens via the `public-corpus.yml` dispatch.
**Target Platform**: Linux, macOS, Windows (file reading only; no Nix invoked).
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**: no measurable change to a scan without overlay pins. `.nix` files are read only when the m926 pass runs and found a `flake.lock` pin; the walk is bounded by the existing walker.
**Constraints**: no Nix evaluation (FR-009); never guess a version (FR-007); a hash only when it describes the Hackage tarball (research R3).
**Scale/Scope**: the public corpus has 2 overlay pins (preliminary, R0). The parser must handle any number of `.nix` files under a scan root.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-checked after Phase 1 design.*

| Principle | Verdict | Note |
|---|---|---|
| I. Pure Rust, statically linked | Pass | No new dependency; regex-based reading. |
| III. Fail closed | Pass | An unreadable or ambiguous pin keeps the package-set version and says so (W-2); never a guess. |
| IV. Type-driven correctness | Pass | `PinVersion::{Literal, NonLiteral}` and `PinSrc::{Hackage, Git, Other}` make the hash and identity rules exhaustive matches. No `.unwrap()` in production. |
| V. Specification compliance | Pass | All three formats carry C169 identically. `vcs_url` and the `vcs` reference reuse the closure tier's standards-native form. |
| VII. Test isolation | Pass | Fixtures seed the package-set cache, and no test touches the network or a real `nix`. |
| VIII. Completeness | Pass | A package only the overlay adds gains a version instead of `absent-from-package-set`. |
| IX. Accuracy | Pass | This is the point of the spec. A hash that describes a git checkout is never presented as the Hackage release's (R3). |
| X. Transparency | Pass | C169 names the file, form and superseded version. `confidence: static-read` under A′. W-2 records why an overlay was not used. |
| XII. External data enrichment | Pass | Scan mode. The pins are the scanned evidence itself, the repository's own files, and their provenance is annotated. |
| Strict boundaries | Pass | Scan mode only; no trace-mode change; no C; no `.unwrap()`. |

Post-design re-check: unchanged. Pins entering the package set (R2) adds no new rename site, and the edge rewrite stays on the existing `renames` path (#980).

## Project Structure

### Documentation (this feature)

```text
specs/1675-cabal2nix-overlay-versions/
├── spec.md
├── plan.md              # this file
├── research.md          # R0 sighting; R1–R7 decisions
├── data-model.md        # OverlayPin, OverlayPins, PackageSetEntry extension
├── quickstart.md
├── contracts/wire.md    # C169 W-1/W-2, outcome B W-3
├── checklists/requirements.md
├── measurements/        # US1: overlay_pins.py, overlay-pins.json, overlay-pins.md
└── tasks.md             # /speckit.tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/nix/haskell_packages/
├── overlay_pins.rs      # NEW: parse the four forms → OverlayPins (R1, R3, R6)
├── package_set.rs       # PackageSetEntry.origin / overlay_unread; apply_overlay_pins (R2)
└── mod.rs               # call apply_overlay_pins after rebinds and evaluation; apply_resolved writes C169 W-1/W-2 and the vcs_url PURL
waybill-cli/src/scan_fs/package_db/haskell/nix_refs.rs   # reused (strip_comments, resolve); no behaviour change
waybill-cli/src/scan_fs/package_db/nix/closure/emit.rs  # VcsSource reused (constructor from url+rev if needed)
docs/reference/sbom-format-mapping.md                    # C169 row: W-1, W-2 fields
waybill-cli/tests/nix_haskell_overlay_pins.rs           # NEW: integration fixtures (quickstart list), assert_parity
waybill-cli/tests/fixtures/nix_haskell/overlay_*/       # NEW: waybill-fixture-* projects
waybill-cli/tests/fixtures/public_corpus/nix-closure-slacklinker/  # regenerated via dispatch only
```

**Structure Decision**: a new module beside `package_set.rs` owns parsing. `package_set.rs` owns applying, next to `apply_version_rebinds` and `apply_evaluated_versions`, so precedence lives in one file. `mod.rs` changes only at the call site and in `apply_resolved`.

## Phases

1. **Measure (US1).** Write and run the probe, record the table, name the outcome. If the outcome is B, W-1 is not built, W-3 is, and the tasks after this point are re-cut.
2. **Parse.** `overlay_pins.rs` with unit tests per form, comment stripping, overlay-context detection for inline pins, literal-only versions, R3 src classification, and ambiguity.
3. **Apply.** `apply_overlay_pins`, precedence after evaluation, superseded value kept, `overlay_unread`.
4. **Emit.** `apply_resolved` writes W-1/W-2; the `vcs_url` PURL and reference for git src; mapping doc row.
5. **Prove.** Integration fixtures with `assert_parity`; negative controls byte-identical to main; mutations (FR-012); gate; corpus dispatch, with every changed golden line explained against R5.

## Complexity Tracking

No constitution violations to justify.
