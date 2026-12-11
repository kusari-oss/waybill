# Spec 1718 T004: predictions, written before any production code changes

Every change below is predicted from research R4 and R7 and from the base documents' current values, read at the base code (`5d6bb9b0`'s production code). Spellings:
- `BJ` = `{"cataloger":"pass:binary-join","input":"binary","reason":R}`
- `LA` = `{"cataloger":"pass:licence-attach","input":"licence_files","reason":R}`
- `IR` = `{"cataloger":"pass:installed-lib-resolve","input":"installed-lib","reason":R}`

R is the reason the producer's status gives (`input-unavailable` or `input-deselected`). C255 is rendered sorted, so the new entries come after `maven` and before nothing else here.

## US1 (T005–T008)

**No document and no assertion changes.** A kept-out cataloger had no consumer, so `Lost` and `KeptOut` read the same to everything that exists.

**Result: held.** After T005 (`FlagState` carried; the context field and `binary::read`'s unreachable return removed), 11,070 of 11,070 passed. After T007, 11,072 of 11,072 passed, the two new kept-out tests included. No baseline changed.

## US2 (T012–T013)

### Committed baselines (research R7), 14 scans in three formats each: 42 files

| Scan | Added to C255 | C105 `cataloger-input-unavailable:` becomes |
|---|---|---|
| `os_readers_on_trait/berkeley-rpm-after` | BJ, LA (`input-unavailable`) | `binary, go_binary, licence_files, maven, pass:binary-join, pass:licence-attach` |
| `os_readers_on_trait/unreadable-apk-after` | BJ, LA (`input-unavailable`) | the same |
| `os_readers_on_trait/unreadable-dpkg-after` | BJ, LA (`input-unavailable`) | the same |
| `os_readers_on_trait/unreadable-dpkg-alone-after` | BJ, LA (`input-unavailable`) | the same |
| `os_readers_on_trait/unreadable-dpkg-no-go-after` | BJ, LA (`input-unavailable`) | `binary, licence_files, maven, pass:binary-join, pass:licence-attach` (`go_binary` kept out) |
| `os_readers_on_trait/unreadable-dpkg-project-after` | BJ, LA (`input-unavailable`) | `binary, go_binary, licence_files, maven, pass:binary-join, pass:licence-attach` |
| `os_readers_on_trait/unreadable-opkg-after` | BJ, LA (`input-unavailable`) | the same |
| `os_readers_on_trait/unreadable-rpm-after` | BJ, LA (`input-unavailable`) | the same |
| `golden/{cyclonedx,spdx-2.3,spdx-3}/rpm` (one scan, three files) | BJ, LA (`input-unavailable`) | the same, after `cataloger-input-unsupported: rpm` |
| `binary_tier_cataloger/lost-claimer` | BJ, LA (`input-unavailable`) | `binary, go_binary, licence_files, maven, pass:binary-join, pass:licence-attach` |
| `binary_tier_cataloger/lost-claimer-no-binary` | BJ, LA (`input-unavailable`) | the same |
| `binary_tier_cataloger/lost-claimer-no-binary-scan-all` | **LA only** (the binary tier is kept out: `KeptOut`, nothing recorded) | `licence_files, maven, pass:licence-attach` |
| `cataloger_pass_hooks/dedup-deselect-opkg` | BJ, LA (`input-deselected`) | unchanged: `input-deselected` adds no code |
| `cataloger_pass_hooks/dedup-deselect-ipk_file` | BJ, LA (`input-deselected`) | unchanged |

The research table listed 9 unreadable-database scans. The base has **8** `os_readers_on_trait/*-after` scans plus the rpm golden, which together are R7's 9, so the total of 14 scans (42 files) stands.

Nothing else in these files changes: no component, edge, verdict (`unknown` stays `unknown`, `partial` stays `partial`) or composition. Pass entries carry no ecosystems.

### This spec's baselines (`tests/fixtures/joined_entry_passes/`, saved at the base)

| Scan | Added to C255 |
|---|---|
| `installed.deselect-binary`, `archive.deselect-binary` | BJ (`input-deselected`) |
| `installed.deselect-licence_files`, `archive.deselect-licence_files` | LA (`input-deselected`) |
| `installed.deselect-installed-lib` | BJ (`input-deselected`: the binary tier ran without its deselected input) and IR (`input-deselected`) |
| the other 10 (`default`, `no-binary-scan-all`, `no-binary-scan-go`, `no-package-db` for both trees; `source.*`) | **unchanged**, including `.info.txt` and `.warnings.txt` |

### Assertion tests

`cataloger_selection.rs::s1703_deselecting_a_producer_records_its_consumers_without_alarm` asserts C255 exactly, and fails on 8 of its 9 producers:

| Producer | Base consumers | Added |
|---|---|---|
| `pip` | binary, go_binary | BJ |
| `installed-lib` | binary | BJ, IR |
| `git-submodule` | cmake | none (unchanged) |
| `dpkg`, `apk`, `alpm`, `opkg`, `rpm`, `ipk_file` | binary, go_binary, licence_files, maven | BJ, LA |

All with `input-deselected`. Its other assertions hold: `partial`, `cataloger-deselected: <producer>`, no `input-unavailable`, and no new `unknown` assembly.

The three `contains("cataloger-input-unavailable: binary, go_binary, licence_files, maven")` assertions (`binary_tier_cataloger.rs:677`, `os_readers_on_trait.rs:883`, `:974`) still hold: the pass names follow `maven`.

**No other test is predicted to fail.**

**Amended before the T012 results were read** (found by reading the two lost-reader suites while the run was in flight; it was not part of the original prediction):
- `os_readers_on_trait.rs`'s `lost()` helper (line 803) and its explicit lists (lines 887–991) assert C255 exactly, so the tests using them are expected to fail too. Each gains BJ and LA (`input-unavailable`); `unreadable-dpkg-no-go` lacks `go_binary`, as before.
- `binary_tier_cataloger.rs::a_tier_that_did_not_run_is_not_recorded` is expected to **hold**: it forbids entries whose cataloger is `binary` or `go_binary`, and the new entry's cataloger is `pass:licence-attach`.

## Corpus (T019)

0 changes: no corpus target deselects or loses a producer.

## SDK timing (T020)

Within noise: nothing is added to or removed from the work a scan does.

## Results: US2 (T012–T013)

**T012's suite:** 11,078 run, 11,060 passed, 18 failed. Every failure is in the original prediction (12) or the amendment (6):
- **Original prediction:** the three rpm format goldens; `s1703_deselecting…`; `s1704_dedup_without_the_{opkg,ipk}_reader`; `tree_lost_claimer{,_no_binary,_no_binary_scan_all}`; and this spec's three suites.
- **The amendment:** six `os_readers_on_trait` tests (`an_unreadable_dpkg…`, `…_apk_opkg_or_rpm…`, `an_unlistable_pacman…`, `a_berkeley_db…`, `the_readers_of_claims…` through `lost()` or the explicit list, and `…withdraws_an_inferred_root` through its baseline only; its root assertions held).

**T013, after regenerating with each suite's variable** (`check_diff.py`): **57 files changed, and 0 differ outside C255 and C105.** That is the 14 committed scans (42 files) and this spec's 5 deselection scans (15 files), each with exactly the predicted entries:

| Prediction | Result |
|---|---|
| BJ, LA `input-unavailable` on 12 lost-reader scans; C105 gains both names after `maven` | **held** |
| `lost-claimer-no-binary-scan-all`: LA only | **held** (US1's `KeptOut` records nothing) |
| BJ, LA `input-deselected` on `dedup-deselect-{opkg,ipk_file}`; C105 unchanged | **held** |
| `-binary`: BJ; `-licence_files`: LA; `-installed-lib`: BJ and IR | **held** |
| the other 10 scans of this spec, `.info.txt` and `.warnings.txt` included | **held** (unchanged) |
| `s1703…`: 8 of 9 producers change | **held** (`-git-submodule` unchanged) |
| the three `contains(…maven)` assertions hold | **held** |
| `a_tier_that_did_not_run_is_not_recorded` holds | **held** |
| no other test fails | **failed, in one test:** spec 1704's `passes::tests::every_fixed_point_belongs_to_one_place` listed the places by hand and did not have the new `JoinedEntries`. Its list is now forced by an exhaustive match, and it asserts `BinaryJoin`'s new place. |

## Swaps (T015), predicted before running

Pairs are numbered by position in `JOINED_ENTRY_PASSES`, the point excluded (1 = `binary-join`). "Forced" means admission refuses the swapped list, because the later pass reads a resource only the earlier one writes, so every scan panics.

| Pair | Prediction | Why |
|---|---|---|
| 1–2 `binary-join` / `installed-lib-resolve` | forced | resolve reads `BinaryStart`, written only by `binary-join` |
| 2–3 `installed-lib-resolve` / `library-identity` | changes | reconciliation before the records are spliced in has no record to merge a curated match into (spec 1645's tests) |
| 3–4 `library-identity` / `library-fingerprints` | no change | they merge different evidence into records; neither reads the other's result |
| 4–5 `library-fingerprints` / `file-package-owners` | no change on committed trees | owners are keyed by PURL, and a fingerprint rename on an attributed file is in no committed tree (uncertain) |
| 5–6 `file-package-owners` / `therock-join` | changes | the join merges a submodule into a record, changing the PURL the owners map holds (spec 1705, 1714 trees) |
| 6–7 `therock-join` / `join-bundled` | no change | different evidence (manifest submodules against bundled trees) |
| 7–8 `join-bundled` / `owned-binaries` | no change | `RECORD`-owned binaries and bundled trees are disjoint in every committed tree |
| 8–9 `owned-binaries` / `vendored-owners` | no change on committed trees | vendored owners skip a binary something owns, but no committed tree has a `RECORD`-owned vendored-tree library (uncertain) |
| 9–10 `vendored-owners` / `therock-sysdeps-owners` | no change | both add owners, to different binaries; `or_insert` keeps the first |
| 10–11 `therock-sysdeps-owners` / `contain-listed` | changes | containment would run before the sysdeps owners are merged, so spec 1714 US4's sysdeps libraries lose their container |
| 11–12 `contain-listed` / `licence-attach` | no change | licences attach to records by directory name; containment adds binary copies, never records |
| 12–13 `licence-attach` / `archive-entries` | no change | no archive is named after a `share/doc` directory |

**Predicted: 1 forced, 3 that change a document, 8 that change nothing.**

**Swap results** (`swaps.md`): 11 of 12 predictions held. 5–6 (`file-package-owners` / `therock-join`) was predicted to change documents; it changes nothing, and the code shows why.

## Order dependencies and mutations (T016, T017), predicted before running

Run against the targeted subset (`mutate.py`'s `SUBSET`, 29.5 s against about 190 s for the whole workspace, measured); a survivor is rerun against the whole workspace.

| ID | Mutation | Predicted |
|---|---|---|
| o1 | records appended after the binary entries | killed: a test of spec 1531's tier-keeping, or the installed-library baselines (R8) |
| o2a, o2b | archives joined earlier | **survive**: no committed tree has a record listing an archive (R8), so a test is built |
| k1–k4 | the kept-out rule broken | killed: the dispatcher tests (k1, k2), the `--no-binary-scan` baselines (k3, k4) |
| d1–d4 | declarations removed or added | killed: `s1718_three_passes_declare_inputs…` (all), and the recording test and deselection baselines (d1–d3) |
| p1 | the point anchor removed | killed: `s1718_three_passes_declare_inputs…` |
| s1 | C228 from no findings | killed: bundled-tree baselines (`listed_binary_ownership`, `rocm_versions_graph`) |
| s2 | default installed tree | killed: test-scope results on installed trees (possibly outside the subset, so possibly only in the full rerun) |
| n-* (13) | each pass made a no-op | all killed, each by the suite `steps.md` names for it |

**Order and mutation results** (`order_deps.md`, `mutations.md`): 27 of 27 killed. One prediction failed: o2a was predicted to survive, but this spec's archive tree catches it (C225 counts the archive as a binary read). o2b survived as predicted. Every `n-*` mutation was killed by the suites `steps.md` named.
