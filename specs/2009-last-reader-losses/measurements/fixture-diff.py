"""Scan every directory two levels under tests/fixtures with two binaries;
print the ones whose C104, C255 or C341 differ. Usage: fixture-diff.py <base> <head> <fixtures> <out>"""
import json, os, pathlib, subprocess, sys, tempfile
B, H, F, O = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3]), pathlib.Path(sys.argv[4])
O.mkdir(parents=True, exist_ok=True)
dirs = sorted({p for p in F.glob("*") if p.is_dir()} | {p for p in F.glob("*/*") if p.is_dir()})
def summary(binary, d):
    with tempfile.TemporaryDirectory() as h:
        out = pathlib.Path(h) / "o.json"
        env = {**os.environ, "HOME": h, "WAYBILL_DEPS_DEV_CACHE_DIR": h + "/none"}
        env.pop("XDG_CACHE_HOME", None)
        r = subprocess.run([binary, "--offline", "sbom", "scan", "--path", str(d), "--no-deep-hash", "--format", "cyclonedx-json", "--output", f"cyclonedx-json={out}"], env=env, capture_output=True, timeout=300)
        if r.returncode != 0 or not out.exists():
            return f"exit {r.returncode}"
        P = {p["name"]: p["value"] for p in json.loads(out.read_text()).get("metadata", {}).get("properties", [])}
        return json.dumps({k: P.get(k) for k in ["waybill:graph-completeness", "waybill:graph-completeness-reason", "waybill:cataloger-failures", "waybill:unnamed-declarations"]}, sort_keys=True)
n = 0
with open(O / "changed.txt", "w") as w:
    for d in dirs:
        a, b = summary(B, d), summary(H, d)
        n += 1
        if a != b:
            w.write(f"== {d.relative_to(F)}\n  base {a}\n  head {b}\n"); w.flush()
print(f"{n} directories scanned")
