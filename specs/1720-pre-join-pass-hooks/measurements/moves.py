"""Spec 1720 T016 (research R6): each network pass's body against the base
lines it came from, after a fixed set of renames. Prints every difference
that remains; the expectation is none beyond the listed renames.

  python3 -I -B specs/1720-pre-join-pass-hooks/measurements/moves.py <base scan_cmd.rs>

The base file is `git show 9620aa56:waybill-cli/src/cli/scan_cmd.rs`.
"""
import re, sys, difflib, pathlib

base = open(sys.argv[1]).read().split("\n")
mine = pathlib.Path("waybill-cli/src/cli/pre_join_passes.rs").read_text()

# The base lines of each step (1-based, inclusive), at 9620aa56.
RANGES = {
    "deps_dev_licences": (4305, 4319),
    "clearly_defined": (4327, 4340),
    "deps_dev_graph": (4352, 4371),
    "deps_dev_licences_post_graph": (4428, 4445),
}
# Renames from `execute`'s locals to the state's fields: the only
# differences a move may make, besides the log target and comments.
RENAMES = [
    (r"\benrich_cfg\.", "s.enrichment.cfg."),
    (r"(?<![.\w])deps_dev_source\b", "s.enrichment.deps_dev_source"),
    (r"(?<![.\w])deps_dev_client\b", "s.enrichment.deps_dev_client"),
    (r"(?<![.\w])components\b", "s.components"),
    (r"(?<![.\w])relationships\b", "s.relationships"),
    (r"(?<![.\w])offline\b", "s.offline"),
    (r"(?<![.\w])enrichment_degraded\b", "s.enrichment_degraded"),
    (r"(?<![.\w])m776_skips\b", "s.m776_skips"),
    (r"(?<![.\w])graph_added\b", "s.graph_added"),
    (r"(?<![.\w])effective_include_declared_deps\b", "s.enrichment.include_declared"),
    (r"ClearlyDefinedSource::new\(s\.offline\)", "(s.enrichment.clearly_defined)(s.offline)"),
    (r"crate::enrich::deps_dev_graph::enrich_dep_graph", "crate::enrich::deps_dev_graph::enrich_dep_graph"),
]

def normalize(text, rename):
    out = []
    for line in text.split("\n"):
        line = re.sub(r"//.*$", "", line).strip()
        if not line:
            continue
        line = line.replace('target: "waybill::cli::scan_cmd", ', "").replace('target: "waybill::cli::scan_cmd",', "")
        if rename:
            # Renames apply to code, never inside a string literal.
            parts = re.split(r'("(?:[^"\\]|\\.)*")', line)
            for i in range(0, len(parts), 2):
                for a, b in RENAMES:
                    parts[i] = re.sub(a, b, parts[i])
            line = "".join(parts)
        out.append(line)
    # Join and re-split on tokens, so line breaks the move changed do not count.
    return re.findall(r"[A-Za-z_][A-Za-z0-9_]*|\d+|\S", " ".join(out))

def body(fn):
    start = mine.index(f"fn {fn}(s: &mut PreJoinState) -> PassFuture<'_> {{")
    inner = mine[start:].split("Box::pin(async move {", 1)[1]
    return inner.split("\n        Ok(())\n    })\n}", 1)[0]

total = 0
for fn, (a, b) in RANGES.items():
    base_tokens = normalize("\n".join(base[a - 1 : b]), rename=True)
    mine_tokens = normalize(body(fn), rename=False)
    diff = [d for d in difflib.ndiff(base_tokens, mine_tokens) if d[:1] in "+-"]
    total += len(diff)
    print(f"{fn}: base lines {a}-{b}, {len(base_tokens)} tokens; differences: {len(diff)}")
    for d in diff:
        print("   ", d)
print("total differences:", total)
