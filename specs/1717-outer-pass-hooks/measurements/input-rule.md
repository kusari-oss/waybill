# Spec 1717 T003: the dispatcher's input rule, pinned at the base

Each row is a unit test in `waybill-cli/src/scan_fs/catalog/dispatch.rs`, module `tests::inputs`, run on `e361764e`'s `finalize_all`. "Records" lists the C255 entries in the order the dispatcher pushes them. T006 factors the rule out, and every one of these tests must pass unchanged.

| Producer | Consumer sees | Records | Test |
|---|---|---|---|
| ran, fact present | `Present(v)` | none | `a_consumer_receives_its_producers_value` |
| ran, fact present and empty | `Present("")` | none | `an_empty_value_is_present` |
| ran, fact not returned | `NotProduced` | none | `a_producer_that_returns_no_such_fact_is_not_produced` |
| ran with a known gap (keeps output) | `Present(v)` | producer's gap only | `s1698_a_producer_with_a_known_gap_still_feeds_its_consumer` |
| failed (lost) | `Unavailable` | producer's failure; consumer `input-unavailable` | `a_lost_producer_leaves_its_consumer_running_and_recorded` |
| refused at admission (lost) | `Unavailable` | consumer `input-unavailable`; producer `registration-failed` | `a_rejected_producer_is_unavailable_to_its_consumer` |
| degraded (ran without its own input) | `Present(v)` | producer's and consumer's `input-unavailable` | `a_value_produced_without_an_input_marks_its_consumer` |
| **deselected** (new) | `Unavailable` | producer `deselected`; consumer `input-deselected` | `s1717_a_deselected_producer_is_unavailable_to_its_consumer` |
| **deselected-degraded** (new) | `Present(v)` | producer of the input `deselected`; producer and consumer `input-deselected` | `s1717_a_value_produced_without_a_deselected_input_is_present_and_recorded` |
| **unregistered, not deselected** (new) | `Unavailable` | consumer `input-unavailable` only; **no record of its own** | `s1717_an_unregistered_producer_is_lost_to_its_consumer` |

## Correction to data-model.md

data-model.md said a cataloger kept out by a flag "has no status" and reads as "not produced". **That holds only where nothing is dispatched.** `--no-package-db` skips `read_all`, so there are no statuses at all, and a pass reads `NotProduced`.

**Inside the dispatch it is false.** The pilot passes every admitted cataloger to `finalize_all` but does not register the ones a flag keeps out:
- `go_binary`, under `--no-binary-scan=go` or `all`;
- the binary tier, under `--no-binary-scan=all`.

`finalize_all` puts an unregistered, non-deselected cataloger in `lost`, silently (`dispatch.rs`, the `let Some(registration) = … else` branch). A consumer of one would read `Unavailable` and be recorded `input-unavailable` (last row).

**No document shows it.** No cataloger declares either one as an input (a search of the `inputs()` declarations finds none), and no pass in this spec reads either.

**Decision:** T006 stays a pure refactor, so this row keeps its behaviour. `CatalogerStatus` reports such a cataloger as `Lost`, as the dispatcher treats it. Making a flag's exclusion read as "not produced" inside the dispatch is a separate change, with no consumer today to test it on. It is noted for #1484's part 2, which makes `--no-binary-scan` a selection.
