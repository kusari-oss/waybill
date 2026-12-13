"""Spec 1721 T017 (spec 1720's script, extended to the join): each of the
join's three network passes against the base lines it came from, after a
fixed set of renames. Prints every difference that remains; the expectation
is none beyond the ones `moves.md` explains.

  python3 -I -B specs/1721-closure-join-passes/measurements/moves.py <base scan_cmd.rs>

The base file is `git show 7aa8cc3:waybill-cli/src/cli/scan_cmd.rs`.
"""
import re, sys, difflib, pathlib

base = open(sys.argv[1]).read().split("\n")
mine = pathlib.Path("waybill-cli/src/cli/pre_join_passes.rs").read_text()

# The base lines of each step (1-based, inclusive), at 7aa8cc3.
RANGES = {
    "closure_identity": (4541, 4610),
    "closure_ecosystem_identity": (4645, 4651),
    "closure_contents": (4660, 4668),
}
# Renames from `execute`'s locals and `args` to the state's fields: the only
# differences a move may make, besides the log target and comments.
RENAMES = [
    (r"\benrich_cfg\.", "s.enrichment.cfg."),
    (r"(?<![.\w])deps_dev_source\b", "s.enrichment.deps_dev_source"),
    (r"(?<![.\w])components\b", "s.components"),
    (r"(?<![.\w])relationships\b", "s.relationships"),
    (r"(?<![.\w])offline\b", "s.offline"),
    (r"(?<![.\w])root_path\b", "s.root_path"),
    (r"(?<![.\w])closure_compilers\b", "s.closure_compilers"),
    (r"(?<![.\w])nixpkgs_haskell_summary\b", "s.nixpkgs_haskell_summary"),
    (r"(?<![.\w])appended_identities\b", "s.appended_identities"),
    (r"(?<![.\w])closure_package_set_available\b", "s.closure_package_set_available"),
    (r"(?<![.\w])closure_ecosystem_identity\b", "s.closure_ecosystem_identity"),
    (r"(?<![.\w])closure_contents\b", "s.closure_contents"),
    (r"\bargs\.nixpkgs_timeout_secs\b", "s.nixpkgs.timeout_secs"),
    (r"\bargs\.no_hackage_lookup\b", "s.hackage.lookup_disabled"),
    # The summary's closure parameter, renamed where the state is `s`.
    (r"and_then\(\|s\| s\.package_set\.clone\(\)\)", "and_then(|summary| summary.package_set.clone())"),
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
    if fn == "closure_identity":
        start = mine.index("fn closure_identity(s: &mut PreJoinState) -> Result<(), PassError> {")
        inner = mine[start:].split("{", 1)[1]
        inner = inner.split("\n    Ok(())\n}", 1)[0]
        # The guard the base's `match` arm was.
        return inner.split("return Ok(());\n    };", 1)[1]
    start = mine.index(f"fn {fn}(s: &mut PreJoinState) -> PassFuture<'_> {{")
    inner = mine[start:].split("Box::pin(async move {", 1)[1]
    inner = inner.split("\n        Ok(())\n    })\n}", 1)[0]
    # The guard the base's `match` arm was.
    return inner.split("if let Some(Ok(classified)) = &s.nix_closure {", 1)[1].rsplit("}", 1)[0]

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
