# Close-out (T028, 2026-12-20)

PR #2101. Commits `45c203cb` (the spec), `63b70105` (solr's band, the Gradle
bench rows), and this close-out.

## Success criteria

| SC | Evidence | Met |
|---|---|---|
| SC-001 | `us1_projects_are_components_and_declarations_hang_off_them` (every Maven component has an incoming edge from its project; the subject reaches the root project), `us1_under_an_npm_subject_no_gradle_component_is_an_unexplained_orphan` (the projects carry `foreign-build-system`; their declarations hang off them) | yes |
| SC-002 | `real-trees.md`: 42 of 42 Gradle-declared Maven components have an edge from their project (0 on main); C105's orphan count 547 → 569, the 22 project components | yes, with one reading: an unreachable declaration is explained by C151, the classifier's own definition (`already_explained`), not by a C45 `waybill:orphan-reason`, as on main |
| SC-003 | `us3_two_scans_from_different_directories_are_identical` (CycloneDX, SPDX 2.3 and SPDX 3 equal apart from the serial number, name and namespace; none holds the scan root's path); `us3_the_cache_tier_cites_the_build_file`; `gradle_options_context` without its mask | yes, in all three tiers |
| SC-004 | `census.sh`: 0 violations in 414 tracked CycloneDX documents (2 on main) | yes |
| SC-005 | `us4_compile_only_is_optional`, `us4_kotlin_compile_only_is_optional` | yes, in both DSLs |
| SC-006 | `us5_an_unreadable_kotlin_declaration_is_recorded_and_counted` | yes |
| SC-007 | `check.py` (21 baselines, 7 controls), `real-trees.md`, `nightly.md`, `corpus-local.md`, the regeneration below | yes for bands, the bench and the corpus, each predicted locally from base against head before CI. For committed test baselines, three (`malformed`, `archive-members`, `split`) were found by the suite during implementation, not by research M3 (`baselines.md`); each was explained and added to `check.py` before the regeneration |

## Decided or found during implementation

All in `spec.md`'s clarifications, each with a test:
- no role for project components, superseding G1 (Mike's decision, `subject.md`);
- an include path's implicit parents (`implicit-parent`);
- declarations named by package URL (`same-artifact`, found on opfab);
- C151's rule refined to "a merge adds no contradiction" (the pip VCS line);
- #1843 in the subprocess and cache tiers;
- FR-005 in the Kotlin DSL reader;
- `testFixtures(project(…))` in both readers (found on bitwarden).

## Tasks

Each ticked task's claim was checked against the diff: T001–T027 are done as
written, apart from the changes the decisions above made to them (noted in
`tasks.md`). Mutations: 27 of 27 killed after one added case (`mutations.md`).

## Follow-ups, drafted for Mike to file

1. A Gradle root project as the document's subject (needs lockfile pin
   ownership and Kotlin DSL subproject components first; `subject.md`).
2. pip: an unnamed VCS requirement is source tier with C151, which C151's
   contract reserves for design tier.
3. Project components for `--gradle-resolve` and the Kotlin DSL reader (with
   its root's invented `@0.0.0`).
4. `testFixtures(project(':x'))` as a test-scoped edge to project x.

## Corpus

- **Regeneration:** `public-corpus.yml` with `regen_goldens`, run 50696472608,
  scanned `63b70105` (its log's "scanned commit"). All 88 files of
  `corpus-goldens-regen` (87 goldens and the README) are byte-identical to the
  committed ones, as `corpus-local.md` predicted, so no golden is committed.
  The first dispatch, run 50693189938, was never scheduled (no job after 30
  minutes) and was replaced.
- **Final read-only run:** dispatched after this commit (T029); its checkout
  SHA is checked against the branch head. No commits after it.
- **PR checks:** Kusari Inspector fails in 1 s without scanning: the PR
  changes 115 files, over its 100-file limit, as on #2084 and #2097.
