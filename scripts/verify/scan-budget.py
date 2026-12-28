#!/usr/bin/env python3
"""Spec 2022 (US3, FR-006): no integration test runs waybill more often than its budget.

A test's wall time varies up to 4.4x between identical runs of the suite, which
is contention-bound (after.md), so time cannot be a test's budget. The number
of times it runs waybill can. A debug `waybill` run by a nextest test appends
the test's name to `$WAYBILL_INVOCATION_COUNT_DIR/<run>.log`
(`record_invocation` in `waybill-cli/src/main.rs`; `.cargo/config.toml` sets
the directory to `target/invocation-count`).

This script reads the newest such log and fails when an `it` test ran waybill
more than DEFAULT_MAX times, unless `waybill-cli/tests/scan-budget.tsv`
(`<file>::<test>\\t<max>\\t<reason>`) allows more. An entry the run no longer
needs, because the test is gone or is now within the default, fails too, so
the list only shrinks.

    python3 -I scripts/verify/scan-budget.py COUNT_DIR [BUDGET_TSV]

Exit 0 within budget, 1 with one line per finding, 2 when there is no log or
no `it` test in it (a check that read nothing passed nothing).
"""
import sys
from collections import Counter
from pathlib import Path

DEFAULT_MAX = 6
PREFIX = "waybill::it$"


def load_budget(path):
    out = {}
    if not path.is_file():
        return out
    for n, line in enumerate(path.read_text().splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) < 3 or not parts[1].isdigit() or not parts[2].strip():
            sys.exit(f"{path}:{n}: want <file>::<test>\\t<max>\\t<reason>")
        out[parts[0]] = int(parts[1])
    return out


def findings(counts, budget):
    out = []
    for test, n in sorted(counts.items()):
        cap = budget.get(test, DEFAULT_MAX)
        if n > cap:
            out.append(f"over\t{test}\truns waybill {n} times > {cap}")
    for test, cap in sorted(budget.items()):
        n = counts.get(test)
        if n is None:
            out.append(f"stale\t{test}\tnot run; remove its line")
        elif n <= DEFAULT_MAX:
            out.append(f"stale\t{test}\truns waybill {n} times, within the default {DEFAULT_MAX}; remove its line")
    return out


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    logs = sorted(Path(sys.argv[1]).glob("*.log"), key=lambda p: p.stat().st_mtime)
    root = Path(__file__).resolve().parents[2]
    budget_path = Path(sys.argv[2]) if len(sys.argv) > 2 else root / "waybill-cli/tests/scan-budget.tsv"
    if not logs:
        print(f"scan-budget: no invocation log in {sys.argv[1]}", file=sys.stderr)
        return 2
    counts = Counter(
        line[len(PREFIX):] for line in logs[-1].read_text().splitlines() if line.startswith(PREFIX)
    )
    if not counts:
        print(f"scan-budget: no `waybill::it` test in {logs[-1]}", file=sys.stderr)
        return 2
    out = findings(counts, load_budget(budget_path))
    for line in out:
        print(line)
    if out:
        print(f"scan-budget: {len(out)} finding(s) over {len(counts)} tests; see {budget_path}", file=sys.stderr)
        return 1
    print(f"scan-budget: {len(counts)} tests, {sum(counts.values())} waybill runs, within budget")
    return 0


if __name__ == "__main__":
    sys.exit(main())
