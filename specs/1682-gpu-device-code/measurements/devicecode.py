#!/usr/bin/env python3
"""GPU device code in an installed tree (waybill spec 1682, #1533).

    python3 -I -B devicecode.py <tree> <out.json>

Ground truth from file bytes and `readelf -SW`; waybill is not run or
modelled. Regular files only (symlinks are spec 1681's concern).

(a) Every file's kind, by magic:
    - `elf`;
    - `bitcode` (`BC\\xC0\\xDE`) and `bitcode-wrapper` (0x0B17C0DE, little-endian);
    - `offload-bundle` (`__CLANG_OFFLOAD_BUNDLE__`);
    - `offload-bundle-compressed` (`CCOB`);
    - `other`.
    For ELF, it records:
    - e_machine, e_type and e_flags;
    - for EM_AMDGPU (224), the raw EF_AMDGPU_MACH value (e_flags & 0xff);
    - the target string the file carries (`amdgcn-amd-amdhsa--gfx…`, as the
      AMDGPU note metadata spells it).
    The mapping from MACH value to target is derived from the data, not
    from a table typed in here.
(b) Every offload bundle's entries: triple, offset and size. For a
    compressed bundle, the header fields: version, method, sizes.
(c) Host ELF files (not EM_AMDGPU or EM_CUDA) with a `.hip_fatbin` or
    `__CLANG_OFFLOAD_BUNDLE__*` section: the section, its size, and the
    bundle it holds (entries, or compressed header).
(d) Every LLVM bitcode file's target triple as `llvm-bcanalyzer -dump` prints
    its MODULE_CODE_TRIPLE record (ground truth; the bitstream container does
    not depend on the LLVM version that wrote the IR, where `llvm-dis` does),
    and as `llvm-dis` prints it; `null` when the tool is not on the runner.
    Every ELF's EI_ABIVERSION.
(e) Every `CTestTestfile.cmake`: the device-code paths, or their directories,
    that it names.
Plus counts by kind, by extension and by directory (first two path segments).
"""
import collections
import glob
import json
import os
import re
import struct
import subprocess
import sys

EM_AMDGPU, EM_CUDA = 224, 190
TARGET_RE = re.compile(rb"amdgcn-amd-amdhsa--(gfx[0-9a-z]+(?::[a-z+\-]+)*)")
NV_RE = re.compile(rb"(sm_[0-9]+[a-z]?)")


def kind_of(head):
    if head[:4] == b"\x7fELF":
        return "elf"
    if head[:4] == b"BC\xc0\xde":
        return "bitcode"
    if head[:4] == b"\xde\xc0\x17\x0b":
        return "bitcode-wrapper"
    if head[:24] == b"__CLANG_OFFLOAD_BUNDLE__":
        return "offload-bundle"
    if head[:4] == b"CCOB":
        return "offload-bundle-compressed"
    return "other"


def parse_bundle(data):
    """Entries of an uncompressed bundle starting at data[0]."""
    if data[:24] != b"__CLANG_OFFLOAD_BUNDLE__" or len(data) < 32:
        return None
    (n,) = struct.unpack_from("<Q", data, 24)
    off, entries = 32, []
    for _ in range(min(n, 4096)):
        if off + 24 > len(data):
            return {"entries": entries, "truncated": True}
        eoff, esize, tlen = struct.unpack_from("<QQQ", data, off)
        off += 24
        triple = data[off : off + tlen].decode("utf-8", "replace")
        off += tlen
        entries.append({"triple": triple, "offset": eoff, "size": esize})
    return {"entries": entries, "truncated": False}


def parse_ccob(data):
    """Header facts of a compressed bundle (`CCOB`): version, method, sizes."""
    if data[:4] != b"CCOB" or len(data) < 8:
        return None
    version, method = struct.unpack_from("<HH", data, 4)
    out = {"version": version, "method": method}
    if version == 1 and len(data) >= 24:
        out["uncompressed_size"], out["hash"] = struct.unpack_from("<IQ", data, 8)[0], data[12:20].hex()
    elif version == 2 and len(data) >= 24:
        out["total_size"], out["uncompressed_size"] = struct.unpack_from("<II", data, 8)
    elif version >= 3 and len(data) >= 32:
        out["total_size"], out["uncompressed_size"] = struct.unpack_from("<QQ", data, 8)
    return out


