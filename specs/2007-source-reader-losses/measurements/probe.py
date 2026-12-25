"""Spec 2007 probe (#2156, the source and lock readers): one tree per
(reader, class), each with one input or entry the reader skips.
Usage: python3 -I probe.py <waybill binary> <work dir> <repo root>
Prints, per tree, C104 and its reason, the C255 entries and the C341 items."""
import io, json, os, pathlib, shutil, subprocess, sys, zipfile

W, D, R = sys.argv[1], pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])
FX = R / "waybill-cli/tests/fixtures"
shutil.rmtree(D, ignore_errors=True); D.mkdir(parents=True)
BAD = b"waybill-fixture\n\xff\xfe\n"


def put(t, rel, data):
    p = D / t / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_bytes(data if isinstance(data, bytes) else data.encode())


def copy(t, fixture):
    shutil.copytree(FX / fixture, D / t, dirs_exist_ok=True)


def pex(reqs):
    return json.dumps({"pex_version": "2.10.0", "requirements": ["waybill-fixture-core==1.0.0"],
                       "locked_resolves": [{"locked_requirements": [
                           {"project_name": n, "version": v, "requires_dists": [], "artifacts": [
                               {"algorithm": "sha256", "hash": "d" * 64, "url": "https://files.pythonhosted.org/x.whl"}]}
                           for n, v in reqs]}]})


def jvm_lock(version="1.0.0", deps="[]", meta_version=1):
    return f"""# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---
# {{
#   "version": {meta_version},
#   "generated_with_requirements": ["dev.waybill.fixture:core:1.0.0"]
# }}
# --- END PANTS LOCKFILE METADATA ---

[[entries]]
directDependencies = []
dependencies = {deps}
file_name = "core-1.0.0.jar"

[entries.coord]
group = "dev.waybill.fixture"
artifact = "core"
version = "{version}"

[entries.file_digest]
fingerprint = "{'0' * 63}1"
serialized_bytes_length = 12345
"""


def jar(entries):
    b = io.BytesIO()
    with zipfile.ZipFile(b, "w", zipfile.ZIP_STORED) as z:
        for n, d in entries:
            z.writestr(n, d)
    return b.getvalue()


def pom(a):
    return f"groupId=org.waybill.fixture\nartifactId={a}\nversion=1.0.0\n"


PANTS_TOML = '[GLOBAL]\npants_version = "2.31.0"\n\n[python]\nenable_resolves = true\n'
CABAL = (FX / "dependency_claims/flat-cabal-freeze/waybill-fixture-app.cabal").read_text()
STACK_LOCK = (FX / "dependency_claims/flat-stack-lock/stack.yaml.lock").read_text()
SBT = (FX / "declared_ranges/sbt/build.sbt").read_text()
SWIFT = FX / "dependency_claims/flat-package-resolved"
PIN = {"identity": "waybill-fixture-dep", "kind": "remoteSourceControl",
       "location": "https://github.com/waybill-fixture/waybill-fixture-dep.git",
       "state": {"revision": "0" * 40, "version": "1.0.0"}}

TREES = {}
def tree(f): TREES[f.__name__.replace("_", "-")] = f; return f

