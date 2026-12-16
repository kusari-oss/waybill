"""Spec 1965 T013 (research R5): what reading ELF `.symtab` global and weak
definitions costs the binary tier.

    python3 -I -B symtab_cost.py <waybill binary> <root> <runs per arm>

Arms, alternated so drift hits both: `off` (WAYBILL_PROBE_1965_SYMTAB=off,
no `.symtab` read) and `always` (the default). Archives are not opened
(`--archive-max-bytes 0`), so exactly one binary-tier timing line is
written per run; anything else is an error. Per run: the wall time, and the
timing line's worker_parse_ms (where scan.rs reads the table),
prepare_wall_ms, symbols_ms and symtab_files (files whose `.symtab` held
definitions: the positive control, 0 under `off`).

The root must hold ELF files with a `.symtab` and no package database, so
the binary tier reads them (claimed files are never read).
"""

import os
import re
import statistics
import subprocess
import sys
import tempfile
import time

FIELDS = ("worker_parse_ms", "prepare_wall_ms", "symbols_ms", "symtab_files")


def run(binary, root, arm, out):
    env = dict(os.environ, RUST_LOG="info", NO_COLOR="1")
    if arm == "off":
        env["WAYBILL_PROBE_1965_SYMTAB"] = "off"
    else:
        env.pop("WAYBILL_PROBE_1965_SYMTAB", None)
    t = time.perf_counter()
    p = subprocess.run([binary, "--offline", "sbom", "scan", "--path", root, "--format", "cyclonedx-json",
                        "--output", f"cyclonedx-json={out}", "--file-inventory=off", "--archive-max-bytes", "0"],
                       env=env, capture_output=True, text=True)
    wall = (time.perf_counter() - t) * 1000
    if p.returncode != 0:
        sys.exit(f"scan failed ({arm}): {p.stderr[-2000:]}")
    lines = [re.sub(r"\x1b\[[0-9;]*m", "", l) for l in p.stderr.splitlines() if "binary tier timing" in l]
    if len(lines) != 1:
        sys.exit(f"expected one binary tier timing line, got {len(lines)}")
    row = {"wall_ms": round(wall)}
    for f in FIELDS:
        m = re.search(rf"\b{f}=(\d+)", lines[0])
        row[f] = int(m.group(1)) if m else None
    return row


def main():
    binary, root, runs = sys.argv[1], sys.argv[2], int(sys.argv[3])
    rows = {"off": [], "always": []}
    with tempfile.TemporaryDirectory() as d:
        out = os.path.join(d, "o.json")
        for _ in range(runs):
            for arm in ("off", "always"):
                rows[arm].append(run(binary, root, arm, out))
    cols = ("wall_ms",) + FIELDS
    print("arm\trun\t" + "\t".join(cols))
    for arm, rs in rows.items():
        for i, r in enumerate(rs, 1):
            print(f"{arm}\t{i}\t" + "\t".join(str(r[c]) for c in cols))
    print("\narm\tstat\t" + "\t".join(cols))
    for arm, rs in rows.items():
        for name, fn in (("min", min), ("median", statistics.median), ("max", max)):
            print(f"{arm}\t{name}\t" + "\t".join(str(fn(r[c] for r in rs)) for c in cols))


if __name__ == "__main__":
    main()
