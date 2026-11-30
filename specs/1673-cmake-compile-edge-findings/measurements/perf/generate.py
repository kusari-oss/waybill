"""Spec 1673 US4 (T017): generate a CMake project at a chosen scale.

Usage: python3 -I -B generate.py <out dir> <targets> <units per target> <packages> <includes per unit>

Writes <out>/src (the project: <targets> static libraries of <units> C files
each, every unit including headers from <includes per unit> of the
<packages> packages, chosen round-robin) and <out>/prefixes (one install
prefix per package, outside the source tree, each with
lib/cmake/<Pkg>/<Pkg>Config.cmake and include/<pkg>/<pkg>.h). Every package
is found with find_package, so every one is a <Name>_DIR in the cache.
"""
import os
import sys


def main(out, targets, units, packages, per_unit):
    targets, units, packages, per_unit = int(targets), int(units), int(packages), int(per_unit)
    src, pre = os.path.join(out, "src"), os.path.join(out, "prefixes")
    os.makedirs(src, exist_ok=True)
    names = ["pkg%04d" % i for i in range(packages)]
    for n in names:
        p = os.path.join(pre, n)
        os.makedirs(os.path.join(p, "lib", "cmake", n.capitalize()), exist_ok=True)
        os.makedirs(os.path.join(p, "include", n), exist_ok=True)
        open(os.path.join(p, "include", n, n + ".h"), "w").write("#define %s_V 1\n" % n.upper())
        open(os.path.join(p, "lib", "cmake", n.capitalize(), n.capitalize() + "Config.cmake"), "w").write(
            'get_filename_component(%s_PREFIX "${CMAKE_CURRENT_LIST_DIR}/../../.." ABSOLUTE)\n' % n.capitalize())
    lines = [
        "cmake_minimum_required(VERSION 3.24)",
        "project(perf1673 LANGUAGES C)",
        "set(CMAKE_EXPORT_COMPILE_COMMANDS ON)",
        "list(APPEND CMAKE_PREFIX_PATH %s)" % " ".join('"%s"' % os.path.abspath(os.path.join(pre, n)) for n in names),
    ]
    lines += ["find_package(%s CONFIG REQUIRED)" % n.capitalize() for n in names]
    k = 0
    for t in range(targets):
        files = []
        incs = set()
        for u in range(units):
            f = "t%04d_u%04d.c" % (t, u)
            chosen = [names[(k + j) % packages] for j in range(per_unit)]
            k += 1
            incs.update(chosen)
            body = "".join("#include <%s/%s.h>\n" % (c, c) for c in chosen)
            open(os.path.join(src, f), "w").write(body + "int f_%d_%d(void) { return 0; }\n" % (t, u))
            files.append(f)
        lines.append("add_library(t%04d STATIC %s)" % (t, " ".join(files)))
        lines.append("target_include_directories(t%04d PRIVATE %s)" % (
            t, " ".join('"${%s_PREFIX}/include"' % c.capitalize() for c in sorted(incs))))
    open(os.path.join(src, "CMakeLists.txt"), "w").write("\n".join(lines) + "\n")
    print("targets=%d units=%d packages=%d includes/unit=%d" % (targets, targets * units, packages, per_unit))


if __name__ == "__main__":
    main(*sys.argv[1:6])
