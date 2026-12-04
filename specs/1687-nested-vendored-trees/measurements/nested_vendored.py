"""Vendored trees nested inside other vendored trees (waybill #1534 follow-up).

Usage: python3 -I -B nested_vendored.py <root> <out.json>

For every ELF file, and every member of every `!<arch>` archive, under
<root>: the embedded source paths (the same SRC and VENDOR rules as
`archives.py`), and for each path the full chain of vendored directories
it passes through, in order (`/third_party/grpc/.../third_party/boringssl-
with-bazel/` gives ["grpc", "boringssl-with-bazel"]). Records chains of
length >= 2, with counts and one example path per chain and file. Also
records every printable string mentioning BoringSSL or an OpenSSL version
banner, verbatim, so identity and version evidence can be read, not
inferred. Reads files only; runs nothing.
"""

import collections
import datetime
import hashlib
import json
import os
import re
import sys

SRC = re.compile(rb"(/[A-Za-z0-9._+@~-]+(?:/[A-Za-z0-9._+@~-]+)+\.(?:c|cc|cpp|cxx|c\+\+|h|hh|hpp|hxx|hip|cu|cuh|inc|def|cl|s|S))(?::\d+)?$")
# Lookahead, so consecutive vendored directories each match.
VENDOR = re.compile(r"(?=/(?:third_party|third-party|thirdparty|3rdparty|external|extern|vendor)/([A-Za-z0-9._+-]+)/)")
PRINTABLE = re.compile(rb"[\x20-\x7e]{6,}")
IDENT = re.compile(rb"BoringSSL|boringssl|OpenSSL [0-9][0-9a-z.]*|OPENSSL_VERSION")


def sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def members(data):
    pos, longnames = 8, b""
    while pos + 60 <= len(data):
        hdr = data[pos:pos + 60]
        if hdr[58:60] != b"`\n":
            return
        raw = hdr[0:16].rstrip(b" ")
        size = int(hdr[48:58].strip() or b"0")
        body = pos + 60
        if body + size > len(data):
            return
        name, off, n, skip = raw, body, size, False
        if raw in (b"/", b"/SYM64/", b"/SYM64") or raw.startswith(b"__.SYMDEF"):
            skip = True
        elif raw == b"//":
            longnames, skip = data[body:body + size], True
        elif raw.startswith(b"#1/"):
            ln = int(raw[3:])
            name, off, n = data[body:body + ln].rstrip(b"\0"), body + ln, size - ln
        elif raw.startswith(b"/") and raw[1:].isdigit():
            i = int(raw[1:])
            end = longnames.find(b"/\n", i)
            name = longnames[i:end if end >= 0 else len(longnames)]
        else:
            name = raw.rstrip(b"/")
        if not skip:
            yield name.decode("utf-8", "replace"), data[off:off + n]
        pos = body + size + (size & 1)


def inspect(data):
    chains = collections.Counter()
    example = {}
    ident = set()
    for m in PRINTABLE.finditer(data):
        s = m.group(0)
        for i in IDENT.finditer(s):
            ident.add(s[max(0, i.start() - 40):i.end() + 80].decode("ascii", "replace"))
        src = SRC.search(s.strip())
        if not src:
            continue
        p = src.group(1).decode("ascii", "replace")
        chain = tuple(VENDOR.findall(p))
        if len(chain) >= 2:
            chains[chain] += 1
            example.setdefault(chain, p)
    return chains, example, ident


def main(root, out):
    records = []
    elf_files = archives = 0
    for d, dirs, fs in os.walk(root, followlinks=False):
        dirs.sort()
        for f in sorted(fs):
            p = os.path.join(d, f)
            if os.path.islink(p) or not os.path.isfile(p):
                continue
            with open(p, "rb") as fh:
                head = fh.read(8)
            if head[:4] == b"\x7fELF":
                elf_files += 1
                data = open(p, "rb").read()
                units = [(None, data)]
            elif head == b"!<arch>\n":
                archives += 1
                data = open(p, "rb").read()
                units = list(members(data))
            else:
                continue
            for member, blob in units:
                chains, example, ident = inspect(blob)
                if chains or ident:
                    records.append({
                        "path": os.path.relpath(p, root),
                        "member": member,
                        "chains": [{"chain": list(c), "count": n, "example": example[c]} for c, n in chains.most_common()],
                        "identity_strings": sorted(ident)[:20],
                    })
    summary = collections.Counter()
    files_by_chain = collections.defaultdict(set)
    for r in records:
        for c in r["chains"]:
            summary[tuple(c["chain"])] += c["count"]
            files_by_chain[tuple(c["chain"])].add(r["path"])
    res = {
        "date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "probe_sha256": sha256(os.path.abspath(__file__)),
        "elf_files": elf_files,
        "archives": archives,
        "chains": [{"chain": list(c), "paths": n, "files": sorted(files_by_chain[c])} for c, n in summary.most_common()],
        "records": records,
    }
    with open(out, "w") as f:
        json.dump(res, f, indent=1, sort_keys=True)
        f.write("\n")
    print(f"ELF files {elf_files}, archives {archives}, records {len(records)}")
    for c, n in summary.most_common(30):
        print(f"{' > '.join(c)}: {n} paths in {len(files_by_chain[c])} files: {sorted(files_by_chain[c])[:6]}")
    idents = collections.Counter(s for r in records for s in r["identity_strings"])
    print("identity strings (top 15):")
    for s, n in idents.most_common(15):
        print(f"  {n} x {s!r}")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
