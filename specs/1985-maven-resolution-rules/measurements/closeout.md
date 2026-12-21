# Close-out (T031, 2026-12-21)

## Golden regeneration (run 50752177958)

The run scanned `c6bceb3a3`, the branch head, with `-f branch` (an earlier dispatch with `--ref` alone, 50752143030, would have scanned main; cancelled before it scanned).

- **Regenerated goldens:** 88 files; 85 are byte-identical to the committed ones, and maven-guice's three differ, byte-identical to the local corpus diff's head. A whole-document sorted diff:
  - **CycloneDX:** the three edges, the orphan count (5 → 2), and `compositions[]`: 46 Maven components move from `unknown` to `complete` dependencies.
  - **SPDX 2.3:** the three edges and the orphan count.
  - **SPDX 3:** the three edges, the orphan count, and 33 `dependsOn → NoAssertionElement` relationships removed.
- **The compositions change was not predicted (SC-009).** The claim is false for externals whose POM was not read, and main makes it already for any orphan-free Maven tree (`collide`, measured). Decided with Mike: shipped, follow-up #2115 (spec.md, close-out session).
- **The run failed on purpose:** `corpus_maven_guice`, I7 `StaleDeclaration — holds`. #1235's declaration of three unexplained orphans no longer applies. It is removed from `invariant-declarations.toml`, and `docs/reference/sbom-invariants.md` says no population fails I7. The goldens were written before the failure (#1286) and are committed here.

## The corpus harness's own tests

The close-out gate failed two of them: `corpus_harness_self_tests` `m1218_a_non_go_npm_orphan_population_is_distinguishable_from_none` and `m1218_foreign_build_system_can_be_made_to_fail`. Both used maven-guice's golden as I7's failing population (#1235's three), which the regenerated golden no longer has.
- **The population test** takes maven-guice's golden with spec 1985's three edges removed (`without_the_1235_edges`), main's document before it. It asserts that I7 passes on the golden first, that exactly three edges are removed, and that I7 then fails with exactly three `pkg:maven/` components; `go-cobra` stays the control with none.
- **The foreign-build-system test** is now a plain `mutate`: I7 passes on maven-guice, and withholding the two Bazel markers fails it with exactly two.
- **The C45 row** (`sbom-format-mapping.md`) said #1234's and #1235's populations "must keep failing invariant I7"; both are now wired by their readers, and it says so.

## Success criteria

| SC | Evidence | Met |
|---|---|---|
| SC-001 | `after.md` (twalk, junit); `us1_*` | yes |
| SC-002 | `after.md` (t2099, t2099vj, t2099vn); `us1_a_managed_*` | yes |
| SC-003 | `after.md` (tversion, maven-guice); corpus golden: the three edges | yes |
| SC-004 | `after.md` (t2028); `us2_a_merged_project_keeps_every_declarations_edge` | yes |
| SC-005 | `us3_*` (byte-identical but for the serial number, C345, no host path) | yes |
| SC-006 | `us4_*`; `after.md` (#1776's case, 36 components online). Offline and unknown parents equal main except C151's text, which FR-013 changed (analyze session) | yes, with FR-013's text |
| SC-007 | `after.md` (t1777-rootonly); `us5_*` | yes |
| SC-008 | `after.md` (junit, `maven-unowned`); `us6_*` | yes |
| SC-009 | committed baselines: `check.py`, 0 unpredicted; bench, quality bands: as predicted; corpus golden: the compositions change was not predicted | no, in that one respect |

## Tasks

Each ticked task's claim was checked against the diff. Two notes:
- **T019** computes the root's modules by parsing `pom.xml` files from disk (`maven::root_module_dirs`), not through `MavenInheritanceContext.by_path`; same result, tested by `us5_*`.
- **T026's prediction** ("only the three edges … nothing else") was wrong; see above.

## Mutations

23 of 23 killed after two new tests (`mutations.md`).

## Follow-ups

- **Filed:** #2115, a dependency whose own dependencies were never read is claimed complete (Maven, pypi).
- **Drafted for Mike, not filed** (research R10):
  - an imported BOM absent from the tree, offline, leaves no record;
  - under `--maven-host-repository`, a JAR hash read from the host's repository is not recorded as the host's.
