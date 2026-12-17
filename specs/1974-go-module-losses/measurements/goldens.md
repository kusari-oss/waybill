# Committed documents (T002 prediction, T013 result)

## Prediction (T002, at the base `187c4758c`, before any source change)

**No committed document is predicted to change.**
- **Hidden modules:** no committed tree, cached fixture tree or cached corpus checkout has a Go module under a `.` or `_` directory outside `testdata/` and module caches (research R6).
- **`+incompatible` pairs:** none requires an `+incompatible` version beside its `/vN` sibling (R5).
- **Cache-shaped directories:** none has a `go.mod` under a `<name>@v<semver>` directory outside `go/pkg/mod`. The base reads such a module today, so the new cache rule (FR-002) would change a tree that had one.
- **`go.mod` with no `go.sum`:**
  - `golang/mod_why_scaling`'s modules (research R4) are read only by `tests/mod_why_scaling.rs`, which keeps no baseline documents; its assertions check orchestration and log fields, not component counts;
  - `golden_inputs/golang/workspace_mode`'s one requirement is a workspace member, so nothing is emitted for it; its test `golang_workspace_mode_preflight.rs` asserts log lines.
  - No committed JSON document contains these fixtures' modules (`git grep`).

`predictions.json` is therefore empty, and `check.py` (spec 1973's, with spec 1972's masks) reports any change as unpredicted.

**FR-003a:** spec 1677's `inventory_evidence` counts a Go component as whole-inventory evidence only at tier `source` or `analyzed`. So for `no-gosum`, whose requirements become `design`, no Go evidence exists.

**Predicted for `no-gosum`:**
- the Go composition is not `complete`;
- C104 is `partial`, with a `transitive-edges-unresolvable` reason naming golang (today `complete`).

The suite asserts that C104 is not `complete`; T013 records the value.

## Result (T013, branch at `08c595759`)

Every suite was regenerated with every `WAYBILL_UPDATE_*` variable but `WAYBILL_UPDATE_C249_BASELINE` (53 variables), in one `cargo nextest run --workspace`. It ran 11,503 tests: 11,499 passed and 4 failed.

**Committed documents:** none changed (`git status` empty after the run), as predicted. `check.py` had nothing to compare. This suite's own baselines (`tests/fixtures/go_module_losses/`) changed in each story's commit, as each story test asserts.

**Not predicted:** the four tests of `graph_completeness_operator_root.rs` (milestone 192) failed. Their fixture is written in code, so T002's search of committed trees for `go.mod` files without a `go.sum` did not see it. The fixture was a `go.mod` requiring `github.com/spf13/cobra v1.8.0` with no `go.sum`, which is #2032's case. They asserted `complete`, which was true only because cobra was dropped. The branch gives `partial` with `transitive-edges-unresolvable: golang`, which is FR-003a.

| fixture variant (branch binary, offline) | no root flag | `--root-name` |
|---|---|---|
| cobra required, no `go.sum` (the old fixture) | `partial`: `transitive-edges-unresolvable: golang` | the same |
| cobra required, with a `go.sum` | `partial`: `go-transitive-coverage-degraded: 1 transitive edge(s) not populated` | the same |
| no requirement | `complete` | `complete` |

The fixture now requires nothing. That gives the components the old fixture gave on the base (the main module and `stdlib`) and keeps `complete` true.

Found while checking the change: disabling milestone 192's synthesis (`bfs.rs`, `if !is_native_root`) fails none of the four tests, with either fixture, because the main module already seeds the golang root. The synthesis is covered by `bfs.rs`'s `m192_*` unit tests: 4 of 6 fail with it disabled. This is not changed here.

**`mod_why_scaling` (R4):** its assertions passed, as predicted.

**`no-gosum` (FR-003a):** T002 predicted `partial` with a `transitive-edges-unresolvable` reason naming golang. The value is `partial`, with `orphaned-components-detected: 1 component(s) not reachable from root; transitive-edges-unresolvable: golang`. The orphan is the `// indirect` requirement, `unresolved-indirect-require`, as in `with-gosum`; that follows from the FR-003 amendment. The Go `assemblies` composition is `incomplete` (`with-gosum`: `complete`).

## Corpus goldens (T016)

**Prediction:** no golden changes. The three Go targets (go-cobra, go-opentelemetry, pants-example-golang) are cached locally. Their 31 `go.mod` files include none under a `.` or `_` directory, none without a `go.sum`, and no `+incompatible` requirement beside its `/vN`.

**Result:** `public-corpus.yml` with `regen_goldens`, run 50155707863, scanned commit `f9c5333362828f300e5440b75aac62046afcfb19` (its summary names the scanned commit apart from the workflow definition's `073ff2c1f`). It regenerated all 28 targets and reported every golden byte-identical. Checked independently: the artifact's 88 files equal the 88 committed files, 0 differing, 0 missing.
