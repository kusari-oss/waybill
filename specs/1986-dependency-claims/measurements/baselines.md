# Committed baselines and the census (T007, T015, T021, T027)

## Phase 2 checkpoint (T007): the foundation's control

The full suite ran with Phase 2's code (the mark, the projection, `unread_only`, the deps.dev clear) and no reader setting the mark yet. 11,854 of 11,857 tests passed. The 3 failures were all in `tests/pre_join_passes.rs`, which saves its scans' log lines as baselines. The `graph completeness computed` log line prints the reason codes' `Debug` form, which gained the new field.

- `waybill-cli/tests/fixtures/pre_join_passes/{image-bound,closure-deselected,nix-eval,closure-hackage-online,closure-hackage-opted-out}.log.txt`: 5 lines, each gaining `, unread_only: []` and nothing else (checked pairwise against the base). Regenerated with `WAYBILL_UPDATE_PRE_JOIN_PASSES=1`.
- No SBOM baseline changed. With no reader setting the mark, none could; this is the control.

## US1 census (T015): `census.sh`, base `21bf784` against the US1 head

Over the 130 committed fixture trees that hold a file an affected reader reads (`census-diff.py`):

- 0 trees differ outside claims and C104/C105, so no component, edge, property or C345 changed.
- 54 trees changed: claims, C104 and C105 only.
- 85 components moved from `complete` to `unknown`, in 51 trees; 0 moved the other way, and no other claim changed.
- None of the 85 is a main module or a document subject. By ecosystem, tier and source file:

| Count | Ecosystem | Tier | Source files |
|---|---|---|---|
| 42 | maven | source | `pom.xml` |
| 10 | maven | source | `gradle.lockfile` |
| 2 | maven | source | `build.gradle` + `gradle.lockfile` |
| 2 | maven | source | `build.gradle` + `pom.xml` |
| 5 | conan | source | `conan.lock` |
| 3 | conan | source | `conan.lock` + `conanfile.txt` |
| 7 | nuget | source | `App.csproj` (a `PackageReference` no lock lists) |
| 5 | pypi | source | `requirements.txt` (not compiled) |
| 1 | pypi | source | `requirements-dev.txt` (not compiled) |
| 3 | pub | source | `pubspec.lock` |
| 5 | swift | source | `Package.resolved` |

A found defect, fixed before this census: a `gradle.lockfile` entry merged with Gradle's design-tier declaration of the same coordinate, which carries no mark, so the merge rule counted it as read. A design-tier source now abstains in a merge (`DependenciesUnread::vote`); the deduplicator's unit test covers it.

## US1's baselines and assertions (T015, continued)

The US1 full suite (11,860 tests) had 50 failures, none of them unpredicted:

- **15 `declared_requirements` verdicts:** the assertions expected `complete` for trees whose pins come only from a hand-written requirements file. They now expect `partial` (`transitive-edges-unresolvable: pypi`). c9 (OS packages) and c15 (a compiled file) stay `complete`.
- **`truthful_identities_2` (conan):** "every requirement is pinned, so conan degrades nothing" now asserts no `declarations-unread` and `transitive-edges-unresolvable: conan`. `conan.lock` 0.5 lists references, not their dependencies.
- **`cataloger_selection`, the complete-tree control:** its `py/requirements.txt` is now compiled (`# via -r requirements.in`), so the control is truly complete. Only that tree changed; the baselines built from the multi tree did not.
- **33 byte-compared baselines,** regenerated through their own switches (`<scratch>/m1986/regen.sh`, failing tests only). With the five log files, the CycloneDX and SPDX versions came to 84 JSON files. `check.py --survey`: 0 unpredicted, with:
  - 39 components moved `complete` → `unknown` in CycloneDX, and 37 SPDX 3 `NoAssertionElement` leaves added; nothing moved `unknown` → `complete`;
  - C104, C105, C341 and the SPDX E1 `complete_ecosystems` follow;
  - `cataloger_documents/pip.json` (a cataloger document, not an SBOM) lists the internal mark under `process_state`.

Found here: `parse_via` drops `-r` parents, so a compiled file whose pins are all top-level gave an empty map. A file is now compiled when any line carries `# via` (`requirements_txt::is_compiled`, with its unit test).

## US2 census (T021)

The full suite ran with US2 (11,864 tests): 1 failure, `cataloger_errors` `divergent`. That tree's lockless crate twin now has one C341 record (`cargo-lock-absent`) and `declarations-unread: 1 cargo`. Its document is `partial`, and the crate, which is the document's subject, claims `unknown`, for both dependencies and cargo's assemblies. Spec 1981's rule takes `cargo` out of the SPDX E1 list. Regenerated: `check.py --survey` over all 87 changed files, 0 unpredicted.

## US3 and US4 checkpoint (T024, T027) and the head census (T030)

- **Full suite with US3 and US4:** 11,873 passed, 0 failed, 63 skipped. No baseline beyond the 87 above changed.
  - US3: no committed baseline holds an absent imported BOM that C151 names.
  - US4: no committed baseline holds C345, because spec 1985's C345 tests assert inline.
- **`check.py --survey`:** 87 changed files, 0 unpredicted. `check.py --controls`: all 6 reported.
- **`census.sh` with the head binary:** 57 of 130 trees changed against the base. 56 changed in claims, C104 and C105 only. The 57th, `maven_resolution_rules/online-bom`, changed only in `waybill-fixture-starter-a`'s C151, the predicted US3 text (`… managed versions from the imported BOM org.waybill.fixture:waybill-fixture-bom:2.0.0 are unknown (the BOM is not in the scan root; deps.dev was not asked)`).
