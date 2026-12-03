# Mutations (spec 1682, T028)

Run 2026-12-03 by a script that applies each mutation, runs `cargo nextest run -p waybill --no-fail-fast -E 'test(device_code) | binary(gpu_device_code)'` (the 15 unit tests and 13 integration tests), and restores the file from a copy. The restore is checked by comparing contents, never with `git checkout`.

**Control:** on the unmutated tree, the same filter runs 28 tests and all 28 pass.

| Mutation | Result | Tests that failed |
|---|---|---|
| M1 table row 0x43 -> gfx1151 | caught (3 failed of 28) | `every_census_pair_maps_to_its_target`, `wire_shapes_match_the_contract`, `us1_code_object_is_device_code_with_its_target` |
| M2 V4 xnack mask 0x300 -> 0x200 | caught (1 failed of 28) | `v4_features_are_suffixed_only_when_on_or_off` |
| M3 any triple is GPU | caught (2 failed of 28) | `host_bitcode_is_not_device_code`, `us2_host_bitcode_is_not_recorded` |
| M4 device ELF keeps linkage kind | caught (1 failed of 28) | `us1_code_object_is_device_code_with_its_target` |
| M6 entries-read omitted | caught (3 failed of 28) | `wire_shapes_match_the_contract`, `us2_compressed_bundle_records_its_header_only`, `us3_compressed_embedded_section_records_its_header` |
| M7' discovery ignores device magics | caught (7 failed of 28) | `sc006_three_scans_identical`, `us2_bundle_in_a_test_directory_is_test_scoped`, `us2_bundle_lists_its_entries_and_targets`, `us2_compressed_bundle_records_its_header_only`, `us2_gpu_bitcode_is_recorded_with_its_triple`, `us2_host_bitcode_is_not_recorded`, `us2_truncated_bundle_keeps_todays_treatment` |
| M8 wrong section name | caught (3 failed of 28) | `wire_shapes_match_the_contract`, `us3_compressed_embedded_section_records_its_header`, `us3_host_records_its_embedded_device_code` |

**Not run, equivalent on real data:** M5 ("bundle targets include the host entry"). A host entry ID (`host-x86_64-unknown-linux-gnu-`) has no `--<processor>` part, so even without the `host-` check it contributes no target. The census's 40 host entries all have this form.

**Replaced:** M7 ("`test_scope::kind` ignores C250") targeted code T020 did not need. M7′ (discovery ignores the device-code magics) takes its place.

## Added at review: the metadata note (research R3, revised)

The same filter now runs 34 tests (19 unit and 15 integration), and all 34 pass on the unmutated tree.

| Mutation | Result | Tests that failed |
|---|---|---|
| M9 the note is never read | caught (1 failed of 34) | `us1_the_metadata_note_names_the_target` |
| M10 the flags win over the note | caught (2 failed of 34) | `the_note_is_preferred_and_the_flags_are_the_fallback`, `us1_the_metadata_note_names_the_target` |
