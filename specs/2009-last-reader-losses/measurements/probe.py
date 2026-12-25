"""Spec 2009 probe (#2180, #2181: scala, cmake and opkg): one
tree per (reader, class), each with one input or entry the reader skips.
Usage: python3 -I probe.py <waybill binary> <work dir> <repo root>
Prints, per tree, C104 and its reason, the C255 entries, the C341 items and
the readers' own coverage facts (C222, C225)."""
import gzip, io, json, os, pathlib, re, shutil, subprocess, sys, tarfile

W, D, R = sys.argv[1], pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])
FX = R / "waybill-cli/tests/fixtures"
shutil.rmtree(D, ignore_errors=True); D.mkdir(parents=True)
BAD = b"waybill-fixture\n\xff\xfe\n"
SHA = "0123456789abcdef0123456789abcdef01234567"
home = D / ".home"; home.mkdir()
GITENV = {**os.environ, "HOME": str(home), "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": str(home / ".gitconfig"),
          "GIT_AUTHOR_DATE": "2026-01-01T00:00:00Z", "GIT_COMMITTER_DATE": "2026-01-01T00:00:00Z"}


def put(t, rel, data):
    p = D / t / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_bytes(data if isinstance(data, bytes) else data.encode())


def git(t, *args):
    subprocess.run(["git", "-c", "init.defaultBranch=main", "-c", "user.name=w", "-c", "user.email=w@example.invalid", *args],
                   cwd=D / t, env=GITENV, check=True, capture_output=True)


def repo(t, gitmodules, links=()):
    (D / t).mkdir(parents=True, exist_ok=True)
    git(t, "init", "-q")
    put(t, ".gitmodules", gitmodules)
    for path, commit in links:
        git(t, "update-index", "--add", "--cacheinfo", f"160000,{commit},{path}")
    git(t, "add", ".gitmodules")
    git(t, "commit", "-q", "-m", "w")


def sub(name, path=None, url="https://github.com/waybill-fixture/waybill-fixture-dep.git"):
    s = f'[submodule "{name}"]\n'
    if path is not None:
        s += f"\tpath = {path}\n"
    return s + f"\turl = {url}\n"


def therock(commit=SHA, pin=SHA, release="7.0.0"):
    return json.dumps({"the_rock_commit": commit, "rocm_package_version": release, "submodules": [
        {"submodule_name": "waybill-fixture-sub", "submodule_path": "waybill-fixture-sub",
         "submodule_url": "https://github.com/waybill-fixture/waybill-fixture-sub.git", "pin_sha": pin, "patches": []}]})


def big_ipk():
    """gzip(tar) .ipk whose control.tar.gz member is 17 MiB of zeros: over the
    reader's 16 MiB cap, and a few KB on disk."""
    b = io.BytesIO()
    with tarfile.open(fileobj=b, mode="w") as t:
        for name, data in (("./debian-binary", b"2.0\n"), ("./control.tar.gz", bytes(17 * 1024 * 1024)), ("./data.tar.gz", b"")):
            i = tarfile.TarInfo(name); i.size = len(data); t.addfile(i, io.BytesIO(data))
    return gzip.compress(b.getvalue())


SBT = (R / "waybill-cli/tests/fixtures/declared_ranges/sbt/build.sbt").read_text()
def lock(org="org.waybill.fixture", version="1.0.0"):
    return json.dumps({"lockVersion": 1, "modules": [
        {"org": org, "name": "waybill-fixture-lib_2.13", "version": version, "configurations": ["compile"]},
        {"org": "org.waybill.fixture", "name": "waybill-fixture-ok_2.13", "version": "1.0.0", "configurations": ["compile"]}]})
DEPS = 'object Dependencies {\n  val a = "{g}" % "waybill-fixture-a" % "1.0.0"\n  val ok = "org.waybill.fixture" % "waybill-fixture-ok" % "1.0.0"\n}\n'
STANZA = "Package: {p}\nVersion: 1.0.0\nArchitecture: all\nStatus: install ok installed\n\n"

TREES = {}
def tree(f): TREES[f.__name__.replace("_", "-")] = f; return f

