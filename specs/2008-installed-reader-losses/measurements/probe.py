"""Spec 2008 probe (#2156, the installed, image and repository readers): one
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


PC = "prefix=/usr\nName: waybill-fixture-{n}\nDescription: x\nVersion: {v}\n"
LAYER = 'BBFILE_COLLECTIONS += "waybill-fixture"\nLAYERSERIES_COMPAT_waybill-fixture = "scarthgap"\n'
RECIPE = 'SUMMARY = "waybill fixture"\nLICENSE = "MIT"\n'
IMG = "build/tmp/deploy/images/qemux86-64/"

TREES = {}
def tree(f): TREES[f.__name__.replace("_", "-")] = f; return f

# ---- git-submodule
@tree
def gitsub_nopath(t): repo(t, sub("a") + sub("b", "waybill-fixture-b"), [("waybill-fixture-b", SHA)])
@tree
def gitsub_unreadable(t): repo(t, "x"); put(t, ".gitmodules", BAD)
@tree
def gitsub_unsafe(t): repo(t, sub("a", "../waybill-fixture-a") + sub("b", "waybill-fixture-b"), [("waybill-fixture-b", SHA)])
@tree
def gitsub_nogitlink(t): repo(t, sub("a", "waybill-fixture-a") + sub("b", "waybill-fixture-b"), [("waybill-fixture-b", SHA)])
@tree
def gitsub_norepo(t): put(t, ".gitmodules", sub("a", "waybill-fixture-a"))
@tree
def gitsub_badpurl(t): repo(t, sub("a", "waybill-fixture-a", url="https://example.invalid/.git"), [("waybill-fixture-a", SHA)])

# ---- installed-lib
@tree
def il_unresolved(t): put(t, "lib/pkgconfig/waybill-fixture-a.pc", PC.format(n="a", v="${undefined}")); put(t, "lib/pkgconfig/waybill-fixture-ok.pc", PC.format(n="ok", v="1.0.0"))
@tree
def il_noversion(t): put(t, "lib/pkgconfig/waybill-fixture-a.pc", "Name: waybill-fixture-a\n"); put(t, "lib/pkgconfig/waybill-fixture-ok.pc", PC.format(n="ok", v="1.0.0"))
@tree
def il_computed(t): put(t, "lib/cmake/WaybillFixtureB/WaybillFixtureBConfigVersion.cmake", "set(PACKAGE_VERSION ${FOO_VERSION})\n"); put(t, "lib/pkgconfig/waybill-fixture-ok.pc", PC.format(n="ok", v="1.0.0"))
@tree
def il_malformed(t): put(t, "lib/pkgconfig/waybill-fixture-a.pc", BAD); put(t, "lib/pkgconfig/waybill-fixture-ok.pc", PC.format(n="ok", v="1.0.0"))
@tree
def il_oversize(t): put(t, "lib/pkgconfig/waybill-fixture-a.pc", PC.format(n="a", v="1.0.0") + "#" * (1024 * 1024 + 1) + "\n"); put(t, "lib/pkgconfig/waybill-fixture-ok.pc", PC.format(n="ok", v="1.0.0"))
@tree
def il_owned_control(t): put(t, "lib/pkgconfig/waybill-fixture-ok.pc", PC.format(n="ok", v="1.0.0"))
@tree
def il_unrecognised(t): put(t, "waybill-fixture-x/waybill-fixture-x.pc", PC.format(n="x", v="1.0.0")); put(t, "lib/pkgconfig/waybill-fixture-ok.pc", PC.format(n="ok", v="1.0.0"))

# ---- ipk
@tree
def ipk_salvaged(t): put(t, "pkgs/waybill-fixture-a_1.0.0_all.ipk", BAD); shutil.copy(FX / "ipk-files/6in4_28_all.ipk", D / t / "pkgs")
@tree
def ipk_unsalvageable(t): put(t, "pkgs/waybill-fixture-garbage.ipk", BAD); shutil.copy(FX / "ipk-files/6in4_28_all.ipk", D / t / "pkgs")
@tree
def ipk_control(t): (D / t / "pkgs").mkdir(parents=True); shutil.copy(FX / "ipk-files/6in4_28_all.ipk", D / t / "pkgs")
@tree
def ipk_oversize(t): put(t, "pkgs/waybill-fixture-big_1.0.0_all.ipk", big_ipk()); shutil.copy(FX / "ipk-files/6in4_28_all.ipk", D / t / "pkgs")

# ---- therock
@tree
def therock_bad(t): put(t, "share/therock/therock_manifest.json", "{ ")
@tree
def therock_pin(t): put(t, "share/therock/therock_manifest.json", therock(pin="main"))
@tree
def therock_commit(t): put(t, "share/therock/therock_manifest.json", therock(commit="main"))
@tree
def therock_control(t): put(t, "share/therock/therock_manifest.json", therock())
@tree
def therock_badpurl(t): put(t, "share/therock/therock_manifest.json", therock().replace("https://github.com/waybill-fixture/waybill-fixture-sub.git", "https://example.invalid/.git"))
# ---- yocto
@tree
def yocto_manifest_bad(t): put(t, IMG + "core-image-minimal.manifest", BAD)
@tree
def yocto_manifest_line(t): put(t, IMG + "core-image-minimal.manifest", "waybill-fixture-a core2-64 1.0.0\nwaybill-fixture-b core2-64\n")
@tree
def yocto_recipe_var(t): put(t, "meta-waybill/conf/layer.conf", LAYER); put(t, "meta-waybill/recipes-x/a/waybill-fixture-${PN}_1.0.bb", RECIPE); put(t, "meta-waybill/recipes-x/ok/waybill-fixture-ok_1.0.bb", RECIPE)
@tree
def yocto_recipe_git(t): put(t, "meta-waybill/conf/layer.conf", LAYER); put(t, "meta-waybill/recipes-x/a/waybill-fixture-a_git.bb", RECIPE); put(t, "meta-waybill/recipes-x/ok/waybill-fixture-ok_1.0.bb", RECIPE)
@tree
def yocto_layerconf_bad(t): put(t, "meta-waybill/conf/layer.conf", BAD); put(t, "meta-waybill/recipes-x/ok/waybill-fixture-ok_1.0.bb", RECIPE)
@tree
def yocto_body_bad(t): put(t, "meta-waybill/conf/layer.conf", LAYER); put(t, "meta-waybill/recipes-x/a/waybill-fixture-a_1.0.bb", BAD); put(t, "meta-waybill/recipes-x/ok/waybill-fixture-ok_1.0.bb", RECIPE)
@tree
def yocto_include_bad(t): put(t, "meta-waybill/conf/layer.conf", LAYER); put(t, "meta-waybill/recipes-x/a/waybill-fixture-a_1.0.bb", RECIPE + "require waybill-fixture-a.inc\n"); put(t, "meta-waybill/recipes-x/a/waybill-fixture-a.inc", BAD)
@tree
def yocto_include_depth(t):
    put(t, "meta-waybill/conf/layer.conf", LAYER)
    put(t, "meta-waybill/recipes-x/a/waybill-fixture-a_1.0.bb", RECIPE + "require waybill-fixture-1.inc\n")
    for i in range(1, 10):
        put(t, f"meta-waybill/recipes-x/a/waybill-fixture-{i}.inc", f'HOMEPAGE = "https://example.invalid/{i}"\nrequire waybill-fixture-{i + 1}.inc\n')
@tree
def yocto_control(t): put(t, "meta-waybill/conf/layer.conf", LAYER); put(t, "meta-waybill/recipes-x/ok/waybill-fixture-ok_1.0.bb", RECIPE)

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
    for k in ("waybill:git-submodule-coverage", "waybill:installed-library-coverage"):
        if k in P:
            print(f"  {k.split(':')[1]} {P[k]}")
    n = 0
    def walk(cs):
        global n
        for c in cs or []:
            n += 1; walk(c.get("components"))
    walk(d.get("components"))
    print(f"  components {n}")
