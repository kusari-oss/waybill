# Mutations (T015, SC-005)

`mutate.py`, 34 mutations, each against the targeted subset: the unit tests plus the 36 integration suites `steps.md` names. A subset run took 44–62 s, against about 190 s for the workspace. A mutation that survives the subset is run against the whole workspace. Every file was restored by copy and checked with `cmp`, and the restored tree passed the subset: 6,698 of 6,698.

**Result: 33 of 34 killed; the one survivor is equivalent.**

| Id | Mutation | Verdict | Caught by (examples) |
|---|---|---|---|
| f1 | the verdict's error made recoverable | killed | `s1719_the_verdict_is_fatal`, `nix_closure_cataloger::require_root_contents_missing_is_an_error` |
| f2 | `root-cpes`' error made recoverable | killed | `s1719_root_cpes_is_fatal_without_a_named_subject` |
| f3 | the resolved phase's fatal error made recoverable | killed (see below) | `s1719_a_fatal_resolved_phase_error_ends_the_list` |
| f4 | `run_passes` continues after a fatal error | killed | the same, and 5 more |
| a1 | the verdict's `after: ClosureJoin` removed | killed | `s1719_the_anchors` |
| a2 | `propagate-scope`'s `before: ResolvedPhase` removed | killed | `s1719_the_anchors` |
| a3 | `resolved-phase`'s `after: ResolvedPhase` removed | killed | `s1719_the_anchors` |
| s1 | C202 never emitted | killed | `scope_exemption_record::t020_…` |
| s2 | the exit status computed from no failures | killed | `post_move_reader_fixes::a_failed_reader_exits_3_…` |
| s3 | `run_passes`' own entries dropped, not appended | **survived** (equivalent) | none |
| n-* | each of the 24 passes made a no-op | 24 killed | 1 to 393 tests each, in that pass's own suites |

**s3 is equivalent.** At `Place::Command`, `run_passes` records only for a declared input or a `may_fail` pass's recoverable error. No pass here declares an input (and `INPUTS` is empty, so admission refuses one), and none is `may_fail`. So the list it records into is always empty. The append is kept so that a future pass which can record is not silently dropped.

**The anchors (a1–a3) are caught only by the declaration test.** By research R7 each anchor is also implied by the data flow, so removing one changes no order and no document. `s1719_the_anchors` asserts that the three declarations exist, as FR-010 requires.

**f3 in the batch:** its subset run reported 0 failures, and it was killed only on the whole-workspace fallback. Run alone (`mutate.py f3`), the subset kills it with the same test. A run with no failure at all fits a build that did not include f3's edit (f2 had just edited and restored the same file); this was not investigated further.
- **A stale build can also make a mutation look killed,** when the previous mutation's binary runs. So every mutation's failing tests were checked to belong to that mutation, and they do.
- **The one repeat was a2,** which listed the same test as a1. Re-run alone, a2 is killed by `s1719_the_anchors`, which asserts all three anchors.