def elf_header(data):
    if len(data) < 64 or data[4] != 2 or data[5] != 1:  # ELF64 little-endian only
        return None
    e_type, e_machine = struct.unpack_from("<HH", data, 16)
    (e_flags,) = struct.unpack_from("<I", data, 48)
    return e_type, e_machine, e_flags


def sections(path):
    out = subprocess.run(["readelf", "-SW", path], capture_output=True, text=True).stdout
    found = []
    for line in out.splitlines():
        m = re.match(r"\s*\[\s*\d+\]\s+(\S+)\s+\S+\s+[0-9a-f]+\s+([0-9a-f]+)\s+([0-9a-f]+)", line)
        if m and (m.group(1) == ".hip_fatbin" or m.group(1).startswith("__CLANG_OFFLOAD_BUNDLE__")):
            found.append((m.group(1), int(m.group(2), 16), int(m.group(3), 16)))
    return found


def llvm_dis():
    found = sorted(glob.glob("/usr/lib/llvm-*/bin/llvm-dis")) or [p for p in ("/usr/bin/llvm-dis",) if os.path.exists(p)]
    return found[-1] if found else None


def bcanalyzer():
    found = sorted(glob.glob("/usr/lib/llvm-*/bin/llvm-bcanalyzer"))
    return found[-1] if found else None


def bcanalyzer_triple(tool, path):
    """The first `<TRIPLE .../> record string = '...'` line of the dump."""
    if not tool:
        return None
    proc = subprocess.Popen([tool, "-dump", path], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, errors="replace")
    found = ""
    for line in proc.stdout:
        if "<TRIPLE" in line:
            m = re.search(r"record string = '([^']*)'", line)
            if m:
                found = m.group(1)
            else:
                ops = [int(x) for x in re.findall(r"\bop\d+=(-?\d+)", line)]
                found = "".join(chr(o) for o in ops if 0 < o < 128) if ops else "<no ops: " + line.strip()[:120] + ">"
            break
    proc.kill()
    proc.wait()
    return found


def bitcode_triple(tool, path):
    if not tool:
        return None
    r = subprocess.run([tool, "-o", "-", path], capture_output=True, text=True)
    m = re.search(r'^target triple = "([^"]*)"', r.stdout, re.M)
    return m.group(1) if m else ("<llvm-dis failed>" if r.returncode else "")


