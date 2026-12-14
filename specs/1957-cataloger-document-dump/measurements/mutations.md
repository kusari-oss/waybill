# Mutations (T014)

`mutate.py`, spec 1956's runner. Only new logic is mutated. Each mutation is built and tested on the build-time subset (`--lib --bins --test cataloger_documents --test cdx_regression --test spdx_regression --test spdx3_regression --test cataloger_selection --test file_tier_archive_catalogers`, 7,081 tests). A survivor is re-run on the whole workspace. Files are restored with `cp` and checked with `cmp`. Raw output: `mutate-run1.txt` (all 15), `mutate-run2.txt` (r1 after the fix).

| Id | Mutation | Result | Killed by |
|---|---|---|---|
| p1 | a path under the root is written absolute | killed | `relative_paths`, `no_host_values`, the four goldens, determinism, schema validation (and others) |
| p2 | only the given spelling of the root is tried | killed | `relative_paths`, `an_entry_groups_its_fields`, `a_document_is_ordered_and_holds_no_host_path` |
| p3 | a `path+file://` marker is not rewritten | killed | `relative_paths`, `an_entry_groups_its_fields`, `no_host_values`, `golden_cargo`, determinism |
| p4 | a path outside the root keeps its host path | killed | `relative_paths` |
| s1 | entries are not sorted | killed | `a_document_is_ordered…`, `golden_pip` |
| s2 | dependency names are not de-duplicated | killed | `an_entry_groups_its_fields` |
| k1 | internal keys stay in the annotations | killed | `an_entry_groups_its_fields`, `no_host_values`, `golden_cargo` |
| g1 | the binary group is written when empty | killed | `an_entry_groups_its_fields`, `golden_{cargo,dpkg,pip}` |
| r1 | a document holds every cataloger's records | **survived run 1**, killed run 2 | `a_cataloger_that_did_not_run_has_its_status_and_records_only`, `us1_statuses` |
| st | `input-deselected` is written as `degraded` | killed | `each_status_has_its_text` |
| c1 | capture after the claims are taken | killed | `us1_claims_are_dumped` |
| m1 | an archive member's scan keeps the sink | killed | `us1_archive_members_are_not_dumped` |
| f1 | no `kept-out` document for a cataloger no dispatcher saw | killed | `us1_statuses` |
| w1 | a failed document write does not end the scan | killed | `us1_a_failed_write_leaves_no_sbom` |
| sc5 | the cargo reader's output changes | killed | `golden_cargo` (see SC-005) |

**r1, why it survived.** Survived run 1 on the whole workspace too (11,261 tests).
- The unit test's foreign record (cargo, `deselected`, no file) was identical to npm's own, so the records' `dedup_by` folded the two into one.
- No integration test looked at the records of a cataloger that ran while another was deselected.

**r1, the fix.**
- The foreign record now names a file, so the two no longer fold together.
- `us1_statuses` asserts that cargo, which ran, has no records under `--catalogers=-npm`.

Run 2 kills r1 with both tests.

**SC-005.** sc5 changes one field of the cargo reader's entries (tier `source` to `design`). Of the four reader goldens, only `golden_cargo` failed; `golden_pip`, `golden_dpkg` and `golden_binary` passed. The cargo format regressions and the scan baselines that hold cargo components failed too, as they should.

Result: 15 of 15 killed.
