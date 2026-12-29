# The doc-impact report's decision points (spec 2014, amendment 2026-12-29), each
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
# verify-pr's review beside the runs (amendment of 2026-12-29), against
# release_gates::verify_pr_reviews_beside_the_runs_and_reads_the_review_last.
P = "scripts/verify-pr.sh"
R = ["-p", "waybill", "--test", "it", "-E", "test(=release_gates::verify_pr_reviews_beside_the_runs_and_reads_the_review_last)"]
M += [
    ("review-in-front: the review blocks before the runs", P, 'swansong pr review "$pr" --no-push > "$V/review.out" 2>&1 &\n', 'swansong pr review "$pr" --no-push > "$V/review.out" 2>&1\n', R),
    ("stop-drops-review: a stop leaves the review unread", P, 'stop() { note "$1" FAIL "$2"; review_collect;', 'stop() { note "$1" FAIL "$2";', R),
    ("unread: the review is never read", P, '\nreview_collect\n[ "$failed"', '\n[ "$failed"', R),
]
