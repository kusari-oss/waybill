"""Spec 1718 T016 and T017: the two entry-order dependencies (ids `o*`) and
each guard mutated (the rest), each with one full workspace suite.

As spec 1717's script: exact-string edits (each anchor must occur once in
the file as it stands), the whole suite runs, the files are restored by copy
and checked byte for byte. A mutation is killed when nextest reports a
failed test or the build fails. The `n-*` mutations make one pass a no-op
(its body returns at once, its declarations unchanged), which shows whether
any committed tree exercises it. Run from the repository root:

    python3 -I -B specs/1718-entries-pass-hooks/measurements/mutate.py [ids...]

Each mutation runs against SUBSET: the unit tests and the integration suites
that exercise this stage (including every suite a swap failed), about 30 s
against about 190 s for the whole workspace (measured 2026-12-11). A mutation
that survives the subset is run once more against the whole workspace before
it is called a survivor.
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import tempfile

JEP = "waybill-cli/src/scan_fs/joined_entry_passes.rs"
MOD = "waybill-cli/src/scan_fs/mod.rs"
INPUTS = "waybill-cli/src/scan_fs/catalog/inputs.rs"
DISPATCH = "waybill-cli/src/scan_fs/catalog/dispatch.rs"
PKGDB = "waybill-cli/src/scan_fs/package_db/mod.rs"

PASSES = [
    "binary-join", "installed-lib-resolve", "library-identity", "library-fingerprints",
    "file-package-owners", "therock-join", "join-bundled", "owned-binaries", "vendored-owners",
    "therock-sysdeps-owners", "contain-listed", "licence-attach", "archive-entries",
]

MUTATIONS = [
    # T016 (FR-008): the two entry-order dependencies.
    ("o1", "the records appended after the binary entries, not spliced ahead", [
        (JEP, "        s.entries.splice(s.binary_start..s.binary_start, resolved.entries);",
         "        s.entries.extend(resolved.entries);"),
    ]),
    ("o2a", "the archives' entries joined right after binary-join", [
        (JEP, "    Step::Pass(&BINARY_JOIN),\n    Step::Pass(&INSTALLED_LIB_RESOLVE),",
         "    Step::Pass(&BINARY_JOIN),\n    Step::Pass(&ARCHIVE_ENTRIES),\n    Step::Pass(&INSTALLED_LIB_RESOLVE),"),
        (JEP, "    Step::Pass(&LICENCE_ATTACH),\n    Step::Pass(&ARCHIVE_ENTRIES),\n];",
         "    Step::Pass(&LICENCE_ATTACH),\n];"),
    ]),
    ("o2b", "the archives' entries joined just before contain-listed", [
        (JEP, "    Step::Pass(&THEROCK_SYSDEPS_OWNERS),\n    Step::Pass(&CONTAIN_LISTED),",
         "    Step::Pass(&THEROCK_SYSDEPS_OWNERS),\n    Step::Pass(&ARCHIVE_ENTRIES),\n    Step::Pass(&CONTAIN_LISTED),"),
        (JEP, "    Step::Pass(&LICENCE_ATTACH),\n    Step::Pass(&ARCHIVE_ENTRIES),\n];",
         "    Step::Pass(&LICENCE_ATTACH),\n];"),
    ]),
    # T017 (SC-005): the kept-out rule.
    ("k1", "KeptOut reads as Lost", [
        (INPUTS, "        Some(CatalogerStatus::KeptOut) => (Availability::Readable, InputRecord::Nothing),",
         "        Some(CatalogerStatus::KeptOut) => (Availability::Unavailable, InputRecord::Unavailable),"),
    ]),
    ("k2", "finalize_all never gives KeptOut", [
        (DISPATCH, "            } else if ctx.flags.kept_out_by(*cataloger).is_some() {",
         "            } else if false && ctx.flags.kept_out_by(*cataloger).is_some() {"),
    ]),
    ("k3", "the registry gate removed for unpinned catalogers (the binary tier)", [
        (PKGDB, "        if ctx.flags.kept_out_by(*cataloger).is_some() {\n            continue;\n        }",
         "        if false && ctx.flags.kept_out_by(*cataloger).is_some() {\n            continue;\n        }"),
    ]),
    ("k4", "the registry gate removed for go_binary", [
        (PKGDB, "    if ctx.flags.keeps_out(ReaderId::GO_BINARY).is_none() {",
         "    if ctx.flags.keeps_out(ReaderId::GO_BINARY).is_none() || true {"),
    ]),
    # The declarations.
    ("d1", "binary-join declares nothing", [
        (JEP, "    inputs: &[ReaderId::BINARY_TIER],\n    after: &[Anchor::Point(FixedPoint::BinaryJoin)],",
         "    inputs: &[],\n    after: &[Anchor::Point(FixedPoint::BinaryJoin)],"),
    ]),
    ("d2", "installed-lib-resolve declares nothing", [
        (JEP, "    inputs: &[ReaderId::INSTALLED_LIB],\n    after: &[],", "    inputs: &[],\n    after: &[],"),
    ]),
    ("d3", "licence-attach declares nothing", [
        (JEP, "    inputs: &[ReaderId::LICENCE_FILES],\n    after: &[],", "    inputs: &[],\n    after: &[],"),
    ]),
    ("d4", "owned-binaries also declares the binary tier", [
        (JEP, '    id: "pass:owned-binaries",\n    reads: &[Entries, OwnedBinaries],\n    writes: &[Entries, PythonOwnedCoverage],\n    inputs: &[],',
         '    id: "pass:owned-binaries",\n    reads: &[Entries, OwnedBinaries],\n    writes: &[Entries, PythonOwnedCoverage],\n    inputs: &[ReaderId::BINARY_TIER],'),
    ]),
    ("p1", "binary-join's anchor to the point removed", [
        (JEP, "    after: &[Anchor::Point(FixedPoint::BinaryJoin)],", "    after: &[],"),
    ]),
    # The summaries.
    ("s1", "C228 computed before binary-join (from no findings)", [
        (MOD, "            let findings = &stage.embedded_findings;",
         "            let findings = &std::collections::BTreeMap::<String, binary::embedded_paths::EmbeddedPathFinding>::new();"),
    ]),
    ("s2", "the test-scope inputs with the default installed tree", [
        (MOD, "            installed_tree: stage.installed_tree,",
         "            installed_tree: test_scope::InstalledTree::NotRecognised,"),
    ]),
]


def noop_mutation(src, name):
    """One pass's body returns at once; its declarations are unchanged."""
    at = src.index(f'    id: "pass:{name}",')
    run = src.index("    run: |s| {", at)
    old = src[at:run + len("    run: |s| {")]
    return (JEP, old, old + "\n        let _ = &s;\n        return;")


