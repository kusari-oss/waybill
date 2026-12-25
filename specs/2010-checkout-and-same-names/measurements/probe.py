"""Spec 2010 probe (#2073, #2150): what a scan records about the checkout it
scanned, and what becomes of two same-named projects.
Usage: python3 -I probe.py <waybill binary> <work dir>
Prints, per tree, the subject (purl, version, external references), SPDX 2.3's
root downloadLocation, C339, and each same-named component's source files and
dependencies."""
import json, os, pathlib, shutil, subprocess, sys

W, D = sys.argv[1], pathlib.Path(sys.argv[2])
shutil.rmtree(D, ignore_errors=True); D.mkdir(parents=True)
home = D / ".home"; home.mkdir()
GITENV = {**os.environ, "HOME": str(home), "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": str(home / ".gitconfig"),
          "GIT_AUTHOR_DATE": "2026-01-01T00:00:00Z", "GIT_COMMITTER_DATE": "2026-01-01T00:00:00Z"}
URL = "https://github.com/waybill-fixture/waybill-fixture-app.git"


def put(t, rel, data):
    p = D / t / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(data)


def git(t, *args):
    subprocess.run(["git", "-c", "init.defaultBranch=main", "-c", "user.name=w", "-c", "user.email=w@example.invalid",
                    "-c", "maintenance.auto=false", "-c", "gc.auto=0", *args],
                   cwd=D / t, env=GITENV, check=True, capture_output=True)


def checkout(t, files, dirty=False):
    for rel, data in files.items():
        put(t, rel, data)
    git(t, "init", "-q"); git(t, "remote", "add", "origin", URL); git(t, "add", "-A"); git(t, "commit", "-q", "-m", "w")
    if dirty:
        put(t, "README.md", "changed\n")


PYPROJECT = '[project]\nname = "waybill-fixture-app"\nversion = "1.0.0"\ndependencies = ["waybill-fixture-dep==1.0.0"]\n'
DYNAMIC = '[project]\nname = "waybill-fixture-app"\ndynamic = ["version"]\ndependencies = ["waybill-fixture-dep==1.0.0"]\n'
TREES = {
    "pkg-subject-clean": lambda t: checkout(t, {"pyproject.toml": PYPROJECT, "README.md": "x\n"}),
    "pkg-subject-modified": lambda t: checkout(t, {"pyproject.toml": PYPROJECT, "README.md": "x\n"}, dirty=True),
    "pkg-subject-dynamic": lambda t: checkout(t, {"pyproject.toml": DYNAMIC, "README.md": "x\n"}),
    "pkg-subject-not-a-checkout": lambda t: put(t, "pyproject.toml", PYPROJECT),
    "repo-subject-clean": lambda t: checkout(t, {"README.md": "x\n", "src/main.c": "int main(void){return 0;}\n"}),
}
def same(kind):
    def b(t):
        for d in ("x", "y"):
            if kind == "npm":
                put(t, f"{d}/app/package.json", json.dumps({"name": "waybill-fixture-app", "version": "1.0.0", "dependencies": {f"waybill-fixture-{d}": "1.0.0"}}))
            elif kind == "pip":
                put(t, f"{d}/app/pyproject.toml", f'[project]\nname = "waybill-fixture-app"\nversion = "1.0.0"\ndependencies = ["waybill-fixture-{d}==1.0.0"]\n')
            elif kind == "cargo":
                put(t, f"{d}/app/Cargo.toml", f'[package]\nname = "waybill-fixture-app"\nversion = "1.0.0"\n\n[dependencies]\nwaybill-fixture-{d} = "1.0.0"\n')
            elif kind == "maven":
                put(t, f"{d}/app/pom.xml", f'<project><modelVersion>4.0.0</modelVersion><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-app</artifactId><version>1.0.0</version><dependencies><dependency><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-{d}</artifactId><version>1.0.0</version></dependency></dependencies></project>')
            elif kind == "go":
                put(t, f"{d}/app/go.mod", f"module example.invalid/waybill-fixture-app\n\ngo 1.21\n\nrequire example.invalid/waybill-fixture-{d} v1.0.0\n")
            else:
                put(t, f"{d}/app/Gemfile", f"source 'https://rubygems.org'\ngem 'waybill-fixture-{d}', '1.0.0'\n")
        put(t, "README.md", "x\n")
    return b
for k in ("npm", "pip", "gem", "cargo", "maven", "go"):
    TREES[f"same-name-{k}"] = same(k)

for name, build in TREES.items():
    (D / name).mkdir(parents=True, exist_ok=True)
    build(name)
    c, s2 = D / f"{name}.cdx.json", D / f"{name}.spdx.json"
    r = subprocess.run([W, "--offline", "sbom", "scan", "--path", str(D / name), "--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json",
                        "--output", f"cyclonedx-json={c}", "--output", f"spdx-2.3-json={s2}"],
                       env={**GITENV, "WAYBILL_DEPS_DEV_CACHE_DIR": str(home / "none")}, capture_output=True, text=True)
    print(f"== {name}")
    if r.returncode != 0:
        print(f"  SCAN FAILED {r.returncode}: {r.stderr[-300:]}"); continue
    d = json.loads(c.read_text())
    m = d["metadata"].get("component", {})
    P = {p["name"]: p["value"] for p in d["metadata"].get("properties", [])}
    MP = {p["name"]: p["value"] for p in m.get("properties", [])}
    print(f"  subject {m.get('purl')} version={m.get('version')!r} source-files={MP.get('waybill:source-files')}")
    for e in m.get("externalReferences", []) or []:
        print(f"    ref {e.get('type')} {e.get('url')}")
    print(f"  C339 {P.get('waybill:source-checkout')}")
    sp = json.loads(s2.read_text())
    roots = set(sp.get("documentDescribes", []))
    for p in sp.get("packages", []):
        if p["SPDXID"] in roots:
            print(f"  spdx root {p.get('name')} downloadLocation={p.get('downloadLocation')}")
    if name.startswith("same-name"):
        deps = {x["ref"]: x.get("dependsOn", []) for x in d.get("dependencies", [])}
        for comp in [m] + list(d.get("components", [])):
            CP = {p["name"]: p["value"] for p in comp.get("properties", [])}
            if "app" in (comp.get("name") or ""):
                print(f"  app {comp.get('bom-ref')} files={CP.get('waybill:source-files')} dependsOn={deps.get(comp.get('bom-ref'), [])}")
