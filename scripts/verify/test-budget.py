#!/usr/bin/env python3
"""Spec 2022 (US3, FR-006): no integration test, and no test file, grows past its time budget.

Reads nextest's per-test lines (`PASS [  1.234s] (n/N) waybill::it <file>::<test>`)
from a log, such as `target/gate/prepr.log` after the gate, and fails when:

  * an `it` test takes more than DEFAULT_TEST_S, or
  * an `it` test file's tests together take more than DEFAULT_FILE_S,

unless `waybill-cli/tests/time-budget.tsv` lists it with a higher ceiling.
Its lines are `<kind>\t<name>\t<ceiling_s>\t<measured_s>\t<date>\t<why>`, where
kind is `test` (`<file>::<test>`) or `file` (`<file>`). A ceiling is the
measured time × 1.5; raising one is a commit that states the new measurement.

    python3 -I scripts/verify/test-budget.py LOG [BUDGET_TSV]

Exit 0 within budget, 1 with one line per breach, 2 when the log holds no
`it` test line (a check that read nothing passed nothing).
"""
import re
import sys
from collections import defaultdict
from pathlib import Path

DEFAULT_TEST_S = 5.0
DEFAULT_FILE_S = 20.0
LINE = re.compile(r"^\s+(?:PASS|SLOW|LEAK)[^\[]*\[\s*([0-9.]+)s\]\s+\(\s*\d+/\d+\)\s+waybill::it\s+([A-Za-z0-9_]+)::(\S+)\s*$")


def load_budget(path):
    out = {}
    if not path.is_file():
        return out
    for n, line in enumerate(path.read_text().splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) < 6 or parts[0] not in ("test", "file") or not parts[5].strip():
            sys.exit(f"{path}:{n}: want <kind>\\t<name>\\t<ceiling_s>\\t<measured_s>\\t<date>\\t<why>")
        out[(parts[0], parts[1])] = float(parts[2])
    return out


def breaches(log_text, budget):
    tests = {}
    files = defaultdict(float)
    for line in log_text.splitlines():
        m = LINE.match(line)
        if m:
            secs, file, test = float(m.group(1)), m.group(2), m.group(3)
            tests[f"{file}::{test}"] = secs
            files[file] += secs
    out = []
    for name, secs in sorted(tests.items()):
        cap = budget.get(("test", name), DEFAULT_TEST_S)
        if secs > cap:
            out.append(f"test\t{name}\t{secs:.1f} s > {cap:.1f} s")
    for name, secs in sorted(files.items()):
        cap = budget.get(("file", name), DEFAULT_FILE_S)
        if secs > cap:
            out.append(f"file\t{name}\t{secs:.1f} s > {cap:.1f} s")
    return len(tests), out


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    log = Path(sys.argv[1])
    root = Path(__file__).resolve().parents[2]
    budget_path = Path(sys.argv[2]) if len(sys.argv) > 2 else root / "waybill-cli/tests/time-budget.tsv"
    n, out = breaches(log.read_text(errors="replace"), load_budget(budget_path))
    if n == 0:
        print(f"test-budget: no `waybill::it` test line in {log}", file=sys.stderr)
        return 2
    for line in out:
        print(line)
    if out:
        print(f"test-budget: {len(out)} over budget of {n} tests; see {budget_path}", file=sys.stderr)
        return 1
    print(f"test-budget: {n} tests within budget")
    return 0


if __name__ == "__main__":
    sys.exit(main())
