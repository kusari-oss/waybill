"""Spec 1722 T019 (SC-006): each document fact's rows call removed one
format at a time, each archive rule swapped, the presence rule broken, each
read of a fact outside its rows dropped, the anchors dropped at a reader, and
the merge's count not added.

Spec 1721's script, adapted: exact-string edits (each must occur once in the
file as it stands), the files restored by copy and checked byte for byte. A
mutation is killed when nextest reports a failed test or the build fails.
Run from the repository root:

    python3 -I -B specs/1722-document-facts-to-emitters/measurements/mutate.py [ids...]

Each mutation runs against SUBSET: the binary's unit tests, the format
goldens, and the suites that pin a moved fact's row (by their row keys,
fixture directories or names). A mutation that survives the subset is run
once more against the whole workspace before it is called a survivor.
"""
import filecmp
import glob
import os
import re
import shutil
import subprocess
import sys
import tempfile

S = "waybill-cli/src/"
FACTS = S + "scan_fs/catalog/facts.rs"

# Each row fact: its declaration, as each emitter's call names it.
ROW_FACTS = {
    "c229": "crate::scan_fs::package_db::cmake_download::DECLARED_DOWNLOADS_DOC",
    "c222": "crate::scan_fs::package_db::git_submodule::COVERAGE_DOC",
    "gradle": "crate::scan_fs::package_db::gradle::SCAN_SUMMARY_DOC",
    "pants": "crate::scan_fs::package_db::pants::RESOLVE_SUMMARY_DOC",
    "haskell": "crate::scan_fs::package_db::haskell::PARSE_SUMMARY_DOC",
}


def rows_mutations():
    out = []
    for fact, decl in ROW_FACTS.items():
        cdx = f"document_facts.rows(&{decl})"
        out.append((f"r-{fact}-cdx", f"{fact}'s rows not written in CycloneDX",
                    [(S + "generate/cyclonedx/metadata.rs", cdx, "Vec::new()")]))
        out.append((f"r-{fact}-spdx23", f"{fact}'s rows not written in SPDX 2.3",
                    [(S + "generate/spdx/annotations.rs", f"artifacts.document_facts.rows(&{decl})", "Vec::<crate::scan_fs::catalog::facts::Row>::new()")]))
        out.append((f"r-{fact}-spdx3", f"{fact}'s rows not written in SPDX 3",
                    [(S + "generate/spdx/v3_annotations.rs", f"scan.document_facts.rows(&{decl})", "Vec::<crate::scan_fs::catalog::facts::Row>::new()")]))
    return out


