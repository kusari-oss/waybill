# Data model: spec 1716

All state is in process, per scan. No new annotation key is written.

| Item | Where | What |
|---|---|---|
| `TestRule::TestFrameworkLibrary` | `scan_fs/test_scope.rs` | New variant. `c62()` is `test-framework-library`, and `scope()` is `Test`. It joins `TestRule::NAMING`, so C226 lists it only when non-zero, and `scoped_by_this_feature`, so SPDX 3 gives it purpose `test`. |
| `framework_library_step(components, index, scoped, kept_runtime) -> usize` | `scan_fs/test_scope.rs` | The candidates, `hold_fixpoint`, the scopes and the DEBUG events (`contracts/framework-library-rule.md`). |
| `naming::Index::hold_fixpoint` | `scan_fs/test_scope/naming.rs` | Spec 1715's, unchanged. |
| `binary::test_runner::EVIDENCE_KEY` | `scan_fs/binary/test_runner.rs` | Spec 1706's internal key, unchanged; read here for libraries too. |

## Relationships

- A framework library passes Test to the bundled trees nested in it through `inherit_nested_scope` (spec 1705), unchanged.
- `kept-runtime.by` names the runtime evidence, as in spec 1715.

## Validation

- A candidate has no parent, no scope and runner evidence, and every one of its paths has a test-scoped program as a neighbour.
- The step never scopes a program.
- After the step, a library scoped by it has C62 `test-framework-library` and scope Test.
