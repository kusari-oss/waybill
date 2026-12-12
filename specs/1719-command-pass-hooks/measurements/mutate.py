"""Spec 1719 T015 (SC-005): each pass made a no-op, each fatal path made
recoverable, each anchor removed, and the summaries' guards broken.

As spec 1718's script: exact-string edits (each anchor must occur once in the
file as it stands), the files restored by copy and checked byte for byte. A
mutation is killed when nextest reports a failed test or the build fails. Run
from the repository root:

    python3 -I -B specs/1719-command-pass-hooks/measurements/mutate.py [ids...]

Each mutation runs against SUBSET: the unit tests and the integration suites
T001 named for the passes (`steps.md`), not the whole workspace (agreed
2026-12-11). A mutation that survives the subset is run once more against the
whole workspace before it is called a survivor.
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import tempfile

CMD = "waybill-cli/src/cli/command_passes.rs"
SCAN = "waybill-cli/src/cli/scan_cmd.rs"
PASSES_RS = "waybill-cli/src/scan_fs/catalog/passes.rs"

PASSES = [
    "root-contents-verdict", "fill-missing-cpes", "cpe-map", "root-cpes", "closure-cpe-sources", "scope-seeds",
    "withdraw-compiler-supplied-scope", "propagation-seeds", "propagate-scope", "edge-scope-types", "role-scope",
    "withdraw-runtime-contradicted-scope", "retier", "boot-library-edges", "bootstrap-boot-scope",
    "absent-edge-types", "nixpkgs-declarations", "resolved-phase", "ci-scope", "test-scope",
    "inherit-nested-scope", "tier-filter", "exclude-scope-filter", "orphan-reasons",
]

MUTATIONS = [
    # The fatal paths (FR-003).
    ("f1", "the verdict's error made recoverable", [
        (CMD, "        .map_err(PassError::fatal)\n    },", "        .map_err(PassError::recoverable)\n    },"),
    ]),
    ("f2", "root-cpes' error made recoverable", [
        (CMD, "        )\n        .map_err(|e| PassError::fatal(e.to_string()))?;\n        Ok(())",
         "        )\n        .map_err(|e| PassError::recoverable(e.to_string()))?;\n        Ok(())"),
    ]),
    ("f3", "the resolved phase's fatal error made recoverable", [
        (CMD, "run_resolved(catalogers, &ctx).map_err(|e| PassError::fatal(e.to_string()))?",
         "run_resolved(catalogers, &ctx).map_err(|e| PassError::recoverable(e.to_string()))?"),
    ]),
    ("f4", "run_passes continues after a fatal error", [
        (PASSES_RS, "            PassErrorKind::Fatal => return Err(error),", "            PassErrorKind::Fatal => {}"),
    ]),
    # The anchors (FR-010).
    ("a1", "the verdict's after: ClosureJoin removed", [
        (CMD, "    after: &[Anchor::Point(FixedPoint::ClosureJoin)],", "    after: &[],"),
    ]),
    ("a2", "propagate-scope's before: ResolvedPhase removed", [
        (CMD, "    before: &[FixedPoint::ResolvedPhase],\n    run: |s| {\n        s.propagation",
         "    before: &[],\n    run: |s| {\n        s.propagation"),
    ]),
    ("a3", "resolved-phase's after: ResolvedPhase removed", [
        (CMD, "    after: &[Anchor::Point(FixedPoint::ResolvedPhase)],\n    before: &[],\n    run: |s| resolved_phase(",
         "    after: &[],\n    before: &[],\n    run: |s| resolved_phase("),
    ]),
    # The summaries after the list (FR-006).
    ("s1", "C202 never emitted", [
        (SCAN, "        Some(scope_propagation_summary) if !boot_libraries.is_empty() => Some(",
         "        Some(scope_propagation_summary) if false && !boot_libraries.is_empty() => Some("),
    ]),
    ("s2", "the exit status computed from no failures", [
        (SCAN, "    let exit_status = lost_reader_status(&cataloger_failures, args.fail_on_lost_reader);",
         "    let exit_status = lost_reader_status(&[], args.fail_on_lost_reader);"),
    ]),
    ("s3", "run_passes' own entries dropped, not appended", [
        (SCAN, "    cataloger_failures.extend(recorded);", "    let _ = recorded;"),
    ]),
]


def noop_mutation(src, name):
    """One pass's body returns at once; its declarations are unchanged."""
    at = src.index(f'    id: "pass:{name}",')
    if name == "resolved-phase":
        old = "    run: |s| resolved_phase(s, scan_fs::catalog::builtin::RESOLVED_CATALOGERS),"
        return (CMD, old, "    run: |_s| Ok(()),")
    run = src.index("    run: |s| {", at)
    old = src[at:run + len("    run: |s| {")]
    return (CMD, old, old + "\n        let _ = &s;\n        return Ok(());")


SUBSET = (
    "kind(bin) | binary(/^(command_passes|cataloger_reachability|nix_closure_cataloger|closure_binary_contents"
    "|closure_component_cpes|closure_declared_cpe|closure_secondary_cpe|operator_cpe|subject_cpe"
    "|propagation_seeds|scope_propagation_ecosystems|scope_exemption_record|haskell_suppression_scope_m938"
    "|closure_edges|closure_role_scope|closure_runtime_scope|closure_resolved_tier|boot_library_edges"
    "|whole_boot_set|bootstrap_boot_scope|bootstrap_only_reach|nixpkgs_declarations|file_tier_archive_catalogers"
    "|file_tier_orphan_emit|scan_dot_directory_manifests|installed_test_scope|test_payload_scope"
    "|framework_library_scope|closure_tier_filter|tier_filter_flag|orphan_explanations|orphan_reason_expand"
    "|post_move_reader_fixes|cdx_regression|spdx_regression|spdx3_regression)$/)"
)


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
    cmd = open(CMD).read()
    all_mutations = MUTATIONS + [(f"n-{n}", f"{n} made a no-op", [noop_mutation(cmd, n)]) for n in PASSES]
    backup_dir = tempfile.mkdtemp(prefix="s1719-mutate-")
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
