"""Spec 1716 T018: each guard of the rule, mutated, must be killed by a test.

As spec 1715's script: one or more exact-string edits per mutation (each
anchor must occur once), this spec's tests run, the file restored with a copy
and checked byte for byte. A mutation is killed when nextest reports a failed
test or the build fails. Run from the repository root:

    python3 -I -B specs/1716-googletest-test-scope/measurements/mutate.py
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import tempfile

SCOPE = "waybill-cli/src/scan_fs/test_scope.rs"

MUTATIONS = [
    ("a", "the beside check removed", [
        ('''        } else if !beside {
            "not-beside"''', '''        } else if false {
            "not-beside"'''),
    ]),
    ("b", "the owner check removed", [
        ('''        } else if c.parent_purl.is_some() {
            "owned"''', '''        } else if false {
            "owned"'''),
    ]),
    ("c", "is_target removed", [
        ('''        } else if !index.is_target(i) {
            "not-eligible"''', '''        } else if false {
            "not-eligible"'''),
    ]),
    ("c2", "is_target and the OS-owned check both removed", [
        ('''        let decision = if c.evidence.source_file_paths.iter().any(|p| os_owned(p, inputs, roots)) {''',
         '''        let decision = if false {'''),
        ('''        } else if !index.is_target(i) {
            "not-eligible"''', '''        } else if false {
            "not-eligible"'''),
    ]),
    ("d", "programs allowed", [
        ('''        if c.binary_role == Some(BinaryRole::Application) || c.lifecycle_scope.is_some() {
            continue;
        }
        let frameworks''', '''        if c.lifecycle_scope.is_some() {
            continue;
        }
        let frameworks'''),
    ]),
    ("e", "the runner-evidence check removed", [
        ('''        let Some(ev) = c.extra_annotations.get(EVIDENCE_KEY) else { continue };''',
         '''        let null = serde_json::Value::Null;
        let ev = c.extra_annotations.get(EVIDENCE_KEY).unwrap_or(&null);
        if c.binary_class.is_none() { continue; }'''),
    ]),
    ("f", "hold_fixpoint skipped", [
        ('''        index.hold_fixpoint(components, &candidates)
    };''', '''        (candidates.clone(), BTreeMap::<usize, (usize, naming::Evidence)>::new())
    };'''),
    ]),
    ("g", "Development instead of Test", [
        ('''            | Self::NamedByTest
            | Self::TestFrameworkLibrary => LifecycleScope::Test,''', '''            | Self::NamedByTest => LifecycleScope::Test,'''),
        ('''            Self::InstalledExampleDirectory | Self::NamedByExample => LifecycleScope::Development,''',
         '''            Self::InstalledExampleDirectory | Self::NamedByExample | Self::TestFrameworkLibrary => LifecycleScope::Development,'''),
    ]),
    ("h", "the C226 key always emitted", [
        ('''            if let Some(n) = self.scoped.get(&r).copied().filter(|n| *n > 0) {''',
         '''            if let Some(n) = Some(self.scoped.get(&r).copied().unwrap_or(0)) {'''),
    ]),
    ("i", "left out of scoped_by_this_feature", [
        ('''                    || v == TestRule::TestFrameworkLibrary.c62()
''', ''),
    ]),
]

FILTER = "test(/test_scope::/) | binary(framework_library_scope)"


def run_tests():
    p = subprocess.run(
        ["cargo", "nextest", "run", "-p", "waybill", "--color", "never", "--no-fail-fast", "-E", FILTER],
        capture_output=True, text=True,
    )
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^\s+FAIL \[[^\]]+\] \([^)]*\) \S+ (\S+)\s*$", out, re.M)))
    counts = re.findall(r"tests run: \d+ passed, (\d+) failed", out)
    n_failed = int(counts[-1]) if counts else 0
    compiled = "error[" not in out
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    return compiled, failed, summary, n_failed


def main():
    rows = []
    backup_dir = tempfile.mkdtemp(prefix="s1716-mutate-")
    for mid, what, edits in MUTATIONS:
        src = open(SCOPE).read()
        if any(src.count(old) != 1 for old, _ in edits):
            rows.append((mid, what, "ANCHOR NOT UNIQUE", []))
            print(f"({mid}) {what}: ANCHOR NOT UNIQUE", flush=True)
            continue
        backup = os.path.join(backup_dir, os.path.basename(SCOPE))
        shutil.copyfile(SCOPE, backup)
        mutated = src
        for old, new in edits:
            mutated = mutated.replace(old, new)
        open(SCOPE, "w").write(mutated)
        try:
            compiled, failed, summary, n_failed = run_tests()
        finally:
            shutil.copyfile(backup, SCOPE)
            assert filecmp.cmp(backup, SCOPE, shallow=False), f"{SCOPE} not restored"
        verdict = "killed" if n_failed > 0 else ("killed (did not compile)" if not compiled else "SURVIVED")
        rows.append((mid, what, verdict, failed))
        print(f"({mid}) {what}: {verdict}; {', '.join(failed) or '-'}; {summary[-1] if summary else ''}", flush=True)
    compiled, failed, summary, n_failed = run_tests()
    print(f"restored tree: compiled={compiled} failed={failed} {summary[-1] if summary else ''}")
    survivors = [r for r in rows if not r[2].startswith("killed")]
    print(f"{len(rows) - len(survivors)} of {len(rows)} mutations killed")
    return 1 if survivors or n_failed else 0


if __name__ == "__main__":
    sys.exit(main())