def main():
    root, out_path = os.path.realpath(sys.argv[1]), sys.argv[2]
    tool = llvm_dis()
    bca = bcanalyzer()
    ctest_files = []
    files, by_kind, by_ext, by_dir = {}, collections.Counter(), collections.Counter(), collections.Counter()
    mach_to_target = collections.defaultdict(collections.Counter)
    for dirpath, _dirs, names in os.walk(root, followlinks=False):
        for name in names:
            p = os.path.join(dirpath, name)
            if os.path.islink(p) or not os.path.isfile(p):
                continue
            rel = os.path.relpath(p, root)
            if name == "CTestTestfile.cmake":
                ctest_files.append(rel)
            try:
                with open(p, "rb") as f:
                    head = f.read(64)
            except OSError:
                continue
            kind = kind_of(head)
            ext = os.path.splitext(name)[1] or "(none)"
            directory = "/".join(rel.split("/")[:2])
            rec = {"kind": kind, "size": os.path.getsize(p)}
            interesting = kind != "other" or ext in (".hsaco", ".co", ".bc", ".hipfb", ".dat", ".cubin", ".fatbin")
            if kind == "elf":
                hdr = elf_header(head)
                if hdr:
                    e_type, e_machine, e_flags = hdr
                    rec.update({"e_type": e_type, "e_machine": e_machine, "e_flags": e_flags, "abi_version": head[8]})
                    if e_machine in (EM_AMDGPU, EM_CUDA):
                        data = open(p, "rb").read()
                        if e_machine == EM_AMDGPU:
                            rec["mach"] = e_flags & 0xFF
                            targets = sorted({m.decode() for m in TARGET_RE.findall(data)})
                            rec["targets"] = targets
                            for t in targets:
                                mach_to_target[rec["mach"]][t.split(":")[0]] += 1
                        else:
                            rec["targets"] = sorted({m.decode() for m in NV_RE.findall(data[:65536])})
                        rec["device"] = True
                    else:
                        secs = sections(p)
                        if secs:
                            data = open(p, "rb").read()
                            emb = []
                            for sname, off, size in secs:
                                blob = data[off : off + size]
                                emb.append({"section": sname, "size": size, "bundle": parse_bundle(blob), "compressed": parse_ccob(blob)})
                            rec["embedded"] = emb
                            interesting = True
            elif kind in ("offload-bundle", "offload-bundle-compressed"):
                data = open(p, "rb").read()
                rec["bundle"] = parse_bundle(data) if kind == "offload-bundle" else None
                rec["compressed"] = parse_ccob(data) if kind == "offload-bundle-compressed" else None
            elif kind in ("bitcode", "bitcode-wrapper"):
                data = open(p, "rb").read(1 << 20)
                rec["targets"] = sorted({m.decode() for m in TARGET_RE.findall(data)})
                rec["llvm_dis_triple"] = bitcode_triple(tool, p)
                rec["bcanalyzer_triple"] = bcanalyzer_triple(bca, p)
                rec["triples_seen"] = sorted({m.decode() for m in re.findall(rb"(amdgcn-amd-amdhsa|nvptx64-nvidia-cuda|x86_64-[a-z-]+linux-gnu)", data)})
            if interesting:
                files[rel] = rec
                by_kind[kind] += 1
                by_ext[(ext, kind)] += 1
                by_dir[(directory, kind)] += 1
    device_paths = [k for k, r in files.items() if r.get("device") or r["kind"] != "elf" and r["kind"] != "other"]
    ctest_refs = {}
    for rel in ctest_files:
        text = open(os.path.join(root, rel), errors="replace").read()
        hits = sorted({p for p in device_paths if p in text or ("/" in os.path.dirname(p) and os.path.dirname(p) in text)})
        ctest_refs[rel] = hits
    json.dump(
        {"files": files, "mach_to_target": {str(k): dict(v) for k, v in mach_to_target.items()},
         "llvm_dis": tool, "llvm_bcanalyzer": bca, "ctest_refs": ctest_refs},
        open(out_path, "w"), indent=1, sort_keys=True,
    )
    dev = [r for r in files.values() if r.get("device")]
    emb = [r for r in files.values() if r.get("embedded")]
    print("## GPU device code census (spec 1682)\n")
    print(f"- kinds (recorded files): {dict(sorted(by_kind.items()))}")
    print(f"- device ELF: {len(dev)} (AMDGPU {sum(1 for r in dev if r['e_machine'] == EM_AMDGPU)}, CUDA {sum(1 for r in dev if r['e_machine'] == EM_CUDA)})")
    print(f"- extension x kind: {dict(sorted((f'{e} {k}', n) for (e, k), n in by_ext.items()))}")
    print(f"- MACH -> target (from the files): {dict(sorted((hex(int(k)), v) for k, v in json.load(open(out_path))['mach_to_target'].items()))}")
    print(f"- host ELF with embedded device code: {len(emb)}, total section bytes {sum(e['size'] for r in emb for e in r['embedded'])}")
    bct = collections.Counter(r.get("llvm_dis_triple") for r in files.values() if r["kind"].startswith("bitcode"))
    print(f"- llvm-dis: {tool}; bitcode triples: {dict(bct)}")
    bca_t = collections.Counter(r.get("bcanalyzer_triple") for r in files.values() if r["kind"].startswith("bitcode"))
    print(f"- llvm-bcanalyzer: {bca}; bitcode triples: {dict(bca_t)}")
    print(f"- ELF EI_ABIVERSION of device ELF: {dict(collections.Counter(r['abi_version'] for r in dev))}")
    print(f"- CTestTestfile.cmake files: {len(ctest_files)}; naming device code: {sum(1 for v in ctest_refs.values() if v)} ({sum(len(v) for v in ctest_refs.values())} paths)")
    print(f"- top directories: {by_dir.most_common(20)}")


if __name__ == "__main__":
    main()
