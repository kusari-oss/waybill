"""Census of compressed clang offload bundles (`CCOB`) in a tree (waybill spec 1684, #1808).

Usage: python3 -I -B ccob.py <root> <out.json>

For every regular file (not a symlink) under the root:
- a file starting with `CCOB` is a standalone compressed bundle;
- an ELF64 little-endian file's `.hip_fatbin` and `__CLANG_OFFLOAD_BUNDLE__*`
  sections (found with `readelf -SW`) are walked for every bundle they hold,
  compressed (`CCOB`) or not (`__CLANG_OFFLOAD_BUNDLE__`), so a section with
  several concatenated bundles is counted as such.

For each compressed bundle it records the header (version, method, declared
total and uncompressed sizes, hash), decodes the payload (zstd with the
`zstd` command-line tool, streamed; zlib with the standard library), and
records:
- the decoded size and whether it equals the declared uncompressed size;
- the decoded bundle's entries (target triples) and device targets;
- which reading of the header hash, if any, matches the decoded bytes
  (MD5 low or high 8 bytes, either byte order);
- the decode wall time, and the children's peak RSS so far.

A measuring script, not a model of a reader. Standard library plus `readelf`
and `zstd`.
"""

import hashlib
import json
import os
import re
import resource
import struct
import subprocess
import sys
import time
import zlib

PLAIN = b"__CLANG_OFFLOAD_BUNDLE__"
CCOB = b"CCOB"
HEAD_BYTES = 1 << 20


def parse_bundle(data):
    """Entries of an uncompressed bundle at data[0], and where it ends."""
    if data[:24] != PLAIN or len(data) < 32:
        return None
    (n,) = struct.unpack_from("<Q", data, 24)
    off, entries, end = 32, [], 32
    for _ in range(min(n, 4096)):
        if off + 24 > len(data):
            return {"entries": entries, "truncated": True, "end": None, "count": n}
        eoff, esize, tlen = struct.unpack_from("<QQQ", data, off)
        off += 24
        if off + tlen > len(data):
            return {"entries": entries, "truncated": True, "end": None, "count": n}
        triple = data[off : off + tlen].decode("utf-8", "replace")
        off += tlen
        entries.append(triple)
        end = max(end, eoff + esize)
    return {"entries": entries, "truncated": False, "end": max(end, off), "count": n}


def targets_of(entries):
    out = set()
    for t in entries:
        if t.startswith("host-"):
            continue
        if "--" in t:
            out.add(t.split("--", 1)[1])
        else:
            out.add(t)
    return sorted(out)


def parse_ccob(data):
    if data[:4] != CCOB or len(data) < 8:
        return None
    version, method = struct.unpack_from("<HH", data, 4)
    h = {"version": version, "method": method}
    if version == 1 and len(data) >= 20:
        h["uncompressed_size"] = struct.unpack_from("<I", data, 8)[0]
        h["hash"] = data[12:20]
        h["header_len"] = 20
    elif version == 2 and len(data) >= 24:
        h["total_size"], h["uncompressed_size"] = struct.unpack_from("<II", data, 8)
        h["hash"] = data[16:24]
        h["header_len"] = 24
    elif version >= 3 and len(data) >= 32:
        h["total_size"], h["uncompressed_size"] = struct.unpack_from("<QQ", data, 8)
        h["hash"] = data[24:32]
        h["header_len"] = 32
    else:
        return None
    return h


def hash_rule(header_hash, md5):
    rules = {
        "md5-low-le": md5[:8],
        "md5-low-be": md5[:8][::-1],
        "md5-high-le": md5[8:],
        "md5-high-be": md5[8:][::-1],
    }
    return [name for name, v in rules.items() if v == header_hash] or ["none"]


