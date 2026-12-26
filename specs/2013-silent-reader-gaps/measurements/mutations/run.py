"""Spec 2013 (T010); spec 2012 (T013), 2011 (T013), 2010 (T013), 2009 (T012), 2008 (T014), 2007 (T013), 2006 (T015), 2005 (T014), 2004 (T014), 2002 (T018), 2001 (T018), 2000 (T018), 1999 (T018), 1998 (T018), 1997 (T017), 1996 (T019), 1995 (T023), 1994 (T033), 1993 (T035), 1992, 1991, 1990, 1989, 1988, 1987, 1986, 1985 and 1983's runner, unchanged: run.py OUT_DIR [ID ...] applies each mutation in
mutations.py, runs its tests, records KILLED / SURVIVED / BUILD-ERROR in
OUT_DIR/results.tsv, and reverts the file by copying the saved one back.
Run from anywhere inside the repository, with a clean or committed tree."""
import subprocess, sys, shutil, re, pathlib, time
sys.path.insert(0, str(pathlib.Path(__file__).parent)); from mutations import M
S = pathlib.Path(sys.argv[1])  # output directory: results.tsv, <id>.log, <id>.bak
repo = pathlib.Path(subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True, check=True).stdout.strip())
only = set(sys.argv[2:])
out = open(S / "results.tsv", "a")
for mid, f, old, new, args in M:
    key = mid.split()[0]
    if only and key not in only: continue
    path = repo / f; backup = S / (key + ".bak")
    text = path.read_text()
    if text.count(old) != 1:
        print(f"{key}\tANCHOR({text.count(old)})\t{mid}", file=out, flush=True); continue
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
        fails = sorted(set(re.findall(r"^\s+FAIL \[.*?\] \(.*?\) (\S+ \S+)", log, re.M)))
        print(f"{key}\t{verdict}\t{mid}\t{summ[-1] if summ else ''}\t{'; '.join(fails)[:300]}\t{int(time.time()-t0)}s", file=out, flush=True)
    finally:
        # Revert with a copy, never `git checkout`. Not `copy2`: restoring the
        # old mtime leaves cargo's mutated artifacts looking fresh.
        shutil.copy(backup, path)
    if path.read_text() != text:
        print(f"{key}\tREVERT-FAILED", file=out, flush=True); sys.exit(2)
