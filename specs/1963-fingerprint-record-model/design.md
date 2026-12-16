# Fingerprint records: what a record should be able to say (#1832)

Design note for spec 1963. Every number cites a file under `measurements/`; a prediction says so. The census runs are named by run ID in `measurements/census.md`.

<!-- sections 1-6 and 9 follow the census; see tasks T011, T014, T018, T019 -->

## 7. Milestone 110's version-2 fields (FR-005)

The library entry replaces the version-2 record (clarification 3). Each field below either carries over into the entry or is dropped. Code references are at the spec's base commit `5dee7bbc`.

| Field | Disposition | Where in the library entry, or why it goes |
|---|---|---|
| `indicators.symbol-set` (`required`, `min_match`, `confidence_baseline`) | **change** | The entry's `symbols` evidence (section 2): the symbol list and its minimum. Two changes: symbols count only when *defined* (spec 1688), and on ELF `.symtab` as well as `.dynsym` (section 4, static and stripped). `confidence_baseline` is dropped from the data: confidence is the engine's, by evidence kind and outcome (section 6). |
| `indicators.rodata-literal` (`patterns`, substring match) | **drop** | Superseded by spec 1962's banner. A banner has a grammar, a boundary and checked samples; a substring pattern has none, and the census shows why that matters: `OpenSSL ` begins hundreds of strings in an OpenSSL build that are not its version (`measurements/census.md`, version strings). |
| `indicators.exact-hash` (build ID, Mach-O UUID, PE PDB) | **drop** | A build ID names one build, not a library. It identifies only against a table of known builds, which no source in waybill holds. The census reports build IDs as present only (research R8). A known-build table is a different dataset; the note leaves it to a spec that has one. |
| `version_range` (a free string, required) | **change** | The entry's `versions`, present only for a library whose ranges the measurements show decisive (clarification 4, section 5), each range carried with the symbols it rests on. A free string nobody checks goes. |
| `purl_aliases` | **drop** | The entry's `slug` and `names` (spec 1962) are the identity. An alias list in each record is a second place to say the same thing, and it is how `libcurl`/`curl` drifted (section 8). |
| `cpe_candidates` | **drop** | CPEs come from one place, the curated table keyed by package URL (`waybill-cli/src/generate/cpe_table.toml`, spec 1375) and the operator's table (spec 1491). A record-level list would be a third, and could disagree. |
| `architectures` | **drop** | The symbol evidence is the library's public API, which is the same on every architecture the census read (x86-64 ELF and PE, arm64 Mach-O; section 4, per format). No measurement shows a record that needs it. |
| `abi` | **drop** | Declared and read by nothing. What an ABI tag was meant to carry, ELF symbol versions (`OPENSSL_3.0.0`), is a discriminator kind of its own (`symbol-version`, section 2). The version-2 `AbiMarker` indicator kind has no indicator spec, so no record could ever use it (`fingerprints/record.rs`). |
| `collision.look_alikes` | **drop** | Under the model, candidate sets are derived by matching every entry, not declared in each record (FR-004, section 2). A declared list goes stale the moment a new look-alike is added to another file. |
| provenance tiers (`automated-ingestion`, `reproducible-build`, `manual-curation`) | **change** | Spec 1962's `evidence` (`provenance`, `observed`, `samples`) carries where an entry came from, as for banners. The tier enum goes: no code reads it, and an entry's samples, which every load checks, say more than a tier. |
| `suppress_when_self_identity_matches` | **drop** | A stub: `self_identity.rs` returns "no match" unconditionally, so it has never suppressed anything. No measurement shows a false identification it would prevent. Re-propose it with a measured case. |

### Version-2 code: retired or ported

| Code (`waybill-cli/src/scan_fs/binary/fingerprints/`) | Lines | Outcome |
|---|---|---|
| `record.rs` (`CorpusRecordV2`, `IndicatorSpec`, `IndicatorKind`, v1 `FingerprintRecord`) | 547 | **retired**: replaced by the library entry's typed model (spec 1962 `identity/record.rs`). |
| `loader.rs` (v1/v2 detection, `upgrade_v1_to_v2`) | 748 | **retired**: spec 1962's `identity/decode.rs` is the one decode boundary. |
| `multi_source.rs`, `source_config.rs` (sources by URL, merge) | 565 + 518 | **retired**: spec 1962's layers (`--corpus-source`, recorded overrides). |
| `fetch.rs` (tarball fetch at a pinned SHA) | 1032 | **ported in part**: `build_client`, `get_with_retry` and `libraries_from_tarball` are already used by spec 1962's `identity/fetch.rs`; they move there and the rest goes. |
| `cache.rs`, `source_sha.rs` (per-SHA cache, `CorpusSha`) | 301 + 165 | **retired**: spec 1962's `identity/cache.rs` and commit handling. |
| `matcher.rs` (indicator matchers, max-plus-bump fusion) | 786 | **ported in part**: the symbol-set matcher already exists in `symbol_fingerprint.rs` and moves into the engine; `match_exact_hash` and `match_rodata_literal` go with their fields; fusion goes (section 6 states confidence per outcome instead). |
| `confidence.rs` (`Confidence` newtype, `High`/`Medium` buckets) | 172 | **ported in part**: the `Confidence` newtype (a checked value in [0, 1]); the buckets go. |
| `v2_bridge.rs` (`BinaryScan` → `BinaryArtifact`) | 177 | **retired**: the engine reads `BinaryScan` directly. |
| `self_identity.rs` (stub) | 86 | **retired**. |
| `mod.rs` | 418 | **retired** with the module. |

Also outside the module: the `waybill fingerprints` command (`cli/fingerprints_cmd.rs`) and `tests/fingerprints.rev` (section 8).

## 8. Migration (FR-009)

<!-- record rows are generated from records.json; see T016 -->
