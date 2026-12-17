"""Spec 1970 (T024): the only change a committed log baseline may show is the
shared walker's INFO line gaining `crate_file` and `gem_file` (dispatch count
0) and `registered_readers` rising by 2. Usage: python3 -I -B
check_walker_logs.py <base-commit> <log>...  (or --self-test)"""
import re, subprocess, sys

def normalize(line):
    m = re.search(r"registered_readers=(\d+)", line)
    if m and '"crate_file": 0, ' in line and '"gem_file": 0, ' in line:
        line = line.replace('"crate_file": 0, ', "").replace('"gem_file": 0, ', "")
        line = line.replace(m.group(0), f"registered_readers={int(m.group(1)) - 2}")
    return line

def check(base, branch):
    if base == branch:
        return ["unchanged"]
    a, b = base.splitlines(), branch.splitlines()
    if len(a) != len(b):
        return ["line count differs"]
    changed = [i for i, (x, y) in enumerate(zip(a, b)) if x != y]
    bad = [i for i in changed if normalize(b[i]) != a[i] or "shared walker completed" not in b[i]]
    return [f"line {i + 1} differs beyond the two readers" for i in bad]

if sys.argv[1:] == ["--self-test"]:
    base = 'x\nINFO shared walker completed files_visited=5 registered_readers=43 per_reader_dispatch_counts={"conan": 0, "dart": 0, "gem": 0, "git": 0} wall_ms=1\n'
    good = base.replace('"conan": 0, ', '"conan": 0, "crate_file": 0, ').replace('"gem": 0, ', '"gem": 0, "gem_file": 0, ').replace("=43", "=45")
    assert check(base, good) == [], check(base, good)
    for name, doc in {"files_visited moved": good.replace("files_visited=5", "files_visited=6"),
                      "another line": good.replace("x\n", "y\n"),
                      "a dispatch count": good.replace('"gem_file": 0', '"gem_file": 1')}.items():
        assert check(base, doc), f"control not reported: {name}"
    print("self-test: 1 clean case passed, 3 controls reported"); sys.exit(0)

base_commit, logs = sys.argv[1], sys.argv[2:]
fails = 0
for log in logs:
    base = subprocess.run(["git", "show", f"{base_commit}:{log}"], capture_output=True, text=True, check=True).stdout
    problems = check(base, open(log).read())
    if problems:
        fails += 1; print(f"FAIL {log}: {'; '.join(problems)}")
print(f"{len(logs)} logs, {fails} with an unpredicted change"); sys.exit(1 if fails else 0)
