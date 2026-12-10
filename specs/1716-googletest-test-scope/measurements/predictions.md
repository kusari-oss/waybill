# Spec 1716 T006: predictions, written before any rule exists

Each figure is marked held or failed after its run (T009, T010, T012, T014, T015).

## SDK (T014)

| ID | Prediction | Basis |
|---|---|---|
| SC-001 | `libgtest.so.1.14.0` and `libgtest_main.so.1.14.0` (each with its link) become Test, C62 `test-framework-library`. Debug events: 2 candidates, both `scoped`, with `beside_test=true`, `owner=none` and `held_by=-` | `base.md`: no parent, no incoming edge, named by nothing, `rdctst` (`test-runner`) beside them |
| SC-002 | googletest's 446 nested copies become Test, C62 `inherited`, in CycloneDX; SPDX's 1 googletest package becomes test-scoped | research R3 |
| SC-002 | abseil-cpp, fmt and ptl unchanged | runtime containers remain |
| C226 | `scoped` gains `"test-framework-library":2`; `runner-evidence` unchanged (`googletest.library` stays 2); no `kept-runtime` | |
| Other components | no other change (`check_scope_diff.py`: 448 changed in CycloneDX, 2 + 446) | |
| SC-006 sizes | CycloneDX about +110 KB (+0.55%); SPDX 2.3 about +2 KB; SPDX 3 about +3 KB | research R8 |
| SC-006 time | wall and user within noise | a handful of candidates |

## Controls (T015)

| Control | Prediction |
|---|---|
| googletest's own install | The 5 library components carrying evidence each logged `decision=owned`; 0 scoped; the document identical to its base scan, masked |
| Fedora, Debian, Homebrew | no candidates, no events; documents identical to their base scans, masked |

## This spec's trees (T009, T012)

| Tree | Prediction |
|---|---|
| `rdctst_shape` | `gt` and `gt_main` `test-framework-library`. The 3 copies of `waybill-fixture-gtest` (in `gt`, `gt_main` and `bin/waybill-fixture-x-test`) `inherited`. C226 `scoped.test-framework-library` 2 |
| `runtime_link` | `gt` held, `kept-runtime` `{by: bin/waybill-fixture-app, path: <gt's link path>}`. `gt_main` scoped (`test-framework-library` 1). The bundled tree stays unscoped, because one container (`gt`) is runtime |
| `runtime_name` | `gt` held by `waybill-fixture-user` (a name). `gt_main` scoped. The bundled tree unscoped |
| `owned` | both libraries contained, so neither is a candidate; byte-identical |
| `not_beside` | byte-identical |
| `copies` | byte-identical: the `lib/` path has no test-scoped program beside it |
| `no_inputs` | byte-identical (FR-007) |

## Committed baselines outside this spec (T010): 0 changes

No committed tree has a library carrying runner evidence beside a test-scoped program. Spec 1706's trees put the framework's libraries in `lib/` with no test program there (`products`); the other test-scope suites have no runner-carrying library.

**Corpus (T013):** 0.

## Results

| Prediction | Held | Where |
|---|---|---|
| SC-001: the pair `test-framework-library`, 2 events `scoped` | yes | `sdk-after.md` |
| SC-002: 446 googletest copies `inherited`; abseil-cpp, fmt, ptl unchanged | yes | `sdk-after.md` |
| C226: `test-framework-library` 2, `runner-evidence` unchanged | yes | `sdk-after.md` |
| "no `kept-runtime`" | the wording was wrong: spec 1715's `roctx` entry remains; nothing added | `sdk-after.md` |
| Other components: none | yes | `sdk-after.md` |
| SC-006 CycloneDX about +110 KB | +132 KB (+0.66%), 20% above | `sdk-after.md` |
| SC-006 SPDX 2.3 about +2 KB, SPDX 3 about +3 KB | yes: +1,787 B and +2,859 B | `sdk-after.md` |
| Controls: none scoped, documents unchanged | yes | `controls.md` |
| This spec's trees, each as listed | yes, all seven | T009/T012 assertions, `check_scope_diff.py` |
| Committed baselines outside this spec: 0 | yes: 11,025 tests passed | |
| Corpus: 0 | in the PR description | |
