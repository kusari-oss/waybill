# Committed documents after the change (T037)

**Before regenerating:** the 23 suites that build git repositories (`grep -l 'git_fixture\|"init"' waybill-cli/tests/*.rs`) were run with no update variable. Three failed, exactly the three `predict.md` names:
- `document_facts::s1722_reader_and_supplement_anchors_both_reach_the_root`;
- `read_only_scan::baselines`;
- `requirements_owner::b1_one_project_per_directory_is_byte_identical_to_main`.

**Regenerated** with `WAYBILL_UPDATE_DOCUMENT_FACTS`, `WAYBILL_UPDATE_READ_ONLY_SCAN` and `WAYBILL_UPDATE_REQUIREMENTS_OWNER_GOLDENS`: 15 files, the 15 `predict.md` lists (3 formats × 5 scans).

| Scan | Subject before | Subject after |
|---|---|---|
| `read_only_scan/{cargo-fresh,cargo-stale,plugin}` | `pkg:generic/tree@0.0.0` | `pkg:generic/tree@<commit>` (no remote), C339 `clean` |
| `requirements_owner/b1-golden` | `pkg:generic/tree@0.0.0` | `pkg:generic/tree@<commit>`, C339 `clean` |
| `document_facts/anchors-with-supplement` | `pkg:generic/app@0.0.0` | `pkg:generic/app@<commit>`, C339 `clean` |

The commits are reproducible because the fixtures' commit dates are fixed: `common::git_fixture` and `read_only_scan`'s `git()` (T005).

**Not reproducible at first: `document_facts/anchors-with-supplement`.** The full gate failed it after regeneration: its app commit differed between runs. Its history had a commit recording the submodule at its temporary path (`git submodule add <tmp path>`), then a second commit rewriting the URL, so `HEAD`'s parent hash changed every run. The test now folds the rewrite into the commit that added the submodule (`--amend`). The baseline was regenerated, and three runs in a row then matched it. The other four scans' histories hold no temporary path, and they passed the full gate unchanged.

**Check** (`check.py HEAD <15 files>`): `15 files checked, 0 with differences outside the subject and C339/C69`. The first run reported 9 differences, of two kinds:
- **SPDX 2.3 supplier:** the synthesized root's `supplier: Organization: waybill contributors` is gone. This is deliberate (`document.rs::synthesize_repository_root`: waybill does not supply someone's repository), but `predict.md` had not listed it. It is now masked and recorded there.
- **SPDX 3 element IDs:** the root's IRI is a hash of the subject's package URL, so the IDs of the relationships and annotations derived from it change, and the `@graph`'s sort order with them. `check.py` now drops IDs derived from the subject and compares the graph as a multiset.

**Controls** (`check.py --controls`) on the regenerated `requirements_owner` CycloneDX, SPDX 2.3 and SPDX 3 documents and on `read_only_scan/plugin`'s SPDX 3:
- every damage is reported: a component or package name, a removed component, relationship or element, a changed licence;
- the undamaged copy is clean.

**Corpus goldens:** not regenerated (research R9 predicts no change); the read-only corpus run with the PR confirms.
