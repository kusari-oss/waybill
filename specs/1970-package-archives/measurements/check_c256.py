"""Spec 1970 (T001): the only change a committed document may show is
`crate_file` and `gem_file` joining every C256 `ran` list.

Usage: python3 -I -B check_c256.py <base-commit> <list-file>
       python3 -I -B check_c256.py --self-test

For each path in <list-file> (one per line, `path<TAB>suite`), compare
`git show <base>:<path>` with the working copy. In the working copy, every
`ran` list must contain exactly one `crate_file` and one `gem_file`; with
those two removed, the document must equal the base byte for byte.
"""
import re, subprocess, sys

RAN = re.compile(r'(ran(?:\\*)"\s*:\s*\[)([^\]]*)(\])')
TOKEN = re.compile(r'\\*"(crate_file|gem_file)\\*",?')


def strip(text):
    """Remove the two ids from every `ran` list; return (text, problems)."""
    problems = []

    def one(m):
        found = sorted(t.group(1) for t in TOKEN.finditer(m.group(2)))
        if found != ["crate_file", "gem_file"]:
            problems.append(f"ran list holds {found or 'neither id'}")
        return m.group(1) + TOKEN.sub("", m.group(2)) + m.group(3)

    out, n = RAN.subn(one, text)
    if n == 0:
        problems.append("no `ran` list")
    return out, problems


def check(base, branch):
    stripped, problems = strip(branch)
    if stripped != base:
        problems.append("differs from the base beyond the two ids")
    return problems


def self_test():
    base = '{"value":"{\\"deselected\\":[\\"cmake\\"],\\"ran\\":[\\"cargo\\",\\"conan\\",\\"gem\\",\\"x\\"]}","p":1}'
    good = base.replace('\\"conan\\",', '\\"conan\\",\\"crate_file\\",').replace('\\"gem\\",', '\\"gem\\",\\"gem_file\\",')
    assert check(base, good) == [], check(base, good)
    controls = {
        "a third id": good.replace('\\"x\\"', '\\"other_file\\",\\"x\\"'),
        "a property changed": good.replace('"p":1', '"p":2'),
        "deselected changed": good.replace('\\"cmake\\"', '\\"cargo\\"'),
        "an id missing": good.replace('\\"gem_file\\",', ''),
    }
    for name, doc in controls.items():
        assert check(base, doc), f"control not reported: {name}"
    print("self-test: 1 clean case passed, 4 controls reported")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test(); sys.exit(0)
    base_commit, listing = sys.argv[1], sys.argv[2]
    failures = 0
    paths = [line.split("\t")[0] for line in open(listing) if line.strip()]
    for path in paths:
        base = subprocess.run(["git", "show", f"{base_commit}:{path}"], capture_output=True, text=True, check=True).stdout
        branch = open(path).read()
        problems = check(base, branch)
        if problems:
            failures += 1
            print(f"FAIL {path}: {'; '.join(problems)}")
    print(f"{len(paths)} documents, {failures} with an unpredicted change")
    sys.exit(1 if failures else 0)
