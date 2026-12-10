# SDK after-run (T025)

**Setup.**
- **Binary:** `target/release/waybill-after-1714`, built from the working tree that became commit `65521663` (`git diff HEAD -- waybill-cli/src waybill-common` is empty after the commit).
- **Scan:** the same SDK and the same command as T001 (`--offline sbom scan --path <sdk> --format cyclonedx-json,spdx-2.3-json,spdx-3-json`, no `--root-name`), with `RUST_LOG=info,waybill::graph_completeness::unreachable=debug`.
- **Base:** T001's documents.

## Three defects the run found, fixed before the numbers below

Each was found here, fixed, rebuilt and rescanned. All are in `65521663`.

1. **The occurrence union was quadratic on bundled trees.**
   - **What happened:** the first after-run's CycloneDX was 66,989,117 bytes against the base's 19,322,949. The component count was unchanged (3,985 → 3,990), but `components` grew from 14.4 to 45.0 MB.
   - **Cause:** each of `googletest`'s 445 nested copies (one per binary bundling it) had received all 445 locations from T013's union.
   - **Fix:** the union covers binary file PURLs only (`goldens.md`).
2. **FR-007 read test programs as googletest builds.**
   - **What happened:** 53 builds got `unrecorded-vendoring-project`. T023 predicted 4.
   - **Cause:** 48 of them are test programs in `bin/` (rocPRIM, hipCUB, rocWMMA, rocRoller) that link googletest statically. Their only compiled paths are googletest's.
   - **Fix (clarification):** only shared and static libraries qualify.
3. **A `bundled` C227 item was skipped.**
   - **What happened:** `libre2.a`, which US1's prediction placed as reachable, was uncontained.
   - **Cause:** `join_bundled`'s item is the only listing `re2@9.0.0` has of `libre2.a`, which `grpc@1.78.1` and `re2@9.0.0` both export at different versions, so FR-018 finds no owner. `contain.rs` skipped `bundled` items on the false premise that the record lists the container elsewhere.
   - **Prediction before the fix:** `libre2.a` would be contained in `re2@9.0.0` (reachable in the base) and become reachable with its nested `grpc`, and `unrecorded-vendoring-project` would go 5 → 4. All three held.

## Success criteria

### SC-001 (US1): held

- **C227-listed binary files:** 801 copies; 0 carry `unowned-binary`, from 794 files in the base. 621 are `contained-in-orphan`, 179 have no reason (reachable), 1 is `test-data-binary`.
- **Record-contained binary files:** 1,646 copies; 0 carry `unowned-binary`. 1,276 are `contained-in-orphan`, 369 are reachable, 1 is `test-data-binary`. Two files whose records disagree on version stay uncontained (C225 `file-package-containment.ambiguous` 2).
- **File → record `dependsOn` edges:** 993 → 0.
- **Shipped packages changing scope:** 0. Three non-file components differ, none in scope: `pkg:generic/elfutils` is new (US4), and the spec 1685 fingerprint identities `pkg:generic/libcap` and `pkg:generic/libnl` joined their records.
- **Per component, against US1's prediction** (`predict_reachability.py … pred-us1.tsv`, base `unowned-binary` components compared with their after reasons):

| Predicted → measured | Components |
|---|---:|
| reachable → reachable | 697 |
| `contained-in-orphan` → `contained-in-orphan` | 1,710 |
| `unowned-binary` → `unowned-binary` | 859 |
| Changed by US2–US4 or spec 1685, outside US1's prediction | 27 |

  - **The 27, by cause:**
    - 19 `unowned-binary` → `contained-in-orphan`: the 10 Dyninst libraries and `libgotcha.so.2.4.2` in the unreachable `rocprofiler-systems@1.7.0` (US3); `libcap.a`, `libpsx.a` and the renamed `nl` and `psx` libraries in unreachable records (US2); `libasm` in `elfutils` (US4).
    - 4 → `unrecorded-vendoring-project` (US3).
    - `libgotcha.so.3.0.0` and its nested `gotcha` → reachable through `rocprofiler-sdk@1.3.1` (US3).
    - `libcap` and `libnl` merged into their records (spec 1685).
  - **Before fix 3** two components differed from US1's prediction (`libre2.a` and its nested `grpc`); after it, none.
