"""Spec 1717 T012 (FR-004, SC-005): swap each adjacent pair of the components
stage's passes and run the full suite, to measure which orders matter.

For each pair, the two `Step::Pass(&X),` lines of `COMPONENT_PASSES` are
swapped, the whole workspace suite runs, and the failing tests are
recorded. The file is then restored by copy and checked byte for byte.
A swap admission refuses shows up as failures everywhere and is recorded
as such. Run from the repository root:

    python3 -I -B specs/1717-outer-pass-hooks/measurements/swaps.py [first last]
"""
import filecmp
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

FILE = "waybill-cli/src/scan_fs/component_passes.rs"
OUT = "specs/1717-outer-pass-hooks/measurements/swaps.json"


def list_lines(src):
    block = src.split("pub(crate) static COMPONENT_PASSES")[1].split("];")[0]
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
    return compiled, failed, (summary[-1] if summary else ""), (int(counts[-1][1]) if counts else 0)


def main():
    src = open(FILE).read()
    lines = list_lines(src)
    assert len(lines) == 14, lines
    first, last = (int(sys.argv[1]), int(sys.argv[2])) if len(sys.argv) == 3 else (1, 13)
    results = json.load(open(OUT)) if os.path.exists(OUT) else {}
    backup = os.path.join(tempfile.mkdtemp(prefix="s1717-swaps-"), "component_passes.rs")
    for i in range(first - 1, last):
        a, b = lines[i], lines[i + 1]
        name = f"{i + 1}-{i + 2} {a.split('&')[1][:-2]} / {b.split('&')[1][:-2]}"
        pair = a + "\n" + b
        assert src.count(pair) == 1, pair
        shutil.copyfile(FILE, backup)
        open(FILE, "w").write(src.replace(pair, b + "\n" + a))
        try:
            compiled, failed, summary, n_failed = run_suite()
        finally:
            shutil.copyfile(backup, FILE)
            assert filecmp.cmp(backup, FILE, shallow=False), "not restored"
        results[name] = {"compiled": compiled, "failed": failed, "n_failed": n_failed, "summary": summary}
        json.dump(results, open(OUT, "w"), indent=1, sort_keys=True)
        print(f"{name}: {n_failed} failed; {summary}", flush=True)
        for t in failed[:12]:
            print("   ", t, flush=True)
    compiled, failed, summary, n_failed = run_suite()
    print(f"restored tree: {summary} (failed {n_failed})")
    return 1 if n_failed else 0


if __name__ == "__main__":
    sys.exit(main())
