"""Pin each library's public API from its upstream source (spec 1685, research R2).

Usage: python3 -I -B extract_api.py <out-dir>

For each library: fetch one upstream file at a release tag (or one member of a
release tarball), parse it by its form, and write `<out-dir>/<slug>.txt`
(sorted, unique). `<out-dir>/sources.json` records the URL, the tag, the file,
the file's sha256 (and the tarball's, when there is one) and the symbol count.

A parse that yields fewer than MIN_SYMBOLS names is treated as a failed parse
and the library is recorded as deferred (FR-008), never silently kept.
"""

import hashlib
import io
import json
import lzma
import os
import re
import sys
import tarfile
import urllib.request

MIN_SYMBOLS = 10

GH = "https://raw.githubusercontent.com"
SOURCES = [
    # slug, project, tag, file, url, form, (tarball member or None)
    ("zstd", "zstd", "v1.5.7", "lib/zstd.h", f"{GH}/facebook/zstd/v1.5.7/lib/zstd.h", "zstd-header", None),
    ("expat", "libexpat", "R_2_7_1", "expat/lib/libexpat.def.cmake",
     f"{GH}/libexpat/libexpat/R_2_7_1/expat/lib/libexpat.def.cmake", "def", None),
    ("liblzma", "xz", "v5.8.1", "src/liblzma/liblzma_linux.map",
     f"{GH}/tukaani-project/xz/v5.8.1/src/liblzma/liblzma_linux.map", "version-script", None),
    ("libelf", "elfutils", "elfutils-0.193", "libelf/libelf.map",
     "https://sourceware.org/git/?p=elfutils.git;a=blob_plain;f=libelf/libelf.map;hb=refs/tags/elfutils-0.193",
     "version-script", None),
    ("libdw", "elfutils", "elfutils-0.193", "libdw/libdw.map",
     "https://sourceware.org/git/?p=elfutils.git;a=blob_plain;f=libdw/libdw.map;hb=refs/tags/elfutils-0.193",
     "version-script", None),
    ("libdrm", "drm", "libdrm-2.4.125", "core-symbols.txt",
     "https://gitlab.freedesktop.org/mesa/drm/-/raw/libdrm-2.4.125/core-symbols.txt", "list", None),
    ("numactl", "numactl", "v2.0.19", "versions.ldscript",
     f"{GH}/numactl/numactl/v2.0.19/versions.ldscript", "version-script", None),
    ("ncurses", "ncurses", "v6_5", "package/ncursesw.map",
     f"{GH}/ThomasDickey/ncurses-snapshots/v6_5/package/ncursesw.map", "version-script", None),
    ("gmp", "gmp", "6.3.0", "gmp-h.in", "https://gmplib.org/download/gmp/gmp-6.3.0.tar.xz", "gmp-header",
     "gmp-6.3.0/gmp-h.in"),
    ("mpfr", "mpfr", "4.2.2", "src/mpfr.h", "https://www.mpfr.org/mpfr-4.2.2/mpfr-4.2.2.tar.xz", "mpfr-header",
     "mpfr-4.2.2/src/mpfr.h"),
    ("libnl", "libnl", "libnl3_11_0", "libnl-3.sym", f"{GH}/thom311/libnl/libnl3_11_0/libnl-3.sym",
     "version-script", None),
    ("libcap", "libcap", "libcap-2.76", "libcap/include/sys/capability.h",
     "https://git.kernel.org/pub/scm/libs/libcap/libcap.git/plain/libcap/include/sys/capability.h?h=libcap-2.76",
     "cap-header", None),
    ("libblkid", "util-linux", "v2.41", "libblkid/src/libblkid.sym",
     f"{GH}/util-linux/util-linux/v2.41/libblkid/src/libblkid.sym", "version-script", None),
    ("libmount", "util-linux", "v2.41", "libmount/src/libmount.sym",
     f"{GH}/util-linux/util-linux/v2.41/libmount/src/libmount.sym", "version-script", None),
    # va/libva.syms names one symbol; the API is the header's declarations.
    ("libva", "libva", "2.22.0", "va/va.h", f"{GH}/intel/libva/2.22.0/va/va.h", "va-header", None),
]

