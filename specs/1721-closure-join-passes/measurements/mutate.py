"""Spec 1721 T018 (SC-005): each join pass made a no-op, the input
declaration removed, the closure read's status not carried (at either end)
or not set, each runner misreported, the list reordered, the anchor removed,
the offline conditions and the Hackage opt-out dropped, and the scan-target
kind not taken back.

Spec 1720's script, adapted: exact-string edits (each must occur once in the
file as it stands), the files restored by copy and checked byte for byte. A
mutation is killed when nextest reports a failed test or the build fails.
Run from the repository root:

    python3 -I -B specs/1721-closure-join-passes/measurements/mutate.py [ids...]

Each mutation runs against SUBSET: the binary's unit tests, the format
goldens, and the integration suites T001 found for the join's passes
(`sites/pass-*.txt`), not the whole workspace. A mutation that survives the
subset is run once more against the whole workspace before it is called a
survivor.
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
DISPATCH = "waybill-cli/src/scan_fs/catalog/dispatch.rs"
SCAN_FS = "waybill-cli/src/scan_fs/mod.rs"

PASSES = [
    "closure-merge", "closure-identity", "closure-twin-merge", "closure-ecosystem-identity", "closure-contents",
    "closure-backport-identities", "closure-graph-edges", "closure-root-heuristic-warning",
]
FNS = {
    "closure-merge": "fn closure_merge(s: &mut PreJoinState) -> Result<(), PassError> {",
    "closure-identity": "fn closure_identity(s: &mut PreJoinState) -> Result<(), PassError> {",
    "closure-ecosystem-identity": "fn closure_ecosystem_identity(s: &mut PreJoinState) -> PassFuture<'_> {\n    Box::pin(async move {",
    "closure-contents": "fn closure_contents(s: &mut PreJoinState) -> PassFuture<'_> {\n    Box::pin(async move {",
}

MUTATIONS = [
    ("d1", "the closure input not declared", [
        (PJ, "    inputs: &[ReaderId::NIX_CLOSURE],\n    pass: Simple {", "    inputs: &[],\n    pass: Simple {"),
    ]),
    ("s1", "execute does not carry the status into the state", [
        (SCAN, "        nix_closure_status,\n        enrichment_degraded: None,",
         "        nix_closure_status: { let _ = nix_closure_status; None },\n        enrichment_degraded: None,"),
    ]),
    ("s2", "the scan does not take the status from the scan-wide outputs", [
        (SCAN_FS, "        let status = outputs.take_statuses().remove(&crate::scan_fs::walk_registry::ReaderId::NIX_CLOSURE);",
         "        let status: Option<catalog::inputs::CatalogerStatus> = None;"),
    ]),
    ("s3", "finalize_unwalked does not set a deselected cataloger's status", [
        (DISPATCH, "        outputs.set_status(id, CatalogerStatus::Deselected);", "        let _ = id;"),
    ]),
    ("r1", "closure-identity reported async", [
        (PJ, "        matches!(self.run, Runner::Async(_))\n", "        matches!(self.run, Runner::Async(_)) || self.id == \"pass:closure-identity\"\n"),
    ]),
    ("r2", "closure-contents reported not async", [
        (PJ, "        matches!(self.run, Runner::Async(_))\n", "        matches!(self.run, Runner::Async(_)) && self.id != \"pass:closure-contents\"\n"),
    ]),
    ("o1", "closure-twin-merge listed before closure-identity", [
        (PJ, "    Step::Pass(&CLOSURE_IDENTITY),\n    Step::Pass(&CLOSURE_TWIN_MERGE),",
         "    Step::Pass(&CLOSURE_TWIN_MERGE),\n    Step::Pass(&CLOSURE_IDENTITY),"),
    ]),
    ("o2", "closure-merge listed before nixpkgs-haskell", [
        (PJ, "    Step::Pass(&NIXPKGS_HASKELL),\n    Step::Pass(&NIXPKGS_HASKELL_EDGES),\n    Step::Pass(&CLOSURE_MERGE),",
         "    Step::Pass(&CLOSURE_MERGE),\n    Step::Pass(&NIXPKGS_HASKELL),\n    Step::Pass(&NIXPKGS_HASKELL_EDGES),"),
    ]),
    ("a1", "closure-merge's anchor removed", [
        (PJ, '    after: &[Anchor::Pass(PassId::new("pass:nixpkgs-haskell-edges"))],', "    after: &[],"),
    ]),
    ("c1", "closure-ecosystem-identity asks offline", [
        (PJ, "&s.appended_identities,\n                    (s.enrichment.cfg.deps_dev && !s.offline)",
         "&s.appended_identities,\n                    (s.enrichment.cfg.deps_dev)"),
    ]),
    ("c2", "closure-contents asks offline", [
        (PJ, "store_dir(),\n                (s.enrichment.cfg.deps_dev && !s.offline)",
         "store_dir(),\n                (s.enrichment.cfg.deps_dev)"),
    ]),
    ("h1", "--no-hackage-lookup ignored", [
        (PJ, "    } else if s.hackage.lookup_disabled {", "    } else if false && s.hackage.lookup_disabled {"),
    ]),
    ("t1", "execute does not take the scan-target kind back", [
        (SCAN, "        nixpkgs_haskell_summary,\n        scan_target_kind,\n        closure_package_set_available,",
         "        nixpkgs_haskell_summary,\n        scan_target_kind: _,\n        closure_package_set_available,"),
    ]),
]


def noop_mutation(src, name):
    """One pass's body returns at once; its declarations are unchanged."""
    if name in FNS:
        head = FNS[name]
        indent = "        " if "Box::pin" in head else "    "
        return (PJ, head, head + f"\n{indent}let _ = &s;\n{indent}return Ok(());")
    at = src.index(f'    id: "pass:{name}",')
    run = src.index("    run: |s| {", at)
    old = src[at:run + len("    run: |s| {")]
    return (PJ, old, old + "\n        let _ = &s;\n        return Ok(());")


def subset():
    stems = set()
    for f in glob.glob("specs/1721-closure-join-passes/measurements/sites/pass-*.txt"):
        for line in open(f):
            m = re.match(r"waybill-cli/tests/([a-z0-9_]+)\.rs$", line.strip())
            if m:
                stems.add(m.group(1))
    stems |= {"pre_join_passes", "cataloger_reachability", "cataloger_selection", "cdx_regression", "spdx_regression",
              "spdx3_regression"}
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
    backup_dir = tempfile.mkdtemp(prefix="s1721-mutate-")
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
