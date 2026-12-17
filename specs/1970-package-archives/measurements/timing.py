"""Spec 1970 (T025): wall time of `sbom scan` for two binaries, alternating.
Usage: python3 -I -B timing.py <rounds> <tree> <main-binary> <branch-binary>"""
import os, subprocess, sys, tempfile, time
rounds, tree, bins = int(sys.argv[1]), sys.argv[2], {"main": sys.argv[3], "branch": sys.argv[4]}
times = {k: [] for k in bins}
with tempfile.TemporaryDirectory() as out, tempfile.TemporaryDirectory() as home:
    env = dict(os.environ, HOME=home)
    def run(b):
        t = time.perf_counter()
        subprocess.run([bins[b], "--offline", "sbom", "scan", "--path", tree, "--format", "cyclonedx-json",
                        "--output", f"cyclonedx-json={out}/{b}.json"], env=env, check=True,
                        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return time.perf_counter() - t
    for b in bins:
        run(b)  # warm the file cache; discarded
    for i in range(rounds):
        order = ["main", "branch"] if i % 2 == 0 else ["branch", "main"]
        for b in order:
            times[b].append(run(b))
for b, ts in times.items():
    ts.sort()
    print(f"{b:6} min {ts[0]:.3f}  median {ts[len(ts)//2]:.3f}  max {ts[-1]:.3f}  (n={len(ts)})")
