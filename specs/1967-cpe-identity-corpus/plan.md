# Implementation Plan: CPE mappings in the identity corpus

**Branch**: `1967-cpe-identity-corpus` | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1967-cpe-identity-corpus/spec.md`

## Summary

Move the 84 curated CPE rows from `waybill-cli/src/generate/cpe_table.toml` into the identity corpus, as a new `cpe/` directory beside `libraries/` and `symbols/`, and read them through the identity catalog like the other directories.

A `pkg:generic` component's CPE is then looked up under the first of:
1. its own name (today's behaviour, unchanged);
2. the one library that lists its name.

(A middle step through joined symbol evidence was dropped at implementation: research R2.)

**Measured effect:** 8 components gain a true CPE (`sqlite3` ×3, four `libpcre2-*`, `libtls`), no CPE changes or disappears, and committed documents are byte-identical (research R3). A corpus commit without CPE data is refused (clarification Q2).

**Split with the corpus:** waybill owns the format, the reader, the lookup and the pin. The corpus's data PR carries the rows, their evidence, the probe script and the checks (research R9).

## Technical Context

**Language/Version**: Rust stable, workspace toolchain pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `serde`/`serde_json` (the new directory's decoder), `toml` (still parses the operator's `--cpe-map`), `waybill_common::types::cpe::Cpe` (the existing `Cpe::parse`), `tracing`; spec 1962's `identity` module (decode, fetch, cache, layers, snapshot, `build.rs` embedding). Measurement only: Python 3.12 (`tomllib`) for the converter, run with `-I -B`. **Zero new Cargo dependencies.**
**Storage**: the identity cache gains `<commit>/cpe/`. No new state.
**Testing**: `cargo nextest` (build-time subset per step; the gate as the only full suite); synthetic pkg-config, CMake and binary fixtures; the masked document diff (spec 1964's `check_diff.py` pattern) with a control.
**Target Platform**: all of waybill's (Linux, macOS, Windows).
**Project Type**: CLI (`waybill sbom scan`, `waybill corpus update|status`) and its output documents.
**Performance Goals**: no measurable change on the SDK (R11).
**Constraints**:
- released waybills keep working against new corpus commits (R4);
- documents change only as predicted (R3);
- corpus goldens only through `public-corpus.yml`.
**Scale/Scope**: 84 rows, 99 pairs, 9 evidence files; 8 components gain a CPE in the measured inputs.

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No new dependency; Python only for a measurement converter. |
| III. Fail Closed | Pass. A commit without CPE data is refused, never scanned without curated CPEs. An older cache entry is re-fetched, never read as "no CPEs". A name two libraries share gives no CPE. A malformed CPE file is refused with its name and reason. |
| IV. Type-Driven Correctness | Pass. The decoder refuses unknown fields and invalid CPE 2.3 names at the boundary; the catalog holds typed pairs. |
| V. Specification Compliance | Pass. No new output field; CPEs go where they go today (CycloneDX `cpe`, SPDX external references). |
| VII. Test Isolation | Pass. Fixtures in temporary trees; the identity cache isolated (`.cargo/config.toml` `[env]`, spec 1962). |
| VIII. Completeness | Pass. 8 real libraries at their release versions gain the identifier a CPE feed needs. |
| IX. Accuracy | Pass. Every added CPE is a library at its own release version (R3); shared names stay without one; the version rules are unchanged. |
| X. Transparency | Pass. The CPE data's commit is in C332; a local source's slugs are listed there; `--cpe-map` keeps its records. |
| XII. External Data | Pass. No scan-time network; the data is the pinned corpus, as for banners and symbols. |

Re-checked after design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1967-cpe-identity-corpus/
├── spec.md
├── plan.md                 # this file
├── research.md             # R1–R12
├── data-model.md
├── quickstart.md
├── contracts/
│   └── cpe-data.md         # the corpus format, load rules, commits without cpe/
├── measurements/
│   ├── cpe_gap.sh, cpe_gap.txt     # R3
│   └── toml_to_cpe.py              # R9 (implement): cpe_table.toml → cpe/
├── checklists/requirements.md
└── tasks.md                # /speckit-tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/binary/identity/cpe.rs        # new: decode cpe/ (index + entries), CpeEntry, rules (contracts)
waybill-cli/src/scan_fs/binary/identity/mod.rs        # Layer.cpes; catalog cpes + by_name; cpe_pairs, only_library_named; layering, SourceReport
waybill-cli/src/scan_fs/binary/identity/decode.rs     # layer_from_files/dir take cpe/; local digest counts cpe/; snapshot_cpe_files
waybill-cli/src/scan_fs/binary/identity/fetch.rs      # CorpusFiles.cpe; corpus_from_tarball takes cpe/; FR-013 refusal
waybill-cli/src/scan_fs/binary/identity/cache.rs      # store cpe/; OLDER_ENTRY keyed on cpe/
waybill-cli/build.rs                                  # SNAPSHOT_CPE_FILES (inverted)
waybill-cli/src/scan_fs/binary/identity/snapshot/cpe/ # the embedded data (converter output, then the pinned commit's)
scripts/refresh-identity-snapshot.sh, check-identity-snapshot.sh   # cover cpe/
waybill-cli/src/generate/cpe.rs                       # synthesize_cpes(component, catalog): lookup key (data-model); ncurses via catalog; table tests sorted per R7
waybill-cli/src/generate/cpe_table.rs                 # operator parser only; built-in table removed
waybill-cli/src/generate/cpe_table.toml               # removed after the pin
waybill-cli/src/scan_fs/component_passes.rs           # ComponentPassState: identity catalog resource; pass:cpe-synthesis
waybill-cli/src/cli/pre_join_passes.rs, scan_cmd.rs, package_db/nix/closure/emit.rs   # catalog to the closure join's CPE comparisons
waybill-cli/src/cli/command_passes.rs                 # CommandState: catalog; fill-missing-cpes, closure-cpe-sources
waybill-cli/src/scan_fs/catalog/passes.rs             # Resource::IdentityCatalog available at the three places
docs/reference/identity-corpus.md, docs/architecture/purls-and-cpes.md, docs/architecture/generation.md, docs/user-guide/cli-reference.md   # the data's home (the three name cpe_table.toml today)
CHANGELOG.md                                          # the move; 8 new CPEs; FR-013 refusal
waybill-cli/tests/cpe_identity_corpus.rs              # new suite: US1, US2, edge cases
```