# ---- scala (#2180)
@tree
def scala_lock_badpurl(t): put(t, "build.sbt", SBT); put(t, "build.sbt.lock", lock(version="1.0.0%ff"))
@tree
def scala_lock_control(t): put(t, "build.sbt", SBT); put(t, "build.sbt.lock", lock())
@tree
def scala_depsscala_badpurl(t): put(t, "build.sbt", 'name := "waybill-fixture-app"\nversion := "1.0.0"\n'); put(t, "project/Dependencies.scala", DEPS.replace("{g}", "org.waybill%ff"))
@tree
def scala_buildsbt_badpurl(t): put(t, "build.sbt", 'name := "waybill-fixture-app"\nversion := "1.0.0"\nlibraryDependencies += "org.waybill%ff" % "waybill-fixture-a" % "1.0.0"\nlibraryDependencies += "org.waybill.fixture" % "waybill-fixture-ok" % "1.0.0"\n')
@tree
def scala_design_control(t): put(t, "build.sbt", 'name := "waybill-fixture-app"\nversion := "1.0.0"\n'); put(t, "project/Dependencies.scala", DEPS.replace("{g}", "org.waybill.fixture"))
# ---- cmake (#2181)
@tree
def cmake_unreadable(t): put(t, "CMakeLists.txt", "cmake_minimum_required(VERSION 3.20)\nproject(waybill_fixture)\nadd_subdirectory(sub)\n"); put(t, "sub/CMakeLists.txt", BAD)
@tree
def cmake_unterminated(t): put(t, "CMakeLists.txt", "cmake_minimum_required(VERSION 3.20)\nproject(waybill_fixture)\nfind_package(WaybillFixtureA 1.0 REQUIRED)\nfind_package(WaybillFixtureB\n")
@tree
def cmake_control(t): put(t, "CMakeLists.txt", "cmake_minimum_required(VERSION 3.20)\nproject(waybill_fixture)\nfind_package(WaybillFixtureA 1.0 REQUIRED)\n")
# ---- opkg (#2181)
@tree
def opkg_nopackage(t): put(t, "var/lib/opkg/status", STANZA.format(p="waybill-fixture-ok") + "Version: 2.0.0\nArchitecture: all\nStatus: install ok installed\n\n")
@tree
def opkg_emptypackage(t): put(t, "var/lib/opkg/status", STANZA.format(p="waybill-fixture-ok") + STANZA.format(p=""))
@tree
def opkg_control(t): put(t, "var/lib/opkg/status", STANZA.format(p="waybill-fixture-ok"))

for name, build in TREES.items():
    build(name)
    out = D / f"{name}.cdx.json"
    env = {**GITENV, "WAYBILL_DEPS_DEV_CACHE_DIR": str(home / "none")}
    env.pop("XDG_CACHE_HOME", None)
    r = subprocess.run([W, "--offline", "sbom", "scan", "--path", str(D / name), "--no-deep-hash",
                        "--format", "cyclonedx-json", "--output", f"cyclonedx-json={out}"], env=env, capture_output=True, text=True)
    print(f"== {name}")
    plain = [re.sub(r"\x1b\[[0-9;]*m", "", l) for l in r.stderr.splitlines()]
    warns = sorted({re.sub(r"/\S*/" + re.escape(name) + "/", "<t>/", l.split(" WARN ", 1)[1].strip())[:150] for l in plain if " WARN " in l})
    for w in warns[:5]:
        print(f"  WARN {w}")
    if r.returncode != 0:
        print(f"  SCAN FAILED {r.returncode}: {r.stderr[-300:]}"); continue
    d = json.loads(out.read_text())
    P = {p["name"]: p["value"] for p in d.get("metadata", {}).get("properties", [])}
    print(f"  C104 {P.get('waybill:graph-completeness')} ({P.get('waybill:graph-completeness-reason', '')})")
    for f in json.loads(P.get("waybill:cataloger-failures", "[]")):
        print(f"  C255 {f.get('cataloger')} {f.get('reason')} {f.get('file', '')}")
    for u in json.loads(P.get("waybill:unnamed-declarations", "[]")):
        print(f"  C341 {u.get('reason')} {json.dumps(u.get('declaration'))} {u.get('file', '')}")
    for k in ("waybill:cmake-fetch-coverage",):
        if k in P:
            print(f"  {k.split(':')[1]} {P[k]}")
    n = 0
    def walk(cs):
        global n
        for c in cs or []:
            n += 1; walk(c.get("components"))
    walk(d.get("components"))
    print(f"  components {n}")
