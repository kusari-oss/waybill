#!/usr/bin/env python3
"""The documents a branch may have left stale: a report, never a failure.

    python3 -I scripts/verify/doc-impact.py BASE_REF REPORT [REPO]

Compares the working tree with BASE_REF. It lists:

- each line of a Markdown document, under its section heading, that names
  something the branch changes:
  - a changed file: its path; its basename, when no other tracked file has
    it; and its stem when that has a `-` or `_` and is as rare
    (`make verify-local` names `scripts/verify-local.sh`);
  - on a changed line, an environment variable, a workflow input or a
    `long = "..."` CLI flag, when the branch changes how many lines name it;
  - a workflow input whose definition the branch changes;
  - a name the branch removed from every file outside Markdown, marked
    `gone`.
  Lines the branch already edits are left out. History, not kept current,
  is not searched: `specs/`, `CHANGELOG.md`, `docs/development/spec-notes.md`,
  `docs/audits/`, `docs/design/`, `docs/research/`, `docs/migration/`,
  `.claude/`, `.specify/templates/` (HISTORY), and any path containing
  `/fixtures/`;
- a change outside Markdown with no edit to `docs/development/spec-notes.md`
  (CLAUDE.md: each spec adds its note there);
- a change to a file a spec governs, without an edit to that spec's
  `spec.md`. A governing spec records each change to its files as a dated
  amendment, which must hold to, or amend, every one of its decisions.

The last line printed is the summary. Exit 0 whatever it finds, 2 on error.
"""
import os
import re
import subprocess
import sys
from collections import OrderedDict

SPEC_NOTES = "docs/development/spec-notes.md"
# A file pattern, and the spec whose amendments record each change to it.
GOVERNED = [
    (re.compile(r"^scripts/(verify-local\.sh|verify-pr\.sh|pre-pr\.sh|verify/)"),
     "specs/2014-verify-automation/spec.md"),
]
ENV = re.compile(r"\b[A-Z][A-Z0-9]+(?:_[A-Z0-9]+)+\b")
WAYBILL_ENV = re.compile(r"\bWAYBILL_[A-Z0-9_]+\b")
FLAG = re.compile(r'\blong\s*=\s*"([a-z][a-z0-9-]+)"')
INPUT_REF = re.compile(r"\binputs\.([a-z][a-z0-9_]*)")
DISPATCH = re.compile(r"(?:^|\s)-f\s+([a-z][a-z0-9_]*)=")
KEBAB = re.compile(r"\b[a-z][a-z0-9]*(?:-[a-z0-9]+)+\b")


def git(repo, *args):
    r = subprocess.run(["git", "-C", repo] + list(args), stdout=subprocess.PIPE,
                       stderr=subprocess.PIPE, universal_newlines=True)
    if r.returncode != 0:
        sys.exit("doc-impact: git %s: %s" % (" ".join(args), r.stderr.strip()))
    return r.stdout


def is_doc(p):
    return p.endswith(".md")


# History, dated records and tooling templates: not kept current, so not read.
HISTORY = ("specs/", "docs/audits/", "docs/design/", "docs/research/", "docs/migration/",
           ".claude/", ".specify/templates/", "CHANGELOG.md", SPEC_NOTES)


def searched(p):
    return is_doc(p) and not p.startswith(HISTORY) and "/fixtures/" not in p


def shell_like(p):
    """A file whose all-capitals names are environment variables."""
    b = os.path.basename(p)
    return b == "Makefile" or "." not in b or b.endswith((".sh", ".yml", ".yaml", ".toml"))


