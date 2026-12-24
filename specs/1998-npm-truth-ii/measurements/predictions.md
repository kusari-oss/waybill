# Predictions (T005), written before any source change

| Test or document | Predicted |
|---|---|
| the 36 committed documents with the member string, and their tests (`cataloger_errors`, `post_move_reader_fixes`) | the reason becomes `standalone project; no lockfile-resolved version`; nothing else; regenerated |
| `unresolved_reason_universal.rs` | fails where a standalone tree asserts the member string; updated |
| alias tests (`js_lock_truth`, `scan_npm`, `optional_dep_error_paths`) | fail where they assert an exact alias versionless; updated |
| `include_dev` unit tests passing `false` | removed or re-pointed with the parameter; no integration test changes |
| every other test | unchanged |

**Corpus:** `npm-express` (3 files): the reason string only. Every other golden unchanged (no directory with two lockfiles; no exact alias without a lockfile, to confirm by the corpus diff).
**Quality:** `npm-express` changes by the reason string; others unchanged.
**Bench:** the npm fixtures unchanged unless they hold a standalone project (checked at T015).
