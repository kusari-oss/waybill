# Implementation Plan: the curated libraries as data (#1667, first slice)

**Branch**: `1962-curated-library-data` | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1962-curated-library-data/spec.md`

## Summary

**The change.** The 18 curated libraries stop being an enum with hand-written match arms and become entries in a catalog:
- one JSON file per library, held in the corpus repository's new `libraries/` directory;
- embedded in each release as a pinned snapshot;
- layered with any local sources;
- decoded at one boundary into a typed model the banner engine reads.

**What stays code:** the twelve grammars (nine banner forms, three anchored candidate forms), the boundary rules, the verdicts, the merge and the census.

**Operator surface:**
- **Explicit updates:** `waybill corpus update` / `status`.
- **Reproducing a scan:** `--corpus-rev`.
- **Private entries:** `--corpus-source` for local directories.
- **Recording:** every document names the corpus commit (CycloneDX natively, plus row C332 in all three formats). Components identified by a local source name it: CycloneDX natively, through `evidence.identity[].tools`; SPDX through C333. All of it is left out under the test placeholder switch, so no committed baseline changes.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched; no `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only:
- `serde`/`serde_json` (entries, the record);
- `reqwest` (blocking, `rustls-tls`) through milestone 108's archive fetch;
- `tar` and `flate2` (archive extraction);
- `clap`, `tracing`, `anyhow`/`thiserror`, `memchr` (prefix search).
Dev: `jsonschema` (schema test), `wiremock` (fetch tests). **Zero new Cargo dependencies.**
**Storage**:
- **Embedded:** the snapshot, through `include_str!`.
- **Cache:** `~/.cache/waybill/identity/<commit>/` and `current.json` (`WAYBILL_IDENTITY_CACHE_DIR`).
**Testing**:
- a new suite, `tests/identity_corpus.rs`;
- unit tests in the new `scan_fs/binary/identity/` module;
- the existing banner tests, rewritten as generated tests over the catalog.
**Target Platform**: Linux, macOS, Windows (paths: `--corpus-source` lists use the platform separator).
**Project Type**: CLI (waybill), plus a data change in the public corpus repository.
**Performance Goals**: `worker_strings_ms` median within run-to-run noise of the baseline, 1785 ms over `/opt/homebrew/Cellar` (`measurements/baseline.md`); the same 2,982 components.
**Constraints**: no scan-time network unless asked; identifications byte-identical with the embedded snapshot; a source is data, never code.
**Scale/Scope**: 18 entries today; dispatch by prefix first byte scales to hundreds.

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No new dependency; JSON through `serde_json`. |
| III. Fail closed | Pass. Every source is checked before the scan reads anything, and a refusal names the source and the entry. `--corpus-rev` that cannot be satisfied refuses rather than scanning with other data. |
| IV. Type-driven correctness | Pass. A typed `LibraryEntry`; grammars, boundaries and anchor kinds are closed enums; an unknown grammar is kept as text only to be skipped and recorded. |
| V. Specification compliance | Pass. Both audits are cited in FR-012 and FR-017.
- **C332:** CycloneDX records the corpus natively in `metadata.tools` (a `data` component). SPDX 2.3 and 3.0.1 have no field for data a tool used (R9), so C332 is a KEEP-NO-NATIVE row.
- **C333:** CycloneDX records a local-source identification natively in `evidence.identity[].tools`. SPDX has no such field (R10), so C333 bridges SPDX only. |
| VII. Test isolation | Pass. No test reaches the network: fetches run against a mock server, and local sources are temp directories. |
| VIII/IX. Completeness, accuracy | Pass. FR-004: every identification byte-identical with the embedded snapshot, proven on all committed baselines, plus the 18 libraries' own positive controls. |
| X. Transparency | Pass. Each document names the corpus commit, its origin, layered sources, overrides and skipped entries; each identification from a local source names that source. |
| XII. External data | Pass with justification. The default path is the embedded snapshot and never touches the network. A missing or corrupt cache falls back to the snapshot, with a WARN and the record (XII.3). One case refuses: `--corpus-rev` naming a commit that cannot be fetched. That is an explicit request for exact data, and scanning with other data would make the document's reproduction claim false, so it fails closed (III). |

