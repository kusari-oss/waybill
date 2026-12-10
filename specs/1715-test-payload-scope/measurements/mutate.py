"""Spec 1715 T026: each guard of the rule, mutated, must be killed by a test.

For each mutation: back the file up, apply one exact-string edit (the anchor
must occur once), run this spec's tests, record which failed, restore the
file with a copy and check it byte for byte. Run from the repository root:

    python3 -I -B specs/1715-test-payload-scope/measurements/mutate.py
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import tempfile

NAMES = "waybill-cli/src/scan_fs/binary/file_names.rs"
NAMING = "waybill-cli/src/scan_fs/test_scope/naming.rs"
SCOPE = "waybill-cli/src/scan_fs/test_scope.rs"

STEP2 = """    let step = naming_step(components, &index, &test_namers, TestRule::NamedByTest);
    record_step(&step, &mut scoped, &mut payload_dirs, &mut kept_runtime);
"""

MUTATIONS = [
    ("a", "tokens accepted", NAMES,
     "        note(s, Strength::Whole);\n",
     "        note(s, Strength::Whole);\n        for w in s.split_whitespace() { note(w, Strength::Whole); }\n"),
    ("b", "substring match", NAMES,
     "        note(s, Strength::Whole);\n",
     "        note(s, Strength::Whole);\n        for n in tree_names.iter() { if s.contains(n.as_str()) { note(n, Strength::Whole); } }\n"),
    ("c", "same-directory layout exclusion removed", NAMING,
     "(!last.is_some_and(|s| LAYOUT.contains(&s))).then_some(Arm::SameDirectory)",
     "{ let _ = last; Some(Arm::SameDirectory) }"),
    ("d", "segment layout exclusion removed", NAMING,
     ".filter(|s| n.dirs.contains(*s) && !LAYOUT.contains(s) && !BUILD_TREE.contains(s))",
     ".filter(|s| n.dirs.contains(*s) && !BUILD_TREE.contains(s))"),
    ("e", "build-tree exclusion removed", NAMING,
     ".filter(|s| n.dirs.contains(*s) && !LAYOUT.contains(s) && !BUILD_TREE.contains(s))",
     ".filter(|s| n.dirs.contains(*s) && !LAYOUT.contains(s))"),
    ("f", "runtime-namer hold removed", NAMING,
     "                    out.entry(t).or_insert((r, Evidence::Name));",
     "                    let _ = (t, r);"),
    ("g", "runtime-dependent hold removed", NAMING,
     "                out.entry(t).or_insert((d, Evidence::Dependent));",
     "                let _ = d;"),
    ("h", "one pass instead of a fixed point", NAMING,
     "                s.extend(new.iter().copied());\n                frontier = new;",
     "                s.extend(new.iter().copied());\n                frontier = Vec::new();"),
    ("i", "any-path instead of all-paths", NAMING,
     "let full = |t: usize| hits.get(&t).is_some_and(|h| h.len() == self.nodes[t].paths.len());",
     "let full = |t: usize| hits.get(&t).is_some_and(|h| !h.is_empty());"),
    ("j", "FR-006 applied to records", SCOPE,
     "            index.is_target(i)\n                && components[i].lifecycle_scope.is_none()",
     "            !index.paths(i).is_empty()\n                && components[i].lifecycle_scope.is_none()"),
    ("k", "FR-006's installed-tree gate removed", SCOPE,
     "    let examples = if inputs.installed_tree.path_rules() {",
     "    let examples = if true {"),
    ("l", "step 3 before step 2", SCOPE,
     STEP2 + "    // Spec 1715 (#1896, FR-006)",
     "    // Spec 1715 (#1896, FR-006)"),
    ("m", "the binary's own name kept", NAMES,
     "if name.is_empty() || name == own_name || !tree_names.contains(name) {",
     "if name.is_empty() || !tree_names.contains(name) {"),
    ("n", "not-named and kept-runtime always emitted", SCOPE,
     "        if !self.not_named.is_empty() {",
     "        if true {"),
    ("o", "the same-PURL rule removed", NAMING,
     "                    .filter(|&t| self.copies(t).iter().all(|&u| u == t || full(u) || non_runtime(components, u)))\n",
     ""),
]

FILTER = "test(/test_scope::|file_names::/) | binary(test_payload_scope)"


def run_tests():
    p = subprocess.run(
        ["cargo", "nextest", "run", "-p", "waybill", "--color", "never", "--no-fail-fast", "-E", FILTER],
        capture_output=True, text=True,
    )
    out = p.stdout + p.stderr
    # The test's name is the last token of a FAIL line; unit tests print as
    # `waybill::bin/waybill <path>`, integration tests as `waybill::<file> <name>`.
    failed = sorted(set(re.findall(r"^\s+FAIL \[[^\]]+\] \([^)]*\) \S+ (\S+)\s*$", out, re.M)))
    counts = re.findall(r"tests run: \d+ passed, (\d+) failed", out)
    n_failed = int(counts[-1]) if counts else 0
    compiled = "error[" not in out
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    return compiled, failed, summary, n_failed


def main():
    rows = []
    backup_dir = tempfile.mkdtemp(prefix="s1715-mutate-")
    for mid, what, path, old, new in MUTATIONS:
        src = open(path).read()
        if src.count(old) != 1:
            rows.append((mid, what, "ANCHOR NOT UNIQUE", []))
            continue
        backup = os.path.join(backup_dir, os.path.basename(path))
        shutil.copyfile(path, backup)
        if mid == "l":
            mutated = src.replace(old, new)
            anchor = "    let step = naming_step(components, &index, &examples, TestRule::NamedByExample);\n"
            assert mutated.count(anchor) == 1
            mutated = mutated.replace(anchor, STEP2 + anchor)
        else:
            mutated = src.replace(old, new)
        open(path, "w").write(mutated)
        try:
            compiled, failed, summary, n_failed = run_tests()
        finally:
            shutil.copyfile(backup, path)
            assert filecmp.cmp(backup, path, shallow=False), f"{path} not restored"
        verdict = "killed" if (n_failed > 0 or not compiled) else "SURVIVED"
        if not compiled:
            verdict = "killed (did not compile)"
        rows.append((mid, what, verdict, failed))
        print(f"({mid}) {what}: {verdict}; {', '.join(failed) or '-'}; {summary[-1] if summary else ''}", flush=True)
    # The restored tree passes.
    compiled, failed, summary, n_failed = run_tests()
    print(f"restored tree: compiled={compiled} failed={failed} {summary[-1] if summary else ''}")
    survivors = [r for r in rows if not r[2].startswith("killed")]
    print(f"{len(rows) - len(survivors)} of {len(rows)} mutations killed")
    return 1 if survivors or n_failed else 0


if __name__ == "__main__":
    sys.exit(main())
