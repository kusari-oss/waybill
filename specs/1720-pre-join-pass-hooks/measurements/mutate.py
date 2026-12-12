"""Spec 1720 T018 (SC-006): each pass made a no-op, each cause chain
dropped, the fatal stop broken, each anchor removed, each guard dropped
inside its pass, and the extracted image not taken back.

As spec 1719's script: exact-string edits (each must occur once in the file
as it stands), the files restored by copy and checked byte for byte. A
mutation is killed when nextest reports a failed test or the build fails.
Run from the repository root:

    python3 -I -B specs/1720-pre-join-pass-hooks/measurements/mutate.py [ids...]

Each mutation runs against SUBSET: the binary's unit tests, the format
goldens, and the integration suites T001 found for the passes
(`sites/pass-*.txt`), not the whole workspace (agreed 2026-12-11). A mutation
that survives the subset is run once more against the whole workspace before
it is called a survivor.
"""
import filecmp
import glob
import os
import re
import shutil
import subprocess
import sys
import tempfile

PJ = "waybill-cli/src/cli/pre_join_passes.rs"
SCAN = "waybill-cli/src/cli/scan_cmd.rs"
PASSES_RS = "waybill-cli/src/scan_fs/catalog/passes.rs"

PASSES = [
    "mark-uncontained", "root-heuristic-warning", "deps-dev-licences", "clearly-defined", "deps-dev-graph",
    "enriched-dedup", "deps-dev-licences-post-graph", "enriched-design-source-reconcile", "early-tier-filter",
    "pkg-alias", "bind-to-source", "identifiers", "user-metadata", "supplement", "reader-root-anchors",
    "layer-digest", "workspace-member", "project-discovery", "conclude-licenses", "nix-eval-config",
    "closure-compilers", "stack-compiler", "nixpkgs-haskell", "nixpkgs-haskell-edges",
]
ASYNC_FNS = {
    "deps-dev-licences": "deps_dev_licences",
    "clearly-defined": "clearly_defined",
    "deps-dev-graph": "deps_dev_graph",
    "deps-dev-licences-post-graph": "deps_dev_licences_post_graph",
}

CHAINED = "        .map_err(PassError::fatal_from)?;"
MUTATIONS = [
    # Cause chains (FR-005): each chained site keeps only its top line.
    ("c1", "--bind-to-source's chain dropped", [
        (PJ, 'source_sbom_path.display()))\n' + CHAINED.replace("        ", "            "),
         'source_sbom_path.display()))\n            .map_err(|e| PassError::fatal(e.to_string()))?;'),
    ]),
    ("c2", "--metadata-file's chain dropped", [
        (PJ, "                    .map_err(|e| PassError::fatal_from(anyhow::anyhow!(e)))?,",
         "                    .map_err(|e| PassError::fatal(e.to_string()))?,"),
    ]),
    ("c3", "the supplement load's chain dropped", [
        (PJ, '(see --supplement-cdx)", path.display()))\n            .map_err(PassError::fatal_from)?;',
         '(see --supplement-cdx)", path.display()))\n            .map_err(|e| PassError::fatal(e.to_string()))?;'),
    ]),
    ("c4", "the supplement merge's chain dropped", [
        (PJ, 'into scanner output", path.display()))\n        .map_err(PassError::fatal_from)?;',
         'into scanner output", path.display()))\n        .map_err(|e| PassError::fatal(e.to_string()))?;'),
    ]),
    ("f1", "the alias conflict made recoverable", [
        (PJ, "build_pkg_alias_map(&s.alias_flags).map_err(PassError::fatal_from)?;",
         "build_pkg_alias_map(&s.alias_flags).map_err(|e| PassError::recoverable(e.to_string()))?;"),
    ]),
    ("f2", "a fatal error no longer stops the list", [
        (PASSES_RS, "        PassErrorKind::Fatal => Err(error),", "        PassErrorKind::Fatal => Ok(()),"),
    ]),
    # Anchors (FR-009). Removed from the built-in list alone an anchor changes
    # nothing (research R8); `s1720_each_anchor_holds` lists each pass out of
    # place, so these are killed there or nowhere.
    ("a1", "pkg-alias's after removed", [
        (PJ, '    after: &[Anchor::Pass(PassId::new("pass:deps-dev-licences-post-graph"))],', "    after: &[],"),
    ]),
    ("a2", "user-metadata's after removed", [
        (PJ, '    after: &[Anchor::Pass(PassId::new("pass:bind-to-source"))],', "    after: &[],"),
    ]),
    ("a3", "supplement's after removed", [
        (PJ, '    after: &[Anchor::Pass(PassId::new("pass:user-metadata"))],', "    after: &[],"),
    ]),
    ("a4", "nix-eval-config's after removed", [
        (PJ, '    after: &[Anchor::Pass(PassId::new("pass:supplement"))],', "    after: &[],"),
    ]),
    ("b1", "nixpkgs-haskell-edges' before removed", [
        (PJ, "    before: &[FixedPoint::ClosureJoin],\n    run: nixpkgs_haskell_edges,", "    before: &[],\n    run: nixpkgs_haskell_edges,"),
    ]),
    # Guards (FR-006).
    ("g1", "the supplement's guard dropped inside its pass", [
        (PJ, "        s.supplement_guard =\n            Some(crate::supplement::install(",
         "        let _ = &s.supplement_guard;\n        drop(Some(crate::supplement::install("),
        (PJ, "outcome.services, outcome.root_anchors));\n        Ok(())",
         "outcome.services, outcome.root_anchors)));\n        Ok(())"),
    ]),
    ("g2", "the reader anchors' guard dropped inside its pass", [
        (PJ, "        s.reader_anchor_guard =\n            (!anchors.is_empty()).then(|| crate::supplement::install_reader_root_anchors(anchors));",
         "        drop((!anchors.is_empty()).then(|| crate::supplement::install_reader_root_anchors(anchors)));"),
    ]),
    # `extracted_image: _` would leave the image in the partly moved state,
    # dropped when `execute` returns as before: an equivalent mutation (the
    # first run's e1, which survived for that reason). This one drops it.
    ("e1", "the extracted image dropped right after the list", [
        (SCAN, "        extracted_image: _extracted,\n        exclude_set,", "        extracted_image: early,\n        exclude_set,"),
        (SCAN, "    cataloger_failures.extend(recorded);\n    let user_metadata = user_metadata.expect(",
         "    cataloger_failures.extend(recorded);\n    drop(early);\n    let user_metadata = user_metadata.expect("),
    ]),
]


