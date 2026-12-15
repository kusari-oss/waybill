"""Spec 1961 R3/R4: what Go's function table (pclntab) says about crypto packages.

Finds the Go 1.20+ pcHeader by its magic (0xFFFFFFF1, little-endian), checks
its fields, reads the function-name table (funcnameOffset..cuOffset) and lists
the packages of every name under crypto/ or golang.org/x/crypto/.

    python3 -I -B probe.py BINARY...
"""
import re
import struct
import sys

# Magic -> (Go releases, has textStart). runtime/symtab.go: Go 1.16 added the
# header with a separate function-name table; 1.18 added textStart; 1.20
# changed only the magic.
MAGICS = {
    b"\xf1\xff\xff\xff\x00\x00": ("1.20+", True),
    b"\xf0\xff\xff\xff\x00\x00": ("1.18-1.19", True),
    b"\xfa\xff\xff\xff\x00\x00": ("1.16-1.17", False),
}
CRYPTO = re.compile(rb"^(?:vendor/)?(crypto/|golang\.org/x/crypto/)")


def headers(data):
    for magic, (release, has_text) in MAGICS.items():
        start = 0
        while True:
            i = data.find(magic, start)
            if i < 0:
                break
            start = i + 1
            min_lc, ptr = data[i + 6], data[i + 7]
            if ptr not in (4, 8) or min_lc not in (1, 2, 4):
                continue
            n = 8 if has_text else 7
            fields = struct.unpack_from("<" + ("Q" if ptr == 8 else "I") * n, data, i + 8)
            nfunc, nfiles = fields[0], fields[1]
            fname, cu, ftab, pctab, pcln = fields[-5:]
            if not (0 < fname < cu < ftab < pctab <= pcln) or i + pcln > len(data) or nfunc <= 0:
                continue
            yield i, nfunc, data[i + fname : i + cu], release


def packages(name):
    # "crypto/internal/fips140/sha256.(*Digest).Write" -> "crypto/internal/fips140/sha256"
    head, _, tail = name.rpartition("/")
    pkg_tail = tail.split(".", 1)[0]
    return (head + "/" + pkg_tail) if head else pkg_tail


for path in sys.argv[1:]:
    data = open(path, "rb").read()
    found = list(headers(data))
    if not found:
        print(f"{path}: no pcHeader found")
        continue
    off, nfunc, names, release = found[0]
    crypto = sorted({packages(n.decode()) for n in names.split(b"\0") if n and CRYPTO.match(n)})
    print(f"{path}: Go {release} pcHeader at {off:#x} (of {len(found)} candidate(s)), {nfunc} funcs, crypto packages {len(crypto)}")
    for c in crypto:
        print("   ", c)
