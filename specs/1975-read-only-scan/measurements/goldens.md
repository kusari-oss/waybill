# Committed documents (T002 prediction, T017 result)

## Prediction (T002, before any source change)

**No committed document is predicted to change.**
- **No committed fixture is written by a scan today.** Spec 1974's full regeneration (53 update variables, 11,503 tests) left `git status` clean apart from the files it predicted. A `go.work.sum`, `go.sum` or `Cargo.lock` written into a committed fixture would have shown as untracked or modified. Every base write therefore lands in a tree a test builds in a temporary directory.
- **Go:** the `go` children's output is byte-identical with the scratch copy (research R1), so the classifier's verdicts (C60–C62) and every document built from them stay as they are. The new C196 value `scratch-unavailable` appears only when a scratch cannot be made, which no test arranges except this spec's.
- **cargo:**
  - The committed documents that carry C199 have `absent-offline` only: `component_passes/cargo_workspace.*` (one each) and the `rust-ripgrep` corpus golden (three each). They come from `--offline` scans, which never run `cargo metadata`.
  - `optional_dep_cargo_e2e.rs` scans online, but runs `cargo fetch` first, so its lock is fresh and `--locked` passes.
- **C337:** no plugin test writes under the scan root (`plugin_runs.rs`'s plugins record what they receive through an environment variable naming a file outside the tree). So no committed document gains C337.

`predictions.json` is therefore empty. `check.py` (spec 1974's, with spec 1972's masks) reports any change as unpredicted.

## The debug check's coverage (SC-005)

`git grep -n 'env_clear()' -- waybill-cli/tests` finds two sites:
- `corpus_harness_self_tests/manifest_audit_tests.rs:88` clears the environment of `git ls-remote`, not of `waybill`, so it is not a gap.
- `go_proxy_fetch_bounds.rs:79` clears the environment of the `waybill` child. T011 sets `WAYBILL_CHECK_SCAN_ROOT_UNCHANGED=1` there explicitly.
