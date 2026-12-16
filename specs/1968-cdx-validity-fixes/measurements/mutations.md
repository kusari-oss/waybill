# Mutations (T028)

The decision points only, after the PR opened. Each mutation was applied by exact
string replacement and run against its own build-time subset
(`cargo nextest run -p waybill --lib --bins --test …`). It was restored by byte
copy and checked equal. The runner was the scratchpad script
`mutations-1968.py`; 0 restore mismatches.

| # | Mutation | Result |
|---|---|---|
| m1 | static parser names a component `group:artifact` again | killed: `static_parser::s1968_component_named_by_artifact`, `cdx_validity::s1968_one_package_one_component` |
| m2 | cache reader, the same | killed: `cache_reader::s1968_component_named_by_artifact` |
| m3 | subprocess reader, the same | killed: `subprocess::s1968_component_named_by_artifact`, the six `gradle_options_context` baselines |
| m4 | cache reader writes bare-artifact dependency names | killed: `cdx_validity::s1968_two_groups_one_artifact` |
| m5 | subprocess reader writes bare-artifact dependency names | **survived** the first run, see below; killed by `subprocess::s1968_dependency_names_keep_the_group` |
| m6 | `total_order` without the name and serialisation tie-breakers | killed: `deduplicator::s1968_ties_are_ordered` |
| m7 | groups merged from a `HashMap` again | **survived**: equivalent (research R3) |
| m8 | the Maven `design` + `source` tier rule removed | killed: `deduplicator::s1968_maven_design_and_source_merge_at_source` |
| m9 | a 1.6 document gated on the 1.7 list | killed: `licenses::s1968_the_embedded_lists_load`, `licenses::s1968_unlisted_identifiers_go_to_name`, `cdx_validity::s1968_license_ids_follow_the_version` |
| m10 | the gate removed from `array_entry` | killed: `licenses::s1968_unlisted_identifiers_go_to_name`, `cdx_validity::s1968_license_ids_follow_the_version` |
| m11 | the gate removed from the `AND` split | killed: the same two |
| m12 | an unlisted identifier dropped instead of written to `name` | killed: the same two |
| m13 | the validator's `{"type":"string"}` stub restored | killed: `cdx_validity::s1968_the_validator_uses_each_versions_own_list` |
| m14 | #1633's clause removed (the subject held back by count only) | killed: `cdx_validity::s1968_a_root_picked_from_several_main_modules_appears_once` |
| m15 | the subject's evidence written only with occurrences again | killed: `component_passes` (2), `root_when_reader_lost` (several) |
| m16 | the subject's role hardcoded `main-module` again | killed: `scan_kmp_polyglot`, `scan_kotlin_dsl` (3) |
| m17 | the parity walker admits `main-module` only | killed: `requirements_owner::o6_uv_workspace_members_own_their_directories` |

**m5.** Once Gradle components are named by artifact, a bare-artifact dependency
name also resolves, through the flat index's `<name>` key, whenever one group ships
that artifact. The `gradle_options_context` baselines have one group, so they could
not tell. The cache reader's version (m4) was killed by the two-groups test. For
the subprocess reader, `s1968_dependency_names_keep_the_group` now asserts the
parent's `depends` is `com.example:transitive`; it fails under m5 (rerun, file
restored by copy and checked equal).

**m7.** Within a group, records arrive in reader order whatever the map type. The
map's order is seen only before the output sort, which with the new tie-breakers
is total. No test can tell the difference, so none was invented.
