"""Spec 1960 T017 (SC-005): mutations of the new logic only.

The import checks (relationships, claims, facts), joining (the end check,
C327, C328, duplicates, provenance), `provides` (each emitter, graph
completeness, --split, scope propagation, shipped files, test-scope
naming), order (imports first, entries last), claims (the kind, the
imported set, inodes, canonical form, each reader's skip, the WARN), and
facts (prefixing, emission, the dump). Spec 1959's runner, subset selected
at build time.

    python3 -I -B specs/1960-import-relationships-claims-facts/measurements/mutate.py [ids...]
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import tempfile

IMP = "waybill-cli/src/scan_fs/catalog/import.rs"
DOC = "waybill-cli/src/scan_fs/catalog/document.rs"
DSP = "waybill-cli/src/scan_fs/catalog/dispatch.rs"
CAT = "waybill-cli/src/scan_fs/catalog/mod.rs"
SCN = "waybill-cli/src/scan_fs/mod.rs"
PDB = "waybill-cli/src/scan_fs/package_db/mod.rs"
MVN = "waybill-cli/src/scan_fs/package_db/maven.rs"
GOB = "waybill-cli/src/scan_fs/package_db/go_binary.rs"
LIC = "waybill-cli/src/scan_fs/package_db/licence_files/mod.rs"
CDX = "waybill-cli/src/generate/cyclonedx/dependencies.rs"
MET = "waybill-cli/src/generate/cyclonedx/metadata.rs"
S23 = "waybill-cli/src/generate/spdx/relationships.rs"
S3R = "waybill-cli/src/generate/spdx/v3_relationships.rs"
A23 = "waybill-cli/src/generate/spdx/annotations.rs"
A3 = "waybill-cli/src/generate/spdx/v3_annotations.rs"
BFS = "waybill-cli/src/generate/graph_completeness/bfs.rs"
SPL = "waybill-cli/src/generate/split.rs"
SPR = "waybill-cli/src/resolve/scope_propagation.rs"
NAM = "waybill-cli/src/scan_fs/test_scope/naming.rs"
RES = "waybill-common/src/resolution.rs"

MUTATIONS = [
    # The import checks.
    ("k1", "claims.os accepted", [(IMP, "    if !doc.claims.os.is_empty() {", "    if false {")]),
    ("k2", "claim paths not checked", [(IMP, "        if let Some(problem) = path_problem(path) {\n            return Err(format!(\"claims.other[{i}]", "        if let Some(problem) = None::<&str> {\n            return Err(format!(\"claims.other[{i}]")]),
    ("k3", "a waybill: fact key accepted", [(IMP, "            Some((\"waybill\", _)) => return Err(at(\"waybill: keys are waybill's own\".to_string())),\n", "")]),
    ("k4", "another prefix accepted", [(IMP, "            Some(_) => return Err(at(format!(\"a key's prefix must be the cataloger id {id:?}, or none\"))),", "            Some((_, name)) => name,")]),
    ("k5", "a repeated key accepted", [(IMP, "        if let Some(j) = facts.iter().position(|(k, _)| *k == key) {", "        if let Some(j) = None::<usize> {")]),
    ("k6", "an empty key accepted", [(IMP, "        if name.is_empty() {\n            return Err(at(\"the key is empty\"", "        if false {\n            return Err(at(\"the key is empty\"")]),
    ("k7", "relationship ends not checked", [(IMP, "            waybill_common::types::purl::Purl::new(text)\n                .map(|p| p.as_str().to_string())\n                .map_err(|err| format!(\"relationships[{i}]: {which} {text:?}: {err}\"))", "            Ok::<String, String>(format!(\"{which}{text}\").split_off(which.len()))")]),
    ("k8", "an unknown type read as depends_on", [(IMP, "        let kind = RelationshipKind::parse(&r.kind).ok_or_else(", "        let kind = RelationshipKind::parse(&r.kind).or(Some(RelationshipKind::DependsOn)).ok_or_else(")]),
    ("k9", "provides maps to depends_on", [(DOC, "            RelationshipKind::Provides => RelationshipType::Provides,", "            RelationshipKind::Provides => RelationshipType::DependsOn,")]),
    # Joining.
    ("j1", "a dangling edge is kept", [(IMP, "        if !missing.is_empty() {", "        if false {")]),
    ("j2", "C328 not recorded", [(IMP, "                edges.dropped.push(record);", "                let _ = record;")]),
    ("j3", "C327 not recorded", [(IMP, "            edges.kept.push(record);", "            let _ = record;")]),
    ("j4", "duplicates added twice", [(IMP, "        if seen.insert((r.from.clone(), r.to.clone(), r.relationship_type.clone())) {", "        if { seen.insert((r.from.clone(), r.to.clone(), r.relationship_type.clone())); true } {")]),
    ("j5", "every cataloger's edges recorded", [(IMP, "        let recorded = imported.iter().any(|d| d.id.as_str() == cataloger);", "        let recorded = !imported.is_empty() || cataloger.is_empty();")]),
    ("j6", "relationships not joined", [(SCN, "        let edges = catalog::import::join_relationships(\n            catalog_relationships,", "        let _ = catalog_relationships;\n        let edges = catalog::import::join_relationships(\n            Vec::new(),")]),
    ("j7", "C327/C328 not inserted", [(SCN, "            document_facts.insert(&catalog::import::IMPORTED_RELATIONSHIPS_DOC, edges);", "            let _ = edges;")]),
    ("j8", "no provenance source", [(IMP, "            source: edge_source(id),", "            source: String::new(),")]),
    ("j9", "the cataloger returns no relationships", [(IMP, "            .with_relationships(relationships)", "            .with_relationships({ let r: Vec<waybill_common::resolution::Relationship> = relationships; drop(r); Vec::new() })")]),
    ("e1", "C327/C328 not in CycloneDX", [(MET, "    crate::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&crate::scan_fs::catalog::import::IMPORTED_RELATIONSHIPS_DOC));\n", "")]),
    ("e2", "C327/C328 not in SPDX 2.3", [(A23, "    for row in artifacts.document_facts.rows(&crate::scan_fs::catalog::import::IMPORTED_RELATIONSHIPS_DOC) {\n        push(&mut out, row.key, row.value);\n    }\n", "")]),
    ("e3", "C327/C328 not in SPDX 3", [(A3, "    for row in scan.document_facts.rows(&crate::scan_fs::catalog::import::IMPORTED_RELATIONSHIPS_DOC) {\n        push(out, row.key, row.value);\n    }\n", "")]),
    # provides.
    ("v1", "CycloneDX writes provides as dependsOn", [(CDX, "        let map = if rel.relationship_type.is_dependency() { &mut dep_map } else { &mut provides_map };", "        let map = &mut dep_map;")]),
    ("v2", "SPDX 2.3 writes provides as DEPENDS_ON", [(S23, "            (_, RelationshipType::Provides) => (from_id, to_id, SpdxRelationshipType::Other),", "            (_, RelationshipType::Provides) => (from_id, to_id, SpdxRelationshipType::DependsOn),")]),
    ("v3", "SPDX 2.3 OTHER without its comment", [(S23, "        let comment = (kind == SpdxRelationshipType::Other).then(|| PROVIDES_COMMENT.to_string());", "        let comment: Option<String> = None;")]),
    ("v4", "SPDX 3 writes provides as dependsOn", [(S3R, "        let rel_type = if rel.relationship_type.is_dependency() { \"dependsOn\" } else { \"other\" };", "        let rel_type = \"dependsOn\";")]),
    ("v5", "SPDX 3 other without its comment", [(S3R, "            element[\"comment\"] = json!(super::relationships::PROVIDES_COMMENT);", "            let _ = super::relationships::PROVIDES_COMMENT;")]),
    ("v6", "graph completeness does not follow provides", [(BFS, "            | RT::OptionalDependsOn\n            | RT::Provides => true,", "            | RT::OptionalDependsOn => true,\n            RT::Provides => false,")]),
    ("v7", "scope propagation follows provides", [(SPR, "    r.relationship_type.is_dependency() && !INFERRED_EDGE_DATA_TYPES", "    !INFERRED_EDGE_DATA_TYPES")]),
    ("v8", "--split does not follow provides", [(SPL, "        DependsOn | DevDependsOn | BuildDependsOn | TestDependsOn | OptionalDependsOn | Provides => true,", "        DependsOn | DevDependsOn | BuildDependsOn | TestDependsOn | OptionalDependsOn => true,\n        Provides => false,")]),
    ("v9", "provides is a dependency", [(RES, "            RelationshipType::Provides => false,", "            RelationshipType::Provides => true,")]),
    ("v10", "shipped files follow provides", [(SPR, "        .filter(|r| r.relationship_type.is_dependency() && runtime_files.contains(r.from.as_str()))", "        .filter(|r| runtime_files.contains(r.from.as_str()))")]),
    ("v11", "test-scope naming holds through provides", [(NAM, "        | RelationshipType::TestDependsOn\n        | RelationshipType::Provides => false,", "        | RelationshipType::TestDependsOn => false,\n        RelationshipType::Provides => true,")]),
    # Order.
    ("o1", "imports run after the built-ins", [(PDB, "    let mut catalogers: Vec<&dyn crate::scan_fs::catalog::Cataloger> = imported.to_vec();\n    catalogers.extend_from_slice(&crate::scan_fs::catalog::builtin::SCAN_CATALOGERS);", "    let mut catalogers: Vec<&dyn crate::scan_fs::catalog::Cataloger> = crate::scan_fs::catalog::builtin::SCAN_CATALOGERS.to_vec();\n    catalogers.extend_from_slice(imported);")]),
    ("o2", "imported entries not last", [(DSP, "            if self.last.contains(&id) {", "            if false {")]),
    # Claims.
    ("c1", "an import claims as Other", [(IMP, "            ClaimKind::Imported\n        }", "            ClaimKind::Other\n        }")]),
    ("c2", "no imported claim set", [(DSP, "                if cataloger.claims() == ClaimKind::Imported {", "                if false {")]),
    ("c3", "no inode", [(IMP, "                    claims.inodes.insert((meta.dev(), meta.ino()));", "                    let _ = meta;")]),
    ("c4", "no canonical form", [(IMP, "                claims.paths.insert(canonical);", "                let _ = canonical;")]),
    ("c5", "Maven reads claimed jars", [(MVN, "        paths.jar_files.retain(|p| !ctx.imported_claims.holds(p));", "")]),
    ("c6", "Maven reads claimed poms", [(MVN, "        paths.pom_files.retain(|p| !ctx.imported_claims.holds(p));", "")]),
    ("c7", "the Go-binary reader reads claimed binaries", [(GOB, "        paths.candidate_paths.retain(|p| !ctx.imported_claims.holds(p));", "")]),
    ("c8", "the licence reader reads claimed files", [(LIC, "        paths.retain(|p| !ctx.imported_claims.holds(p));", "")]),
    ("c9", "no WARN for a missing path", [(IMP, "            Err(_) => tracing::warn!(", "            Err(_) => tracing::debug!(")]),
    ("c10", "the cataloger returns no claims", [(IMP, "            .with_claims(claims_under(&self.doc.claims, ctx.root, self.doc.id))", "            .with_claims(PathClaims::default())")]),
    # Facts.
    ("f1", "a bare key not prefixed", [(IMP, "        format!(\"{id}:{key}\")", "        key.to_string()")]),
    ("f2", "facts not in CycloneDX", [(MET, "    crate::scan_fs::catalog::facts::Row::push_cdx(&mut properties, crate::scan_fs::catalog::import::plugin_fact_rows(document_facts));", "")]),
    ("f3", "facts not in SPDX 2.3", [(A23, "    for row in crate::scan_fs::catalog::import::plugin_fact_rows(artifacts.document_facts) {\n        push(&mut out, row.key, row.value);\n    }", "")]),
    ("f4", "facts not in SPDX 3", [(A3, "    for row in crate::scan_fs::catalog::import::plugin_fact_rows(scan.document_facts) {\n        push(out, row.key, row.value);\n    }", "")]),
    ("f5", "facts not dumped", [(DOC, "            .chain(output.plugin_facts.iter().map(|(key, value)| FactRow { id: key.to_string(), value: value.clone() }))", "")]),
    ("f6", "facts not sorted", [(IMP, "    rows.sort_by(|a, b| a.key.cmp(b.key));\n    rows", "    rows")]),
]

SUBSET_ARGS = ['--lib', '--bins', '--test', 'imported_graph', '--test', 'plugin_runs', '--test', 'imported_documents', '--test', 'example_plugin', '--test', 'plugin_docs_warning', '--test', 'cataloger_documents', '--test', 'cdx_regression', '--test', 'spdx_regression', '--test', 'spdx3_regression', '--test', 'mapping_doc_bidirectional', '--test', 'sbom_format_mapping_coverage']


def run_suite(full=False):
    cmd = ["cargo", "nextest", "run", "--workspace", "--no-fail-fast", "--color", "never"]
    if not full:
        cmd += SUBSET_ARGS
    p = subprocess.run(cmd, capture_output=True, text=True)
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^\s+(?:FAIL|SIGABRT|SIGSEGV) \[[^\]]+\] \([^)]*\) (\S+ \S+)\s*$", out, re.M)))
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    # Any parenthesised note after "passed": nextest writes "(N slow)",
    # "(N leaky)" or both; the first runner read only "slow", so a summary
    # with a leaky test parsed as no failure (found at spec 1959 T017).
    counts = re.findall(r"tests? run: (\d+) passed(?: \([^)]*\))?, (\d+) failed", out)
    compiled = "error[" not in out and "could not compile" not in out
    return compiled, failed, (summary[-1] if summary else ""), (int(counts[-1][1]) if counts else 0)


def main():
    wanted = set(sys.argv[1:])
    backup_dir = tempfile.mkdtemp(prefix="s1960-mutate-")
    print("subset:", " ".join(SUBSET_ARGS), flush=True)
    rows = []
    for mid, what, edits in MUTATIONS:
        if wanted and mid not in wanted:
            continue
        files = sorted({f for f, _, _ in edits})
        sources = {f: open(f).read() for f in files}
        if any(sources[f].count(old) != 1 for f, old, _ in edits):
            print(f"({mid}) {what}: ANCHOR NOT UNIQUE", flush=True)
            rows.append((mid, "ANCHOR NOT UNIQUE"))
            continue
        backups = {}
        for f in files:
            backups[f] = os.path.join(backup_dir, f.replace("/", "_"))
            shutil.copyfile(f, backups[f])
        mutated = dict(sources)
        for f, old, new in edits:
            mutated[f] = mutated[f].replace(old, new)
        for f in files:
            open(f, "w").write(mutated[f])
        try:
            compiled, failed, summary, n_failed = run_suite()
            if n_failed == 0 and compiled:
                print(f"({mid}) survived the subset; running the whole workspace", flush=True)
                compiled, failed, summary, n_failed = run_suite(full=True)
        finally:
            for f in files:
                shutil.copyfile(backups[f], f)
                assert filecmp.cmp(backups[f], f, shallow=False), f"{f} not restored"
        verdict = "killed" if n_failed > 0 else ("killed (did not compile)" if not compiled else "SURVIVED")
        rows.append((mid, verdict))
        print(f"({mid}) {what}: {verdict}; {summary}", flush=True)
        for t in failed[:15]:
            print("     ", t, flush=True)
    compiled, failed, summary, n_failed = run_suite()
    print(f"restored tree: {summary} (failed {n_failed})")
    survivors = [r for r in rows if not r[1].startswith("killed")]
    print(f"{len(rows) - len(survivors)} of {len(rows)} mutations killed")
    return 1 if survivors or n_failed else 0


if __name__ == "__main__":
    sys.exit(main())