# ---- pants (pex)
@tree
def pex_lock_noname(t): put(t, "pants.toml", PANTS_TOML); put(t, "3rdparty/python/default.lock", pex([("waybill-fixture-core", "1.0.0"), ("  ", "1.0.0")]))
@tree
def pex_lock_badpurl(t): put(t, "pants.toml", PANTS_TOML); put(t, "3rdparty/python/default.lock", pex([("waybill-fixture-core", "1.0.0"), ("waybill-fixture-a", "1.0.0%ff")]))
@tree
def pex_resolves_table(t): put(t, "pants.toml", PANTS_TOML + '\n[python.resolves.waybill-fixture-r]\npath = "build-support/r.lock"\n'); put(t, "build-support/r.lock", pex([("waybill-fixture-core", "1.0.0")]))
@tree
def pex_resolves_missing(t): put(t, "pants.toml", PANTS_TOML + '\n[python.resolves]\nghost = "3rdparty/python/ghost.lock"\n')
@tree
def pex_toml_broken(t): copy(t, "pants_pex/malformed_pants_toml")
@tree
def pex_lock_corrupt(t): copy(t, "pants_pex/corrupt_lockfile")
# ---- pants (jvm)
@tree
def jvm_lock_emptyver(t): put(t, "3rdparty/jvm/default.lock", jvm_lock(version=""))
@tree
def jvm_lock_badpurl(t): put(t, "3rdparty/jvm/default.lock", jvm_lock(version="1.0.0%ff"))
@tree
def jvm_lock_baddep(t): put(t, "3rdparty/jvm/default.lock", jvm_lock(deps='["dev.waybill.fixture:waybill-fixture-core"]'))
@tree
def jvm_lock_corrupt(t): copy(t, "pants_coursier_jvm/corrupt_lockfile")
@tree
def jvm_meta_version(t): put(t, "3rdparty/jvm/default.lock", jvm_lock(meta_version=2))
@tree
def jvm_resolves_missing(t): put(t, "pants.toml", '[jvm.resolves]\nghost = "3rdparty/jvm/ghost.lock"\n'); put(t, "3rdparty/jvm/default.lock", jvm_lock())
# ---- pants (go, shell)
@tree
def go_pin_badpurl(t): put(t, "pants.toml", '[GLOBAL]\npants_version = "2.31.0"\n\n[golang]\nexpected_version = "1.21%ff"\n'); put(t, "go.mod", "module example.invalid/waybill-fixture\n\ngo 1.21\n"); put(t, "BUILD", 'go_mod(name="mod")\n')
@tree
def shell_build_unbalanced(t): copy(t, "pants_shell/malformed_build_partial")
@tree
def shell_source_variable(t): put(t, "scripts/BUILD", 'shell_source(name="a", source=SRC)\nshell_source(name="b", source="waybill-fixture-b.sh")\n'); put(t, "scripts/waybill-fixture-b.sh", "#!/bin/sh\n")
@tree
def shell_missing_source(t): copy(t, "pants_shell/missing_source_file")
@tree
def shell_pin_badpurl(t): put(t, "pants.toml", '[shellcheck]\nversion = "v0.9.0%ff"\n'); put(t, "scripts/BUILD", 'shell_source(name="a", source="waybill-fixture-a.sh")\n'); put(t, "scripts/waybill-fixture-a.sh", "#!/bin/sh\n")
@tree
def shell_glob_bad(t): put(t, "scripts/BUILD", 'shell_sources(name="s", sources=["waybill-fixture-[.sh", "*.sh"])\n'); put(t, "scripts/waybill-fixture-a.sh", "#!/bin/sh\n")
# ---- bazel, elixir, erlang
@tree
def bazel_module_bad(t): put(t, "MODULE.bazel", BAD)
@tree
def elixir_lock_bad(t): copy(t, "declared_ranges/mix-lock"); put(t, "mix.lock", BAD)
@tree
def elixir_lock_emptyname(t):
    copy(t, "declared_ranges/mix-lock")
    h = "1" * 64
    put(t, "mix.lock", '%{\n  "": {:hex, :waybill_fixture_lib, "1.4.2", "' + h + '", [:mix], [], "hexpm", "' + h + '"}\n}\n')
@tree
def elixir_exs_giturl(t): put(t, "mix.exs", 'defmodule WaybillFixture.MixProject do\n  use Mix.Project\n  def project do\n    [app: :waybill_fixture_app, version: "1.0.0", deps: deps()]\n  end\n  defp deps do\n    [{:waybill_fixture_dep, git: "https://example.invalid/waybill-fixture-dep%ff.git"}]\n  end\nend\n')
@tree
def erlang_lock_bad(t): copy(t, "scope_propagation/rebar"); put(t, "rebar.lock", "this is not a rebar lock\n")
@tree
def erlang_lock_badver(t): copy(t, "scope_propagation/rebar"); put(t, "rebar.lock", '{"1.2.0",\n[\n  {<<"waybill_fixture_dep">>,{pkg,<<"waybill_fixture_dep">>,<<"1.0.0%ff">>},0}\n]}.\n')
# ---- haskell
@tree
def haskell_freeze_bad(t): put(t, "waybill-fixture-app.cabal", CABAL); put(t, "cabal.project.freeze", "index-state: hackage.haskell.org 2024-01-01T00:00:00Z\n")
@tree
def haskell_stacklock_bad(t): copy(t, "dependency_claims/flat-stack-lock"); put(t, "stack.yaml.lock", "packages: []\n")
@tree
def haskell_two_cabal(t): put(t, "waybill-fixture-a.cabal", CABAL); put(t, "waybill-fixture-b.cabal", CABAL.replace("waybill-fixture-app", "waybill-fixture-b"))
@tree
def haskell_git_extradep(t):
    copy(t, "dependency_claims/flat-stack-lock")
    put(t, "stack.yaml.lock", STACK_LOCK + "  - completed:\n      name: waybill-fixture-gitdep\n    original:\n      git: https://example.invalid/waybill-fixture-gitdep.git\n      commit: " + "0" * 40 + "\n")