- **C45, base → after:**

| Value | Base | After |
|---|---:|---:|
| `unowned-binary` | 3,293 | 860 |
| `contained-in-orphan` | | 1,731 |
| `test-data-binary` | 60 | 28 |
| `unrecorded-vendoring-project` | | 4 |

  - **`test-data-binary`:** of the base's 60, 33 copies are now reachable, contained in a reachable lister (for example `share/amd_smi/tests/amdsmitst` under `amd_smi`); 28 keep the reason.
  - **Orphans:** "3625 component(s) not reachable from root" → 2,895.

### SC-002 (US2): held for the 10 predicted; 2 more not predicted

- **`-l` attributed 12 files:** the 10 predicted (six libnl, `libcap` and `libpsx`, each `.so` and `.a`), plus `zlib`'s two copies of `librocm_sysdeps_z` (`lib/rocm_sysdeps` and `lib/rdc/grpc/lib/rocm_sysdeps`) through `libz.so`.
- **Why T004 missed zlib:** its script skipped a file any record lists. The base `zlib@1.3.2` lists the file because spec 1645 merged the binary's own zlib identification into it, which is identification, not attribution by name or exported target. The contract's rule, as implemented, does not count it.
- **Unchanged:** `mpfr`'s and `utf8_range`'s lines attribute nothing (`several_libraries=2`). 119 `-l` matches reach files a record already attributes (`already_attributed=119`), against T004's 119 pairs.
- **A consequence T004 did not predict:** the spec 1685 fingerprint identities `pkg:generic/libcap` (10/10 symbols) and `pkg:generic/libnl` (12/12) joined `libcap@2.69` and `libnl-3.0@3.12.0`, because those records now list the files. No record was renamed (no C253). This closes the "libcap and libnl unidentified" gap spec 1685 recorded.

### SC-003 (US3): held for the 11; 5 more found at T023

- **Contained in `rocprofiler-systems@1.7.0`:** the 11 predicted builds (10 Dyninst libraries, `libgotcha.so.2.4.2`). The record is unreachable, so they are `contained-in-orphan`.
- **Contained in `rocprofiler-sdk@1.3.1`:** `libgotcha.so.3.0.0`, now reachable. T004 had said a record attributes it; it had no edge (T023).
- **`unrecorded-vendoring-project`:** 4 libraries whose chain's project is the build directory (`build`): `libfftw3_threads`, `libfftw3f_threads`, and `rdctst`'s `libgtest` and `libgtest_main`.
- **Left alone (not libraries):** 48 programs.
- **Nested children:** kept. `bundled-source-trees` grows by 2 binaries and 2 components: `libdynElf` and `libpatchAPI` gain a nested `dyninst` from their `.C` paths (FR-010a), as revised SC-003 predicted.
- **Log:** `vendored-tree builds (spec 1714) owned=12 no_record=4 ambiguous=0 already_owned=44 not_a_library=48`.

### SC-004 (US4): the predicted naming held; the count did not

- **`libasm`:** named `elfutils` from its build directory, in a versionless `pkg:generic/elfutils` (C55 `therock-sysdeps`). The component is unreachable, so `unowned-binary`, and `libasm` is `contained-in-orphan`, as predicted.
- **`sysdeps_named`:** 2 → 1, where 3 was predicted. The base's 2 were `zlib`'s two copies, which `-l` now attributes first (SC-002), so the TheRock pass skips them. They are contained in the same `zlib@1.3.2` record as before, by a different route.
- **No table-named library changed its upstream.**

### SC-005: 179 → 157

| Group | Base | After | Predicted |
|---|---:|---:|---|
| `lib/rocprofiler-systems` | 20 | 9 | 9 |
| `lib/rocm_sysdeps` | 23 | 13 | 12 |
| `lib/rocprofiler-sdk` | 1 | 0 | not at T004; 0 at T023 |
| everything else | 135 | 135 | unchanged |

