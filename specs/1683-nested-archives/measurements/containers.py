"""Census of archive and compressed files in a tree (waybill spec 1683, #1530).

Usage: python3 -I -B containers.py <root> <out.json>

Every regular file (not a symlink) under the root is classified by its magic,
never its name:

- multi-member containers: tar (ustar, GNU or pax: "ustar" at offset 257),
  zip, 7z, and `ar` (recorded so it can be excluded: #1534);
- compressed streams: gzip, xz, zstd, bzip2, lz4, lzip. A stream is
  decompressed far enough to see whether it holds a tar.

For each container (and each compressed tar) it streams every member, without
extracting anything to disk, and records:
- path, size, format, compression;
- member count, uncompressed bytes, the largest member;
- nesting depth: a container inside a container is opened in turn, to depth 4;
- what the members are: ELF (by e_type), `ar`, nested containers by the same
  magics, and by name: pkg-config `.pc`, CMake package config and version
  files, `.dist-info/` files, headers, static libraries (`.a`), and the rest,
  with bytes per class;
- special members: symlinks, hard links, devices, FIFOs; and member names that
  are absolute or contain `..`.
- the seconds this process spent streaming it and its peak RSS so far.

zstd and lz4 have no Python standard-library decoder on the runner; the
`zstd` / `lz4` command-line tools decode them, when installed. Anything that
cannot be decoded is recorded as such.

A measuring script, not a model of a reader. Standard library only.
"""

import io
import json
import os
import re
import resource
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import zipfile
import bz2
import gzip
import lzma

MAX_DEPTH = 4

CMAKE_PKG = re.compile(r"(?:Config|-config)(?:Version|-version)?\.cmake$")
CMAKE_VERSION = re.compile(r"(?:ConfigVersion|-config-version)\.cmake$")
HEADER = re.compile(r"\.(?:h|hh|hpp|hxx|inc|inl|cuh)$", re.I)


def compression_of(head):
    if head[:2] == b"\x1f\x8b":
        return "gzip"
    if head[:6] == b"\xfd7zXZ\x00":
        return "xz"
    if head[:4] == b"\x28\xb5\x2f\xfd":
        return "zstd"
    if head[:3] == b"BZh" and head[3:4].isdigit():
        return "bzip2"
    if head[:4] == b"\x04\x22\x4d\x18":
        return "lz4"
    if head[:4] == b"LZIP":
        return "lzip"
    return None


def container_of(head):
    if len(head) >= 262 and head[257:262] == b"ustar":
        return "tar"
    if head[:4] in (b"PK\x03\x04", b"PK\x05\x06"):
        return "zip"
    if head[:6] == b"7z\xbc\xaf\x27\x1c":
        return "7z"
    if head[:8] in (b"!<arch>\n", b"!<thin>\n"):
        return "ar"
    return None


def decompressor(kind, raw):
    """A readable stream of the decompressed bytes, or None."""
    if kind == "gzip":
        return gzip.GzipFile(fileobj=raw)
    if kind == "xz":
        return lzma.LZMAFile(raw)
    if kind == "bzip2":
        return bz2.BZ2File(raw)
    tool = {"zstd": "zstd", "lz4": "lz4", "lzip": "lzip"}.get(kind)
    if tool and shutil.which(tool):
        return ToolStream(tool, raw)
    return None