**Structure Decision**: the existing workspace. The CPE data joins the identity catalog as a third directory, so it inherits the catalog's layering, caching, fetching, embedding and C332 record unchanged. The lookup takes the catalog explicitly at each of its three pass places (R1).

## Design

1. **Decoder** (`identity/cpe.rs`): `decode_cpe(files) -> Result<Vec<CpeEntry>, EntryError>` applies the contract's rules. `CpeEntry { slug, pairs: Vec<CpePair { vendor, product, evidence } > }`.
2. **Layers and catalog** (`identity/mod.rs`, `decode.rs`):
   - `Layer.cpes`: layering by slug replaces an entry whole, and records `added`/`overrides`.
   - The catalog keeps `cpes` (slug → pairs) and `by_name` (name → slugs, from both name sources plus each slug), and `shares_name` reads `by_name`.
   - Accessors `cpe_pairs`, `only_library_named`.
3. **Fetch and cache** (`fetch.rs`, `cache.rs`):
   - `CorpusFiles.cpe`.
   - A fetched commit with no `cpe/` is refused with the FR-013 message, naming the embedded snapshot's commit.
   - A cache entry without `cpe/` is `OLDER_ENTRY`.
   - `store` writes `cpe/`.
4. **Snapshot** (`build.rs`, scripts): `cpe/` embedded inverted; refresh and check cover it. During development the converter's output stands in, unpinned (R6).
5. **Lookup** (`generate/cpe.rs`):
   - `synthesize_cpes(component, catalog)` finds the key (own name, then unique name), then applies the unchanged version rules, keyed on the slug found.
   - `ncurses_split_cpes` reads ncurses' pairs from the catalog.
   - A `#[cfg(test)]` wrapper uses `identity::embedded()` for the unit tests.
6. **Threading** (R1): `Resource::IdentityCatalog` becomes a start resource of `ComponentPassState`, `PreJoinState` and `CommandState`. Each caller passes `s.identity`.
7. **Removal** (after the pin): `cpe_table.toml` and the built-in half of `cpe_table.rs` are removed, and the data-enforcement tests move to the corpus (R7).
8. **Order of work** (so every step is checkable):
   1. Decoder and catalog, with tests.
   2. Converter output as the snapshot's `cpe/`; the rows-equal test (SC-001).
   3. Switch the lookup to the catalog with step 1 only. The masked diff must show every document byte-identical, with a control.
   4. Add step 2 (unique name); predict the 8, then regenerate.
   5. Hand the format to the corpus; pin after its merge; remove the table.

## Complexity Tracking

None: no constitution violation to justify.
