# The doc-impact report's decision points (spec 2014, amendment 2026-12-29b), each
# against the two tests in waybill-cli/tests/doc_impact.rs.
F = "scripts/verify/doc-impact.py"
T = ["-p", "waybill", "--test", "it", "-E", "test(/^doc_impact::/)"]
M = [
    ("edited lines listed too", F, "            if i in edited:\n", "            if False:\n", T),
    ("spec-notes note missing", F, "    if code and SPEC_NOTES not in changed:", "    if False:", T),
    ("governing spec always edited", F, "        if spec in changed:", "        if True:", T),
    ("gone: nothing", F, "        if r.returncode == 1:", "        if False:", T),
    ("history searched", F, "    return is_doc(p) and not p.startswith(HISTORY) and", "    return is_doc(p) and", T),
    ("carried names count", F, "            if counts[f]:", "            if True:", T),
    ("input: none found", F, "                    if any(lo <= n <= hi for n in lines):", "                    if False:", T),
]
