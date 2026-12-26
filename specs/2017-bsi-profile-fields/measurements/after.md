# After: spec 2017, measured

`base.txt` is main (`059a74a`); `head.txt` is this branch. Both are from `probe.py`, `--offline`, with each tree scanned plain and with `--profile bsi-tr-03183`. The probe compiles its binaries each run, so hashes and times differ between the two files; the comparisons below scan the same trees with both binaries.

## With the profile (FR-001, FR-002)

| Tree | Component | Version (head) | executable / archive / structured |
|---|---|---|---|
| `bin-c` | C binary | file time, C350 | executable / no archive / unstructured |
| `bin-go` | Go binary | file time, C350 | executable / no archive / **structured** (BuildInfo module) |
| `bin-go` | `pkg:golang/stdlib` | `v1.27.5` (kept) | non-executable / archive / structured |
| `archive` | the tar | file time, C350 | non-executable / archive / structured |
| `archive` | its member `run.sh` | none (D3, archive member) | executable / no archive / unstructured |
| `files` | `#!` script | file time, C350 | executable / no archive / unstructured |
| `npm-lock` | `waybill-fixture-dep` | `1.2.3` (kept) | non-executable / archive / structured |
| `declaration` | `Cargo.toml` (file tier) | file time, C350 | non-executable / no archive / unstructured |

On main, with the profile, none of these had a version or any of the three properties.

## Without the profile (FR-003)

All 18 documents (6 trees × CycloneDX, SPDX 2.3, SPDX 3) are identical between main and the head, scanned from the same trees with serial numbers and times masked.

## SPDX 3 schema

The profiled SPDX 3 of every probe tree validates (`scripts/spdx3-validate-offline`). Building, a file-tier `software_File` first carried `software_packageVersion`, which the schema rejects. That's D4a: in SPDX 3 a file-tier file keeps no version, and its C350 annotation records the derivation.

## Against the predictions (`predictions.md`)

- **Probe:** as predicted.
- **The suite, near the change:** 8 failures.
  - 5 were predicted `.bsi.` baselines: 4 of spec 1712's and `installed_tree_licences`'s `doc_text.bsi`. `no_file_components.bsi` didn't change: its only component is the subject.
  - **Not predicted (3):**
    - `annotation_key_audit`: the new key was out of sorted order;
    - spec 1712's "SPDX 2.3 unchanged under the profile" test, which now states spec 2017's rule (only the derived version and C350);
    - spec 1712's schema test, which found D4a.
- **13 baselines changed:** 11 of spec 1712's and 2 of `installed_tree_licences`. `check_baselines.py` reads 13 with 0 unpredicted changes, each only by the three properties, the pinned `2026-01-01T00:00:00Z` with C350, and SPDX 3's purposes and comment (`baselines-check.txt`, run from the repository root against main `059a74ac6`; the first committed copy was a traceback from the wrong directory, caught by the review).
- **Corpora:** they scan without the profile, so no change is predicted (checked by `make verify-local` and the CI runs).
