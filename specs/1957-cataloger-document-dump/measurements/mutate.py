"""Spec 1957 T014 (SC-004, SC-005): mutations of the new logic only.

The path rule's branches, ordering and de-duplication, the process-state
split, the narrow-field groups, the record filter, the status mapping, the
capture point, the member exclusion, the kept-out fill, the write failure,
and one reader's output changed (SC-005: only that reader's golden among the
four may fail). Spec 1956's runner, subset selected at build time.

    python3 -I -B specs/1957-cataloger-document-dump/measurements/mutate.py [ids...]
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import tempfile

DOC = "waybill-cli/src/scan_fs/catalog/document.rs"
DIS = "waybill-cli/src/scan_fs/catalog/dispatch.rs"
SFM = "waybill-cli/src/scan_fs/mod.rs"
CMD = "waybill-cli/src/cli/scan_cmd.rs"
CARGO = "waybill-cli/src/scan_fs/package_db/cargo.rs"

MUTATIONS = [
    ("p1", "a path under the root is written absolute", [
        (DOC, '            return if rel.is_empty() { ".".to_string() } else { rel };', "            return path.to_string();")]),
    ("p2", "only the given spelling of the root is tried", [
        (DOC, "            if real != root {\n                all.push(real);\n            }", "            let _ = real;")]),
    ("p3", "a path+file:// marker is not rewritten", [
        (DOC, '        return format!("path+file://{}", relative(inner, roots));', "        return path.to_string();")]),
    ("p4", "a path outside the root keeps its host path", [
        (DOC, '    format!("{OUTSIDE_ROOT}{name}")', "    path.to_string()")]),
    ("s1", "entries are not sorted", [
        (DOC, "        entries.sort_by_key(Entry::sort_key);\n", "")]),
    ("s2", "dependency names are not de-duplicated", [
        (DOC, "        depends.sort();\n        depends.dedup();\n", "")]),
    ("k1", "internal keys stay in the annotations", [
        (DOC, "        let target = if key_kind(key) == Some(KeyKind::Internal) { &mut process_state } else { &mut annotations };",
         "        let target = if false { &mut process_state } else { &mut annotations };")]),
    ("g1", "the binary group is written when empty", [
        (DOC, "            binary: (binary != BinaryFields::default()).then_some(binary),", "            binary: Some(binary),")]),
    ("r1", "a document holds every cataloger's records", [
        (DOC, "    let mut mine: Vec<&CatalogFailure> = failures.iter().filter(|f| f.cataloger == id).collect();",
         "    let mut mine: Vec<&CatalogFailure> = failures.iter().collect();")]),
    ("st", "input-deselected is written as degraded", [
        (DOC, "            CatalogerStatus::DeselectedDegraded => Status::InputDeselected,", "            CatalogerStatus::DeselectedDegraded => Status::Degraded,")]),
    ("c1", "capture after the claims are taken", [
        (DIS, """                if let Some(roots) = &roots {
                    captured.insert(id, super::document::Captured::of(&output, roots));
                }
                claims.all.extend_from(&output.os_claims);
                claims.os.extend(std::mem::take(&mut output.os_claims));
                claims.all.extend(std::mem::take(&mut output.claims));""",
         """                claims.all.extend_from(&output.os_claims);
                claims.os.extend(std::mem::take(&mut output.os_claims));
                claims.all.extend(std::mem::take(&mut output.claims));
                if let Some(roots) = &roots {
                    captured.insert(id, super::document::Captured::of(&output, roots));
                }""")]),
    ("m1", "an archive member's scan keeps the sink", [
        (SFM, "            dump: None,\n            ..*self", "            ..*self")]),
    ("f1", "no kept-out document for a cataloger no dispatcher saw", [
        (CMD, "        if !sink.has(id) && flags.kept_out_by(*cataloger).is_some() {", "        if false && !sink.has(id) {")]),
    ("w1", "a failed document write does not end the scan", [
        (CMD, "        write_cataloger_documents(dir, sink, &flags)?;", "        let _ = write_cataloger_documents(dir, sink, &flags);")]),
    ("sc5", "the cargo reader's output changes (SC-005)", [
        (CARGO, "        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),\n        shade_relocation: None,\n        extra_annotations: Default::default(),\n        binary_role: None,\n    })",
         "        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Design),\n        shade_relocation: None,\n        extra_annotations: Default::default(),\n        binary_role: None,\n    })")]),
]

SUBSET_ARGS = ['--lib', '--bins', '--test', 'cataloger_documents', '--test', 'cdx_regression', '--test', 'spdx_regression', '--test', 'spdx3_regression', '--test', 'cataloger_selection', '--test', 'file_tier_archive_catalogers']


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
    backup_dir = tempfile.mkdtemp(prefix="s1957-mutate-")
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
