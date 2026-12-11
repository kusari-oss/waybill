"""Spec 1717 T019: each guard, mutated, must be killed by a named test.

As spec 1716's script: exact-string edits (each anchor must occur once), the
whole workspace suite runs, the files are restored by copy and checked byte
for byte. A mutation is killed when nextest reports a failed test or the
build fails. Run from the repository root:

    python3 -I -B specs/1717-outer-pass-hooks/measurements/mutate.py [ids...]
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import tempfile

CP = "waybill-cli/src/scan_fs/component_passes.rs"
PASSES = "waybill-cli/src/scan_fs/catalog/passes.rs"
INPUTS = "waybill-cli/src/scan_fs/catalog/inputs.rs"
PANTS_GO = "waybill-cli/src/scan_fs/package_db/pants_go/mod.rs"

MUTATIONS = [
    ("a", "swap the dependent pair 7-8 (deduplicate / design-source-reconcile)", [
        (CP, '''    Step::Pass(&DEDUPLICATE),
    Step::Pass(&DESIGN_SOURCE_RECONCILE),''', '''    Step::Pass(&DESIGN_SOURCE_RECONCILE),
    Step::Pass(&DEDUPLICATE),'''),
    ]),
    ("b", "run_passes does not record input entries", [
        (PASSES, '''            if let Some(reason) = record.reason() {
                failures.push(CatalogFailure {''', '''            if let Some(reason) = record.reason().filter(|_| false) {
                failures.push(CatalogFailure {'''),
    ]),
    ("c", "input_state gives Readable for Deselected", [
        (INPUTS, '''        Some(CatalogerStatus::Deselected) => (Availability::Unavailable, InputRecord::Deselected),''',
         '''        Some(CatalogerStatus::Deselected) => (Availability::Readable, InputRecord::Deselected),'''),
    ]),
    ("d", "input-deselected recorded as input-unavailable", [
        (INPUTS, '''            InputRecord::Deselected => Some(Reason::InputDeselected),''',
         '''            InputRecord::Deselected => Some(Reason::InputUnavailable),'''),
    ]),
    ("e", "an entry recorded for an input kept out by a flag (no status)", [
        (INPUTS, '''        None | Some(CatalogerStatus::Ran) => (Availability::Readable, InputRecord::Nothing),''',
         '''        None => (Availability::Readable, InputRecord::Unavailable),
        Some(CatalogerStatus::Ran) => (Availability::Readable, InputRecord::Nothing),'''),
    ]),
    ("f", "admit accepts an input the place does not carry", [
        (PASSES, '''        if let Some(producer) = pass.inputs().iter().find(|p| !S::INPUTS.contains(p)) {''',
         '''        if let Some(producer) = pass.inputs().iter().find(|p| !S::INPUTS.contains(p)).filter(|_| false) {'''),
    ]),
    ("g", "enrich walks the tree again when its input is not present", [
        (PANTS_GO, '''        Input::NotProduced | Input::Unavailable => return,''',
         '''        Input::NotProduced | Input::Unavailable => {
            super::pants_common::discover_build_files(scan_root, &super::exclude_path::ExclusionSet::default())
        }'''),
    ]),
    ("h", "source-files-union removed from the list", [
        (CP, '''    Step::Pass(&SOURCE_FILES_UNION),
''', ''),
    ]),
    ("i", "owner-edges takes its snapshot after the first edges", [
        (CP, '''    let targeted_before = cmake_link_attach::depended_on(&s.components, &s.relationships);
    let index = declared_attach::OwnerIndex::build(&s.components, &s.submodule_dirs, root, s.scan_mode);
    let declared = declared_attach::attach(&s.components, &s.relationships, &index, root);
    s.relationships.extend(declared.edges);''', '''    let index = declared_attach::OwnerIndex::build(&s.components, &s.submodule_dirs, root, s.scan_mode);
    let declared = declared_attach::attach(&s.components, &s.relationships, &index, root);
    s.relationships.extend(declared.edges);
    let targeted_before = cmake_link_attach::depended_on(&s.components, &s.relationships);'''),
    ]),
    ("i2", "owner-edges takes its snapshot after the link edges (edges into CMake records)", [
        (CP, """    let targeted_before = cmake_link_attach::depended_on(&s.components, &s.relationships);
    let index = declared_attach::OwnerIndex::build(&s.components, &s.submodule_dirs, root, s.scan_mode);""",
         """    let index = declared_attach::OwnerIndex::build(&s.components, &s.submodule_dirs, root, s.scan_mode);"""),
        (CP, """    s.relationships.extend(links.attached.edges);
    // Spec 1614: a paired search is a dependency of its project.""",
         """    s.relationships.extend(links.attached.edges);
    let targeted_before = cmake_link_attach::depended_on(&s.components, &s.relationships);
    // Spec 1614: a paired search is a dependency of its project."""),
    ]),
]


def run_suite():
    p = subprocess.run(
        ["cargo", "nextest", "run", "--workspace", "--no-fail-fast", "--color", "never"],
        capture_output=True, text=True,
    )
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^\s+FAIL \[[^\]]+\] \([^)]*\) (\S+ \S+)\s*$", out, re.M)))
    counts = re.findall(r"tests? run: \d+ passed(?: \(\d+ slow\))?, (\d+) failed", out)
    compiled = "error[" not in out and "could not compile" not in out
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    return compiled, failed, (summary[-1] if summary else ""), (int(counts[-1]) if counts else 0)


def main():
    wanted = set(sys.argv[1:])
    backup_dir = tempfile.mkdtemp(prefix="s1717-mutate-")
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