MUTATIONS = [
    # Archive rules.
    ("a-c222", "C222's sum keeps the parent's value", [
        (S + "scan_fs/package_db/git_submodule/mod.rs", "        across: crate::scan_fs::catalog::facts::Across::Sum(sum_coverage),",
         "        across: crate::scan_fs::catalog::facts::Across::Sum(|a, _| Some(a.clone())),"),
    ]),
    ("a-c229", "C229's sum keeps the parent's value", [
        (S + "scan_fs/package_db/cmake_download.rs", "    crate::scan_fs::archive::merge::sum_counts(a, b)\n",
         "    let _ = b;\n    Some(a.clone())\n"),
    ]),
] + [
    (f"a-{fact}", f"{fact}'s parent-only rule made a union", [
        (S + path, decl + "\n        across: crate::scan_fs::catalog::facts::Across::ParentOnly,",
         decl + "\n        across: crate::scan_fs::catalog::facts::Across::Union(|a, _| a.clone()),"),
    ])
    for fact, path, decl in [
        ("gradle", "scan_fs/package_db/gradle/mod.rs", "        rows: scan_summary_rows,"),
        ("haskell", "scan_fs/package_db/haskell.rs", "        rows: parse_summary_rows,"),
        ("pants", "scan_fs/package_db/pants/mod.rs", "        rows: resolve_summary_rows,"),
        ("divergences", "scan_fs/package_db/cargo.rs", "        rows: |_| Vec::new(),"),
    ]
] + [
    ("m1", "the merge's count not added", [
        (S + "scan_fs/archive/merge.rs", "    not_merged += parent.document_facts.merge_member(document_facts);",
         "    let _ = parent.document_facts.merge_member(document_facts);"),
    ]),
    # Presence.
    ("p1", "an empty divergence list inserted when cargo returned none", [
        (S + "scan_fs/package_db/mod.rs", "    if let Some(v) = shared_pilot.catalog.resolve(&cargo::DIVERGENCES).filter(|v| !v.is_empty()) {\n        document_facts.insert(&cargo::DIVERGENCES_DOC, v);\n    }",
         "    document_facts.insert(&cargo::DIVERGENCES_DOC, shared_pilot.catalog.resolve(&cargo::DIVERGENCES).unwrap_or_default());"),
    ]),
    # Reads and edits outside the rows.
    ("e1", "project-discovery's C200 edit dropped", [
        (S + "cli/pre_join_passes.rs", "            summary.amend_scope_dropped(&dropped_manifest_candidates);",
         "            let _ = (summary, &dropped_manifest_candidates);"),
    ]),
    ("e2", "CycloneDX's hpack_unread read dropped", [
        (S + "generate/cyclonedx/builder.rs", "            .get(&crate::scan_fs::package_db::haskell::PARSE_SUMMARY_DOC)",
         "            .get(&crate::scan_fs::package_db::haskell::PARSE_SUMMARY_DOC)\n            .filter(|_| false)"),
    ]),
    ("e3", "the collision check's read dropped", [
        (S + "cli/scan_cmd.rs", "        .get(&scan_fs::package_db::cargo::DIVERGENCES_DOC)",
         "        .get(&scan_fs::package_db::cargo::DIVERGENCES_DOC)\n        .filter(|_| false)"),
    ]),
    # The anchors.
    ("n1", "the anchors dropped in CycloneDX", [
        (S + "generate/cyclonedx/builder.rs", "        let root_anchors = crate::supplement::root_anchors(&self.document_facts);",
         "        let root_anchors: Vec<String> = Vec::new();"),
    ]),
    ("n2", "the anchors dropped for the orphan classifier", [
        (S + "cli/command_passes.rs", "            &crate::supplement::root_anchors(&s.document_facts),", "            &[],"),
    ]),
    ("n3", "the reader's anchors not written into the set", [
        (S + "cli/pre_join_passes.rs", "            s.document_facts.insert(&crate::supplement::READER_ROOT_ANCHORS_DOC, anchors);",
         "            let _ = anchors;"),
    ]),
]


def subset():
    keys = ["cabal-entries-skipped", "hpack-read-outcome", "gradle-resolution-tier", "resolve-ownership",
            "git-submodule-coverage", "declared-downloads", "purl-collisions-detected", "catalog_facts",
            "document_facts", "last_four_readers", "cataloger_errors", "git_submodule", "cmake_declared", "divergent"]
    stems = set()
    for f in glob.glob("waybill-cli/tests/*.rs"):
        text = open(f).read()
        if any(k in text for k in keys):
            stems.add(os.path.basename(f)[:-3])
    stems |= {"archives", "cdx_regression", "spdx_regression", "spdx3_regression", "supplement_cdx_integration"}
    return "kind(bin) | binary(/^(" + "|".join(sorted(stems)) + ")$/)"


SUBSET = subset()


def run_suite(full=False):
    cmd = ["cargo", "nextest", "run", "--workspace", "--no-fail-fast", "--color", "never"]
    if not full:
        cmd += ["-E", SUBSET]
    p = subprocess.run(cmd, capture_output=True, text=True)
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^\s+(?:FAIL|SIGABRT|SIGSEGV) \[[^\]]+\] \([^)]*\) (\S+ \S+)\s*$", out, re.M)))
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    counts = re.findall(r"tests? run: (\d+) passed(?: \(\d+ slow\))?, (\d+) failed", out)
    compiled = "error[" not in out and "could not compile" not in out
    return compiled, failed, (summary[-1] if summary else ""), (int(counts[-1][1]) if counts else 0)


def main():
    wanted = set(sys.argv[1:])
    all_mutations = MUTATIONS + rows_mutations()
    backup_dir = tempfile.mkdtemp(prefix="s1722-mutate-")
    print("subset:", SUBSET, flush=True)
    rows = []
    for mid, what, edits in all_mutations:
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
