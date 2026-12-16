# Implementation Plan: Fingerprint records as library evidence, the engine and the migration (#1999, slice 2 of 3)

**Branch**: `1965-fingerprint-symbol-engine` | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1965-fingerprint-symbol-engine/spec.md`

## Summary

waybill stops carrying fingerprint records in its code. The identity corpus (spec 1962) gains its `symbols/` directory: per library, the sets of symbols that identify it.
- **What waybill reads:** the sets from the embedded snapshot, the cache, a fetched commit and local sources, layered as banners are.
- **The load check:** two libraries whose sets share a symbol are refused.
- **The matching:** every binary is matched against every set on the symbols it defines, `.symtab` global and weak definitions included.
- **Results:**
  - OpenSSL, LibreSSL and BoringSSL are told apart by their own sets;
  - the 21 other records find what they find today, and also find the same libraries in Mach-O, PE and static code;
  - `libcurl` is `curl`.
- **Retired:**
  - milestone 110's version-2 code and milestone 109's CMake attribution;
  - the old flags and commands, which become one-release deprecations.

Output shapes do not change; slice 3 adds the candidate and version rows.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only. `object` (`.symtab` walk), `memchr` (a gate, if R5 needs one), `serde`/`serde_json`, `reqwest` via the existing fetch helpers. **Zero new Cargo dependencies.**
**Storage**: the identity cache (`WAYBILL_IDENTITY_CACHE_DIR`), extended with `<commit>/symbols/`; the embedded snapshot, extended with `symbols/` (278,114 bytes at the pinned `f7cf3e7`, byte-inverted).
**Testing**: `cargo nextest`:
- a new suite with synthetic binaries per fork, per format, static and stripped;
- the curated-parity check (run before the tables are deleted);
- the deprecation contract;
- the kept fingerprint suites reading corpus data;
- the census comparison through the fixture repository's workflow.

**Target Platform**: as waybill.
**Project Type**: CLI (`waybill-cli`).
**Performance Goals**: the matcher's added cost (31 sets, 1,544 symbols) and `.symtab` reading measured by phase, N ≥ 3 (R5). Gate `.symtab` if it costs more than the run-to-run spread.
**Constraints**:
- output shapes unchanged (FR-016);
- documents change only as predicted (FR-012);
- the corpus change lands first (Decision 10);
- TheRock only through workflows.

**Scale/Scope**:
- 24 libraries, 31 sets;
- about 6,300 lines retired (version-2 module 5,515, milestone 109 758, and the two tables);
- 10 test suites retired or reduced, 2 kept and moved to data.

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No new dependency. |
| III. Fail Closed | Pass. Unknown fields, unknown index versions and overlapping sets are refused at load, before anything is read. A cache entry from an older build is never taken as "no sets". |
| IV. Type-Driven Correctness | Pass. Typed decode with `deny_unknown_fields`; the share is compared in integers. |
| V. Specification Compliance | Pass. No output shape changes; existing native fields and rows only (C283; C333 on a new kind of identification). |
| VII. Test Isolation | Pass. Synthetic binaries in temporary trees; the identity cache isolated per suite (`.cargo/config.toml` `[env]`, spec 1962). |
| VIII. Completeness | Pass. Bundled libraries reach Mach-O, PE and static code. |
| IX. Accuracy | Pass. This is the fix for the wrong OpenSSL identity. Predictions are checked per file. |
| X. Transparency | Pass. C283 carries the counts; C332/C333 name the data's commit and source; deprecations warn once. |
| XII. External Data | Pass. Scans use pinned data; the network only for `corpus update` and an uncached `--corpus-rev`, as spec 1962. |

Re-checked after design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1965-fingerprint-symbol-engine/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/
│   ├── corpus-symbols.md       # the corpus format read, and the corpus change made first
│   └── cli-deprecations.md     # the old flags and commands
├── measurements/
│   ├── curated_parity.md       # the 21 carried-over records against the corpus sets, before deletion
│   ├── symtab-cost.md          # R5, both arms, N ≥ 3, ELF root and the SDK
│   ├── predict_census.py       # per census file: the libraries its symbols reach
│   ├── census.md               # main against the branch on the census roots
│   └── check_diff.py           # masked diff of committed documents, with controls
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/binary/identity/
├── symbols.rs        # new: decode symbols/ (index + files), LibrarySymbols, SymbolSet, the reach rule
├── decode.rs         # layers carry symbols; local sources' symbols/ subdirectory; snapshot symbols
├── mod.rs            # IdentityCatalog: sets per slug, names, overlap check, origin
├── cache.rs          # <commit>/symbols/; an entry without it is from an older build
├── fetch.rs          # build_client, get_with_retry and the tarball reader moved here; libraries/ and symbols/
└── snapshot/symbols/ # the pinned corpus's symbols/ (refresh script)
waybill-cli/src/scan_fs/binary/
├── symbol_match.rs   # new: match a file's defined symbols against the catalog's sets
├── scan.rs           # .symtab global and weak definitions (gated per R5)
├── mod.rs            # one matcher in place of the three paths; corroboration unchanged
├── entry.rs          # symbol_match_to_entry reads the new match; v2 and C58/C59/C242 writes removed
├── fingerprints/     # removed
├── source_binding/   # removed (Decision 9)
├── symbol_fingerprint.rs, bundled_fingerprints.rs   # removed
waybill-cli/src/scan_fs/library_identity.rs   # reconcile_fingerprints reads names from the catalog
waybill-cli/src/cli/scan_cmd.rs               # deprecated flags (contracts/cli-deprecations.md)
waybill-cli/src/cli/fingerprints_cmd.rs       # deprecated commands
waybill-cli/build.rs                          # snapshot embeds symbols/; fingerprint pin removed
tests/fingerprints.rev                        # removed
scripts/refresh-identity-snapshot.sh, check-identity-snapshot.sh   # both directories
xtask/src/bench/                              # fingerprints-corpus mode removed
waybill-cli/tests/fingerprint_symbol_sets.rs  # new suite
docs/reference/{identity-corpus,binary-identity,identifiers,sbom-format-mapping}.md, docs/ecosystems.md, docs/perf/
```

