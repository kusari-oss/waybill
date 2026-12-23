# Predictions (T005), written before any source change

Written 2026-12-23, from main `24eb73c` (the base binary `$S/m1993/waybill-main`), `baselines.md` (T001–T004) and the plan-time decisions. A number marked **exact count to measure** is bounded here; the bound is the claim.

## The suite (11,972 passing on main)

| Story | Test | Predicted change | Resolution |
|---|---|---|---|
| US1 | `helm_reader::us2_templated_image_ref_emits_unresolved_property` | fails: no `pkg:generic/` placeholder component, no C289/C290 | asserts the C341 `helm-image-templated` record instead |
| US1 | `helm_reader::m203_us2_1_missing_helm_binary_falls_back_to_unrendered`, `m203_us2_2_…nonzero_exit…`, `m203_us2_3_…timeout…` | fail: they detect the unrendered fallback by a placeholder component | detect it by the C341 record (and C123 `partial`, as m204 does) |
| US1 | `last_four_readers::a_helm_chart_is_unchanged`, `…inside_an_archive_is_unchanged`, `…rendered_without_helm_is_unchanged`, `a_packaged_chart_given_by_flag_is_unchanged` (and the subcharts case in the first) | fail against their goldens: placeholder components gone (all but `-flag`), C341 records and `declarations-unread: N helm` added, the dependency's `source-files` `[""]` → `["Chart.yaml"]` (all five), reason strings per kind (all five) | goldens regenerated; each line checked against `contracts/wire.md` |
| US1 | `declared_document_rows::s1723_archive_members_combine_as_today` | fails: the helm reason string in `archive-members/o.*` | golden regenerated (reason only) |
| US1 | `unresolved_reason_universal::sc001_every_reader_ships_locked_reason_string` | fails once the string leaves `helm.rs` | the new strings pinned |
| US1 | helm.rs unit test `m236_helm_design_tier_carries_unresolved_reason` | fails | per-kind reasons |
| US1 | `last_four_readers::a_chart_that_cannot_be_read_is_recorded` (and the in-tar, project, partial-loss cases) | unchanged: chart-level `name`/`version` stay required | — |
| US2 | none on main: no committed document has a platform variant | new tests only; `package_archives::s1970_us1_a_platform_gem_is_the_same_package` keeps passing | — |
| US3 | `pip/mod.rs` unit test for `normalize_pypi_name_for_purl` (~2085-2105, `zope.interface` keeps dots) | fails | asserts PEP 503 |
| US3 | `unresolved_reason_universal` (pip's `MANIFEST_UNRESOLVED_REASON` pin) | the new string added; the old one stays (no lockfile) | — |
| US3 | `pants_pex_reader::a_dotted_requirement_resolves_to_its_normalized_project`, `transitive_parity_pip_poetry` (100 edges) | unchanged: matching was PEP 503 already | — |
| US4 | none on main: no committed document has a numbered module (`archives::main_module_markers_inside_archives_name_the_archive` asserts the source-files string only) | new tests only | — |

**Every other test:** unchanged (the 11,972 names in `tests-base.txt` minus the rows above).

## Committed documents

Only the 18 helm documents of T003 (`last_four_readers/helm-chart{,-subcharts,-render,-in-tar,-flag}.*`, `declared_document_rows/archive-members/o.*`), in all three formats, as above. No other committed document changes: none holds a gem platform variant, a non-PEP 503 pypi package URL or a numbered module (T003).

## Corpus goldens

**None change.** No golden of the 28 targets holds any affected shape (`specify-time.md`; the pip census of every `pkg:pypi/` under `tests/`).

## Quality corpus (18 targets; base values are CI run 51268014595, the same tree as main)

| Target | Predicted |
|---|---|
| ruby-rails | `pkgs` 752 → **720** (8 gems' 40 components fold into 8). `edges` 1373 → **about 1357**: the 23 edges leaving the 40 become 7 (google-protobuf 10 → 2, nokogiri 6 → 2, sass-embedded 6 → 2, sqlite3 1); edges into them are re-pointed, not removed (exact count to measure). The 5 `dead-lockfile-entry` components lose 4 (nokogiri); `rails@8.1.3` keeps its reason. All within the bands (`pkgs` 653–799, `edges` 1161–1421) |
| pants-backend-ai | `pkgs` 270 → **267** (3 PEP 503 twins merge); `backend.ai@0.0.0-unknown` → `backend-ai`; edges re-pointed to the merged components (count may fall by up to 3). Within bands (243–299) |
| python-pytorch | `sphinxcontrib.katex` → `sphinxcontrib-katex`; counts unchanged; `torch@unresolved`'s reason changes only if a lockfile is beside its `pyproject.toml` (to measure) |
| cpp-mongo | its 10 pypi `@unresolved` have no lockfile beside their manifests: unchanged |
| the other 14 | unchanged |

## Bench (14 fixtures)

**Byte-identical.** None holds an affected shape (`baselines.md`, analyze time). Wall time: no measurable change (per-line and per-entry work only).

## Misses, found by the US1 story run (2026-12-23)

The targeted US1 run failed 10 tests: the 9 predicted above, and **1 that was not predicted**.

| Test | Cause | Resolution |
|---|---|---|
| `helm_reader::m203_us2_4_default_flow_without_helm_render_does_not_invoke_helm` | it asserts that the default flow "still extract[s] the templated placeholder", by `!components_by_purl_prefix(&cdx, "pkg:generic/").is_empty()`. T004 looked for the C289/C290 property names and missed this assertion, which reads the placeholder component's package-URL prefix | asserts the C341 `helm-image-templated` record, as the other four do |

The regenerated goldens changed only the 18 files T003 named. Two kinds of line were not in `contracts/wire.md` before regeneration and are consequences of FR-010: a dependency with a source gains C120 `waybill:workspace-member` and an `evidence.occurrences` entry, as every sourced component has (the contract now says so). The story's full run: `11985 tests run: 11985 passed (1 slow), 63 skipped`; every one of the 11,972 base names passes, and the 13 new ones are this story's.

## Misses, found by the quality run (T031)

- **cpp-mongo, predicted unchanged; `pkgs` 421 → 420.** `pkg:pypi/twisted@unresolved` (declared `Twisted` in a vendored `pyproject.toml`) is now covered by `twisted@24.3.0` from another project's `poetry.lock`, by FR-006's PEP 503 match and the scan-wide coverage milestone 670 chose. The census grouped twins by package-URL name, already lower-cased, so it did not see `Twisted` as a second spelling (`quality-bench.md`).
- Everything else measured as predicted: ruby-rails 720 / 1357, pants-backend-ai 267, python-pytorch, the other 14 targets, the 14 bench fixtures, and no corpus golden (`corpus-local.md`).
