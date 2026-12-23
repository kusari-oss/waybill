# Baselines (plan time)

Main `24eb73c`, debug build, macOS arm64, 2026-12-23.

## Suite and CI (T001)

- Main's CI at `24eb73c` (`ci.yml`): 13 jobs `success`, 1 `skipped` (the dispatch-only eBPF lane). Realistic projects and Keyless Conformance: `success`.
- The full suite on main's source (the branch carried no source change): `Summary [ 143.545s] 11972 tests run: 11972 passed, 63 skipped`. The 11,972 passing names are in `tests-base.txt`.
- The probe (T002): `probe.sh` on main gives the rows of `specify-time.md`, byte-identical over two runs; the `pip-unlocked` tree added at analyze time leaves the others unchanged.

## Quality targets: reach of each defect

`./quality-scan.sh <waybill> ~/.cache/waybill/quality-corpus <out>` scans each cached checkout as `xtask quality` does (`--offline`, CycloneDX, `--root-name`/`--root-version`, an empty `HOME`, `GOPATH` and `GOMODCACHE`). All 18 targets scanned, exit 0. Each document was then searched for each defect's package-URL shape; the same filter finds each shape in the probe's documents (`specify-time.md`).

| Shape | Targets with it |
|---|---|
| `__PLACEHOLDER_` component, `pkg:helm/` component | none |
| gem platform variant (a version with a platform after `-`, `0.0.0-unknown` excluded) | **ruby-rails:** 32 components across 8 gems (`ffi`, `google-protobuf`, `nokogiri`, `pg`, `sass-embedded`, `sqlite3`, `tailwindcss-ruby`, `thruster`), matching the 32 such lines in its `Gemfile.lock` (`PLATFORMS`: `aarch64-linux`, `arm64-darwin`, `ruby`, `x86_64-darwin`, `x86_64-linux`). `dead-lockfile-entry` on 4 nokogiri components (`1.18.10` and three variants) and on `rails@8.1.3` |
| pypi PEP 503 twins (two pypi names in one document with the same PEP 503 name) | **pants-backend-ai:** 3, each a dotted `requirements.txt` pin beside its lock entry: `backend.ai-krunner-alpine`, `backend.ai-krunner-static-gnu`, `ruamel.yaml` |
| dotted pypi package URL without a twin | pants-backend-ai: `pkg:pypi/backend.ai@0.0.0-unknown` (its main module); python-pytorch: `pkg:pypi/sphinxcontrib.katex@0.9.11` |
| pypi `@unresolved` | cpp-mongo 10 (no lockfile beside their manifests: they stay); python-pytorch 1 (`torch`, a nested `pyproject.toml`) |
| numbered `pkg:generic/<n>@` module | none |

ruby-rails's C104 on main: `partial`, `orphaned-components-detected: 212 component(s) not reachable from root; declarations-unread: 2 gem`.

## Corpus goldens

None of the shapes above (`specify-time.md`, 28 targets). The pip agent's census of every `pkg:pypi/` string under `waybill-cli/tests/` found no dotted, underscored or upper-case pypi package URL in any golden.

## Bench fixtures (analyze time)

The 14 fixtures of `benchmark/manifest.json` (fixtures `891f6342`), scanned with main `24eb73c` (`--offline`, CycloneDX, an empty `HOME`; `debian-slim` with `--image`). All exit 0. None holds a `__PLACEHOLDER_` or `pkg:helm/` component, a gem platform variant, a pypi `@unresolved` component, a pypi package URL with `.`, `_` or upper case, or a numbered `pkg:generic/<n>@` module. Positive controls: `gem-bundler-small` has 35 gem components and no platform line in its `Gemfile.lock`; `pip-poetry-medium` has 37 pypi components; the pypi-name filter finds 1 in the probe's `pip-pyproject`. The bench is predicted byte-identical.

## `pip-unlocked` (analyze time)

Added for FR-007: `pyproject.toml` declares `waybill-fixture-plain` and `waybill-fixture-unlocked`; `uv.lock` locks only `waybill-fixture-plain`. On main: `pkg:pypi/waybill-fixture-unlocked@unresolved` with `declared in pyproject.toml; no uv.lock / poetry.lock / Pipfile.lock fallback`, though a `uv.lock` is beside it. The other probe trees' output is unchanged by the addition.

## Same-named projects (analyze time)

Two `Gemfile` applications, `x/app` and `y/app` (no lockfiles), in one scan root: one component, `pkg:generic/app@0.0.0-unknown`, `source-files` `["x/app"]`, no edges. The second project is merged away and its evidence lost (the spec's edge case; a follow-up, T032).

## Committed documents (T003)

Every `*.json` under `waybill-cli/tests/` (1,609 files, the base binary's committed output), searched per file for each shape. The same filter run over the probe's documents finds each shape (`gem-platform` 2 variants, `pip-pyproject` 1 name, `archive-gem-bare` 1 numbered module, `helm-placeholder` 35 placeholder tokens), so a zero is not a broken filter.

| File (`waybill-cli/tests/fixtures/…`) | `__PLACEHOLDER_` tokens | helm reason string | `source-files` `[""]` |
|---|---|---|---|
| `last_four_readers/helm-chart.{cdx,spdx,spdx3}.json` | 14 / 4 / 6 | 4 / 4 / 4 | yes |
| `last_four_readers/helm-chart-subcharts.*` | 14 / 4 / 6 | 5 / 5 / 5 | yes |
| `last_four_readers/helm-chart-render.*` | 14 / 4 / 6 | 4 / 4 / 4 | yes |
| `last_four_readers/helm-chart-in-tar.*` | 14 / 4 / 6 | 4 / 4 / 4 | yes |
| `last_four_readers/helm-chart-flag.*` | 0 | 2 / 2 / 2 | yes |
| `declared_document_rows/archive-members/o.*` | 0 | 1 / 1 / 1 | no |

No committed document holds a gem platform variant, a pypi package URL with `.`, `_` or upper case, or a numbered `pkg:generic/<n>@` module. (`post_move_reader_fixes/failing-reader.*` holds no helm component: the helm reader fails there.)

## Tests that pin the changed behaviour (T004)

- **helm:** `tests/helm_reader.rs` (us2 templated reference ~305-339, and ~384, 453, 559, 587, 623, 723); `tests/last_four_readers.rs` (the goldens above; `a_chart_that_cannot_be_read_is_recorded` 608-613 keeps its chart-level cases); `tests/unresolved_reason_universal.rs` 67-70 (the helm reason string); helm.rs unit tests 1185-1441 (`m236_helm_design_tier_carries_unresolved_reason` 1419-1441, placeholder tests 1324-1338, `ChartMetadata`/`ChartDep` literals 1199-1300).
- **gem:** `tests/package_archives.rs` 392-401 (`s1970_us1_a_platform_gem_is_the_same_package`, must still pass); gem.rs unit tests 2366-3513; no test holds a platform variant.
- **pip:** `pip/mod.rs` 2085-2105 (dots kept), `scan_fs/mod.rs` 3787-3788 (`normalize_dep_name`, PEP 503 already); `tests/pants_pex_reader.rs:997`; `tests/unresolved_reason_universal.rs` (`MANIFEST_UNRESOLVED_REASON`); external `transitive_parity/pip_poetry` (100 edges).
- **archives:** `tests/archives.rs:530` (asserts the source-files string, not the name); `tests/package_archives.rs` 309, 429, 642, 655.
