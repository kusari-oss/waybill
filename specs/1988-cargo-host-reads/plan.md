# Implementation Plan: A cargo project's document depends only on its tree, unless the operator opts in to the host's cargo caches; what a cache contributes is recorded as the host's; and an image's crates are never described from the scanning host's caches

**Branch**: `1988-cargo-host-reads` | **Date**: 2026-12-21 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1988-cargo-host-reads/spec.md`

## Summary

One gate, one cargo home, one read moved, one field corrected (research R1–R5):

- **The gate (R1):** `--cargo-host-cache` becomes `CargoOptions.host_cache`, which reaches the cargo reader through the catalog context. Both host reads run only on a directory scan with it set.
- **The cargo home (R2):** one `cargo_home()`, `$CARGO_HOME` else `$HOME/.cargo`, for both reads.
- **The registry read (R3):** out of the per-package entry builder, where it ran in every scan mode, into a post-pass beside the checkout read. It matches crates.io's index directories only.
- **The field (R4):** authors go to an internal key that the writers turn into CycloneDX `authors[]`, SPDX 2.3 `originator` and SPDX 3 `originatedBy`. The supplier stays `crates.io`. Mapping row A5, empty today in all three formats, is filled.
- **The record (R5):** C340 gains `cargo-registry-src`.

## Technical Context

- **Language/Version:** Rust stable, workspace pin (`rust-toolchain.toml`). No `+toolchain` on the gate.
- **Primary Dependencies:** existing only (`toml`, `serde_json`, `clap`). **Zero new Cargo dependencies.**
- **Storage:** none.
- **Testing:** `cargo nextest`.
  - **New suite:** `tests/cargo_host_reads.rs`, over `tests/fixtures/cargo_host_reads/`: the probe's tree and a cargo home holding both caches, synthetic `waybill-fixture-*` names. Each scan gets a fresh `HOME`, with `CARGO_HOME` removed or set by the test.
  - **Unit tests:** `cargo_home()`; the index-directory match; the `authors` parse (`Name <email>`); the writers' three fields; the gate's two conditions.
- **Target Platform:** the scanner on Linux, macOS and Windows (`%USERPROFILE%` in `cargo_home()`).
- **Project Type:** CLI (`waybill-cli`), plus one internal key in `waybill-common`'s annotation key list.
- **Performance Goals:** none measurable. A default scan does less: no `registry/src` listing per crates.io package.
- **Constraints:**
  - documents change only as predicted, base binary against head, by a masked whole-document diff with controls in all three formats;
  - corpus goldens only through `public-corpus.yml` `regen_goldens`, dispatched with `-f branch=1988-cargo-host-reads`.
- **Scale/Scope:**
  - **Readers:** one (`cargo.rs`, `cargo/git_checkout.rs`, one new `cargo/` module).
  - **Writers:** CycloneDX builder, SPDX 2.3 packages, SPDX 3 agents.
  - **Shared:** one flag, one internal key, two mapping rows (A5, C340), one extractor (A5).

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | not touched | N/A |
| IV. Type-driven, no production `.unwrap()` | the gate is a `bool` on the existing options struct; the authors value is a parsed `{name, email?}` list | Pass |
| V. Specification compliance | authors move to the formats' native author fields (CycloneDX 1.6 `authors[]`, SPDX 2.3 `originator`, SPDX 3 `originatedBy`); schema validators run in the suite | Pass, strengthened |
| VI. Three-crate architecture | reader and writers in `waybill-cli`; one key-list entry in `waybill-common` | Pass |
| VII. Test isolation | every new test sets `HOME` and `CARGO_HOME` explicitly | Pass |
| VIII. Completeness | no component removed; a default scan loses only host-sourced suppliers, which return as authors under the opt-in | Pass |
| IX. Accuracy | a crate's authors are no longer presented as its supplier; an image's crates no longer take facts from the scanning machine | Pass, strengthened |
| X. Transparency | every host-sourced fact carries C340 | Pass, strengthened |
| XII. External data sources | nothing is fetched; the host cache is read only with consent | Pass, strengthened |

Post-design re-check: unchanged, all pass. SPDX 2.3 carries the first author only (one `originator` per package), which mapping row A5 states (R4).

## Project Structure

### Documentation (this feature)

```text
specs/1988-cargo-host-reads/
├── spec.md, plan.md, research.md (R1–R8), data-model.md, quickstart.md
├── contracts/cargo-host-reads.md
├── measurements/cargo-host-probe.sh, strip-supplier.py, specify-time.md, plan-time.md
│                (to add: check.py, census, before/after, corpus-local, quality-bench, mutations)
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/src/cli/scan_cmd.rs                          # R1: --cargo-host-cache, help, CargoOptions
waybill-cli/src/scan_fs/package_db/cargo/configured.rs   # R1: CargoOptions.host_cache
waybill-cli/src/scan_fs/package_db/cargo/host_cache.rs   # NEW: R2 cargo_home(); R3 registry_src::apply
waybill-cli/src/scan_fs/package_db/cargo/git_checkout.rs # R2: cargo_home() moved out
waybill-cli/src/scan_fs/package_db/cargo.rs              # R3: the call removed from the entry builder; the gate in finalize
waybill-common/src/types/annotation_keys.rs              # R4: waybill:manifest-authors, Internal
waybill-cli/src/generate/cyclonedx/builder.rs            # R4: authors[]
waybill-cli/src/generate/spdx/packages.rs                # R4: originator
waybill-cli/src/generate/spdx/v3_agents.rs               # R4: originatedBy Person elements
waybill-cli/src/parity/extractors/{mod,cdx,spdx2,spdx3}.rs   # R4: A5's extractors
waybill-cli/tests/cargo_host_reads.rs                    # NEW
waybill-cli/tests/fixtures/cargo_host_reads/             # NEW
docs/reference/sbom-format-mapping.md (A5, C340), docs/ecosystems.md, CHANGELOG.md,
docs/development/spec-notes.md                           # R8
```

**Structure Decision:** the two host reads share one gated post-pass site in the cargo reader's `finalize`, so the scan-mode and opt-in checks are written once (R1). The authors travel as an internal key (R4), as `waybill:licence-sources` does, rather than as a new field on two structs with about 200 literals between them.

## Iteration and verification

- **Before any change:**
  - the probe on the base binary (done, `specify-time.md`);
  - the census, the corpora's cargo targets, the bench fixture and the harnesses' `HOME` (done, `plan-time.md`);
  - copy spec 1987's `check.py`, `census.sh` and `census-diff.py`, with `BASE = "32bbb97"`, taught this spec's change kinds (supplier → `crates.io`, added `authors[]` / `originator` / `originatedBy`, C340's new value).
- **Per step:** red tests first, from the probe's tree; then the change. A build-time subset (`--lib --bins --test cargo_host_reads`, plus the touched suite) and `cargo clippy --workspace --all-targets`.
- **Per user story:** one full `cargo nextest run --workspace --no-fail-fast`, the census of byte-compared baselines; each changed baseline explained by a masked whole-document diff, base against head, in all three formats.
- **Before the PR:**
  - the probe and the quickstart, base against head;
  - `scripts/corpus-diff-local.sh 32bbb97`, whole documents and both logs' `FAILED` lists. Predicted on this machine: `rust-ripgrep` changes only in its cargo suppliers that the base run took from this machine's cache, each becoming `crates.io` (14 on the quality corpus's clone at `0e8390a`; the public corpus's pin is checked at implement time);
  - every quality-corpus target with the local harness, base against head. Predicted: no metric changes (isolated `HOME`);
  - the bench fixtures. Predicted: unchanged;
  - then `quality-corpus.yml` and `bench.yml` dispatched on the branch. Any band that moves is re-authored in this PR.
- **At the end:** the gate, once.
- **The PR:** opens with the `regen_goldens` dispatch (`-f branch=1988-cargo-host-reads`). Predicted: the `rust-ripgrep` goldens change in `shlex@1.3.0`'s supplier only, to `crates.io`, in all three formats. Closes #2130 and #2023. Then mutations, the close-out, and the final read-only corpus run; no commit after it.

**Mutations** (decision points only, after the PR opens):
- the gate: always on; the scan-mode check dropped (an image scan reads the host);
- `cargo_home()`: `$CARGO_HOME` ignored;
- the registry read: authors to `maintainer` again; the index-directory match dropped;
- the record: C340 missing on a registry crate;
- the writers: CycloneDX `authors[]`, SPDX 2.3 `originator`, SPDX 3 `originatedBy`, each dropped;
- the checkout read: its licence taken without the opt-in.

## Complexity Tracking

No constitution violations. The registry read moves from a per-package call to a per-scan post-pass; that is the only structural change.
