"""Spec 1958 T023 (SC-006): mutations of the new logic only.

Reading (size, version, status, every check in research R4), the
conversion (path join, role, key prefix, C325), joining (the imported
catalogers, the de-duplication union, archive members, --no-package-db,
C256, C326), the v1 format (the dump's role move, unknown fields), and the
WARN line. Spec 1957's runner, subset selected at build time.

    python3 -I -B specs/1958-import-cataloger-document/measurements/mutate.py [ids...]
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
SEL = "waybill-cli/src/scan_fs/catalog/selection.rs"
SFM = "waybill-cli/src/scan_fs/mod.rs"
CMD = "waybill-cli/src/cli/scan_cmd.rs"
DED = "waybill-cli/src/resolve/deduplicator.rs"

MUTATIONS = [
    ("r1", "no size limit", [(IMP, "    if len > SIZE_LIMIT {", "    if false {")]),
    ("r2", "any schema version is read", [(IMP, "        Some(SCHEMA) => {}", "        Some(_) => {}")]),
    ("r3", "any status is accepted", [(IMP, "    if doc.status != Status::Ran {", "    if false {")]),
    ("r4", "other sections are accepted", [(IMP, "    if let Some((name, _)) = sections.iter().find(|(_, empty)| !empty) {", "    if let Some((name, _)) = sections.iter().find(|_| false) {")]),
    ("r5", "any id pattern", [(IMP, "    if id.is_empty() || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {", "    if false {")]),
    ("r6", "reserved ids accepted", [(IMP, "    if RESERVED_IDS.contains(&id) {", "    if false {")]),
    ("r7", "built-in ids accepted", [(IMP, "    if super::builtin::ALL_CATALOGERS.iter().any(|c| c.id().as_str() == id) {", "    if false {")]),
    ("r8", "a repeated id accepted", [(IMP, "        if let Some(first) = docs.iter().find(|d| d.id == doc.id) {", "        if let Some(first) = docs.iter().find(|_| false) {")]),
    ("r9", "process_state accepted", [(IMP, "        if !e.process_state.is_empty() {", "        if false {")]),
    ("r10", "waybill: keys accepted", [(IMP, "                if prefix == \"waybill\" {", "                if false {")]),
    ("r11", "other prefixes accepted", [(IMP, "                if prefix != id {", "                if false {")]),
    ("r12", "paths not checked", [(IMP, "            if let Some(problem) = path_problem(path) {", "            if let Some(problem) = None::<&str> {")]),
    ("r13", "`..` accepted", [(IMP, "    if inner.split(['/', '\\\\']).any(|segment| segment == \"..\") {", "    if false {")]),
    ("r14", "absolute paths accepted", [(IMP, "    if inner.starts_with('/') || inner.starts_with('\\\\') || drive {", "    if false {")]),
    ("r15", "outside-scan-root: accepted", [(IMP, "    if inner.starts_with(super::document::OUTSIDE_ROOT) {", "    if false {")]),
    ("r16", "parent_purl not checked", [(IMP, "            if let Err(err) = waybill_common::types::purl::Purl::new(parent) {", "            if let Err(err) = Ok::<(), String>(()) {")]),
    ("t1", "paths not joined onto the root", [(IMP, "    let join = |rel: &str| if rel == \".\" { root.to_path_buf() } else { root.join(rel) };", "    let join = |rel: &str| PathBuf::from(rel);")]),
    ("t2", "the role is dropped", [(IMP, "    if e.role == Some(Role::MainModule) {", "    if false {")]),
    ("t3", "bare keys not prefixed", [(IMP, "        format!(\"{}:{key}\", id.as_str())", "        key.to_string()")]),
    ("t4", "no C325", [(IMP, "    extra_annotations.insert(IMPORTED_BY_KEY.to_string(), serde_json::Value::Array(vec![doc.reference()]));\n", "")]),
    ("j1", "C325 not unioned", [(DED, "                        Some(existing) => crate::scan_fs::catalog::import::union_imported_by(existing, &value),", "                        Some(existing) => existing.clone(),")]),
    ("j2", "archive members import", [(SFM, "            imports: &[],\n            ..*self", "            ..*self")]),
    ("j3", "no refusal with --no-package-db", [(CMD, "    if !args.import_catalogers.is_empty() && args.no_package_db {", "    if false {")]),
    ("j4", "imports not in C256", [(SEL, "        self.selected.extend(ids);", "        let _ = ids;")]),
    ("j5", "no C326", [(SFM, "        if !imports.is_empty() {\n            scan_result.document_facts.insert(", "        if false {\n            scan_result.document_facts.insert(")]),
    ("j6", "imported catalogers not run", [(SFM, "imports.iter().map(|doc| catalog::import::ImportedCataloger { doc }).collect();", "imports.iter().filter(|_| false).map(|doc| catalog::import::ImportedCataloger { doc }).collect();")]),
    ("f1", "the dump keeps the role annotation", [(DOC, "            Some(Value::String(v)) if v == MAIN_MODULE_ROLE => {", "            Some(Value::String(v)) if v == \"waybill-fixture-never\" => {")]),
    ("f2", "an entry accepts unknown fields", [(DOC, "#[serde(deny_unknown_fields)]\npub(crate) struct Entry {", "pub(crate) struct Entry {")]),
    ("o1", "no WARN line", [(CMD, "    for doc in &imports {\n        tracing::warn!(", "    for doc in imports.iter().filter(|_| false) {\n        tracing::warn!(")]),
]

SUBSET_ARGS = ['--lib', '--bins', '--test', 'imported_documents', '--test', 'example_plugin', '--test', 'cataloger_documents', '--test', 'plugin_docs_warning', '--test', 'cataloger_selection', '--test', 'cdx_regression', '--test', 'spdx_regression', '--test', 'spdx3_regression']


def run_suite(full=False):
    cmd = ["cargo", "nextest", "run", "--workspace", "--no-fail-fast", "--color", "never"]
    if not full:
        cmd += SUBSET_ARGS
    p = subprocess.run(cmd, capture_output=True, text=True)
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^\s+(?:FAIL|SIGABRT|SIGSEGV) \[[^\]]+\] \([^)]*\) (\S+ \S+)\s*$", out, re.M)))
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    counts = re.findall(r"tests? run: (\d+) passed(?: \(\d+ slow\))?, (\d+) failed", out)
    compiled = "error[" not in out and "could not compile" not in out
    return compiled, failed, (summary[-1] if summary else ""), (int(counts[-1][1]) if counts else 0)


def main():
    wanted = set(sys.argv[1:])
    backup_dir = tempfile.mkdtemp(prefix="s1958-mutate-")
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