SUBSET = (
    "kind(bin) | binary(/^(joined_entry_passes|binary_tier_cataloger|listed_binary_ownership|rocm_versions_graph"
    "|installed_tree_licences|library_identity|merged_binary_evidence|bundled_fingerprints|os_readers_on_trait"
    "|cataloger_pass_hooks|cataloger_selection|cataloger_reachability|file_tier_archive_catalogers"
    "|shipped_binaries_complete|llvm_runtime_ownership|cdx_regression|spdx_regression|spdx3_regression)$/)"
)


def run_suite(full=False):
    cmd = ["cargo", "nextest", "run", "--workspace", "--no-fail-fast", "--color", "never"]
    if not full:
        cmd += ["-E", SUBSET]
    p = subprocess.run(cmd, capture_output=True, text=True)
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^\s+FAIL \[[^\]]+\] \([^)]*\) (\S+ \S+)\s*$", out, re.M)))
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    counts = re.findall(r"tests? run: (\d+) passed(?: \(\d+ slow\))?, (\d+) failed", out)
    compiled = "error[" not in out and "could not compile" not in out
    return compiled, failed, (summary[-1] if summary else ""), (int(counts[-1][1]) if counts else 0)


def main():
    wanted = set(sys.argv[1:])
    jep = open(JEP).read()
    all_mutations = MUTATIONS + [(f"n-{n}", f"{n} made a no-op", [noop_mutation(jep, n)]) for n in PASSES]
    backup_dir = tempfile.mkdtemp(prefix="s1718-mutate-")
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
            assert mutated[f].count(old) == 1, (mid, old)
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
