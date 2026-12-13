"""Spec 1722 T001/T018 (SC-001): the field counts of the carriers between
`read_all` and the emitters, and which of the moved facts' fields each holds.

    python3 -I -B specs/1722-document-facts-to-emitters/measurements/count_fields.py
"""
import re, pathlib

STRUCTS = [
    ("waybill-cli/src/scan_fs/package_db/mod.rs", "ScanDiagnostics"),
    ("waybill-cli/src/scan_fs/mod.rs", "ScanResult"),
    ("waybill-cli/src/cli/pre_join_passes.rs", "PreJoinState"),
    ("waybill-cli/src/generate/mod.rs", "ScanArtifacts"),
    ("waybill-cli/src/generate/cyclonedx/builder.rs", "CycloneDxBuilder"),
    ("waybill-cli/src/generate/cyclonedx/metadata.rs", "MetadataExtras"),
]
MOVED = ["cmake_declared_downloads", "declared_downloads", "git_submodule_coverage", "gradle_scan_summary",
         "haskell_parse_summary", "pants_resolve_summary", "divergence_records", "reader_anchor_guard"]

def fields(path, struct):
    s = pathlib.Path(path).read_text()
    m = re.search(rf"pub(?:\(crate\))? struct {struct}\b[^{{]*\{{", s)
    body = s[m.end(): s.index("\n}\n", m.end())]
    return re.findall(r"^    (?:pub(?:\(crate\))? )?([a-z_0-9]+):", body, re.M)

for path, struct in STRUCTS:
    f = fields(path, struct)
    held = [x for x in MOVED if x in f]
    print(f"{struct}: {len(f)} fields; moved-fact fields held: {', '.join(held) or 'none'}")
