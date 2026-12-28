#!/usr/bin/env python3
"""Spec 2022: record what a local test run caught, so later cuts rest on data.

CI's history shows only what got past the local gate; nothing recorded what
the local gate itself caught. `make verify-local` calls this after its near
tests and after its gate (not after mutations, whose failures are
deliberate), with the nextest log of that step. It appends:

- one row per run to `runs.tsv`: date, commit, branch, step, tests run,
  failed;
- one row per failing test to `failures.tsv`: date, commit, branch, step,
  result (FAIL, TIMEOUT, SIGSEGV, ...), test id (`<binary> <test>`).

Both live in `$WAYBILL_TEST_LEDGER_DIR`, or `$XDG_STATE_HOME/waybill/test-ledger`
(`~/.local/state/waybill/test-ledger`), outside `target/` so `cargo clean`
keeps them.

    python3 -I scripts/verify/record-failures.py STEP NEXTEST_LOG [COMMIT [BRANCH]]

Exit 0 when recorded, 2 when the log has no nextest Summary line (a run
that never reached its summary is not recorded as a clean one).
"""
import datetime
import os
import re
import subprocess
import sys
from pathlib import Path

SUMMARY = re.compile(r"^\s+Summary \[\s*[\d.]+s\] (\d+) tests? run: (\d+) passed")
FAILED = re.compile(r", (\d+) failed")
RESULT = re.compile(r"^\s+(FAIL|TIMEOUT|LEAK-FAIL|ABORT|SIG[A-Z]+) \[\s*[\d.]+s\](?: \([\d/ ]+\))? (\S+) (\S+)\s*$")


def ledger_dir():
    d = os.environ.get("WAYBILL_TEST_LEDGER_DIR")
    if d:
        return Path(d)
    state = os.environ.get("XDG_STATE_HOME") or str(Path.home() / ".local" / "state")
    return Path(state) / "waybill" / "test-ledger"


def git(*args):
    r = subprocess.run(["git", *args], capture_output=True, text=True)
    return r.stdout.strip() if r.returncode == 0 else ""


def parse(text):
    """(tests run, failed, [(result, test id)]) from a nextest log, or None."""
    summary = None
    for line in text.splitlines():
        m = SUMMARY.match(line)
        if m:
            f = FAILED.search(line)
            summary = (int(m.group(1)), int(f.group(1)) if f else 0)
    if summary is None:
        return None
    seen, results = set(), []
    for line in text.splitlines():
        m = RESULT.match(line)
        if m:
            key = (m.group(1), f"{m.group(2)} {m.group(3)}")
            # nextest prints each failure inline and again in the summary.
            if key not in seen:
                seen.add(key)
                results.append(key)
    return summary[0], summary[1], results


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    step, log = sys.argv[1], Path(sys.argv[2])
    commit = sys.argv[3] if len(sys.argv) > 3 else git("rev-parse", "HEAD")
    branch = sys.argv[4] if len(sys.argv) > 4 else git("rev-parse", "--abbrev-ref", "HEAD")
    parsed = parse(log.read_text(errors="replace")) if log.is_file() else None
    if parsed is None:
        print(f"record-failures: no nextest Summary line in {log}; nothing recorded", file=sys.stderr)
        return 2
    run, failed, results = parsed
    d = ledger_dir()
    d.mkdir(parents=True, exist_ok=True)
    now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    with open(d / "runs.tsv", "a") as o:
        o.write(f"{now}\t{commit}\t{branch}\t{step}\t{run}\t{failed}\n")
    with open(d / "failures.tsv", "a") as o:
        for result, test in results:
            o.write(f"{now}\t{commit}\t{branch}\t{step}\t{result}\t{test}\n")
    print(f"record-failures: {step}: {run} run, {failed} failed, {len(results)} recorded in {d}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