@tree
def haskell_coord_nodash(t): copy(t, "dependency_claims/flat-stack-lock"); put(t, "stack.yaml.lock", STACK_LOCK.replace("original:\n      hackage: waybill-fixture-dep-1.0.0", "original:\n      hackage: waybillfixturedep"))
# ---- kotlin, scala, swift, vcpkg
@tree
def kotlin_partial_gav(t): put(t, "build.gradle.kts", 'plugins { java }\ndependencies {\n    implementation("org.waybill.fixture:waybill-fixture-lib")\n    implementation(libs.waybill.fixture.other)\n    implementation("org.waybill.fixture:waybill-fixture-ok:1.0.0")\n}\n')
@tree
def kotlin_bad(t): put(t, "build.gradle.kts", BAD)
@tree
def scala_lock_bad(t): put(t, "build.sbt", SBT); put(t, "build.sbt.lock", '{ "lockVersion": 1, "modules": [ ')
@tree
def scala_build_bad(t): put(t, "build.sbt", BAD)
@tree
def scala_main_badpurl(t): put(t, "build.sbt", 'organization := "waybill%ff"\nname := "waybill-fixture-app"\nversion := "1.0.0"\n')
@tree
def swift_revision_bad(t): shutil.copytree(SWIFT, D / t); put(t, "Package.resolved", json.dumps({"pins": [{**PIN, "state": {"revision": "not-a-sha", "version": "1.0.0"}}], "version": 2}))
@tree
def swift_location_bad(t): shutil.copytree(SWIFT, D / t); put(t, "Package.resolved", json.dumps({"pins": [{**PIN, "location": "https://example.invalid/waybill-fixture-dep"}], "version": 2}))
@tree
def swift_resolved_bad(t): shutil.copytree(SWIFT, D / t); put(t, "Package.resolved", '{ "pins": [ ')
@tree
def swift_version_unknown(t): shutil.copytree(SWIFT, D / t); put(t, "Package.resolved", '{"version":4,"pins":[]}')
@tree
def vcpkg_overlay_bad(t): put(t, "vcpkg.json", '{"name":"waybill-fixture-app","version":"1.0.0","dependencies":["waybill-fixture-port"],"vcpkg-configuration":{"overlay-ports":["./overlays/waybill-fixture-port"]}}'); put(t, "overlays/waybill-fixture-port/vcpkg.json", '{ "name": "waybill-fixture-port", ')
# ---- helm, maven (limits)
@tree
def helm_depth(t):
    put(t, "Chart.yaml", "apiVersion: v2\nname: waybill-fixture-root\nversion: 1.0.0\n")
    p = ""
    for i in range(1, 14):
        p += f"charts/waybill-fixture-c{i}/"
        put(t, p + "Chart.yaml", f"apiVersion: v2\nname: waybill-fixture-c{i}\nversion: 1.0.0\n")
@tree
def maven_nested_notzip(t): put(t, "app/lib/waybill-fixture-outer-1.0.0.jar", jar([("META-INF/maven/org.waybill.fixture/waybill-fixture-outer/pom.properties", pom("waybill-fixture-outer")), ("BOOT-INF/lib/waybill-fixture-broken-1.0.0.jar", b"not a zip archive")]))
@tree
def maven_nested_depth(t):
    inner = jar([("META-INF/maven/org.waybill.fixture/waybill-fixture-deep/pom.properties", pom("waybill-fixture-deep"))])
    for k in range(7, 0, -1):
        inner = jar([(f"META-INF/maven/org.waybill.fixture/waybill-fixture-l{k}/pom.properties", pom(f"waybill-fixture-l{k}")), (f"lib/waybill-fixture-l{k + 1}-1.0.0.jar", inner)])
    put(t, "app/lib/waybill-fixture-outer-1.0.0.jar", jar([("META-INF/maven/org.waybill.fixture/waybill-fixture-outer/pom.properties", pom("waybill-fixture-outer")), ("lib/waybill-fixture-l1-1.0.0.jar", inner)]))
# ---- control
@tree
def control_pex(t): copy(t, "pants_pex/implicit_default_python")

home = D / ".home"; home.mkdir()
for name, build in TREES.items():
    build(name)
    out = D / f"{name}.cdx.json"
    env = {**os.environ, "HOME": str(home), "WAYBILL_DEPS_DEV_CACHE_DIR": str(home / "none")}
    env.pop("XDG_CACHE_HOME", None)
    r = subprocess.run([W, "--offline", "sbom", "scan", "--path", str(D / name), "--no-deep-hash",
                        "--format", "cyclonedx-json", "--output", f"cyclonedx-json={out}"], env=env, capture_output=True, text=True)
    print(f"== {name}")
    import re as _re
    plain = [_re.sub(r"\x1b\[[0-9;]*m", "", l) for l in r.stderr.splitlines()]
    warns = sorted({l.split(" WARN ", 1)[1].strip()[:150] for l in plain if " WARN " in l and _re.search(r"skip|fail|could not|cannot|malformed|limit|depth|unparseable|invalid|dropping|not be|unreadable|exceeds", l, _re.I)})
    for w in warns[:4]:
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
    n = 0
    def walk(cs):
        global n
        for c in cs or []:
            n += 1; walk(c.get("components"))
    walk(d.get("components"))
    print(f"  components {n}")