- **Query:** `unowned_after.jq` is `unowned.jq` with a container counted as an owner under the same rule as an edge (a version, or a declared absence). On the base document it gives 179, equal to `unowned.jq`.
- **Why `lib/rocm_sysdeps` is 13, not 12:** `libasm`'s owner `elfutils` is versionless with no declared absence, so the rule still counts `libasm`. This was stated before the run.

### SC-006: every difference traced

**Normalised diff.** `check_containment_diff.py` on the three formats, with SPDX 3's per-scan document id masked:
- CycloneDX: moved 3,634, edge-gone 993, reason 3,127, union 50, composition 4, completeness 2, copy 2, c225 2;
- SPDX 2.3: moved 1,819, edge-gone 993, reason 3,123, union 48, completeness 2, copy 2, c225 2;
- SPDX 3: moved 1,819, edge-gone 3,658, reason 3,127, union 48, completeness 2, copy 2, c225 2.

**The lines it leaves (59, 68, 68),** all traced:
- the timestamps (two scans);
- US2's attribution: records gain the files in `source-files` and `workspace-member` gains `lib/rocm_sysdeps/lib`;
- spec 1685's merge of `libcap` and `libnl` into their records, which gain the `binary-analysis` method and `fingerprint-symbols-matched`;
- `pkg:generic/elfutils` (US4);
- the four `unrecorded-vendoring-project` libraries (US3);
- `bundled-source-trees` +2/+2 (FR-010a);
- **`test-scope-coverage` +1** in `test-directory` and in `already-scoped`: `amdsmitst` has two owners, so two copies;
- **C225 `embedded-paths` −12 read** (`static-libraries` −2): the embedded-path step reads only binaries no record attributes, and `-l` attributes 12 more.

**Corpus:** T024 and T032 (`goldens.md`).

### SC-008: sizes

| Format | Base | After | Change | Expected |
|---|---:|---:|---:|---|
| CycloneDX | 19,322,949 | 20,049,898 | +3.8% | +1% to +3% |
| SPDX 2.3 | 16,179,397 | 16,169,900 | −0.06% | under +1% |
| SPDX 3 | 22,654,652 | 23,145,545 | +2.2% | +1% to +2% |

CycloneDX is above the rough expectation. Each of 3,634 moved components' `bom-ref`, and every dependency reference to it, gains `#<owner PURL>`. The expectation was a rough one, not a measurement.

## Schema validation (T026)

**Documents:** the SDK's three from the after-run, and this spec's 8 committed baselines per format.

- **CycloneDX,** with spec 1708's `validate.py` (`.venv/spdx3-validate` interpreter), against the official schemas and their real `spdx.schema.json`. The 1.6 directory holds only 1.6's files.
  - **1.6:** 9 documents, 0 invalid.
  - **1.7:** 9 documents, 0 invalid.
  - **Positive control:** `listed_by_record` with `name` deleted from its nested components. Rejected by both (`required` at `components/items/components/items`).
- **SPDX 2.3,** against the vendored `tests/fixtures/schemas/spdx-2.3.json`:
  - 9 documents, 0 invalid. The baselines' masked `creationInfo` string was replaced by a valid object.
  - **Positive control:** a package without `SPDXID` is rejected (`'SPDXID' is a required property`).
- **SPDX 3,** with `spdx3-validate` 0.0.5 through `scripts/spdx3-validate-offline/run.py --quiet -j`:
  - **SDK document:** exit 0, 227 s.
  - **Positive control:** the SDK document with one `contains` relationship's `to` removed. Rejected: exit 1, `MinCountConstraintComponent`.

## Timing (T027)

The base and branch release binaries on the SDK, alternating, 3 rounds each, outputs discarded. Seconds:

| | Base min / median / max | Branch min / median / max |
|---|---|---|
| wall | 55.15 / 56.73 / 58.99 | 54.99 / 55.08 / 55.90 |
| user | 70.70 / 71.17 / 73.13 | 71.30 / 71.34 / 71.44 |
| sys | 41.45 / 47.92 / 48.21 | 41.32 / 50.07 / 50.45 |

The ranges overlap on every measure.
