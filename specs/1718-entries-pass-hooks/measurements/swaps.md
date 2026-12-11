# Spec 1718 T015: adjacent swaps of the entries stage (FR-009, SC-004)

**Script:** `measurements/swaps.py` (raw results in `swaps.json`). For each of the 12 adjacent pairs in `JOINED_ENTRY_PASSES` (the point excluded), the two entries are swapped, the whole workspace suite runs (about 3 minutes), and the file is restored by copy and checked byte for byte. The run was stopped during its final restored-tree check, after all 12 swaps had completed. The file was confirmed unchanged against the commit afterwards.

**Positive control:** every swap failed `joined_entry_passes::tests::s1718_the_built_in_list_is_admitted_in_its_order`, which pins the list. So every swapped list was the one the integration tests ran.

## Results

| Pair | Predicted | Measured | Verdict |
|---|---|---|---|
| 1–2 `binary-join` / `installed-lib-resolve` | forced | admission refused (3,219 failures) | **held.** The declarations already carry it: resolve reads `BinaryStart`. |
| 2–3 `installed-lib-resolve` / `library-identity` | changes | 10 failures: 8 in `library_identity`, 2 in `merged_binary_evidence` | **held.** Reconciliation before the records are spliced in has nothing to merge into. Already pinned by those suites. |
| 3–4 `library-identity` / `library-fingerprints` | no change | only the order test | **held** |
| 4–5 `library-fingerprints` / `file-package-owners` | no change | only the order test | **held** |
| 5–6 `file-package-owners` / `therock-join` | changes | only the order test | **failed: independent, by the code.** The join edits only TheRock's submodule entries: it attributes binaries to them, removes those merged into a record, and adds a source reference to records. `file_package_owners` reads only installed-library records and file components (`resolve.rs:452–470`), and the join neither adds, removes nor renames either. |
| 6–7 `therock-join` / `join-bundled` | no change | only the order test | **held** |
| 7–8 `join-bundled` / `owned-binaries` | no change | only the order test | **held** |
| 8–9 `owned-binaries` / `vendored-owners` | no change | only the order test | **held** (no committed tree has a `RECORD`-owned vendored library) |
| 9–10 `vendored-owners` / `therock-sysdeps-owners` | no change | only the order test | **held** |
| 10–11 `therock-sysdeps-owners` / `contain-listed` | changes | 4 failures: 2 in `listed_binary_ownership` (US4 sysdeps), 2 in `rocm_versions_graph` (US2) | **held.** Containment needs the sysdeps owners merged first. Already pinned by those suites. |
| 11–12 `contain-listed` / `licence-attach` | no change | only the order test | **held** |
| 12–13 `licence-attach` / `archive-entries` | no change | only the order test | **held** |

**My predictions:** 11 of 12 held; 5–6 was wrong.

## What this leaves

- **Both real dependencies are already pinned by existing tests**, so no test is added. Since the stage's resources are as coarse as "the entries", the list order carries them, and the order test makes any change deliberate.
- **No anchor is added.** FR-009 forbids anchoring a pair whose order changes nothing, and the two that matter are already ordered by the list.
- **Cost.** Each swap reran the full workspace suite: about 36 minutes for these 12. Every result here was either predicted from the code or, for 5–6, settled by reading it afterwards. The same knowledge, checked against only the suites that can see this stage, would have cost minutes. Recorded here because the decision to stop doing this by default (with the user, 2026-12-11) rests on it.
