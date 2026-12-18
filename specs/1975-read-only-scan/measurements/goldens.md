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

## Result (T017, branch at `f6524a974`)

Every suite was regenerated with every `WAYBILL_UPDATE_*` variable but `WAYBILL_UPDATE_C249_BASELINE` (54 variables). The run was one `cargo nextest run --workspace` with the test-suite check on (`.cargo/config.toml`): 11,535 tests run, 11,535 passed.

- **No other writer in the suite:** every test that scans ran with the check, and none failed it.
- **SBOM documents:** no committed SBOM document changed, as T002 predicted. This spec's own suite, `read_only_scan.rs`, changed only as each story's commit shows (the `cargo-stale` case).
- **Subprocess call logs:** these changed after T002, from T003's decisions. The change was predicted when T013 made it, before this regeneration.
  - The 13 Nix stub call logs (`command_passes/`, `nix_closure_cataloger/`, `pre_join_passes/`) gain `--no-write-lock-file` on the lines that evaluate the project's flake. Compared with the flag removed, no line differs.
  - The 5 Gradle argv logs (`catalog_facts/gradle_options/`) gain `--project-cache-dir <scratch>`, the path masked by the test. They were committed with T013; again no line differs with the flag removed.

## Corpus goldens (T020)

**Prediction:** no golden changes (research R7). The Go children's output is unchanged, and the corpus scans run with `--offline`, which never runs `cargo metadata`.

**Result:** `public-corpus.yml` with `regen_goldens`, run 50203844052, scanned commit `801e01b50dcf03af6a93a73307244f60838a1c8f`, as its summary names it, apart from the workflow definition's `2b5f7874e`. It regenerated all 28 targets and reported every golden byte-identical. Checked independently: the artifact's 88 files equal the 88 committed files, 0 differing, 0 missing.

The corpus job builds and tests with `--release`, so the debug-build check did not run on the corpus targets; this result covers the documents only.
