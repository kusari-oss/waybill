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

## After (T018)

```text
ScanDiagnostics: 17 fields; moved-fact fields held: none
ScanResult: 31 fields; moved-fact fields held: none
PreJoinState: 51 fields; moved-fact fields held: none
ScanArtifacts: 77 fields; moved-fact fields held: none
CycloneDxBuilder: 61 fields; moved-fact fields held: none
MetadataExtras: 63 fields; moved-fact fields held: none
```

Against the base: `ScanDiagnostics` 23 → 17, `ScanResult` 36 → 31, `ScanArtifacts` 81 → 77, `CycloneDxBuilder` 65 → 61, `MetadataExtras` 67 → 63, `PreJoinState` 52 → 51. Each is research R8's predicted count (prediction P6).

**SC-005:** the reader cell's names (`install_reader_root_anchors`, `ReaderAnchorGuard`, `current_root_anchors`, `reader_anchor_guard`, the cell's `static`) appear on 29 lines at `ef567b5b` (the control, `sites/sc005-base.txt`), and on 0 on the branch (`sites/sc005-branch.txt`). A first search also matched `READER_ROOT_ANCHORS`, which is the pass's own name, so it is not used.
