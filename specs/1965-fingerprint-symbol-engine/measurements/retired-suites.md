# The retired fingerprint suites (T029, T031, T032)

Each suite tested milestone 108/109/110 code that spec 1965 retires (Decisions 2, 9). The table checks what each one checked against what still exists. Nothing current is left uncovered, so no test was added beyond the spec's own suites.

| Suite (tests) | What it checked | Now |
|---|---|---|
| `fingerprints_v1_regression` (2) | C59 `waybill:fingerprint-confidence` under `--fingerprints-corpus`; absent without the opt-in | C59 is no longer written (research R10). `fingerprint_symbol_sets::s1965_us2_output_unchanged` asserts C58, C59 and C242 are absent from a fingerprint component |
| `fingerprints_v2_e2e` (3) | version-2 records: a versioned package URL and numeric confidence; zlib still found beside them | version-2 records retired (Decision 2). zlib by symbols: `fingerprint_symbol_sets::s1965_us2_static_zlib`, `s1965_us2_output_unchanged` |
| `fingerprints_env_flags` (3) | #1815: `WAYBILL_FINGERPRINTS_CORPUS=1` and `_NO_DEFAULT=1` accepted (boolish), and the corpus they opted into read | still accepted, now deprecated no-ops: `fingerprint_deprecations::s1965_us4_scan_flags_and_variables` sets both to `1`, one warning each, documents unchanged |
| `fingerprints_fetch_cmd` (3) | `fingerprints fetch` fills the cache; a cache hit; a malformed `--corpus-rev` exits 1 | `fetch` is `corpus update` (`fingerprint_deprecations::s1965_us4_commands`); `corpus update` filling the cache, being current, and refusing a non-commit: `identity_corpus::s1962_us4_*`, `s1965_us3_update_stores_symbols` |
| `fingerprints_list_cmd` (3) | listing cached commits | `list` is deprecated, pointing at `corpus status` (`s1965_us4_commands`); `corpus status`: `identity_corpus::s1962_us4_update_status_and_the_scan_that_follows` |
| `fingerprints_cache_clear_cmd` (4) | removing cache directories, `--keep-rev` | `cache-clear` is a deprecated no-op that changes nothing (`s1965_us4_commands`) |
| `scan_fingerprint_corpus_external` (1, network-gated) | a real fetch of the external corpus, then a scan | the identity corpus's fetch, against a mock repository: `identity_corpus::s1962_us3_*`, `s1965_us3_*` |
| `scan_fingerprint_corpus_annotation_provenance` (2) | C58's 12-hex prefix of the embedded pin | C58 is no longer written; a document names its corpus commit in C332: `identity_corpus::s1962_us3_every_document_records_the_corpus_it_used` |
| `airgapped_fingerprint_roundtrip` (1) | fetch, archive the cache, scan offline from it | `corpus update` then an offline scan from that cache: `identity_corpus::s1965_us3_update_stores_symbols` (the cache is a plain directory; shipping it is a copy) |
| `binary_source_binding_cmake` (3), `binary_source_binding_regression` (4) | milestone 109's CMake attribution | retired (Decision 9); all 7 tests skipped everywhere (no `../waybill-cmake-demo` binary) |
| `offline_mode_audit_ecosystem_109` (1) | milestone 109's files make no network calls | the files are gone |
| `hermetic_build_pin` (6) | `tests/fingerprints.rev` embedded by `build.rs`, and `--fingerprints-rev` reaching the loader | the pin is retired (FR-015); the identity snapshot's pin has its own check (`scripts/check-identity-snapshot.sh`, `identity_snapshot_check`); `--fingerprints-rev` is `--corpus-rev` (`s1965_us4_scan_flags_and_variables`) |

**Carried over, not retired:** `offline_mode_audit_ecosystem_108` (2 tests) audited that `fingerprints/fetch.rs` was the module's only network file. Its rule still holds for the module that replaced it, and spec 1962 had no such audit, so it became `offline_mode_audit_identity.rs`: `identity/fetch.rs` is the only file of `identity/` with a network primitive, the files read from the directory rather than listed. Missed in the first retirement pass and found by the gate (T040). A planted `reqwest::` line in `identity/cache.rs` fails it.
