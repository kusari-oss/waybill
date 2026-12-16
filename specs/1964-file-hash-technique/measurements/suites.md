# Suites that own a predicted change (T009)

From `predicted.json`: 28 fixture directories hold a document predicted to change. Research R4's 30 directories with `file-sha256=` included two whose only such files are cataloger documents (entries, no technique). Each directory is matched to the test file that names it and the update variable that test reads.

| Directory | Predicted files | Suite | Update variable |
|---|---|---|---|
| binary_hashes_version_files | 63 | binary_hashes_version_files | WAYBILL_UPDATE_BINARY_HASHES_VERSION_FILES |
| binary_tier_cataloger | 36 | binary_tier_cataloger | WAYBILL_UPDATE_BINARY_TIER_BASELINE |
| bsi_sha512_deployable_hash | 18 | bsi_sha512_deployable_hash | WAYBILL_UPDATE_BSI_SHA512_DEPLOYABLE_HASH |
| catalog_facts | 1 | catalog_facts_byte_identity | WAYBILL_UPDATE_CATALOG_FACTS_BASELINE |
| cataloger_errors | 1 | cataloger_errors | WAYBILL_UPDATE_CATALOGER_ERRORS_BASELINE |
| cataloger_pass_hooks | 9 | cataloger_pass_hooks | WAYBILL_UPDATE_CATALOGER_PASS_HOOKS |
| cataloger_selection | 6 | cataloger_selection | WAYBILL_UPDATE_CATALOGER_SELECTION |
| declared_document_rows | 3 | declared_document_rows | WAYBILL_UPDATE_DECLARED_DOCUMENT_ROWS |
| document_facts | 3 | document_facts | WAYBILL_UPDATE_DOCUMENT_FACTS |
| file_tier_archive_catalogers | 48 | file_tier_archive_catalogers | WAYBILL_UPDATE_FILE_TIER_BASELINE |
| five_readers | 6 | five_readers | WAYBILL_UPDATE_FIVE_READERS_BASELINE |
| framework_library_scope | 21 | framework_library_scope | WAYBILL_UPDATE_FRAMEWORK_LIBRARY_SCOPE |
| installed_record_scope | 3 | installed_record_scope | WAYBILL_UPDATE_INSTALLED_RECORD_SCOPE_GOLDENS |
| joined_entry_passes | 24 | joined_entry_passes | WAYBILL_UPDATE_JOINED_ENTRY_PASSES |
| last_four_readers | 6 | last_four_readers | WAYBILL_UPDATE_LAST_FOUR_BASELINE |
| listed_binary_ownership | 24 | listed_binary_ownership | WAYBILL_UPDATE_LISTED_BINARY_OWNERSHIP |
| llvm_runtime_ownership | 51 | llvm_runtime_ownership | WAYBILL_UPDATE_LLVM_RUNTIME_OWNERSHIP |
| nix_closure_cataloger | 3 | nix_closure_cataloger | WAYBILL_UPDATE_NIX_CLOSURE_BASELINE |
| os_readers_on_trait | 33 | os_readers_on_trait | WAYBILL_UPDATE_OS_READERS_BASELINE |
| pkg_alias_binding | 1 | pkg_alias_binding_us1 | WAYBILL_UPDATE_CDX_GOLDENS |
| pre_join_passes | 3 | pre_join_passes | WAYBILL_UPDATE_PRE_JOIN_PASSES |
| rocm_versions_graph | 18 | rocm_versions_graph | WAYBILL_UPDATE_ROCM_VERSIONS_GRAPH |
| shipped_binaries_complete | 36 | shipped_binaries_complete | WAYBILL_UPDATE_SHIPPED_BINARIES_COMPLETE |
| test_payload_scope | 27 | test_payload_scope | WAYBILL_UPDATE_TEST_PAYLOAD_SCOPE |
| test_runner_evidence | 12 | test_runner_evidence | WAYBILL_UPDATE_TEST_RUNNER_EVIDENCE |
| version_string_boundary | 3 | version_string_boundary | WAYBILL_UPDATE_VERSION_BOUNDARY_GOLDENS |
| wildcard_pins_note_os | 12 | wildcard_pins_note_os | WAYBILL_UPDATE_WILDCARD_PINS_NOTE_OS |
| public_corpus (`image-postgres16`) | 3 | the corpus harness, in CI only | `public-corpus.yml` with `regen_goldens: true` |

`public_corpus` is never regenerated locally (spec 840's rule zero, `docs/development/refreshing-corpus-goldens.md`). T014 refreshes it through the workflow and takes the goldens from the run's artifact.
