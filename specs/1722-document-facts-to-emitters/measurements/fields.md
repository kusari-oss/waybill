# Field counts (SC-001)

Counted by `count_fields.py` (kept here). The moved facts' fields are named per struct.

## Before (`ef567b5b`)

```text
ScanDiagnostics: 23 fields; moved-fact fields held: cmake_declared_downloads, git_submodule_coverage, gradle_scan_summary, haskell_parse_summary, pants_resolve_summary, divergence_records
ScanResult: 36 fields; moved-fact fields held: declared_downloads, git_submodule_coverage, gradle_scan_summary, haskell_parse_summary, pants_resolve_summary, divergence_records
PreJoinState: 52 fields; moved-fact fields held: haskell_parse_summary, reader_anchor_guard
ScanArtifacts: 81 fields; moved-fact fields held: declared_downloads, git_submodule_coverage, gradle_scan_summary, haskell_parse_summary, pants_resolve_summary
CycloneDxBuilder: 65 fields; moved-fact fields held: declared_downloads, git_submodule_coverage, gradle_scan_summary, haskell_parse_summary, pants_resolve_summary
MetadataExtras: 67 fields; moved-fact fields held: declared_downloads, git_submodule_coverage, gradle_scan_summary, haskell_parse_summary, pants_resolve_summary
```
