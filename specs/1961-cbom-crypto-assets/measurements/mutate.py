"""Spec 1961 T028 (SC-007): mutations of the new logic only.

The asset model (identity, merge), the package table, the import scanner,
the function-table reader, the opt-in, the Go-binary fact, the cataloger,
providers, each emitter's form, the coverage record, --split, the archive
merge, the document checks and the dump. Spec 1960's runner, subset
selected at build time. `--check` only verifies every anchor is unique.

Run 1 went through the list in order and was stopped at p8 (2026-12-14):
at ~50 s a mutation plus ~5 min for each survivor's whole-workspace re-run,
all 86 would have taken well over an hour. Since then (the practice now):
only the decision points run by default, a survivor is reported from the
subset with no whole-workspace re-run, and the run happens after the PR
opens, alongside CI and the corpus. Name ids to run others.

    python3 -I -B specs/1961-cbom-crypto-assets/measurements/mutate.py [--check] [ids...]
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import tempfile

CRY = "waybill-common/src/crypto.rs"
GC = "waybill-cli/src/scan_fs/package_db/go_crypto/"
TAB = GC + "table.rs"
IMS = GC + "imports.rs"
PCL = GC + "pclntab.rs"
GCM = GC + "mod.rs"
PRV = GC + "providers.rs"
GOB = "waybill-cli/src/scan_fs/package_db/go_binary.rs"
PDB = "waybill-cli/src/scan_fs/package_db/mod.rs"
SEL = "waybill-cli/src/scan_fs/catalog/selection.rs"
SCM = "waybill-cli/src/cli/scan_cmd.rs"
CPS = "waybill-cli/src/scan_fs/component_passes.rs"
MRG = "waybill-cli/src/scan_fs/archive/merge.rs"
IMP = "waybill-cli/src/scan_fs/catalog/import.rs"
DOC = "waybill-cli/src/scan_fs/catalog/document.rs"
DSP = "waybill-cli/src/scan_fs/catalog/dispatch.rs"
CXC = "waybill-cli/src/generate/cyclonedx/crypto.rs"
BLD = "waybill-cli/src/generate/cyclonedx/builder.rs"
MET = "waybill-cli/src/generate/cyclonedx/metadata.rs"
SPC = "waybill-cli/src/generate/spdx/crypto.rs"
S23 = "waybill-cli/src/generate/spdx/document.rs"
S3D = "waybill-cli/src/generate/spdx/v3_document.rs"
A23 = "waybill-cli/src/generate/spdx/annotations.rs"
A3 = "waybill-cli/src/generate/spdx/v3_annotations.rs"
SPL = "waybill-cli/src/generate/split.rs"
EXC = "waybill-cli/src/parity/extractors/crypto.rs"
EXD = "waybill-cli/src/parity/extractors/cdx.rs"

MUTATIONS = [
    # The asset model.
    ("c1", "the id is not lowercased", [(CRY, "    name.to_ascii_lowercase()\n        .chars()", "    name.to_string()\n        .chars()")]),
    ("c2", "a merge keeps the first level", [(CRY, "                    have.level = have.level.max(o.level);", "                    let _ = o.level;")]),
    ("c3", "a merge is test-only if either is", [(CRY, "                    have.test_only = have.test_only && o.test_only;", "                    have.test_only = have.test_only || o.test_only;")]),
    ("c4", "merge_all keeps the first copy only", [(CRY, "                Some(have) => have.merge(a),", "                Some(have) => drop((have, a)),")]),
    ("c5", "the strongest level is the weakest", [(CRY, "        self.occurrences.iter().map(|o| o.level).max()", "        self.occurrences.iter().map(|o| o.level).min()")]),
    ("c6", "test-only if any occurrence is", [(CRY, "        !self.occurrences.is_empty() && self.occurrences.iter().all(|o| o.test_only)", "        !self.occurrences.is_empty() && self.occurrences.iter().any(|o| o.test_only)")]),
    # The package table.
    ("t1", "internal packages count", [(TAB, "    under && !p.split('/').any(|e| e == \"internal\")", "    under")]),
    ("t2", "vendor/ is not normalised", [(TAB, "    package.strip_prefix(\"vendor/\").unwrap_or(package)", "    package")]),
    ("t3", "prefix rows are not read", [(TAB, "        rows().iter().filter(|r| r.subpackages && (p == r.package || p.starts_with(&format!(\"{}/\", r.package)))).collect()", "        Vec::new()")]),
    ("t4", "no quantum level", [(TAB, "                if let Some(q) = self.quantum {", "                if let Some(q) = self.quantum.filter(|_| false) {")]),
    ("t5", "no oid", [(TAB, "                if let (Some(oid), Some(map)) = (&self.oid, props.as_object_mut()) {", "                if let (Some(oid), Some(map)) = (&None::<String>, props.as_object_mut()) {")]),
    ("t6", "vendored x/crypto is not the stdlib's", [(TAB, "    package.starts_with(\"vendor/\") || package == \"crypto\"", "    package == \"crypto\"")]),
    # The import scanner.
    ("i1", "line comments are not skipped", [(IMS, "                Some(b'/') if self.b.get(self.i + 1) == Some(&b'/') => {", "                Some(b'/') if false => {")]),
    ("i2", "block comments are not skipped", [(IMS, "                Some(b'/') if self.b.get(self.i + 1) == Some(&b'*') => {", "                Some(b'/') if false => {")]),
    ("i3", "a group stops after its first spec", [(IMS, "                    _ => match s.spec() {\n                        Some(path) => out.push(path),", "                    _ => match s.spec() {\n                        Some(path) => {\n                            out.push(path);\n                            return out;\n                        }")]),
    ("i4", "escapes are not read", [(IMS, "            if c == b'\\\\' && quote == b'\"' {", "            if false {")]),
    ("i5", "no package clause is needed", [(IMS, "    if s.ident() != Some(\"package\") {\n        return Vec::new();\n    }", "    let _ = s.ident();")]),
    # The function-table reader.
    ("p1", "the 1.16 layout read with textStart", [(PCL, "(0xFFFF_FFFA, false)];", "(0xFFFF_FFFA, true)];")]),
    ("p2", "big-endian is not searched", [(PCL, "        for order in [Order::Little, Order::Big] {\n            let needle = magic_bytes(magic, order);", "        for order in [Order::Little] {\n            let needle = magic_bytes(magic, order);")]),
    ("p3", "offsets out of order accepted", [(PCL, "        && fname < cu\n", "")]),
    ("p4", "a table past the file accepted", [(PCL, "        && end < len;", "        && end > 0;")]),
    ("p5", "generic instantiations kept", [(PCL, "        (Some(start), Some(end)) if end > start => format!", "        (Some(start), Some(end)) if false => format!")]),
    ("p6", "internal packages linked", [(PCL, "        .filter(|p| table::is_public_crypto(p))", "        .filter(|_| true)")]),
    ("p7", "a Go 1.2 table read as none", [(PCL, "            return Err(Unread::GoBefore116);", "            return Err(Unread::NoTable);")]),
    ("p8", "a stated pointer size unchecked", [(PCL, "(matches!(min_lc, 1 | 2 | 4) && matches!(ptr, 4 | 8)).then_some(usize::from(ptr))", "matches!(min_lc, 1 | 2 | 4).then_some(usize::from(ptr))")]),
    # The opt-in, and the Go-binary reader's fact.
    ("s1", "go_crypto runs without --cbom", [(SEL, "if id == ReaderId::GO_CRYPTO && !self.cbom_requested {", "if id == ReaderId::GO_CRYPTO && false {")]),
    ("s2", "--cbom accepted with --no-package-db", [(SCM, "    if args.cbom && args.no_package_db {", "    if false {")]),
    ("g1", "tables read without --cbom", [(GOB, "    flags.cbom_requested && !deselected.contains(&ReaderId::GO_CRYPTO)", "    !deselected.contains(&ReaderId::GO_CRYPTO)")]),
    ("g2", "a non-Go file's table read", [(GOB, "    let linked = (status != BuildInfoStatus::NotGoBinary).then(|| ", "    let linked = true.then(|| ")]),
    ("g3", "the fact not returned", [(GOB, "        Ok(if crypto { out.with_fact(&LINKED_CRYPTO, linked) } else { out })", "        Ok({\n            let _ = linked;\n            out\n        })")]),
    # The cataloger.
    ("m1", "test files are not test-only", [(GCM, "        let test_only = rel.ends_with(\"_test.go\");", "        let test_only = false;")]),
    ("m2", "binary findings are imported", [(GCM, "                    found.add(package, &rel, EvidenceLevel::Linked, false);", "                    found.add(package, &rel, EvidenceLevel::Imported, false);")]),
    ("m3", "unread binaries are not listed", [(GCM, "            Err(why) => unread.push((rel, *why)),", "            Err(why) => {\n                let _ = (rel, why);\n            }")]),
    ("m4", "linked evidence is not stated", [(GCM, "            coverage.evidence.insert(EvidenceLevel::Linked);\n", "")]),
    ("m5", "unmapped packages are not listed", [(GCM, "        coverage.packages_unmapped = found.unmapped;", "        let _ = &found.unmapped;")]),
    ("m6", "unmapped packages are not collected", [(GCM, "                self.unmapped.insert(table::normalise(package).to_string());", "                let _ = package;")]),
    ("m7", "imported source not read", [(GCM, "            found.add(&package, &rel, EvidenceLevel::Imported, test_only);", "            let _ = (&package, &rel, test_only);")]),
    # Providers.
    ("r1", "a binary's own component ignored", [(PRV, "            let found = if !exact.is_empty() {", "            let found = if false {")]),
    ("r2", "the shallowest manifest wins", [(PRV, "                        Some(b) if depth < b => {}", "                        Some(b) if depth > b => {}")]),
    ("r3", "stdlib and x/crypto swapped", [(PRV, "            let prefix = if table::from_stdlib(&o.symbol) { STDLIB } else { X_CRYPTO };", "            let prefix = if table::from_stdlib(&o.symbol) { X_CRYPTO } else { STDLIB };")]),
    ("r4", "unresolved not counted", [(PRV, "                unresolved += 1;\n", "")]),
    ("r5", "every occurrence resolved", [(PRV, "        for o in asset.occurrences.iter().filter(|o| table::is_public_crypto(&o.symbol)) {", "        for o in asset.occurrences.iter() {")]),
    ("r6", "C331 not given the count", [(CPS, "            coverage.providers_unresolved += unresolved;", "            let _ = (coverage, unresolved);")]),
    ("r7", "the provider pass does nothing", [(CPS, "        let unresolved = crate::scan_fs::package_db::go_crypto::providers::resolve(&mut s.crypto_assets, &s.components, &s.root);", "        let unresolved = 0;")]),
    # CycloneDX.
    ("x1", "1.6 keeps 1.7's fields", [(CXC, "    if version == CycloneDxVersion::V1_6 {", "    if false {")]),
    ("x2", "related material's value written", [(CXC, "        material.remove(\"value\");", "        let _ = material;")]),
    ("x3", "a test-only asset in scope", [(CXC, "        c[\"scope\"] = json!(\"excluded\");", "        let _ = &c;")]),
    ("x4", "test occurrences not marked", [(CXC, "            let context = if o.test_only { format!(\"{}, test\", o.level.as_str()) } else { o.level.as_str().to_string() };", "            let context = o.level.as_str().to_string();")]),
    ("x5", "no provides", [(CXC, "                provides.entry(r.clone()).or_default().insert(a.id.clone());", "                let _ = r;")]),
    ("x6", "no composition", [(CXC, "        compositions.push(json!({\"aggregate\": \"incomplete\", \"assemblies\": ids}));", "        let _ = ids;")]),
    ("x7", "assets without dependency entries", [(CXC, "        deps.extend(assets.iter().map(|a| json!({\"ref\": a.id, \"dependsOn\": []})));\n", "")]),
    ("x8", "no C330", [(CXC, "        c[\"properties\"] = json!([{\"name\": EVIDENCE_KEY, \"value\": level.as_str()}]);", "        let _ = level;")]),
    ("x9", "assets not added", [(BLD, "        super::crypto::extend(&mut bom, &self.crypto_assets, self.config.version);\n", "")]),
    # SPDX.
    ("y1", "SPDX 2.3 provides as DEPENDS_ON", [(SPC, "                    kind: SpdxRelationshipType::Other,", "                    kind: SpdxRelationshipType::DependsOn,")]),
    ("y2", "SPDX 2.3 without C330", [(SPC, "        if let Some(level) = asset.strongest() {\n            annotations.push(build_annotation(", "        if let Some(level) = asset.strongest().filter(|_| false) {\n            annotations.push(build_annotation(")]),
    ("y3", "SPDX 3 without C330", [(SPC, "        if let Some(level) = asset.strongest() {\n            annotations.push(super::v3_annotations", "        if let Some(level) = asset.strongest().filter(|_| false) {\n            annotations.push(super::v3_annotations")]),
    ("y4", "SPDX 3 other without its comment", [(SPC, "                rel[\"comment\"] = json!(PROVIDES_COMMENT);", "                let _ = &rel;")]),
    ("y5", "SPDX 3 without assets", [(S3D, "        scan.crypto_assets,\n        &package_iri_by_purl,", "        &[],\n        &package_iri_by_purl,")]),
    ("y6", "SPDX 2.3 without assets", [(S23, "    super::crypto::extend(&mut packages, &mut relationships, artifacts.crypto_assets, &annotator, &date);", "    super::crypto::extend(&mut packages, &mut relationships, &[], &annotator, &date);")]),
    ("y7", "SPDX occurrences lose test_only", [(SPC, "\"test_only\": o.test_only}))", "\"test_only\": false}))")]),
    # The coverage record.
    ("v1", "members' unresolved counts not added", [(GCM, "            providers_unresolved: a.providers_unresolved + b.providers_unresolved,", "            providers_unresolved: a.providers_unresolved,")]),
    ("v2", "members' unread paths not rebased", [(GCM, "            .map(|(path, why)| (relative(&mount(Path::new(&path)), Path::new(\"\")), why))", "            .map(|(path, why)| (path, why))")]),
    ("v3", "C331 only when go_crypto ran", [(PDB, "        let coverage = shared_pilot.catalog.resolve(&go_crypto::COVERAGE).unwrap_or_default();\n        document_facts.insert(&go_crypto::COVERAGE_DOC, coverage);", "        if let Some(coverage) = shared_pilot.catalog.resolve(&go_crypto::COVERAGE) {\n            document_facts.insert(&go_crypto::COVERAGE_DOC, coverage);\n        }")]),
    ("v4", "imports not named", [(PDB, "        coverage.detectors.extend(catalog_rest.crypto_detectors.iter().map(|id| id.as_str().to_string()));", "        let _ = (coverage, &catalog_rest.crypto_detectors);")]),
    ("v5", "C331 not in CycloneDX", [(MET, "    crate::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&crate::scan_fs::package_db::go_crypto::COVERAGE_DOC));\n", "")]),
    ("v6", "C331 not in SPDX 2.3", [(A23, "    for row in artifacts.document_facts.rows(&crate::scan_fs::package_db::go_crypto::COVERAGE_DOC) {\n        push(&mut out, row.key, row.value);\n    }\n", "")]),
    ("v7", "C331 not in SPDX 3", [(A3, "    for row in scan.document_facts.rows(&crate::scan_fs::package_db::go_crypto::COVERAGE_DOC) {\n        push(out, row.key, row.value);\n    }\n", "")]),
    ("v8", "C331 without --cbom", [(PDB, "    if flags.cbom_requested {\n        let coverage", "    if true {\n        let coverage")]),
    # --split and archives.
    ("sp1", "every asset in every split document", [(SPL, "                .filter(|a| a.providers.is_empty() || a.providers.iter().any(|p| purls.contains(p.as_str())))", "                .filter(|_| true)")]),
    ("sp2", "an unprovided asset in no split document", [(SPL, "                .filter(|a| a.providers.is_empty() || a.providers.iter().any(|p| purls.contains(p.as_str())))", "                .filter(|a| a.providers.iter().any(|p| purls.contains(p.as_str())))")]),
    ("a1", "members' assets dropped", [(MRG, "    if !crypto_assets.is_empty() {\n        let rebased", "    if crypto_assets.is_empty() {\n        let rebased")]),
    ("a2", "members' paths not rebased", [(MRG, "                o.path = mount.rel_str(&o.path);", "                let _ = &o.path;")]),
    # The document.
    ("k1", "assetType disagreement accepted", [(IMP, "    if props.get(\"assetType\").and_then(serde_json::Value::as_str) != Some(asset_type.as_str()) {", "    if false {")]),
    ("k2", "related material accepted", [(IMP, "    if props.contains_key(\"relatedCryptoMaterialProperties\") {", "    if false {")]),
    ("k3", "a value accepted", [(IMP, "    if holds_value(&a.crypto_properties) {", "    if false {")]),
    ("k4", "a nested value unseen", [(IMP, "            serde_json::Value::Object(m) => m.contains_key(\"value\") || m.values().any(holds_value),", "            serde_json::Value::Object(m) => m.contains_key(\"value\"),")]),
    ("k5", "any id accepted", [(IMP, "    if a.id != expected {", "    if false {")]),
    ("k6", "providers unchecked", [(IMP, "            waybill_common::types::purl::Purl::new(p).map(|p| p.as_str().to_string()).map_err(|err| format!(\"provider {p:?}: {err}\"))", "            Ok::<String, String>(p.clone())")]),
    ("k7", "occurrence paths unchecked", [(IMP, "        if let Some(problem) = path_problem(&o.path) {\n            return Err(format!(\"occurrences[{j}] path", "        if let Some(problem) = None::<&str> {\n            return Err(format!(\"occurrences[{j}] path")]),
    ("k8", "an empty name accepted", [(IMP, "    if a.name.trim().is_empty() {", "    if false {")]),
    ("k9", "imported assets dropped", [(IMP, "            .with_crypto_assets(self.doc.crypto_assets.clone()))", "            .with_crypto_assets(Vec::new()))")]),
    ("d1", "the dump without assets", [(DOC, "        let mut crypto_assets: Vec<CryptoAssetDoc> = output.crypto_assets.iter().map(CryptoAssetDoc::of).collect();", "        let mut crypto_assets: Vec<CryptoAssetDoc> = Vec::new();")]),
    ("o1", "imported assets first", [(DSP, "                last_crypto.extend(o.crypto_assets);", "                rest.crypto_assets.extend(o.crypto_assets);")]),
    ("o2", "detectors not recorded", [(DSP, "            if !o.crypto_assets.is_empty() {\n                rest.crypto_detectors.push(id);\n            }\n", "")]),
    # Parity extractors.
    ("e1", "C329 CycloneDX reads test as not", [(EXC, "                        Some((l, \"test\")) => (l, true),", "                        Some((l, \"test\")) => (l, false),")]),
    ("e2", "D2 counts crypto occurrences", [(EXD, "        if component.get(\"type\").and_then(|t| t.as_str()) == Some(\"cryptographic-asset\") {\n            continue;\n        }\n", "")]),
]

# Where a wrong answer would silently ship a wrong document and no golden
# would catch it; and run 1's survivors, to confirm their new tests.
DECISION_POINTS = [
    "i4", "i5", "p3", "p8",
    "s1", "g1", "r1", "r2", "r3", "r5", "r6", "x1", "x2", "x3",
    "v1", "v3", "sp2", "a2", "k3", "k4", "k5", "o1",
]

SUBSET_ARGS = ['--lib', '--bins', '--test', 'cbom_go', '--test', 'imported_documents', '--test', 'cataloger_documents', '--test', 'cataloger_selection', '--test', 'archives', '--test', 'cdx_regression', '--test', 'spdx_regression', '--test', 'spdx3_regression', '--test', 'mapping_doc_bidirectional', '--test', 'sbom_format_mapping_coverage', '--test', 'split_modes']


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
    args = sys.argv[1:]
    if args[:1] == ["--check"]:
        bad = 0
        for mid, what, edits in MUTATIONS:
            for f, old, _ in edits:
                n = open(f).read().count(old)
                if n != 1:
                    print(f"({mid}) {what}: {f} anchor found {n} times")
                    bad += 1
        print(f"{len(MUTATIONS)} mutations, {bad} bad anchors")
        return 1 if bad else 0
    wanted = set(args) or set(DECISION_POINTS)
    backup_dir = tempfile.mkdtemp(prefix="s1961-mutate-")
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