def noop_mutation(src, name):
    """One pass's body returns at once; its declarations are unchanged."""
    if name in ASYNC_FNS:
        head = f"fn {ASYNC_FNS[name]}(s: &mut PreJoinState) -> PassFuture<'_> {{\n    Box::pin(async move {{"
        return (PJ, head, head + "\n        let _ = &s;\n        return Ok(());")
    if name == "nixpkgs-haskell-edges":
        head = "fn nixpkgs_haskell_edges(state: &mut PreJoinState) -> Result<(), PassError> {"
        return (PJ, head, head + "\n    let _ = &state;\n    return Ok(());")
    at = src.index(f'    id: "pass:{name}",')
    run = src.index("    run: |s| {", at)
    old = src[at:run + len("    run: |s| {")]
    return (PJ, old, old + "\n        let _ = &s;\n        return Ok(());")


def subset():
    stems = set()
    for f in glob.glob("specs/1720-pre-join-pass-hooks/measurements/sites/pass-*.txt"):
        for line in open(f):
            m = re.match(r"waybill-cli/tests/([a-z0-9_]+)\.rs$", line.strip())
            if m:
                stems.add(m.group(1))
    stems |= {"pre_join_passes", "cataloger_reachability", "cdx_regression", "spdx_regression", "spdx3_regression",
              "scan_image", "git_submodule_reader", "supplement_cdx_integration"}
    return "kind(bin) | binary(/^(" + "|".join(sorted(stems)) + ")$/)"


SUBSET = subset()


def run_suite(full=False):
    cmd = ["cargo", "nextest", "run", "--workspace", "--no-fail-fast", "--color", "never"]
    if not full:
        cmd += ["-E", SUBSET]
    p = subprocess.run(cmd, capture_output=True, text=True)
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^\s+(?:FAIL|SIGABRT|SIGSEGV) \[[^\]]+\] \([^)]*\) (\S+ \S+)\s*$", out, re.M)))
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    counts = re.findall(r"tests? run: (\d+) passed(?: \(\d+ slow\))?, (\d+) failed", out)
    compiled = "error[" not in out and "could not compile" not in out
    return compiled, failed, (summary[-1] if summary else ""), (int(counts[-1][1]) if counts else 0)


def main():
    wanted = set(sys.argv[1:])
    pj = open(PJ).read()
    all_mutations = MUTATIONS + [(f"n-{n}", f"{n} made a no-op", [noop_mutation(pj, n)]) for n in PASSES]
    backup_dir = tempfile.mkdtemp(prefix="s1720-mutate-")
    print("subset:", SUBSET, flush=True)
    rows = []
    for mid, what, edits in all_mutations:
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
