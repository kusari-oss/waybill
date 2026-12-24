# Mutations (T018)

`python3 -I run.py OUT_DIR` on `eb0dc3c`, macOS arm64, 2026-12-24. One mutation per decision point, each reverted by copying the saved file back. **8 of 8 killed** (`results.tsv`). E2 and E3 replaced the first E2 after the review of #2168 (Principle V): SPDX 3 no longer repeats its native description, run on the change's own tree:

| Id | Decision | Killed by |
|---|---|---|
| W1 | the SPDX 3 walker counts datasets | `format_parity::datasets_are_counted_in_spdx3`, two `declared_url_credentials` tests |
| O1 | SPDX 2.3 B2 counts `OPTIONAL_DEPENDENCY_OF` | `format_parity::an_optional_edge_is_b2_everywhere` |
| O2 | SPDX 3 B1 leaves optional targets out | the same |
| O3 | SPDX 3 B2 counts optional targets | the same |
| O4 | the optional annotation is recognised | the same |
| E1 | SPDX 3 writes service endpoints | `format_parity::a_supplement_service_…`, `pre_join_passes::s1720_every_operator_input_valid` |
| E2 | SPDX 3 does not repeat its native description as `waybill:description` | `format_parity::a_supplement_service_…` |
| E3 | SPDX 3's service package carries the description natively | the same |
