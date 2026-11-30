"""Spec 1673 US5 (T021): capture compile databases and file-API replies.

Usage: python -I -B run.py <out dir> <compilers> <generators>
  compilers:  comma list of cl, clang-cl, cc (cc: the host default)
  generators: comma list of CMake generator names
PROBE_CMAKE names the cmake binary (default: `cmake` on PATH).
Run inside an MSVC developer environment for cl / clang-cl. For each
compiler x generator x {plain, launcher, system}, configures the probe
project (no build) and copies compile_commands.json, the file-API reply and
`cmake --version` into <out dir>/<compiler>-<generator>-<config>/.
"""
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
CMAKE = os.environ.get("PROBE_CMAKE", "cmake")


def launcher(work):
    if os.name == "nt":
        p = os.path.join(work, "launch.cmd")
        open(p, "w").write("@echo off\r\n%*\r\n")
    else:
        p = os.path.join(work, "launch.sh")
        open(p, "w").write('#!/bin/sh\nexec "$@"\n')
        os.chmod(p, 0o755)
    return p


def main(out, compilers, generators):
    work = os.path.abspath(os.path.join(out, "_work"))
    os.makedirs(work, exist_ok=True)
    launch = launcher(work)
    version = subprocess.run([CMAKE, "--version"], capture_output=True, text=True).stdout.splitlines()[0]
    results = []
    for comp in compilers.split(","):
        for gen in generators.split(","):
            for cfg in ("plain", "launcher", "system"):
                name = "%s-%s-%s" % (comp, gen.replace(" ", "").lower(), cfg)
                b = os.path.join(work, name)
                shutil.rmtree(b, ignore_errors=True)
                os.makedirs(os.path.join(b, ".cmake", "api", "v1", "query"))
                for q in ("codemodel-v2", "cache-v2"):
                    open(os.path.join(b, ".cmake", "api", "v1", "query", q), "w").close()
                args = [CMAKE, "-S", os.path.join(HERE, "project"), "-B", b, "-G", gen,
                        "-DCMAKE_PREFIX_PATH=" + os.path.join(HERE, "prefix")]
                if comp != "cc":
                    args.append("-DCMAKE_C_COMPILER=" + comp)
                if cfg == "launcher":
                    args.append("-DCMAKE_C_COMPILER_LAUNCHER=" + launch)
                if cfg == "system":
                    args.append("-DPROBE_SYSTEM=ON")
                r = subprocess.run(args, capture_output=True, text=True)
                dest = os.path.join(out, name)
                os.makedirs(dest, exist_ok=True)
                open(os.path.join(dest, "configure.log"), "w").write(r.stdout + r.stderr)
                for f in ("compile_commands.json", "CMakeCache.txt"):
                    if os.path.exists(os.path.join(b, f)):
                        shutil.copy(os.path.join(b, f), dest)
                reply = os.path.join(b, ".cmake", "api", "v1", "reply")
                if os.path.isdir(reply):
                    shutil.copytree(reply, os.path.join(dest, "reply"))
                results.append("%s rc=%d" % (name, r.returncode))
    open(os.path.join(out, "runs.txt"), "w").write("\n".join(results + [version]) + "\n")
    print("\n".join(results + [version]))


if __name__ == "__main__":
    main(*sys.argv[1:4])