**Structure Decision**: the symbol sets join spec 1962's identity module, because they share its layers, cache, fetch, pin and records. One matcher replaces three, because their only differences were which table they read and which symbols they saw.

## Sequencing

1. **Corpus first** (Decision 10). The corpus session adds `symbols/index.json`, the 11 libraries' `names`, and `libcurl` (`contracts/corpus-symbols.md`). Then pin the snapshot to that commit with `scripts/refresh-identity-snapshot.sh`.
2. **Measure before changing:**
   - curated parity: a test comparing today's tables with the pinned sets, run and recorded before the tables go;
   - `.symtab` cost (R5);
   - census predictions (`predict_census.py`).
3. **Data path:** decode, layers, cache, fetch, snapshot, scripts, overlap check, names.
4. **Matcher:** `.symtab` input, the one matcher, corroboration, reconciliation names.
5. **Deprecations:** flags, commands, environment.
6. **Retire:** modules, build pin, xtask mode, retired suites; docs and catalog notes (C58, C59, C242).
7. **The new suite;** the kept suites on data; the self-scan guard.
8. **Check:**
   - masked diff of committed documents (predicted: no change);
   - census comparison, main against the branch;
   - gate.
9. **Push:** corpus goldens refreshed through `public-corpus.yml` `regen_goldens` and compared with a prediction; final read-only run with the PR.
10. **Mutations after the PR opens,** on the decision points:
    - the share comparison;
    - which symbols count (defined only; `.symtab` global and weak);
    - the overlap check;
    - several libraries per file emitted;
    - the older-cache rule;
    - the alias and deprecation paths.

## Complexity Tracking

None. The change removes more than it adds.
