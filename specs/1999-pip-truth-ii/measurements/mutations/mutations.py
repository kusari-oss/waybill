"""Spec 1999's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (run.py checks)."""
P = "waybill-cli/src/scan_fs/package_db/pip/requirements_txt.rs"
R = "waybill-cli/src/resolve/reconciler.rs"
C = "waybill-cli/src/scan_fs/package_db/cmake.rs"
E = "waybill-cli/src/scan_fs/package_db/entry_passes.rs"
A = ["-E", "binary(pip_truth_ii) | binary(truthful_identities) | binary(scan_cmake) | binary(cmake_find_package_dedup_integration) | binary(also_detected_via) | test(/reconciler::/) | test(/pip::/) | test(/cmake::/) | test(/entry_passes::/)"]
M = [
    ("T1 an unresolved identity at a ref is source tier", P,
     "if named.version.is_empty() || named.unresolved.is_some() {", "if named.version.is_empty() {", A),
    ("E1 editable lines are skipped again", P,
     "if let Some(target) = editable_path(line) {", "if let Some(target) = editable_path(line).filter(|_| false) {", A),
    ("E2 an editable VCS line is read", P,
     "if matches!(entry.reference, Some(super::direct_reference::Reference::Path(_))) {", "if true {", A),
    ("E3 --editable= is not recognised", P,
     '.strip_prefix("--editable=")', '.strip_prefix("--editable=#")', A),
    ("R1 the reconciler emits no range", R,
     "        acc.ranges.extend(ranges);\n", "        let _ = ranges;\n", A),
    ("R2 a hit without a manifest drops its ranges", R,
     "        acc.manifests.extend(manifest);\n        acc.ranges.extend(ranges);\n",
     "        if let Some(m) = manifest {\n            acc.manifests.push(m);\n            acc.ranges.extend(ranges);\n        }\n", A),
    ("R3 hits are not sorted", R,
     "    acc.hits.sort();\n", "", A),
    ("C1 the paired search's range is not added", E,
     "if let Some(r) = requirement {", "if let Some(r) = requirement.filter(|_| false) {", A),
    ("C2 the paired search's range is not carried", C,
     "fetches.search_evidence.push((purl, s.source_path, s.requirement));", "fetches.search_evidence.push((purl, s.source_path, None));", A),
]