class ToolStream(io.RawIOBase):
    """`<tool> -dc` over a stream, fed from a thread; `finish` drains and reaps it."""

    def __init__(self, tool, raw):
        import threading

        self.p = subprocess.Popen([tool, "-dc"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL)
        self.raw = raw

        def feed():
            try:
                while True:
                    b = raw.read(1 << 20)
                    if not b:
                        break
                    self.p.stdin.write(b)
            except (BrokenPipeError, ValueError):
                pass
            finally:
                try:
                    self.p.stdin.close()
                except (BrokenPipeError, ValueError):
                    pass

        self.t = threading.Thread(target=feed, daemon=True)
        self.t.start()

    def readable(self):
        return True

    def readinto(self, b):
        data = self.p.stdout.read(len(b))
        n = len(data)
        b[:n] = data
        return n

    def finish(self):
        while self.p.stdout.read(1 << 20):
            pass
        self.t.join()
        self.p.wait()


class Prepend(io.RawIOBase):
    def __init__(self, head, rest):
        self.head, self.rest = head, rest

    def readable(self):
        return True

    def readinto(self, b):
        if self.head:
            n = min(len(b), len(self.head))
            b[:n] = self.head[:n]
            self.head = self.head[n:]
            return n
        data = self.rest.read(len(b))
        n = len(data)
        b[:n] = data
        return n


def read_head(stream, n=1024):
    out = b""
    while len(out) < n:
        b = stream.read(n - len(out))
        if not b:
            break
        out += b
    return out


def member_class(name, head):
    c = container_of(head)
    if c == "ar":
        return "ar"
    if c:
        return "container:" + c
    k = compression_of(head)
    if k:
        return "compressed:" + k
    if head[:4] == b"\x7fELF":
        et = int.from_bytes(head[16:18], "little" if head[5:6] == b"\x01" else "big") if len(head) >= 18 else 0
        return {1: "elf:rel", 2: "elf:exec", 3: "elf:dyn"}.get(et, "elf:other")
    if "/.dist-info/" in "/" + name or re.search(r"\.dist-info/", name):
        return "dist-info"
    if name.endswith(".pc"):
        return "pkgconfig"
    if CMAKE_VERSION.search(name):
        return "cmake-version"
    if CMAKE_PKG.search(name):
        return "cmake-config"
    if HEADER.search(name):
        return "header"
    return "other"


def new_record(path, size, fmt, comp, depth):
    return {
        "path": path, "size": size, "format": fmt, "compression": comp, "depth": depth,
        "members": 0, "uncompressed_bytes": 0, "largest_member": 0,
        "classes": {}, "class_bytes": {}, "special": {}, "unsafe_names": 0,
        "nested": [], "error": None, "seconds": None, "peak_rss_kib": None,
    }


def note_member(rec, name, size, cls):
    rec["members"] += 1
    rec["uncompressed_bytes"] += size
    rec["largest_member"] = max(rec["largest_member"], size)
    rec["classes"][cls] = rec["classes"].get(cls, 0) + 1
    rec["class_bytes"][cls] = rec["class_bytes"].get(cls, 0) + size
    if name.startswith("/") or ".." in name.split("/"):
        rec["unsafe_names"] += 1


def open_nested(rec, name, head, rest, size, depth, out):
    """A member that is itself a container or a compressed stream."""
    stream = io.BufferedReader(Prepend(head, rest), 1 << 20)
    child = census_stream(f"{rec['path']}!/{name}", size, stream, head, depth + 1, out)
    if child is not None:
        rec["nested"].append(child["path"])


def census_tar(rec, stream, depth, out):
    with tarfile.open(fileobj=stream, mode="r|") as t:
        for m in t:
            if m.issym() or m.islnk() or m.ischr() or m.isblk() or m.isfifo():
                kind = "symlink" if m.issym() else "hardlink" if m.islnk() else "device-or-fifo"
                rec["special"][kind] = rec["special"].get(kind, 0) + 1
                continue
            if not m.isfile():
                continue
            f = t.extractfile(m)
            head = read_head(f)
            cls = member_class(m.name, head)
            note_member(rec, m.name, m.size, cls)
            if (cls.startswith("container:") or cls.startswith("compressed:")) and depth < MAX_DEPTH:
                open_nested(rec, m.name, head, f, m.size, depth, out)


def census_zip(rec, fileobj, depth, out):
    with zipfile.ZipFile(fileobj) as z:
        for info in z.infolist():
            if info.is_dir():
                continue
            if (info.external_attr >> 16) & 0o170000 == 0o120000:
                rec["special"]["symlink"] = rec["special"].get("symlink", 0) + 1
                continue
            with z.open(info) as f:
                head = read_head(f)
                cls = member_class(info.filename, head)
                note_member(rec, info.filename, info.file_size, cls)
                if (cls.startswith("container:") or cls.startswith("compressed:")) and depth < MAX_DEPTH:
                    open_nested(rec, info.filename, head, f, info.file_size, depth, out)


def census_stream(path, size, stream, head, depth, out):
    """Classify one stream; record it if it is a container or compressed."""
    comp = compression_of(head)
    fmt = container_of(head)
    if comp is None and fmt is None:
        return None
    t0 = time.monotonic()
    inner_tool = None
    if comp is not None:
        inner = decompressor(comp, stream)
        inner_tool = inner
        if inner is None:
            rec = new_record(path, size, "undecoded", comp, depth)
            rec["error"] = "no decoder"
            out.append(rec)
            return rec
        try:
            ihead = read_head(inner, 1024)
        except Exception as e:  # noqa: BLE001 - a census records every failure
            rec = new_record(path, size, "unreadable", comp, depth)
            rec["error"] = f"{type(e).__name__}: {e}"
            out.append(rec)
            getattr(inner, "finish", lambda: None)()
            return rec
        fmt = container_of(ihead)
        if fmt is None:
            rec = new_record(path, size, "single-file", comp, depth)
            rec["inner_class"] = member_class(path.rsplit("/", 1)[-1], ihead)
            out.append(rec)
            getattr(inner, "finish", lambda: None)()
            return rec
        stream = io.BufferedReader(Prepend(ihead, inner), 1 << 20)
    rec = new_record(path, size, fmt, comp, depth)
    out.append(rec)
    try:
        if fmt == "tar":
            census_tar(rec, stream, depth, out)
        elif fmt == "zip":
            with tempfile.TemporaryFile() as tmp:
                shutil.copyfileobj(stream, tmp, 1 << 20)
                tmp.seek(0)
                census_zip(rec, tmp, depth, out)
        # ar and 7z: recorded, not opened.
    except Exception as e:  # noqa: BLE001
        rec["error"] = f"{type(e).__name__}: {e}"
    finish = getattr(inner_tool, "finish", None) if comp is not None else None
    if finish:
        finish()
    rec["seconds"] = round(time.monotonic() - t0, 3)
    rec["peak_rss_kib"] = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return rec


def main():
    root, out_path = sys.argv[1:3]
    out = []
    files = 0
    for d, dirs, fs in os.walk(root):
        dirs.sort()
        for name in sorted(fs):
            p = os.path.join(d, name)
            if os.path.islink(p) or not os.path.isfile(p):
                continue
            files += 1
            rel = os.path.relpath(p, root)
            with open(p, "rb") as h:
                head = read_head(h)
                if compression_of(head) is None and container_of(head) is None:
                    continue
                h.seek(0)
                census_stream(rel, os.path.getsize(p), io.BufferedReader(h, 1 << 20), head, 1, out)
    summary = {"files": files, "records": len(out), "by_kind": {}, "member_classes": {}, "member_class_bytes": {},
               "depth": {}, "largest": None}
    for r in out:
        key = f"{r['format']}/{r['compression'] or 'none'}"
        summary["by_kind"][key] = summary["by_kind"].get(key, 0) + 1
        summary["depth"][str(r["depth"])] = summary["depth"].get(str(r["depth"]), 0) + 1
        for c, n in r["classes"].items():
            summary["member_classes"][c] = summary["member_classes"].get(c, 0) + n
        for c, n in r["class_bytes"].items():
            summary["member_class_bytes"][c] = summary["member_class_bytes"].get(c, 0) + n
    opened = [r for r in out if r["format"] in ("tar", "zip")]
    if opened:
        big = max(opened, key=lambda r: r["uncompressed_bytes"])
        summary["largest"] = {k: big[k] for k in ("path", "size", "format", "compression", "members",
                                                   "uncompressed_bytes", "seconds", "peak_rss_kib")}
    json.dump({"summary": summary, "records": out}, open(out_path, "w"), indent=1, sort_keys=True)
    print("```")
    print(json.dumps(summary, indent=1, sort_keys=True))
    print("```")
    print()
    print("| path | format | compression | depth | members | uncompressed | classes |")
    print("|---|---|---|---|---|---|---|")
    for r in sorted(out, key=lambda r: -r["uncompressed_bytes"])[:60]:
        top = ", ".join(f"{c} {n}" for c, n in sorted(r["classes"].items(), key=lambda x: -x[1])[:6])
        print(f"| `{r['path'][:120]}` | {r['format']} | {r['compression'] or ''} | {r['depth']} | {r['members']} "
              f"| {r['uncompressed_bytes']} | {top}{' ERROR ' + r['error'] if r['error'] else ''} |")


main()
