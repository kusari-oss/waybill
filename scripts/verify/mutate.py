"""Mutation runner shared by every spec (it was copied, unchanged, from spec 1983 to 2013).

Usage: python3 -I scripts/verify/mutate.py <mutations dir> <out dir> [ID ...]

<mutations dir>/mutations.py defines M, a list of (id, file, old, new, nextest args); `id`'s
first word is its key. Each mutation is applied, its tests run, and a verdict appended to
<out dir>/results.tsv: KILLED, SURVIVED, BUILD-ERROR, or ANCHOR(n) when `old` does not occur
exactly once. The file is reverted by copying the saved one back. Exits 1 when any mutation
survived or did not build, 2 when a revert failed.
"""
import importlib.util
import pathlib
import re
import shutil
import subprocess
import sys
import time

src, S = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
S.mkdir(parents=True, exist_ok=True)
spec = importlib.util.spec_from_file_location("mutations", src / "mutations.py")
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
repo = pathlib.Path(subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True, check=True).stdout.strip())
only = set(sys.argv[3:])
out = open(S / "results.tsv", "a")
bad = 0
for mid, f, old, new, args in mod.M:
    key = mid.split()[0]
    if only and key not in only:
        continue
    path = repo / f
    backup = S / (key + ".bak")
    text = path.read_text()
    if text.count(old) != 1:
        print(f"{key}\tANCHOR({text.count(old)})\t{mid}", file=out, flush=True)
        bad += 1
        continue
    shutil.copy2(path, backup)
    try:
        path.write_text(text.replace(old, new))
        t0 = time.time()
        r = subprocess.run(["cargo", "nextest", "run", "-p", "waybill", "--no-fail-fast", "--color", "never", *args],
                           cwd=repo, capture_output=True, text=True)
        log = r.stdout + r.stderr
        (S / (key + ".log")).write_text(log)
        summ = [l.strip() for l in log.splitlines() if re.match(r"^\s+Summary \[", l)]
        if re.search(r"^error(\[E\d+\])?:", log, re.M) and not summ:
            verdict = "BUILD-ERROR"
        elif summ and re.search(r"\b[1-9]\d* failed", summ[-1]):
            verdict = "KILLED"
        else:
            verdict = "SURVIVED"
        if verdict != "KILLED":
            bad += 1
        fails = sorted(set(re.findall(r"^\s+FAIL \[.*?\] \(.*?\) (\S+ \S+)", log, re.M)))
        print(f"{key}\t{verdict}\t{mid}\t{summ[-1] if summ else ''}\t{'; '.join(fails)[:300]}\t{int(time.time()-t0)}s", file=out, flush=True)
    finally:
        # Revert with a copy, never `git checkout`. Not `copy2`: restoring the
        # old mtime leaves cargo's mutated artifacts looking fresh.
        shutil.copy(backup, path)
    if path.read_text() != text:
        print(f"{key}\tREVERT-FAILED", file=out, flush=True)
        sys.exit(2)
sys.exit(1 if bad else 0)
