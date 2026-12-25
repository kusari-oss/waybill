# Predictions, written before the full suite and the corpus run

Each prediction names the evidence it was made from, which was run on main's binary unless it says otherwise.

## Committed documents and tests

- **`fixture-diff.py`** (base and head binaries, 685 fixture directories): no directory changes (`fixture-diff.txt` is empty). It compares C104, C105, C255 and C341, so a fake `unknown` component dropped from a fixture would show as a new C341 item.
- **Committed documents:** none counts a C231 `unparseable-files` above 0 (57 documents carry it, every one 0). No committed document or test matches `unknown/unknown`, outside the new test.
- **Tests built in code:**
  - nine other test files mention `opkg/status`, and a search for a stanza with no or an empty `Package:` finds none;
  - `polyglot_robustness_ecosystem_106.rs` mentions "unterminated", but in a `package.json`, not a CMake file.
- **Predicted:** no committed baseline changes, and no test fails. *Inference for the tests: from a text search, not from running them on main.*

## Quality corpus

**Census** (`quality-warn-census.txt`): 18 targets, each scanned with main's binary. No warning from `package_db::scala`, `package_db::cmake` or `package_db::opkg` in any of them, including the two CMake targets. The filter was checked on three probe trees and caught each one's warning.

Predicted: all 18 targets unchanged.

## Public corpus

The cached corpus checkouts hold no `*.sbt.lock`, `build.sbt`, `Dependencies.scala`, `CMakeLists.txt`, `*.cmake` or opkg `status` file. The one image target, `image-postgres16`, is Debian, with no opkg database.

Predicted: every corpus target unchanged.

## Observed: the full suite

`Summary [ 200.744s] 11739 tests run: 11739 passed, 63 skipped`. No baseline changed, as predicted.
