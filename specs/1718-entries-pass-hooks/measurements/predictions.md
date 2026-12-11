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
