# Where each removed check lives now (T027)

`waybill-cli/src/generate/cpe_table.toml` and `scripts/probe-cpe-dictionary.sh` are removed. The curated pairs and their probe are the identity corpus's (kusari-sandbox/waybill-fingerprints#11, merge `6e18c19c`: `cpe/`, `scripts/probe-cpe-dictionary.sh`, `scripts/check_cpe.py`, `measurements/cpe/`).

| Removed from waybill | What it checked | Where it lives now |
|---|---|---|
| `generate::cpe::tests::mappings_alphabetically_sorted` | rows sorted by slug | corpus `scripts/check_cpe.py` (index sorted); waybill's decoder reads the index in order |
| `m1375_no_duplicate_slug` | no slug twice | corpus checker; waybill's decoder refuses a slug listed twice (`identity::cpe` tests) |
| `mappings_all_emit_valid_cpe23` | every pair forms a valid CPE 2.3 name | corpus schema and checker; waybill's decoder (`cpe_table::check_pair`) |
| `every_table_pair_exists_in_the_nvd_dictionary` | every pair probed, count > 0 | corpus checker and `probe-cpe-dictionary.sh` (re-run 2026-12-16 on all 96 distinct pairs: all present); waybill refuses `dictionary_entries` 0 |
| `m1491_every_evidence_path_exists` | cited evidence files exist | corpus checker (paths restricted to `measurements/cpe/`) |
| `m1491_every_count_matches_its_evidence` | each count equals its evidence file | corpus checker |
| `m1491_shared_pairs_agree` | a pair in two rows carries the same evidence | corpus checker |
| `m1375_every_product_has_a_committed_title_query` | each product has a title query | corpus checker (`measurements/cpe/cpe-titles.py`) |
| `m1375_the_vendor_is_nvds_not_the_component_name` | measured vendors stay NVD's | corpus checker |
| `m1491_the_table_carries_no_vulnerability_data` | identifiers and evidence only | corpus schema (`deny`-style: every field named) and checker |
| `cpe_table::tests::the_built_in_table_parses`, `the_built_in_rules_are_enforced` | the built-in table's shape and extra rules | waybill `identity::cpe` decoder tests; the rows-equal record (`rows_equal.txt`, 84 rows, 99 pairs, at the pin) |
| `cpe_table::tests::s1967_the_embedded_cpe_data_equals_the_table` | the corpus data equals the table | one-time check, recorded in `rows_equal.txt` (converter output, `41d1f4f`, and the pin `6e18c19c`) |

Kept, pointed at the embedded catalog: `mappings_cover_all_curated_libraries`, `boringssl_has_no_release_version`, `m1375_the_rejected_names_emit_no_cpe`, `nix_gap_bindings_and_prefixed_names_get_no_cpe`, and every lookup and version-rule test. The `--cpe-map` operator parser and its tests stay in `cpe_table.rs`.

Outside `specs/` and `CHANGELOG.md`, nothing names `cpe_table.toml`.