def zstd_frame(payload):
    """Window size and declared content size from a zstd frame header."""
    if payload[:4] != b"\x28\xb5\x2f\xfd" or len(payload) < 6:
        return {"frame": "not-zstd"}
    fhd = payload[4]
    fcs_flag, single = fhd >> 6, (fhd >> 5) & 1
    dict_flag = fhd & 3
    pos = 5
    window = None
    if not single:
        wd = payload[pos]
        pos += 1
        log = 10 + (wd >> 3)
        base = 1 << log
        window = base + (base // 8) * (wd & 7)
    pos += [0, 1, 2, 4][dict_flag]
    size = {0: 1 if single else 0, 1: 2, 2: 4, 3: 8}[fcs_flag]
    fcs = None
    if size:
        fcs = int.from_bytes(payload[pos : pos + size], "little") + (256 if size == 2 else 0)
    if single:
        window = fcs
    return {"frame": "zstd", "single_segment": bool(single), "window": window, "content_size": fcs}


def decode(payload, method):
    """Stream-decode `payload`; return (head bytes, decoded size, md5, seconds, error)."""
    t0 = time.monotonic()
    md5 = hashlib.md5()
    head = bytearray()
    size = 0
    err = None

    def take(chunk):
        nonlocal size
        size += len(chunk)
        md5.update(chunk)
        if len(head) < HEAD_BYTES:
            head.extend(chunk[: HEAD_BYTES - len(head)])

    if method == 1:
        p = subprocess.Popen(["zstd", "-dc"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        import threading

        def feed():
            try:
                p.stdin.write(payload)
            except BrokenPipeError:
                pass
            finally:
                try:
                    p.stdin.close()
                except BrokenPipeError:
                    pass

        t = threading.Thread(target=feed, daemon=True)
        t.start()
        while True:
            chunk = p.stdout.read(1 << 20)
            if not chunk:
                break
            take(chunk)
        t.join()
        rc = p.wait()
        if rc != 0:
            err = "zstd exit %d: %s" % (rc, p.stderr.read().decode("utf-8", "replace").strip()[:200])
    elif method == 0:
        try:
            d = zlib.decompressobj()
            for i in range(0, len(payload), 1 << 20):
                take(d.decompress(payload[i : i + (1 << 20)]))
            take(d.flush())
        except zlib.error as e:
            err = "zlib: %s" % e
    else:
        err = "unknown method %d" % method
    return bytes(head), size, md5.digest(), round(time.monotonic() - t0, 3), err


def compressed_record(where, path, section, index, data):
    h = parse_ccob(data)
    rec = {"where": where, "path": path, "section": section, "index": index}
    if h is None:
        rec["error"] = "bad header"
        return rec, None
    total = h.get("total_size")
    payload = data[h["header_len"] : total if total else len(data)]
    frame = zstd_frame(payload) if h["method"] == 1 else {}
    head, size, md5, seconds, err = decode(payload, h["method"])
    decoded = parse_bundle(head) if not err else None
    rec.update(
        version=h["version"],
        method=h["method"],
        total_size=total,
        declared_uncompressed=h["uncompressed_size"],
        compressed_payload=len(payload),
        decoded_size=size if not err else None,
        size_matches=(size == h["uncompressed_size"]) if not err else None,
        hash_rule=hash_rule(h["hash"], md5) if not err else None,
        seconds=seconds,
        peak_child_rss_kib=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss,
        error=err,
        frame=frame,
        decoded_is_bundle=decoded is not None,
        decoded_truncated=decoded["truncated"] if decoded else None,
        entries=decoded["entries"] if decoded else None,
        targets=targets_of(decoded["entries"]) if decoded else None,
    )
    return rec, total


def sections(path):
    out = subprocess.run(["readelf", "-SW", path], capture_output=True, text=True).stdout
    found = []
    for line in out.splitlines():
        m = re.match(r"\s*\[\s*\d+\]\s+(\S+)\s+\S+\s+[0-9a-f]+\s+([0-9a-f]+)\s+([0-9a-f]+)", line)
        if m and (m.group(1) == ".hip_fatbin" or m.group(1).startswith("__CLANG_OFFLOAD_BUNDLE__")):
            found.append((m.group(1), int(m.group(2), 16), int(m.group(3), 16)))
    return found


def walk_section(path, name, data, out, shapes):
    """Every bundle in a section, in order; record the section's shape."""
    pos, index, shape = 0, 0, []
    while pos < len(data):
        if data[pos : pos + 4] == CCOB:
            rec, total = compressed_record("section", path, name, index, data[pos:])
            out.append(rec)
            shape.append("ccob")
            if not total:
                break
            pos += total
        elif data[pos : pos + 24] == PLAIN:
            b = parse_bundle(data[pos:])
            shape.append("plain")
            if not b or b["end"] is None:
                break
            pos += b["end"]
        else:
            nxt = [i for i in (data.find(CCOB, pos), data.find(PLAIN, pos)) if i >= 0]
            if not nxt:
                if any(data[pos:]):
                    shape.append("trailing-bytes")
                break
            gap = min(nxt) - pos
            if any(data[pos : pos + gap]):
                shape.append("gap")
            pos = min(nxt)
        index += 1
    shapes[",".join(shape)] = shapes.get(",".join(shape), 0) + 1


def main():
    root, out_path = sys.argv[1:3]
    records, shapes = [], {}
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
                head = h.read(64)
            if head[:4] == CCOB:
                with open(p, "rb") as h:
                    rec, _ = compressed_record("file", rel, None, 0, h.read())
                records.append(rec)
            elif head[:4] == b"\x7fELF" and len(head) >= 6 and head[4] == 2 and head[5] == 1:
                secs = sections(p)
                if secs:
                    with open(p, "rb") as h:
                        for sname, off, size in secs:
                            h.seek(off)
                            walk_section(rel, sname, h.read(size), records, shapes)

    ok = [r for r in records if r.get("error") is None and r.get("decoded_is_bundle")]
    summary = {
        "files": files,
        "compressed_bundles": len(records),
        "by_where": {w: sum(1 for r in records if r["where"] == w) for w in ("file", "section")},
        "by_version_method": {},
        "decoded_as_bundle": len(ok),
        "size_mismatch": sum(1 for r in records if r.get("size_matches") is False),
        "errors": sorted({r["error"] for r in records if r.get("error")}),
        "hash_rules": {},
        "section_shapes": shapes,
        "targets": {},
        "entries_per_bundle": {},
        "largest_declared_uncompressed": max((r.get("declared_uncompressed") or 0 for r in records), default=0),
        "largest_decoded": max((r.get("decoded_size") or 0 for r in records), default=0),
        "largest_compressed_payload": max((r.get("compressed_payload") or 0 for r in records), default=0),
        "max_decode_seconds": max((r.get("seconds") or 0 for r in records), default=0),
        "total_decode_seconds": round(sum(r.get("seconds") or 0 for r in records), 3),
        "peak_child_rss_kib": resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss,
        "max_window": max(((r.get("frame") or {}).get("window") or 0 for r in records), default=0),
        "windows_over_128mib": sum(1 for r in records if ((r.get("frame") or {}).get("window") or 0) > (128 << 20)),
        "single_segment": sum(1 for r in records if (r.get("frame") or {}).get("single_segment")),
        "content_size_absent": sum(1 for r in records if (r.get("frame") or {}).get("frame") == "zstd" and (r.get("frame") or {}).get("content_size") is None),
        "content_size_mismatch": sum(1 for r in records if (r.get("frame") or {}).get("content_size") not in (None, r.get("declared_uncompressed"))),
    }
    for r in records:
        k = "v%s/m%s" % (r.get("version"), r.get("method"))
        summary["by_version_method"][k] = summary["by_version_method"].get(k, 0) + 1
        for rule in r.get("hash_rule") or []:
            summary["hash_rules"][rule] = summary["hash_rules"].get(rule, 0) + 1
        for t in r.get("targets") or []:
            summary["targets"][t] = summary["targets"].get(t, 0) + 1
        n = str(len(r.get("entries") or []))
        summary["entries_per_bundle"][n] = summary["entries_per_bundle"].get(n, 0) + 1
    biggest = max(records, key=lambda r: r.get("decoded_size") or 0, default=None)
    if biggest:
        summary["largest"] = {k: biggest.get(k) for k in ("where", "path", "section", "compressed_payload", "decoded_size", "seconds")}
    json.dump({"summary": summary, "records": records}, open(out_path, "w"), indent=1, sort_keys=True)
    print("```")
    print(json.dumps(summary, indent=1, sort_keys=True))
    print("```")


main()
