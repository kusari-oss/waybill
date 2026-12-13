# Carrier field counts (SC-001)

`count_fields.py`, run at the base (`c0b2bb3d`).

## Before

```text
ScanDiagnostics: 17 fields; moved-fact fields held (11): cmake_fetch_coverage, cmake_build_tree_coverage, cmake_find_coverage, go_mod_why, go_transitive_coverage, gosum_fallback_count, go_cache_warming, go_workspace_mode, go_toolchains_detected, os_release_missing_fields, helm_extraction_mode
DbScanResult: 19 fields; moved-fact fields held (1): scan_target_coord
ScanResult: 31 fields; moved-fact fields held (12): cmake_fetch_coverage, cmake_build_tree_coverage, cmake_find_coverage, go_mod_why, go_transitive_coverage, go_transitive_fallback_count, go_cache_warming, go_workspace_mode, go_toolchains_detected, os_release_missing_fields, helm_extraction_mode, scan_target_coord
EntryPassState: 12 fields; moved-fact fields held (1): go_mod_why
ComponentPassState: 16 fields; moved-fact fields held (3): cmake_build_tree_coverage, cmake_find_coverage, scan_target_coord
PreJoinState: 51 fields; moved-fact fields held (1): scan_target_coord
CommandState: 40 fields; moved-fact fields held (1): scan_target_coord
ScanArtifacts: 77 fields; moved-fact fields held (12): cmake_fetch_coverage, cmake_build_tree_coverage, cmake_find_coverage, go_mod_why, go_transitive_coverage, go_transitive_fallback_count, go_cache_warming, go_workspace_mode, go_toolchains_detected, os_release_missing_fields, helm_extraction_mode, scan_target_coord
CycloneDxBuilder: 61 fields; moved-fact fields held (11): cmake_fetch_coverage, cmake_build_tree_coverage, cmake_find_coverage, go_mod_why, go_transitive_coverage, go_transitive_fallback_count, go_cache_warming, go_workspace_mode, go_toolchains_detected, os_release_missing_fields, helm_extraction_mode
MetadataExtras: 63 fields; moved-fact fields held (12): cmake_fetch_coverage, cmake_build_tree_coverage, cmake_find_coverage, go_mod_why, go_transitive_coverage, go_transitive_fallback_count, go_cache_warming, go_workspace_mode, go_toolchains_detected, os_release_missing_fields, helm_extraction_mode, scan_target_coord
moved-fact fields in all: 65
```

**Predicted after** (data model):

- ScanDiagnostics 17 → 6, DbScanResult 19 → 18, ScanResult 31 → 19, ComponentPassState 16 → 13 (+1 `document_facts` = 14), PreJoinState 51 → 50, CommandState 40 → 39, ScanArtifacts 77 → 65, CycloneDxBuilder 61 → 50, MetadataExtras 63 → 51;
- EntryPassState keeps `go_mod_why`: it is `pass:go-mod-why`'s own outcome (`GoModWhyOutcome`), from which the status the fact holds is derived, not a carrier of the fact. It gains `document_facts` (12 → 13).
- 64 moved-fact fields removed in all (65 counted, less EntryPassState's).

## After (T025, at the head of US4)

```text
ScanDiagnostics: 6 fields; moved-fact fields held (0): none
DbScanResult: 18 fields; moved-fact fields held (0): none
ScanResult: 19 fields; moved-fact fields held (0): none
EntryPassState: 13 fields; moved-fact fields held (1): go_mod_why
ComponentPassState: 14 fields; moved-fact fields held (0): none
PreJoinState: 50 fields; moved-fact fields held (0): none
CommandState: 39 fields; moved-fact fields held (0): none
ScanArtifacts: 65 fields; moved-fact fields held (0): none
CycloneDxBuilder: 50 fields; moved-fact fields held (0): none
MetadataExtras: 51 fields; moved-fact fields held (0): none
moved-fact fields in all: 1
```

Every count is the prediction's. The one name left, `EntryPassState.go_mod_why`, is `pass:go-mod-why`'s own outcome (`GoModWhyOutcome`), not a carrier of the fact; 64 moved-fact fields are gone.