def changed_lines(repo, base, paths):
    """{path: ({head line number: added text}, {base line number: removed text})}."""
    out = {}
    if not paths:
        return out
    diff = git(repo, "diff", "-U0", "--no-color", "--no-ext-diff", base, "--", *paths)
    path = old = None
    n = o = left_old = left_new = 0
    for line in diff.splitlines():
        if left_old or left_new:
            if line.startswith("+"):
                out[path][0][n] = line[1:]
                n += 1
                left_new -= 1
            elif line.startswith("-"):
                out[path][1][o] = line[1:]
                o += 1
                left_old -= 1
            continue
        if line.startswith("--- "):
            old = line[6:] if line.startswith("--- a/") else None
        elif line.startswith("+++ "):
            path = line[6:] if line.startswith("+++ b/") else old
            out.setdefault(path, ({}, {}))
        elif line.startswith("@@"):
            m = re.match(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", line)
            o = int(m.group(1))
            left_old = int(m.group(2)) if m.group(2) is not None else 1
            n = int(m.group(3))
            left_new = int(m.group(4)) if m.group(4) is not None else 1
    return out


def workflow_inputs(text):
    """{input name: (first line, last line)} of each `inputs:` block."""
    found, lines = {}, text.splitlines()
    for i, line in enumerate(lines):
        m = re.match(r"^(\s*)inputs:\s*$", line)
        if not m:
            continue
        indent, cur = len(m.group(1)), None
        for j in range(i + 1, len(lines)):
            s = lines[j]
            if not s.strip():
                continue
            ind = len(s) - len(s.lstrip())
            if ind <= indent:
                break
            k = re.match(r"^\s*([a-z][a-z0-9_]*):\s*$", s)
            if k and ind == indent + 2:
                cur = k.group(1)
                found[cur] = (j + 1, j + 1)
            elif cur:
                found[cur] = (found[cur][0], j + 1)
    return found


def show(repo, rev, path):
    r = subprocess.run(["git", "-C", repo, "show", "%s:%s" % (rev, path)],
                       stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                       universal_newlines=True)
    return r.stdout if r.returncode == 0 else ""


def read(repo, path):
    try:
        with open(os.path.join(repo, path), encoding="utf-8") as f:
            return f.read()
    except (OSError, UnicodeDecodeError):
        return ""


def main():
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    base, report = sys.argv[1], sys.argv[2]
    repo = sys.argv[3] if len(sys.argv) == 4 else "."
    base = git(repo, "rev-parse", "--verify", base + "^{commit}").strip()
    changed = [p for p in git(repo, "diff", "--name-only", "--no-renames", base).splitlines() if p]
    code = [p for p in changed if not is_doc(p)]
    tracked = git(repo, "ls-files").splitlines()
    basenames, stems = {}, {}
    for p in tracked + git(repo, "ls-tree", "-r", "--name-only", base).splitlines():
        b = os.path.basename(p)
        basenames.setdefault(b, set()).add(p)
        stems.setdefault(os.path.splitext(b)[0], set()).add(p)

    # name -> why it is a name (shown in the report).
    names = OrderedDict()
    for p in code:
        names[p] = "changed file"
        b = os.path.basename(p)
        if b != p and len(basenames.get(b, ())) == 1:
            names[b] = "changed file"
        # `make verify-local` names scripts/verify-local.sh.
        stem = os.path.splitext(b)[0]
        if stem != b and re.search(r"[-_]", stem) and len(stems.get(stem, ())) == 1:
            names[stem] = "changed file"
    diffs = changed_lines(repo, base, code)
    removed = set()
    for p in code:
        added, gone = diffs.get(p, ({}, {}))
        counts = {}
        for side, texts in ((1, added.values()), (-1, gone.values())):
            for t in texts:
                found = WAYBILL_ENV.findall(t)
                if shell_like(p):
                    found += ENV.findall(t)
                found += ["--" + f for f in FLAG.findall(t)]
                found += INPUT_REF.findall(t) + DISPATCH.findall(t)
                for f in set(found):
                    counts[f] = counts.get(f, 0) + side * found.count(f)
                if side < 0:
                    removed |= set(found) | set(KEBAB.findall(t))
        # A name an edited line only carries along (as many times before as
        # after) is not one the branch changes.
        for f in sorted(counts):
            if counts[f]:
                names.setdefault(f, "changed line")
        if p.startswith(".github/workflows/") and p.endswith((".yml", ".yaml")):
            for rev_text, lines in ((read(repo, p), added), (show(repo, base, p), gone)):
                for name, (lo, hi) in workflow_inputs(rev_text).items():
                    if any(lo <= n <= hi for n in lines):
                        names.setdefault(name, "workflow input")

    # A removed name that no non-Markdown file has any more.
    gone_names = set()
    for n in sorted(removed):
        r = subprocess.run(["git", "-C", repo, "grep", "-q", "-w", "-F", "-e", n, "--", ".", ":!*.md"],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if r.returncode == 1:
            gone_names.add(n)
            names.setdefault(n, "removed")

    docs = sorted(p for p in tracked if searched(p))
    doc_edits = changed_lines(repo, base, [p for p in docs if p in changed])
    pats = [(n, re.compile(r"(?<![\w-])" + re.escape(n) + r"(?![\w-])")) for n in names]
    hits = OrderedDict()  # (doc, section) -> [(line number, text, [names])]
    for d in docs:
        edited = set(doc_edits.get(d, ({}, {}))[0])
        section, fence = "(top)", False
        for i, line in enumerate(read(repo, d).splitlines(), 1):
            if line.lstrip().startswith("```"):
                fence = not fence
            elif not fence and line.startswith("#"):
                section = line.lstrip("#").strip()
            if i in edited:
                continue
            named = [n for n, rx in pats if rx.search(line)]
            if named:
                hits.setdefault((d, section), []).append((i, line.strip(), named))

    out = ["doc-impact: HEAD's working tree against %s" % base[:9],
           "%d changed file(s), %d outside Markdown; %d name(s) searched in %d document(s)"
           % (len(changed), len(code), len(names), len(docs))]
    for why in ("changed file", "changed line", "workflow input", "removed"):
        these = [n + (" (gone)" if n in gone_names else "") for n, w in names.items() if w == why]
        if these:
            out.append("  %s: %s" % (why, ", ".join(these)))
    out.append("")
    for (d, section), rows in hits.items():
        out.append('%s § "%s"' % (d, section))
        for i, text, named in rows:
            tags = ", ".join(n + (" (gone)" if n in gone_names else "") for n in named)
            out.append("  %d: %s  [%s]" % (i, text[:200], tags))
        out.append("")
    notes = []
    if code and SPEC_NOTES not in changed:
        notes.append("no %s entry, and %d file(s) outside Markdown changed" % (SPEC_NOTES, len(code)))
    for rx, spec in GOVERNED:
        mine = [p for p in code if rx.search(p)]
        if not mine:
            continue
        if spec in changed:
            notes.append("%s governs %s; it is edited: check the amendment against all its "
                         "decisions, requirements and out-of-scope lines" % (spec, ", ".join(mine)))
        else:
            notes.append("%s governs %s and is not edited: add a dated amendment, after reading "
                         "all its decisions, requirements and out-of-scope lines" % (spec, ", ".join(mine)))
    out += ["NOTE " + n for n in notes]
    sections = len(hits)
    lines = sum(len(r) for r in hits.values())
    summary = ("%d section(s), %d line(s) in %d of %d document(s) name %d of %d changed name(s); %d note(s)"
               % (sections, lines, len({d for d, _ in hits}), len(docs),
                  len({n for rows in hits.values() for _, _, ns in rows for n in ns}), len(names),
                  len(notes)))
    out.append(summary)
    with open(report, "w", encoding="utf-8") as f:
        f.write("\n".join(out) + "\n")
    print(summary)


if __name__ == "__main__":
    main()
