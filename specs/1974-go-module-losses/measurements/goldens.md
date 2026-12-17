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
