"""Scan every directory two levels under tests/fixtures with two binaries;
print the ones whose whole CycloneDX document differs (serialNumber and
timestamps removed), with the top-level keys and properties that differ.
Usage: fixture-diff.py <base> <head> <fixtures> <out>"""
import json, os, pathlib, subprocess, sys, tempfile
B, H, F, O = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3]), pathlib.Path(sys.argv[4])
O.mkdir(parents=True, exist_ok=True)
dirs = sorted({p for p in F.glob("*") if p.is_dir()} | {p for p in F.glob("*/*") if p.is_dir()})
def doc(binary, d):
    with tempfile.TemporaryDirectory() as h:
        out = pathlib.Path(h) / "o.json"
        env = {**os.environ, "HOME": h, "WAYBILL_DEPS_DEV_CACHE_DIR": h + "/none", "WAYBILL_FIXED_TIMESTAMP": "2026-01-01T00:00:00Z"}
        env.pop("XDG_CACHE_HOME", None)
        r = subprocess.run([binary, "--offline", "sbom", "scan", "--path", str(d), "--no-deep-hash", "--format", "cyclonedx-json", "--output", f"cyclonedx-json={out}"], env=env, capture_output=True, timeout=300)
        if r.returncode != 0 or not out.exists():
            return {"exit": r.returncode}
        v = json.loads(out.read_text()); v.pop("serialNumber", None); v.get("metadata", {}).pop("timestamp", None)
        return v
n = 0
with open(O / "changed.txt", "w") as w:
    for d in dirs:
        a, b = doc(B, d), doc(H, d)
        n += 1
        if a != b:
            keys = sorted(k for k in set(a) | set(b) if a.get(k) != b.get(k))
            P = lambda x: {p["name"]: p["value"] for p in x.get("metadata", {}).get("properties", [])}
            props = sorted(k for k in set(P(a)) | set(P(b)) if P(a).get(k) != P(b).get(k)) if isinstance(a.get("metadata"), dict) and isinstance(b.get("metadata"), dict) else []
            mc = (a.get("metadata", {}).get("component") != b.get("metadata", {}).get("component")) if "metadata" in keys else False
            w.write(f"== {d.relative_to(F)}\n  keys {keys}\n  properties {props}\n  metadata.component differs: {mc}\n"); w.flush()
print(f"{n} directories scanned")
