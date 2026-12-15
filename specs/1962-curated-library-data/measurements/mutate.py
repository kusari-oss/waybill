"""Spec 1962 T031: mutations at the decision points of the identity corpus.

The practice since spec 1961: only decision points run by default, a
survivor is reported from the subset with no whole-workspace re-run, and
the run happens after the PR opens, alongside CI and the corpus. Name ids
to run others. `--check` only verifies every anchor is unique.

    python3 -I -B specs/1962-curated-library-data/measurements/mutate.py [--check] [ids...]
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import tempfile

ID = "waybill-cli/src/scan_fs/binary/identity/"
MOD = ID + "mod.rs"
DEC = ID + "decode.rs"
REC = ID + "record.rs"
VS = "waybill-cli/src/scan_fs/binary/version_strings.rs"
ENT = "waybill-cli/src/scan_fs/binary/entry.rs"
BLD = "waybill-cli/src/generate/cyclonedx/builder.rs"

MUTATIONS = [
    # Layering and its refusals.
    ("l1", "a duplicate slug accepted", [(MOD, "                if !seen.insert(e.slug.as_str()) {", "                if seen.insert(e.slug.as_str()) && false {")]),
    ("l2", "a prefix that begins another accepted", [(MOD, "                if a.1.starts_with(b.1) || b.1.starts_with(a.1) {", "                if a.1 == b.1 {")]),
    ("l3", "a sample at the wrong version accepted", [(MOD, "                } else if !found.iter().any(|(_, v)| *v == sample.version) {", "                } else if false {")]),
    ("l4", "a sample naming another entry accepted", [(MOD, "found.iter().find(|(slug, _)| *slug != lib.slug())", "found.iter().find(|_| false)")]),
    ("l5", "an override reported as an addition", [(MOD, "                if was.is_some() {", "                if was.is_none() {")]),
    ("l6", "a skipped entry not recorded", [(DEC, "                layer.skipped.push(Skipped { slug: s, source: source.to_string(), reason });", "                let _ = (s, reason);")]),
    # The engine reading entries.
    ("e1", "zlib's leading space ignored", [(VS, "    let class = library.boundary();\n    if library.leading_space() {", "    let class = library.boundary();\n    if false {")]),
    ("e2", "expat's terminator ignored", [(VS, "        Terminator::Nul => (tail.get(v.len()) == Some(&0)).then_some(v),", "        Terminator::Nul => Some(v),")]),
    ("e3", "the dispatch reads the wrong byte", [(VS, "    let first = *window.first()?;", "    let first = *window.get(1)?;")]),
    ("e4", "no symbol anchors", [(MOD, "        self.anchor_symbols.binary_search_by(|s| s.as_str().cmp(name)).is_ok()", "        { let _ = name; false }")]),
    # The data in use.
    ("d1", "the cache and --corpus-rev ignored", [(MOD, "    if corpus.is_none() && sources.is_empty() {", "    if sources.is_empty() {")]),
    ("d2", "an unusable cache refuses", [(MOD, "            Err(reason) => {\n                fallback(&reason);\n                Ok(None)\n            }\n        },", "            Err(reason) => return Err(reason),\n        },")]),
    ("d3", "--corpus-rev changes current.json", [(MOD, "    store_commit(root, &endpoints, &commit)?;\n    Ok(commit)", "    store_commit(root, &endpoints, &commit)?;\n    cache::write_current(root, &cache::Current { commit: commit.sha.clone(), date: commit.date.clone(), fetched_at: String::new() })?;\n    Ok(commit)")]),
    ("d4", "--offline fetches an uncached commit", [(MOD, "            None if offline => {", "            None if false => {")]),
    # The records.
    ("r1", "records written under the switch", [(REC, "    crate::version::stated() != crate::version::PLACEHOLDER", "    true")]),
    ("r2", "C333 on corpus identifications too", [(ENT, "        extra_annotations: m\n            .library\n            .origin()", "        extra_annotations: Some(m.library.origin().unwrap_or(\"local:000000000000\"))")]),
    ("r3", "C333 a CycloneDX property too", [(BLD, "            if key == crate::scan_fs::binary::identity::record::SOURCE_KEY {", "            if false {")]),
    # The staleness note.
    ("s1", "0 does not turn the note off", [(MOD, "    (threshold > 0 && age > threshold).then(|| {", "    (age > threshold).then(|| {")]),
    ("s2", "the default never notes", [(MOD, ".and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(90);", ".and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(1_000_000);")]),
]

DECISION_POINTS = [m[0] for m in MUTATIONS]

SUBSET_ARGS = ['--lib', '--bins', '--test', 'identity_corpus', '--test', 'identity_snapshot_check', '--test', 'version_string_boundary', '--test', 'version_string_anchored', '--test', 'version_string_static', '--test', 'library_identity', '--test', 'self_scan_guards', '--test', 'cdx_regression', '--test', 'spdx_regression', '--test', 'spdx3_regression']


def run_suite(full=False):
    cmd = ["cargo", "nextest", "run", "--workspace", "--no-fail-fast", "--color", "never"]
    if not full:
        cmd += SUBSET_ARGS
    p = subprocess.run(cmd, capture_output=True, text=True)
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^\s+(?:FAIL|SIGABRT|SIGSEGV) \[[^\]]+\] \([^)]*\) (\S+ \S+)\s*$", out, re.M)))
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    # Any parenthesised note after "passed": nextest writes "(N slow)",
    # "(N leaky)" or both; the first runner read only "slow", so a summary
    # with a leaky test parsed as no failure (found at spec 1959 T017).
    counts = re.findall(r"tests? run: (\d+) passed(?: \([^)]*\))?, (\d+) failed", out)
    compiled = "error[" not in out and "could not compile" not in out
    return compiled, failed, (summary[-1] if summary else ""), (int(counts[-1][1]) if counts else 0)


def main():
    args = sys.argv[1:]
    if args[:1] == ["--check"]:
        bad = 0
        for mid, what, edits in MUTATIONS:
            for f, old, _ in edits:
                n = open(f).read().count(old)
                if n != 1:
                    print(f"({mid}) {what}: {f} anchor found {n} times")
                    bad += 1
        print(f"{len(MUTATIONS)} mutations, {bad} bad anchors")
        return 1 if bad else 0
    wanted = set(args) or set(DECISION_POINTS)
    backup_dir = tempfile.mkdtemp(prefix="s1962-mutate-")
    print("subset:", " ".join(SUBSET_ARGS), flush=True)
    rows = []
    for mid, what, edits in MUTATIONS:
        if wanted and mid not in wanted:
            continue
        files = sorted({f for f, _, _ in edits})
        sources = {f: open(f).read() for f in files}
        if any(sources[f].count(old) != 1 for f, old, _ in edits):
            print(f"({mid}) {what}: ANCHOR NOT UNIQUE", flush=True)
            rows.append((mid, "ANCHOR NOT UNIQUE"))
            continue
        backups = {}
        for f in files:
            backups[f] = os.path.join(backup_dir, f.replace("/", "_"))
            shutil.copyfile(f, backups[f])
        mutated = dict(sources)
        for f, old, new in edits:
            mutated[f] = mutated[f].replace(old, new)
        for f in files:
            open(f, "w").write(mutated[f])
        try:
            compiled, failed, summary, n_failed = run_suite()
        finally:
            for f in files:
                shutil.copyfile(backups[f], f)
                assert filecmp.cmp(backups[f], f, shallow=False), f"{f} not restored"
        verdict = "killed" if n_failed > 0 else ("killed (did not compile)" if not compiled else "SURVIVED")
        rows.append((mid, verdict))
        print(f"({mid}) {what}: {verdict}; {summary}", flush=True)
        for t in failed[:15]:
            print("     ", t, flush=True)
    compiled, failed, summary, n_failed = run_suite()
    print(f"restored tree: {summary} (failed {n_failed})")
    survivors = [r for r in rows if not r[1].startswith("killed")]
    print(f"{len(rows) - len(survivors)} of {len(rows)} mutations killed")
    return 1 if survivors or n_failed else 0


if __name__ == "__main__":
    sys.exit(main())
