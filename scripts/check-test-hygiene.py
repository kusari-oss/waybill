#!/usr/bin/env python3
"""Spec 2022 (US3): the integration tests cannot regrow the waste the audit removed.

Three rules over `waybill-cli/tests/**/*.rs` (not `tests/fixtures/`):

  repeat      A `for _ in A..B` loop, or a `SCANS`/`REPEATS`/`RUNS` constant:
              a repeated scan of one input. Determinism is checked once per
              fixture family (`scan_determinism.rs`, spec 2022 D1); a golden
              helper scans once (D2).
  host-path   A string literal naming a path under a real home directory
              (`/Users/<name>/`, `/home/<name>/`): a test reads only what it
              builds or the fixtures directory holds; one under a single
              developer's home checks nothing anywhere else (spec 2022 FR-003).
  silent-skip A `#[test]` without `#[ignore]` that reads an environment
              variable and returns early: it reports a pass having checked
              nothing. Mark it `#[ignore = "<reason>"]` (D5).

Exceptions are listed in `waybill-cli/tests/test-hygiene.allowlist`, one per
line: `<rule>\t<file>[:<max>]\t<reason>`. For `repeat`, `<max>` caps a
constant's value. An entry that no longer matches anything fails too, so the
list only shrinks.

    python3 -I scripts/check-test-hygiene.py [ROOT]

Exit 0 when clean, 1 with one line per finding.
"""
import re
import sys
from pathlib import Path

PLACEHOLDER_HOMES = {"user", "runner", "x", "me", "someone", "alice", "bob", "dev", "example", "name", "you", "u", "test"}
REPEAT_LOOP = re.compile(r"\bfor\s+_\s+in\s+(\(?\s*)?[0-9A-Za-z_]+\s*\.\.")
REPEAT_CONST = re.compile(r"\bconst\s+(SCANS|REPEATS|RUNS)\s*:\s*usize\s*=\s*(\d+)")
HOST_PATH = re.compile(r'"[^"\n]*?/(Users|home)/([A-Za-z0-9._-]+)/')
ENV_READ = re.compile(r"env::var(?:_os)?\(\s*\"([A-Z0-9_]+)\"")


def load_allowlist(path):
    out = {}
    if not path.is_file():
        return out
    for n, line in enumerate(path.read_text().splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) < 3 or not parts[2].strip():
            sys.exit(f"{path}:{n}: want <rule>\\t<file>[:<max>]\\t<reason>")
        rule, target = parts[0], parts[1]
        file, cap = target, ""
        if rule == "repeat" and ":" in target:
            file, _, cap = target.partition(":")
        out[(rule, file)] = {"cap": int(cap) if cap else None, "line": n, "used": False}
    return out


def test_fns(text):
    """(name, ignored, body) for each `#[test]` fn, by brace matching."""
    lines = text.split("\n")
    i = 0
    while i < len(lines):
        if lines[i].strip() == "#[test]":
            j = i + 1
            ignored = False
            while j < len(lines) and lines[j].strip().startswith("#["):
                ignored |= lines[j].strip().startswith("#[ignore")
                j += 1
            m = re.match(r"\s*(?:pub\s+)?(?:async\s+)?fn\s+([a-z0-9_]+)", lines[j] if j < len(lines) else "")
            if not m:
                i += 1
                continue
            depth, k, body = 0, j, []
            started = False
            while k < len(lines):
                body.append(lines[k])
                depth += lines[k].count("{") - lines[k].count("}")
                started |= "{" in lines[k]
                if started and depth <= 0:
                    break
                k += 1
            yield m.group(1), ignored, body
            i = k
        i += 1


def silent_skips(text):
    for name, ignored, body in test_fns(text):
        if ignored:
            continue
        for n, line in enumerate(body):
            m = ENV_READ.search(line)
            if not m:
                continue
            window = "\n".join(body[n:n + 8])
            if re.search(r"\breturn\b\s*(;|None|Ok\(\(\)\))", window):
                yield name, m.group(1)
                break


def main():
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent
    tests = root / "waybill-cli/tests"
    allow = load_allowlist(tests / "test-hygiene.allowlist")
    findings = []

    def allowed(rule, rel, value=None):
        e = allow.get((rule, rel))
        if e is None:
            return False
        e["used"] = True
        return e["cap"] is None or value is None or value <= e["cap"]

    for p in sorted(tests.rglob("*.rs")):
        if "fixtures" in p.relative_to(tests).parts:
            continue
        rel = str(p.relative_to(tests))
        text = p.read_text(errors="replace")
        for n, line in enumerate(text.split("\n"), 1):
            if line.lstrip().startswith("//"):
                continue
            m = REPEAT_CONST.search(line)
            if m and not allowed("repeat", rel, int(m.group(2))):
                findings.append(f"repeat\t{rel}:{n}\tconst {m.group(1)} = {m.group(2)}")
            elif not m and REPEAT_LOOP.search(line) and not allowed("repeat", rel):
                findings.append(f"repeat\t{rel}:{n}\t{line.strip()}")
            h = HOST_PATH.search(line)
            if h and h.group(2).lower() not in PLACEHOLDER_HOMES and not h.group(2).startswith("waybill") and not allowed("host-path", rel):
                findings.append(f"host-path\t{rel}:{n}\t{line.strip()[:120]}")
        for name, var in silent_skips(text):
            if not allowed("silent-skip", f"{rel}::{name}") and not allowed("silent-skip", rel):
                findings.append(f"silent-skip\t{rel}::{name}\treads {var} and returns without #[ignore]")

    for (rule, file), e in sorted(allow.items()):
        if not e["used"]:
            findings.append(f"stale-allowlist\t{rule}\t{file}\tmatches nothing; remove line {e['line']}")
    for f in findings:
        print(f)
    if findings:
        print(f"check-test-hygiene: {len(findings)} finding(s); see the docstring of scripts/check-test-hygiene.py", file=sys.stderr)
        return 1
    print("check-test-hygiene: clean")
    return 0


if __name__ == "__main__":
    sys.exit(main())