IDENT = r"[A-Za-z_][A-Za-z0-9_]*"


def strip_c_comments(text):
    text = re.sub(r"/\*.*?\*/", " ", text, flags=re.S)
    return re.sub(r"//[^\n]*", " ", text)


def parse(form, text):
    if form == "version-script":
        names = set()
        scope = None
        for line in text.splitlines():
            line = line.split("#", 1)[0].strip()
            if not line:
                continue
            if line.startswith("global:"):
                scope, line = "global", line[len("global:"):].strip()
            elif line.startswith("local:"):
                scope, line = "local", line[len("local:"):].strip()
            elif line.startswith("}"):
                scope = None
                continue
            if scope == "global":
                for tok in line.split(";"):
                    tok = tok.strip()
                    if re.fullmatch(IDENT, tok):
                        names.add(tok)
        return names
    if form == "list":
        return {l.strip() for l in text.splitlines() if re.fullmatch(IDENT, l.strip())}
    if form == "def":
        return set(re.findall(r"^\s*(XML_\w+)\s+@\d+", text, flags=re.M))
    text = strip_c_comments(text)
    if form == "zstd-header":
        return set(re.findall(r"ZSTDLIB_API\b[^;#{]*?\b(ZSTD_\w+)\s*\(", text))
    if form == "gmp-header":
        return set(re.findall(r"^#define\s+\w+\s+(__gmp[a-z]*_\w+)\s*$", text, flags=re.M))
    if form == "mpfr-header":
        return set(re.findall(r"__MPFR_DECLSPEC\b[^;#{]*?\b(mpfr_\w+)\s*\(", text))
    if form == "cap-header":
        return set(re.findall(r"^\s*extern\b[^;#{]*?\b(cap_\w+)\s*\(", text, flags=re.M))
    if form == "va-header":
        return set(re.findall(r"^[A-Za-z_][\w \t\*]*?\b(va[A-Z]\w*)\s*\(", text, flags=re.M))
    raise ValueError(form)


def fetch(url):
    req = urllib.request.Request(url, headers={"User-Agent": "waybill-spec-1685-probe"})
    with urllib.request.urlopen(req, timeout=120) as r:
        return r.read()


def main(out):
    os.makedirs(out, exist_ok=True)
    records = []
    for slug, project, tag, file, url, form, member in SOURCES:
        rec = {"slug": slug, "project": project, "tag": tag, "file": file, "url": url, "form": form}
        try:
            blob = fetch(url)
            if member:
                rec["tarball_sha256"] = hashlib.sha256(blob).hexdigest()
                with tarfile.open(fileobj=io.BytesIO(lzma.decompress(blob))) as t:
                    blob = t.extractfile(member).read()
            rec["sha256"] = hashlib.sha256(blob).hexdigest()
            names = sorted(parse(form, blob.decode("utf-8", "replace")))
        except Exception as e:  # recorded, never swallowed
            rec["deferred"] = f"fetch or parse failed: {type(e).__name__}: {e}"
            records.append(rec)
            continue
        rec["symbols"] = len(names)
        if len(names) < MIN_SYMBOLS:
            rec["deferred"] = f"parse yielded {len(names)} names (< {MIN_SYMBOLS}); form not parseable as expected"
        else:
            with open(os.path.join(out, f"{slug}.txt"), "w") as f:
                f.write("\n".join(names) + "\n")
        records.append(rec)
    with open(os.path.join(out, "sources.json"), "w") as f:
        json.dump(records, f, indent=1, sort_keys=True)
        f.write("\n")
    for r in records:
        print(f"{r['slug']:9} {r.get('symbols', '-'):>5} {r.get('deferred', '')}")


if __name__ == "__main__":
    main(sys.argv[1])
