"""Spec 1955 T014 (SC-005): mutations of the new logic only.

The refusal, the key list against the catalog in both directions, the
emitters' internal filter, the source scan, the document check and the
catalog key reader. The sixty catalog rows are documentation pinned by the
list-against-catalog test, and are not mutated one by one.

Spec 1954's runner: exact-string edits (each must occur once), files restored
by copy and checked byte for byte; a mutation is killed when nextest reports
a failed test or the build fails. A mutation that survives the subset is run
against the whole workspace. Run from the repository root:

    python3 -I -B specs/1955-annotation-key-audit/measurements/mutate.py [ids...]
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import tempfile

C = "waybill-common/src/"
S = "waybill-cli/src/"
A = S + "scan_fs/annotation_key_audit.rs"
K = C + "types/annotation_keys.rs"
V = C + "types/vocab.rs"

MUTATIONS = [
    # The refusal (FR-005).
    ("r1", "an unknown waybill: key is accepted", [
        (V, "            Some(KeyKind::Component) => {}", "            Some(KeyKind::Component) | None => {}")]),
    ("r2", "an internal key is accepted", [
        (V, "            Some(KeyKind::Component) => {}", "            Some(KeyKind::Component) | Some(KeyKind::Internal) => {}")]),
    ("r3", "an internal key is refused as unknown", [
        (V, "                    internal: kind == Some(KeyKind::Internal),", "                    internal: false,")]),
    ("r4", "keys outside the namespace are checked too", [
        (V, '    for key in map.keys().filter(|k| k.starts_with("waybill:")) {', "    for key in map.keys() {")]),
    # The list against the catalog (FR-003).
    ("l1", "a component key on the list alone", [
        (K, '    ("waybill:version-status", Component),\n', '    ("waybill:version-status", Component),\n    ("waybill:waybill-fixture-listed-only", Component),\n')]),
    ("l2", "a component key in the catalog alone", [
        (K, '    ("waybill:arch-source", Component),\n', "")]),
    ("l3", "a row's scope changed alone (C263 to document)", [
        ("docs/reference/sbom-format-mapping.md",
         "The parity extractor compares the decoded CycloneDX `url`s with the annotation. | component |",
         "The parity extractor compares the decoded CycloneDX `url`s with the annotation. | document |")]),
    ("k1", "catalog_keys never reads a prefix", [
        (S + "parity/catalog.rs", "                    prefix: !c[2].is_empty(),", "                    prefix: false,")]),
    # The internal filter (FR-002).
    ("f1", "an internal key listed as a component key", [
        (K, '    ("waybill:is-workspace-root", Internal),', '    ("waybill:is-workspace-root", Component),')]),
    # The source scan (FR-001).
    ("s1", "an unlisted literal in production code", [
        (S + "generate/bsi.rs", 'pub const DEPLOYABLE_ARTIFACT_KEY: &str = "waybill:deployable-artifact";\n',
         'pub const DEPLOYABLE_ARTIFACT_KEY: &str = "waybill:deployable-artifact";\n#[allow(dead_code)]\nconst S1955_MUTANT: &str = "waybill:waybill-fixture-mutant";\n')]),
    ("s2", "the scan reads comments", [
        (A, '        .filter(|(_, l)| !l.trim_start().starts_with("//"))', "        .filter(|_| true)")]),
    ("s3", "the scan reads test modules", [
        (A, "    lines[..end].to_vec()", "    let _ = end;\n    lines.clone()")]),
    ("o1", "an outside key nothing writes", [
        (A, "const OUTSIDE_THE_COMPONENT_MAP: &[Outside] = &[\n",
         'const OUTSIDE_THE_COMPONENT_MAP: &[Outside] = &[\n    Outside { key: "waybill:waybill-fixture-gone", form: Form::Exact, place: Place::TopLevel, documented: "docs/reference/sbom-format-mapping.md" },\n')]),
    # The document check (FR-001).
    ("d1", "scope is not compared", [
        (A, "    (!rows.iter().any(|c| c.scope == Some(want))).then(|| {", "    false.then(|| {")]),
    ("d2", "an emitted internal key is not refused as internal", [
        (A, '    if key_kind(key) == Some(KeyKind::Internal) {\n        return Some("an internal key, which is never emitted".to_string());\n    }\n', "")]),
    ("d3", "an outside key is accepted anywhere", [
        (A, "        return (place.as_ref() != Ok(&o.place)).then(", "        return false.then(")]),
    ("d4", "SPDX 3 annotations are all component-scope", [
        (A, "let place = if e.get(\"subject\").and_then(Value::as_str) == document { Place::Document } else { Place::Component };",
         "let place = if document.is_none() { Place::Document } else { Place::Component };")]),
    ("d5", "CycloneDX metadata properties are component-scope", [
        (A, '        Some("metadata") if path.len() == 1 => Ok(Place::Document),', '        Some("metadata") if path.len() == 1 => Ok(Place::Component),')]),
    ("d6", "envelopes are not limited to the waybill: namespace", [
        (A, '    field.starts_with("waybill:").then(|| field.to_string())', "    Some(field.to_string())")]),
]

SUBSET = "kind(bin) | kind(lib) | binary(/^(mapping_doc_bidirectional|cdx_regression|spdx_regression|spdx3_regression)$/)"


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
    backup_dir = tempfile.mkdtemp(prefix="s1955-mutate-")
    print("subset:", SUBSET, flush=True)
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
