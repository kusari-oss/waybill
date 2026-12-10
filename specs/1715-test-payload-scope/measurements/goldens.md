# Spec 1715: committed baselines and the corpus

## This spec's trees (T016, T021)

Base baselines were saved at `7c14accc`, before any production change (T004), and kept outside the repository.
- **`examples` re-saved once:** its tree changed after T004. On a case-insensitive filesystem, `Examples/` and `examples/` were one directory, so the case rule was not exercised (T015's positive control found it). The tree was moved to `share/waybill-fixture-y/Examples/`.
- **How it was re-saved:** with `test_scope.rs` and `scan_cmd.rs` restored to `53ef1f92` and `naming.rs` set aside. That commit carries only the Phase 2 reading, which T010 showed leaves every document byte-identical to the base. The files were restored with `cp` and checked with `cmp`.

`measurements/check_scope_diff.py <base> <new>` requires every difference to touch a component one of the three new rules scoped, or C226. As a positive control, it catches a renamed component planted in a copy of `runtime_holds`.

| Tree | Scoped by a new rule | CycloneDX | SPDX 2.3 | SPDX 3 | Prediction |
|---|---|---|---|---|---|
| `named_same_dir` | 3 | ok | ok | ok | held |
| `named_by_segment` | 1 | ok | ok | ok | held |
| `runtime_holds` | 1 | ok | ok | ok | held |
| `helper_chain` | 3 | ok | ok | ok | held |
| `copies` | 0 | identical | identical | identical | held |
| `examples` | 7 | ok | ok | ok | held |
| `examples_unrecognised` | 0 | identical | identical | identical | held |
| `unlinked_neighbour` | 0 | identical | identical | identical | held |
| `no_inputs` | 0 | identical | identical | identical | held |

## Other committed baselines

Predicted: 0 changes (`predictions.md`). **Held:** with US1–US3 in place, the full workspace suite passes, `Summary [ 180.259s] 11001 tests run: 11001 passed, 61 skipped`. Its only changed baselines are this spec's own.

An earlier run is void, and recorded so the gap is visible: `target/debug/waybill` was rebuilt while it ran, so tests that started after the rebuild used the new binary. Its only failure was `s1715_examples`, the tree the samples rule changes.

## Corpus (T022)

Predicted: 0 changed goldens (research R10). Result recorded in the PR description, per the no-post-corpus-commit rule.
