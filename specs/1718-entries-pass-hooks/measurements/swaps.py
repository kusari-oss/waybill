"""Spec 1718 T015 (FR-009, SC-004): swap each adjacent pair of the entries
stage's passes and run the full suite, to measure which orders matter.

For each pair, the two `Step::Pass(&X),` lines of `JOINED_ENTRY_PASSES`
(the point excluded) are swapped, the whole workspace suite runs, and the
failing tests are recorded. The file is restored by copy and checked byte
for byte. A swap admission refuses panics in every scan; it is recorded as
forced (`refused` is true). Run from the repository root:

    python3 -I -B specs/1718-entries-pass-hooks/measurements/swaps.py [first last]
"""
import filecmp
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

FILE = "waybill-cli/src/scan_fs/joined_entry_passes.rs"
OUT = "specs/1718-entries-pass-hooks/measurements/swaps.json"
REFUSED = "the built-in entries-stage passes are refused"


def list_lines(src):
    block = src.split("pub(crate) static JOINED_ENTRY_PASSES")[1].split("];")[0]
    return re.findall(r"^    Step::Pass\(&[A-Z_]+\),$", block, re.M)


def run_suite():
    p = subprocess.run(
        ["cargo", "nextest", "run", "--workspace", "--no-fail-fast", "--color", "never"],
        capture_output=True, text=True,
    )
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^\s+FAIL \[[^\]]+\] \([^)]*\) (\S+ \S+)\s*$", out, re.M)))
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    counts = re.findall(r"tests? run: (\d+) passed(?: \(\d+ slow\))?, (\d+) failed", out)
    compiled = "error[" not in out and "could not compile" not in out
    return compiled, failed, (summary[-1] if summary else ""), (int(counts[-1][1]) if counts else 0), REFUSED in out


def main():
    src = open(FILE).read()
    lines = list_lines(src)
    assert len(lines) == 13, lines
    first, last = (int(sys.argv[1]), int(sys.argv[2])) if len(sys.argv) == 3 else (1, 12)
    results = json.load(open(OUT)) if os.path.exists(OUT) else {}
    backup = os.path.join(tempfile.mkdtemp(prefix="s1718-swaps-"), "joined_entry_passes.rs")
    for i in range(first - 1, last):
        a, b = lines[i], lines[i + 1]
        name = f"{i + 1}-{i + 2} {a.split('&')[1][:-2]} / {b.split('&')[1][:-2]}"
        pair = a + "\n" + b
        assert src.count(pair) == 1, pair
        shutil.copyfile(FILE, backup)
        open(FILE, "w").write(src.replace(pair, b + "\n" + a))
        try:
            compiled, failed, summary, n_failed, refused = run_suite()
        finally:
            shutil.copyfile(backup, FILE)
            assert filecmp.cmp(backup, FILE, shallow=False), "not restored"
        results[name] = {"compiled": compiled, "refused": refused, "failed": failed, "n_failed": n_failed, "summary": summary}
        json.dump(results, open(OUT, "w"), indent=1, sort_keys=True)
        print(f"{name}: {n_failed} failed{' (refused)' if refused else ''}; {summary}", flush=True)
        for t in failed[:14]:
            print("   ", t, flush=True)
    compiled, failed, summary, n_failed, _ = run_suite()
    print(f"restored tree: {summary} (failed {n_failed})")
    return 1 if n_failed else 0


if __name__ == "__main__":
    sys.exit(main())
