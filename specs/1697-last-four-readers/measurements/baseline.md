# Baselines (FR-006)

Base commit `18f4e022b5b4fb2e077b74ff3bfc73aca32d4c38`, debug binary built there. Saved by `WAYBILL_UPDATE_LAST_FOUR_BASELINE=1 cargo nextest run -p waybill --test last_four_readers` into `waybill-cli/tests/fixtures/last_four_readers/`, before any production change; then run without the variable: 7 tests, 7 passed.

Every scan is `--offline --no-deep-hash`, with an empty `PATH` (so no `helm`), a temporary `HOME`, a fixed timestamp, the placeholder version and a named root. Each tree is scanned three times and the three results must be identical; the three formats must hold the same packages. A baseline is the three masked documents plus the WARN lines as a sorted set.

| Baseline | Tree | Control |
|---|---|---|
| `yocto-manifest` | this repository's `golden_inputs/yocto_manifest_basic` | the manifest's `pkg:opkg/` packages, one of them a host tool |
| `yocto-manifest-and-opkg` | the same plus an opkg database naming one manifest package | that package is one component |
| `pants-pex` | `pants_pex/multi_resolve`: three Pex lockfiles | the `pkg:pypi/` packages; `waybill:resolve-ownership` lists the three discovered resolves |
| `pants-pex-and-jvm` | `pants_namespace_collision`: two Pex lockfiles and a JVM lockfile | one summary with `python:` and `jvm:` names: parts from two producers |
| `helm-chart` | a chart with one dependency, one concrete image and one templated image | `pkg:helm/` and `pkg:docker/` components; `waybill:image-extraction-completeness: partial`; no warning |
| `helm-chart-subcharts` | the same with a `Chart.lock`, a subchart directory and a packaged subchart | the lock's version; the packaged subchart; the directory subchart is not read |
| `helm-chart-render` | the first chart with `--helm-render` and no `helm` | one warning (the fallback); the same packages as without the flag; no C255 |
| `helm-chart-in-tar` | a gzip tar holding a chart | the inner scan's Helm components |
| `helm-chart-flag` | a packaged chart given with `--helm-chart` | Helm components |
| `other` | a `requirements.txt` | nothing from the four readers, neither document-scope statement, no warning |

## After the move

All ten baselines byte-identical with the three readers moved and the stub deleted (commit `14134740`).

## Masked

The directory a packaged subchart is unpacked into has a random name and is in the document at the base commit (`readers.md`, "Found"). Baselines replace it with `<subchart>`, as they replace the scan root and the archive scratch directory.

## Corrected while saving

Two controls first looked for document-scope properties by guessing their names; the real names are `waybill:resolve-ownership` and `waybill:image-extraction-completeness`. One control expected a directory subchart to be read; it is not. No baseline was edited to fit an assertion.
