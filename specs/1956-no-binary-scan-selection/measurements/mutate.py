"""Spec 1956 T014 (SC-004): mutations of the new logic only.

The removal rule, where the removals apply, the refusal and tag expansion
consulting it, the default set, the go_binary registration, and the C153
values test. Spec 1955's runner, with one change (practice since
2026-12-14): the subset is selected at build time (`--lib --bins --test ...`),
not with `-E`, so a mutation does not relink every integration test.
A mutation that survives the subset is run against the whole workspace.

    python3 -I -B specs/1956-no-binary-scan-selection/measurements/mutate.py [ids...]
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import tempfile

SEL = "waybill-cli/src/scan_fs/catalog/selection.rs"
PDB = "waybill-cli/src/scan_fs/package_db/mod.rs"
DOC = "docs/reference/sbom-format-mapping.md"

MUTATIONS = [
    ("m1", "go mode does not remove go_binary", [
        (SEL, "        if id == ReaderId::GO_BINARY && self.go_binary_off {", "        if id == ReaderId::GO_BINARY && self.binary_tier_off {")]),
    ("m2", "the removals are not applied after --catalogers terms", [
        (SEL, "        selected.retain(|id| flags.removes(*id).is_none());\n        Ok(Selection { default, selected })", "        Ok(Selection { default, selected })")]),
    ("m3", "a term adding a removed cataloger back is not refused", [
        (SEL, "                        if let Some(flag) = flags.withholds(cataloger) {", "                        if let Some(flag) = flags.kept_out_by(cataloger) {")]),
    ("m4", "a tag adds a removed cataloger back", [
        (SEL, "            carriers.into_iter().filter(|c| flags.withholds(**c).is_none()).map(|c| c.id()).collect(),", "            carriers.into_iter().filter(|c| flags.kept_out_by(**c).is_none()).map(|c| c.id()).collect(),")]),
    ("m5", "the default selection keeps the removed catalogers", [
        (SEL, "        let selected = default.iter().copied().filter(|id| flags.removes(*id).is_none()).collect();", "        let selected = default.clone();")]),
    ("m6", "go_binary registered despite being deselected", [
        (PDB, '    if let Some(r) = pinned(ReaderId::GO_BINARY).and_then(|reg| register("go_binary", reg)) {', '    if let Some(r) = crate::scan_fs::catalog::dispatch::registration_of(catalogers, ReaderId::GO_BINARY, ctx).and_then(|reg| register("go_binary", reg)) {')]),
    ("m7", "the flag still keeps the binary tier out", [
        (SEL, '            return Some("--no-package-db");\n        }\n        None\n    }', '            return Some("--no-package-db");\n        }\n        if id == ReaderId::BINARY_TIER && self.binary_tier_off {\n            return Some("--no-binary-scan=all");\n        }\n        None\n    }')]),
    ("m8", "the refusal names the wrong mode", [
        (SEL, '        let mode = if self.binary_tier_off { "--no-binary-scan=all" } else { "--no-binary-scan=go" };', '        let mode = if self.binary_tier_off { "--no-binary-scan=go" } else { "--no-binary-scan=all" };')]),
    ("c1", "C153's row lists one value too few", [
        (DOC, "**Values:** `go`, `all`. Value MUST match", "**Values:** `go`. Value MUST match")]),
    ("c2", "C153's row lists one value too many", [
        (DOC, "**Values:** `go`, `all`. Value MUST match", "**Values:** `go`, `all`, `elf`. Value MUST match")]),
]

SUBSET_ARGS = ['--lib', '--bins', '--test', 'cataloger_selection', '--test', 'binary_tier_cataloger', '--test', 'component_passes', '--test', 'file_tier_archive_catalogers', '--test', 'joined_entry_passes', '--test', 'os_readers_on_trait', '--test', 'no_binary_scan_error', '--test', 'no_binary_scan_us1_registration_skip', '--test', 'no_binary_scan_us2_help', '--test', 'no_binary_scan_us3_annotation', '--test', 'mapping_doc_bidirectional', '--test', 'cdx_regression', '--test', 'spdx_regression', '--test', 'spdx3_regression']



def run_suite(full=False):
    cmd = ["cargo", "nextest", "run", "--workspace", "--no-fail-fast", "--color", "never"]
    if not full:
        cmd += SUBSET_ARGS
    p = subprocess.run(cmd, capture_output=True, text=True)
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^\s+(?:FAIL|SIGABRT|SIGSEGV) \[[^\]]+\] \([^)]*\) (\S+ \S+)\s*$", out, re.M)))
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    counts = re.findall(r"tests? run: (\d+) passed(?: \(\d+ slow\))?, (\d+) failed", out)
    compiled = "error[" not in out and "could not compile" not in out
    return compiled, failed, (summary[-1] if summary else ""), (int(counts[-1][1]) if counts else 0)


def main():
    wanted = set(sys.argv[1:])
    backup_dir = tempfile.mkdtemp(prefix="s1956-mutate-")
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
            if n_failed == 0 and compiled:
                print(f"({mid}) survived the subset; running the whole workspace", flush=True)
                compiled, failed, summary, n_failed = run_suite(full=True)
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
