"""Spec 2017 probe: what `--profile bsi-tr-03183` writes for each kind of component.

Usage: python3 -I probe.py <waybill> <empty-dir>. Needs `cc` and `go` on PATH (the binaries are
compiled here; Mach-O on macOS, ELF on Linux). Synthetic waybill-fixture-* names. Each tree is scanned
--offline with and without the profile; per component: its package URL, version, the three BSI
properties, `bsi:component:filename`, and whether a version absence (C197) is recorded.
"""
import json, os, pathlib, shutil, subprocess, sys, tarfile

BIN, OUT = sys.argv[1], pathlib.Path(sys.argv[2])
T = {}


def w(p, s, mode=None):
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(s)
    if mode:
        p.chmod(mode)


def tree(name):
    d = OUT / name
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    T[name] = d
    return d


work = OUT / "_build"
work.mkdir(parents=True, exist_ok=True)

# A C binary: executable, no archive, unstructured (no embedded package record).
d = tree("bin-c")
w(work / "hello.c", "int main(void){return 0;}\n")
subprocess.run(["cc", "-o", str(d / "waybill-fixture-hello"), str(work / "hello.c")], check=True)

# A Go binary: executable, no archive, structured (BuildInfo is a package record).
d = tree("bin-go")
w(work / "gomod/go.mod", "module example.invalid/waybill-fixture-gobin\n\ngo 1.21\n")
w(work / "gomod/main.go", "package main\n\nfunc main() {}\n")
subprocess.run(["go", "build", "-o", str(d / "waybill-fixture-gobin"), "."], cwd=work / "gomod", check=True,
               env={**os.environ, "GOFLAGS": "-mod=mod", "CGO_ENABLED": "0", "GOTOOLCHAIN": "local"})

# A tar archive holding a script: archive, structured.
d = tree("archive")
w(work / "pkg/run.sh", "#!/bin/sh\necho hi\n", 0o755)
with tarfile.open(d / "waybill-fixture-bundle.tar", "w") as tf:
    tf.add(work / "pkg/run.sh", arcname="run.sh")

# Interpreted code and a configuration file (file tier).
d = tree("files")
w(d / "tools/waybill-fixture-tool.sh", "#!/bin/sh\necho hi\n", 0o755)
w(d / "tools/waybill-fixture-tool.py", "print('hi')\n")
w(d / "conf/waybill-fixture.yaml", "key: value\n")

# A package from a lockfile, and a declaration with no lock.
d = tree("npm-lock")
w(d / "package.json", json.dumps({"name": "waybill-fixture-app", "version": "1.0.0", "dependencies": {"waybill-fixture-dep": "1.2.3"}}))
w(d / "package-lock.json", json.dumps({"name": "waybill-fixture-app", "version": "1.0.0", "lockfileVersion": 3, "packages": {
    "": {"name": "waybill-fixture-app", "version": "1.0.0", "dependencies": {"waybill-fixture-dep": "1.2.3"}},
    "node_modules/waybill-fixture-dep": {"version": "1.2.3", "resolved": "https://registry.npmjs.org/waybill-fixture-dep/-/waybill-fixture-dep-1.2.3.tgz",
                                         "integrity": "sha512-" + "A" * 86 + "=="}}}))
d = tree("declaration")
w(d / "Cargo.toml", '[package]\nname = "waybill-fixture-crate"\nversion = "0.1.0"\n\n[dependencies]\nwaybill-fixture-dep = "1"\n')


def scan(d, profile):
    o = d.parent / (d.name + (".bsi" if profile else ".plain") + ".cdx.json")
    home = OUT / "home"
    home.mkdir(exist_ok=True)
    args = [BIN, "--offline", "sbom", "scan", "--path", str(d), "--format", "cyclonedx-json", "--output", str(o)]
    if profile:
        args += ["--profile", "bsi-tr-03183"]
    r = subprocess.run(args, capture_output=True, text=True, env={**os.environ, "HOME": str(home)})
    if r.returncode != 0:
        return {"exit": r.returncode, "stderr": r.stderr[-300:]}
    doc = json.loads(o.read_text())
    rows = []

    def walk(cs):
        for c in cs or []:
            p = {x["name"]: x["value"] for x in c.get("properties", [])}
            rows.append({"purl": c.get("purl", "-"), "version": c.get("version"),
                         "bsi": {k.split(":")[-1]: v for k, v in p.items() if k.startswith("bsi:")},
                         "version-absence": p.get("waybill:version-absence")})
            walk(c.get("components"))

    walk(doc.get("components"))
    rows.sort(key=lambda r: r["purl"])
    return rows


for k, d in T.items():
    for profile in (False, True):
        print("##", k, "profile" if profile else "plain")
        print(json.dumps(scan(d, profile), indent=1))
