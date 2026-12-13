"""Spec 1723 T027 (SC-006): each moved fact's rows removed one format at a
time, each archive rule swapped, the rebase and the keyed selection broken,
each pass write or read dropped, and the four audits' inputs broken.

Spec 1722's script, adapted: exact-string edits (each must occur once in the
file as it stands), the files restored by copy and checked byte for byte. A
mutation is killed when nextest reports a failed test or the build fails.
Run from the repository root:

    python3 -I -B specs/1723-declared-document-rows/measurements/mutate.py [ids...]

Only what this spec changes is mutated: the archive rules, the rebase, the
keyed selection, the pass writes and reads, the audits' inputs, and the rows
of the four facts no committed document pinned before this spec (C246, C119,
C112, C136; `paths.md`). The other facts' rows were pinned by the format and
corpus goldens before the move, and the full suite stayed byte-identical
after each move, so removing them would re-test those goldens.

Each mutation runs against SUBSET: the binary's and the library's unit
tests, the format goldens, and the suites that name a moved fact's row key,
fixture directory or reader. A mutation that survives the subset is run once
more against the whole workspace before it is called a survivor.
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
PKG = "crate::scan_fs::package_db::"
F = "crate::scan_fs::catalog::facts::"

# Each fact with rows, as each emitter's call names it.
ROW_FACTS = {
    "c22": "crate::scan_fs::os_release::MISSING_FIELDS_DOC",
    "c123": PKG + "helm::EXTRACTION_MODE_DOC",
    "c110": PKG + "golang::graph_resolver::TRANSITIVE_COVERAGE_DOC",
    "c117": PKG + "golang::legacy::FALLBACK_COUNT_DOC",
    "c112": PKG + "golang::gowork::WORKSPACE_MODE_DOC",
    "c136": PKG + "golang::legacy::TOOLCHAINS_DOC",
    "c195": PKG + "GO_MOD_WHY_DOC",
    "c231": PKG + "cmake::fetches::FETCH_COVERAGE_DOC",
    "c246": PKG + "cmake::build_tree::BUILD_TREE_COVERAGE_DOC",
    "c237": PKG + "cmake::searches::FIND_COVERAGE_DOC",
}
WARMING = PKG + "golang::warm_cache::CACHE_WARMING_DOC"
WARMING_KEYS = {"c119": PKG + "golang::warm_cache::ANN_GO_CACHE_WARMING_FAILED",
                "c118": PKG + "golang::warm_cache::ANN_GO_CACHE_WARMING_MODE"}
EMPTY = "Vec::<crate::scan_fs::catalog::facts::Row>::new()"
# Rows no committed document pinned at the base: only this spec's suite does.
PINNED_ONLY_HERE = {"c246", "c119", "c112", "c136"}


def rows_mutations():
    out = []
    for fact, decl in ROW_FACTS.items():
        if fact not in PINNED_ONLY_HERE:
            continue
        out.append((f"r-{fact}-cdx", f"{fact}'s rows not written in CycloneDX",
                    [(S + "generate/cyclonedx/metadata.rs", f"document_facts.rows(&{decl})", EMPTY)]))
        out.append((f"r-{fact}-spdx23", f"{fact}'s rows not written in SPDX 2.3",
                    [(S + "generate/spdx/annotations.rs", f"artifacts.document_facts.rows(&{decl})", EMPTY)]))
        out.append((f"r-{fact}-spdx3", f"{fact}'s rows not written in SPDX 3",
                    [(S + "generate/spdx/v3_annotations.rs", f"scan.document_facts.rows(&{decl})", EMPTY)]))
    for fact, key in WARMING_KEYS.items():
        if fact not in PINNED_ONLY_HERE:
            continue
        call = f"rows_keyed(&{WARMING}, {key})"
        for fmt, path, var in [("cdx", "generate/cyclonedx/metadata.rs", "document_facts"),
                               ("spdx23", "generate/spdx/annotations.rs", "artifacts.document_facts"),
                               ("spdx3", "generate/spdx/v3_annotations.rs", "scan.document_facts")]:
            out.append((f"r-{fact}-{fmt}", f"{fact}'s row not written in {fmt}",
                        [(S + path, f"{var}.{call}", EMPTY)]))
    return out


def across(path, decl_line, new):
    return (S + path, decl_line, new)


def parent_only_union(fact, path, fid):
    """A DocumentFact's ParentOnly made a union that keeps the parent's, so
    a member's value is taken when the parent has none, and never counted.
    The anchor is the declaration's own block, from its id to its rule (a
    channel FactDecl with the same id has no `across`)."""
    text = open(S + path).read()
    head = f'        id: "{fid}",'
    starts = [i for i in range(len(text)) if text.startswith(head, i)]
    for i in starts:
        end = text.index("};", i)
        block = text[i:end]
        if "Across::ParentOnly," in block:
            stop = block.index("Across::ParentOnly,") + len("Across::ParentOnly,")
            old = block[:stop]
            return (f"a-{fact}", f"{fact}'s parent-only rule made a union",
                    [(S + path, old, old.replace("Across::ParentOnly,", "Across::Union(|a, _| a.clone()),"))])
    raise SystemExit(f"no ParentOnly DocumentFact {fid} in {path}")


MUTATIONS = [
    # Archive rules.
    ("a-c22", "the os-release fields' Drop made ParentOnly (counted)", [
        across("scan_fs/os_release.rs", "        across: crate::scan_fs::catalog::facts::Across::Drop,",
               "        across: crate::scan_fs::catalog::facts::Across::ParentOnly,")]),
    ("a-c136", "the toolchains' union made ParentOnly", [
        across("scan_fs/package_db/golang/legacy.rs", "        across: crate::scan_fs::catalog::facts::Across::Union(union_toolchains),",
               "        across: crate::scan_fs::catalog::facts::Across::ParentOnly,")]),
    ("a-c231", "the fetch coverage's sum keeps the parent's value", [
        across("scan_fs/package_db/cmake/fetches.rs", "        across: crate::scan_fs::catalog::facts::Across::Sum(sum_wire_counts),",
               "        across: crate::scan_fs::catalog::facts::Across::Sum(|a, _| Some(a.clone())),")]),
    ("a-c246", "the build-tree coverage's sum made ParentOnly", [
        across("scan_fs/package_db/cmake/build_tree/mod.rs", "        across: crate::scan_fs::catalog::facts::Across::Sum(super::fetches::sum_wire_counts),",
               "        across: crate::scan_fs::catalog::facts::Across::ParentOnly,")]),
    ("a-c237", "the find coverage's sum made Drop (not counted)", [
        across("scan_fs/package_db/cmake/searches.rs", "        across: crate::scan_fs::catalog::facts::Across::Sum(sum_find_coverage),",
               "        across: crate::scan_fs::catalog::facts::Across::Drop,")]),
] + [
    parent_only_union(fact, path, fid)
    for fact, path, fid in [
        ("c123", "scan_fs/package_db/helm.rs", "helm-extraction-mode"),
        ("c110", "scan_fs/package_db/golang/graph_resolver.rs", "go-transitive-coverage"),
        ("c117", "scan_fs/package_db/golang/legacy.rs", "go-transitive-fallback-count"),
        ("c118", "scan_fs/package_db/golang/warm_cache.rs", "go-cache-warming"),
        ("c112", "scan_fs/package_db/golang/gowork.rs", "go-workspace-mode"),
        ("c195", "scan_fs/package_db/mod.rs", "go-mod-why"),
        ("coord", "scan_fs/package_db/maven.rs", "maven-scan-target-coord"),
    ]
] + [
    ("rb", "the toolchains' rebase dropped", [
        (S + "scan_fs/package_db/golang/legacy.rs", "        rebase: Some(rebase_toolchains),", "        rebase: None,")]),
    ("rk", "C119's keyed call given C118's key (CycloneDX)", [
        (S + "generate/cyclonedx/metadata.rs",
         f"document_facts.rows_keyed(&{WARMING}, {WARMING_KEYS['c119']}));",
         f"document_facts.rows_keyed(&{WARMING}, {WARMING_KEYS['c118']}));")]),
    # Pass writes, edits, removals and reads.
    ("w-gomodwhy", "pass:go-mod-why's insert dropped", [
        (S + "scan_fs/package_db/entry_passes.rs", "            s.document_facts.insert(&super::GO_MOD_WHY_DOC, status);", "            let _ = status;")]),
    ("w-c246", "the owner-edge pass's C246 edit dropped", [
        (S + "scan_fs/component_passes.rs", "    if let Some(cov) = s.document_facts.get_mut(&package_db::cmake::build_tree::BUILD_TREE_COVERAGE_DOC) {",
         "    if let Some(cov) = s.document_facts.get_mut(&package_db::cmake::build_tree::BUILD_TREE_COVERAGE_DOC).filter(|_| false) {")]),
    ("w-c237", "the pairing pass's find-coverage edit dropped", [
        (S + "scan_fs/component_passes.rs", "                s.document_facts.get_mut(&package_db::cmake::searches::FIND_COVERAGE_DOC),",
         "                None,")]),
    ("w-coord", "the coordinate's suppression never removes it", [
        (S + "scan_fs/component_passes.rs", "        if let Some(kept) = super::maybe_suppress_scan_target_coord(&s.components, coord) {",
         "        if let Some(kept) = coord {")]),
    ("w-coord-lost", "the coordinate removed and never put back", [
        (S + "scan_fs/component_passes.rs", "            s.document_facts.insert(&package_db::maven::SCAN_TARGET_COORD_DOC, kept);",
         "            let _ = kept;")]),
    ("w-advisory", "the advisory log's read of the fallback count dropped", [
        (S + "cli/scan_cmd.rs", "        fallback_count: document_facts.get(&crate::scan_fs::package_db::golang::legacy::FALLBACK_COUNT_DOC).copied(),",
         "        fallback_count: None,")]),
    ("w-rootsel", "CycloneDX's root selection does not read the coordinate", [
        (S + "generate/cyclonedx/mod.rs", f"scan.document_facts.get(&{PKG}maven::SCAN_TARGET_COORD_DOC),", "None,")]),
    # The audits' inputs.
    ("k1", "a declared key renamed (C22)", [
        (S + "scan_fs/os_release.rs", "        keys: &[ANN_OS_RELEASE_MISSING_FIELDS],", '        keys: &[ANN_OS_RELEASE_MISSING_FIELDS, "waybill:os-release-missing-field"],')]),
    ("k2", "a fact left off the declared list", [
        (S + "scan_fs/catalog/facts.rs", "    &crate::scan_fs::package_db::helm::EXTRACTION_MODE_DOC,\n", "")]),
    ("s1", "one catalog row's scope changed (C22 to component)", [
        ("docs/reference/sbom-format-mapping.md", "SymmetricEqual`. | document |", "SymmetricEqual`. | component |")]),
    ("s2", "one registry scope changed (C110 to component)", [
        (S + "parity/extractors/mod.rs",
         'row_id: "C110", label: "waybill:go-transitive-coverage",',
         'row_id: "C110", label: "waybill:go-transitive-coverage", /* mutated */'),
        (S + "parity/extractors/mod.rs",
         "c110_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Document },",
         "c110_spdx3, directional: Directionality::SymmetricEqual, order_sensitive: false, scope: Scope::Component },")]),
]


def subset():
    keys = ["os-release-missing-fields", "image-extraction-completeness", "go-transitive-coverage", "go-transitive-fallback-count",
            "go-cache-warming", "go-workspace-mode", "go-toolchain-detected", "go-mod-why", "cmake-fetch-coverage",
            "cmake-build-tree-coverage", "cmake-find-coverage", "scan_target", "maven-scan-target", "warm-go-cache",
            "declared_document_rows", "document_facts", "helm"]
    stems = set()
    for f in glob.glob("waybill-cli/tests/*.rs"):
        text = open(f).read()
        if any(k in text for k in keys):
            stems.add(os.path.basename(f)[:-3])
    stems |= {"archives", "cdx_regression", "spdx_regression", "spdx3_regression", "mapping_doc_bidirectional",
              "root_selection_integration", "scan_maven", "goroot_skip", "go_workspace_edges", "cmake_build_tree"}
    stems = {s for s in stems if os.path.exists(f"waybill-cli/tests/{s}.rs")}
    return "kind(bin) | kind(lib) | binary(/^(" + "|".join(sorted(stems)) + ")$/)"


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
    backup_dir = tempfile.mkdtemp(prefix="s1723-mutate-")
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
