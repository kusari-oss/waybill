# After the change (spec 1686)

**Date:** 2026-12-04. Measured in CI only.

**waybill:** branch `3a4e4912` against `main` `88f59aa9`.

## SDK: `measure-full`

**Run:** 47241934329 (`kusari-sandbox/waybill-fixture-therock-sdk`). **Join:** `join_after.py catch.json <run dir>`.

**C226, before and after:**

| | `locations.resolved` | `locations.unresolved` | `scoped.ctest-discovery-script` |
|---|---|---|---|
| `main` | 1213 | 528 | (absent) |
| branch | 1267 (+54) | 474 (−54) | 54 |

Every other C226 field is unchanged: `declarations`, `installed-tree`, `not-shipped`, `outside-root`, and the other three `scoped` counts (432, 22, 93).

| Criterion | Result |
|---|---|
| **SC-001** | **Met.** 54 components carry C62 `ctest-discovery-script`, all with CycloneDX `scope: excluded`. Their paths are exactly the 54 executables the census found named, with none missing and none extra; together 0.485 GB (`census.md`). |
| **SC-002** | **Met.** 2,563 components on each side, none added or removed. No component outside the 54 changes scope or its C62 value. |
| **FR-006** | **Met.** None of the 24 helpers no script names is scoped. |
| **SC-005** | **Met.** The three branch runs' CycloneDX documents are identical once serial number and timestamp are masked (sha256 prefix `4d0e25201fa7f1bc`). |

**Scan time** (not a criterion): `main` 18.74–19.51 s, branch 18.68–19.08 s. Reading 54 small scripts is within run-to-run noise.

## Corpus: `public-corpus.yml`

**Run:** 47241939491, `scanned commit: 3a4e4912c6b12c65c5ac506810e43bc8c7bbf124` (the branch head), `test result: ok. 38 passed; 0 failed`.

**SC-004: met.** All 87 regenerated files, the 84 goldens plus 3 `recall-truth.json`, are byte-identical to the committed ones, as T003 predicted (0 changes).
