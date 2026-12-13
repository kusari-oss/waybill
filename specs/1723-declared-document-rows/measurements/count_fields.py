"""Spec 1723 T001/T025 (SC-001): the field counts of the carriers between
the readers and the emitters, and which moved facts' fields each holds.

    python3 -I -B specs/1723-declared-document-rows/measurements/count_fields.py
"""
import re, pathlib

STRUCTS = [
    ("waybill-cli/src/scan_fs/package_db/mod.rs", "ScanDiagnostics"),
    ("waybill-cli/src/scan_fs/package_db/mod.rs", "DbScanResult"),
    ("waybill-cli/src/scan_fs/mod.rs", "ScanResult"),
    ("waybill-cli/src/scan_fs/package_db/entry_passes.rs", "EntryPassState"),
    ("waybill-cli/src/scan_fs/component_passes.rs", "ComponentPassState"),
    ("waybill-cli/src/cli/pre_join_passes.rs", "PreJoinState"),
    ("waybill-cli/src/cli/command_passes.rs", "CommandState"),
    ("waybill-cli/src/generate/mod.rs", "ScanArtifacts"),
    ("waybill-cli/src/generate/cyclonedx/builder.rs", "CycloneDxBuilder"),
    ("waybill-cli/src/generate/cyclonedx/metadata.rs", "MetadataExtras"),
]
MOVED = ["cmake_fetch_coverage", "cmake_build_tree_coverage", "cmake_find_coverage", "go_mod_why",
         "go_transitive_coverage", "gosum_fallback_count", "go_transitive_fallback_count", "go_cache_warming",
         "go_workspace_mode", "go_toolchains_detected", "os_release_missing_fields", "helm_extraction_mode",
         "scan_target_coord"]

def fields(path, struct):
    s = pathlib.Path(path).read_text()
    m = re.search(rf"pub(?:\(crate\))? struct {struct}\b[^{{]*\{{", s)
    body = s[m.end(): s.index("\n}\n", m.end())]
    return re.findall(r"^    (?:pub(?:\(crate\))? )?([a-z_0-9]+):", body, re.M)

total = 0
for path, struct in STRUCTS:
    f = fields(path, struct)
    held = [x for x in MOVED if x in f]
    total += len(held)
    print(f"{struct}: {len(f)} fields; moved-fact fields held ({len(held)}): {', '.join(held) or 'none'}")
print(f"moved-fact fields in all: {total}")
