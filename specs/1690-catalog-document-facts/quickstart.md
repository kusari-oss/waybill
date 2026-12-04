# Quickstart: verifying spec 1690

1. **Records (FR-001 to FR-003):** `measurements/side-outputs.md`, `measurements/gradle-options.md`, `measurements/baseline.md`, and the saved documents under `waybill-cli/tests/fixtures/catalog_facts/`.
2. **Unit tests:** `cargo nextest run -p waybill catalog::` (facts: stamped, combined by each rule, undeclared rejected, failed cataloger's dropped, `to_json` for every declaration, `DECLARED_FACTS` unique and complete).
3. **`read_all` tests:** `cargo nextest run -p waybill catalog_tests`.
4. **Reader fixtures and merged archives:** `cargo nextest run -p waybill --test catalog_facts_byte_identity`.
5. **gradle options:** `cargo nextest run -p waybill --test gradle_options_context`.
6. **Reachability:** `cargo nextest run -p waybill --test cataloger_reachability` (18 readers; gradle reads no flag-set variable).
7. **Format goldens:** `./scripts/regen-goldens.sh`, then `git status --short waybill-cli/tests/fixtures` shows only this feature's new fixtures.
8. **Gate**, default features, the command in CLAUDE.md.
9. **Corpus goldens:** `gh workflow run public-corpus.yml -f branch=1690-catalog-document-facts -f regen_goldens=true`; check `scanned commit:`; `cmp` all 87.
10. **Mutations:** `python3 -I -B specs/1690-catalog-document-facts/measurements/mutate.py <out>`.