Re-checked after design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1962-curated-library-data/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/{cli,entry-format,output}.md
├── measurements/{baseline.md, time.sh, spec-classification.md}
├── checklists/requirements.md
└── tasks.md            (/speckit-tasks)
```

### Source Code

```text
waybill-cli/src/scan_fs/binary/identity/        # new
├── mod.rs        # LibraryEntry, Banner, Anchor, Grammar, IdentityCatalog (indexes, layering, refusals)
├── decode.rs     # the one format boundary: decode_json
├── cache.rs      # the identity cache, current.json, "the data in use"
├── fetch.rs      # commit lookup (commits API) + archive fetch of libraries/, reusing fingerprints/fetch.rs
├── record.rs     # CorpusRecord (C332), identity provenance (C333)
└── snapshot/     # embedded: libraries/index.json, libraries/<slug>.json, snapshot.json
waybill-cli/src/scan_fs/binary/version_strings.rs   # CuratedLibrary enum → catalog-driven dispatch; parsers unchanged
waybill-cli/src/scan_fs/library_identity.rs         # names from the catalog
waybill-cli/src/scan_fs/catalog/context.rs          # CatalogContext gains the identity catalog
waybill-cli/src/cli/corpus_cmd.rs                   # new: `waybill corpus update|status`
waybill-cli/src/cli/scan_cmd.rs                     # --corpus-rev, --corpus-source; build the catalog first
waybill-cli/src/generate/cyclonedx/metadata.rs      # the `data` tool component; C332
waybill-cli/src/generate/spdx/{annotations,v3_annotations}.rs   # C332
waybill-common/src/types/annotation_keys.rs         # C333
docs/reference/sbom-format-mapping.md               # C332, C333
docs/reference/identity-corpus.md                   # new: what the corpus holds, updating, sources, contributing
docs/user-guide/cli-reference.md, CHANGELOG.md
scripts/refresh-identity-snapshot.sh, scripts/check-identity-snapshot.sh   # new; the check runs in CI's lint job
waybill-cli/tests/identity_corpus.rs                # new suite
```

**Corpus repository** (`kusari-sandbox/waybill-fingerprints`, a separate PR merged first):
- `libraries/` with the 18 entries and their evidence;
- `schema/library-entry.v1.json` and `schema/library-index.v1.json`;
- CI validation extended;
- the README's scope widened.

**Structure Decision**: the catalog lives beside the banner engine in `scan_fs/binary/identity/`, because the binary tier is its reader. The command is a new noun, `waybill corpus` (the CLI's noun-verb pattern).

## Sequencing

1. **The corpus repository PR:** entries, schemas, CI, README. Its merge commit becomes the snapshot's pin. It's a PR in another repository, so confirm with the maintainer before opening it.
2. **waybill:**
   - the typed model and decoder;
   - the catalog, layering and refusals;
   - the engine reading the catalog, proven byte-identical on every baseline before anything else changes;
   - the snapshot, with its scripts and CI check;
   - the cache, update, status and `--corpus-rev`;
   - `--corpus-source`;
   - recording (C332, C333, the `data` component);
   - the staleness note;
   - docs.
3. **The measurements** for SC-006 at the end: alternating local runs, and the SDK fixture's `measure` workflow.

## Complexity Tracking

| Item | Why needed | Simpler alternative rejected because |
|---|---|---|
| A new `libraries/` directory instead of extending v1 records | v1's schema and waybill's reader refuse unknown fields; banner-only libraries cannot be v1 records | extending v1 breaks every release that reads the corpus (R5) |
| Records left out under the test placeholder switch, and dropped by the shared golden mask | 1,144 committed baselines over 52 update switches would otherwise change at once (clarify, R11). The mask is needed too: 22 suites and the release-built corpus lane mask the version instead of setting the switch (R11, corrected at T011) | regenerating them all makes a 1,000+-file PR that review tooling skips; dedicated tests pin the records instead |
| `--corpus-rev` refuses when unsatisfiable | an explicit reproduction request must not silently use other data | falling back would make the document's commit mean something other than what was asked |
