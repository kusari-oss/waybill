# Close-out (T033)

Each ticked task's claim checked against the code and tests, 2026-12-19, on
the follow-up branch (after #2084 landed at `be28cfd`).

## Tasks whose claim did not hold as written

| Task | Claim | What was true | Now |
|---|---|---|---|
| T002 | the helper scans "all three formats" | it wrote CycloneDX only | scans all three; `every_identity_is_the_same_in_all_three_formats` compares each fixture's package URLs across them (the subject is in CycloneDX `metadata.component`) |
| T007 | a parameter on `compute_graph_completeness` | `apply_unread_declarations`, chained in `for_document` | as built; the contract was corrected at implement time |
| T009(d) | a unit test in `maven.rs` for `${project.artifactId}` and a `<properties>` group | covered only by `us1_an_unresolvable_group_is_recorded_not_emitted` (the `maven-unresolvable` fixture) | unchanged; the integration test covers both expansions |
| T010 | `resolve_with_properties` falls back to the parent; the JAR-embedded keys are resolved | every caller passes `effective_self_coord`; JAR keys unchanged (they come from `pom.properties`, which has its own guard) | as built; research R1 records both |
| T012(a) | "C104 not degraded by conan" | not asserted | asserted in `us2_the_lock_gives_versions_revisions_and_transitive_packages` |
| T012(d) | a unit test for `user`/`channel` and the dropped timestamp | none existed | `spec1981_a_lock_reference_gives_its_qualifiers`; mutation M30 kills against it |
| T014 | update `scan_conan.rs` and `scan_vcpkg_conan_cross.rs` | neither asserts a tier; both passed unchanged | nothing to change |
| T023(b) | a `gradle-unread/` fixture | a temporary tree inside the test, with synthetic names | unchanged |
| T031 | PR, regen, final corpus run, no commits after | #2084 landed at `b1f118403` before the regen and mutation round finished | the goldens, tests and records follow in a second PR (`goldens.md`) |

The other tasks' claims hold as written.

## A defect the close-out found

The gate on the close-out tree failed the corpus harness's self-test
`pants_targets_agree_across_formats`: example-django's root had 12 direct
dependencies in the regenerated golden, not 15. The 12 merged requirements
cite `requirements.txt`, and spec 1537's `direct_members` took the lock's
edges between them for the file's `# via` lines, so `django`, `pytest` and
`requests` (each also a dependency of another requirement) were dropped from
the root. #2084 had landed with it. Fixed in the follow-up PR, with a test that
fails without the fix (research R7). The local corpus diff of #2084 did
show it, but its comparison printed only the first six of the root's changed
edges, and `corpus-local.md` said "12 edges retarget" without counting them:
9 did, 3 were lost. A count stated without being counted.

## Success criteria

| SC | Evidence | Met |
|---|---|---|
| SC-001 | `scan.sh` on the 7 fixtures (quickstart): no purl with `${`, `[` or `]`; vcpkg zlib versionless with `>=1.3` | yes |
| SC-002 | `pants`: 2 Python components, `waybill-fixture-ranged@1.2.0` and `waybill-fixture-gitpkg@0.4.0?vcs_url=…`, each citing both files | yes |
| SC-003 | `conan`: `waybill-fixture-transitive@0.2.0` and `waybill-fixture-ranged@1.3.1`, with `rrev` | yes |
| SC-004 | `gradle`: 4 Maven components; an unread notation is counted (`us5_an_unreadable_notation_is_recorded_and_counted`) | yes |
| SC-005 | `real-trees.md` | yes; each residual recorded |
| SC-006 | `corpus-local.md`, `goldens.md` | **partly.** `pants-example-python`, and the `design` phase leaving `pants-example-django`'s lifecycle phases, were not predicted before the change. Both were found by the local diff and the regenerated goldens, explained, and verified with `check.py` before commit. |

## Follow-ups, filed 2026-12-20

Each was filed after this spec landed; the issue number follows its item.

1. **Maven: the version-only placeholder copy.** A dependency whose version
   alone is unresolved is a second, `@unknown` design-tier component beside the
   module's own (research M2); 89 on powsybl-core. #2087.
2. **Maven: `<plugin>` and `<profile>` dependencies** are read as ordinary
   dependencies (`parse_pom_xml` takes any `<dependency>` outside
   `dependencyManagement`). #2088.
3. **A main module that is also a dependency loses its own directory** from
   `waybill:source-files` when the two merge: on main's `maven-unknown`
   fixture and this branch's `maven` fixture, `waybill-fixture-core` cites only
   `waybill-fixture-app/pom.xml`. This spec makes such merges more common.
   #2086, a regression; fixed by #2094 (`743cc95`). Fixing it found #2095: a
   managed `<scope>` is not applied, and a coordinate several modules declare
   takes the first declaration's scope.
4. **Static-tier Gradle components have no edge** from their project ("US3
   emits COMPONENTS ONLY"): operatorfabric-core's 41 new components are
   orphans. #2089.
5. **conan:** `conanfile.txt` `[test_requires]` is skipped without a record
   (probe: a recipe with `[requires]` and `[test_requires]` gives only the
   former), and `conanfile.py` list syntax drops a range containing a space
   (research R4). #2090.
6. **composer and dart ranges inside purls** (FR-015's recorded exception).
   #2091.
7. **Kotlin DSL declarations** are not counted as unread; only the Groovy
   reader records them. #2092.
8. **pip's C341 reasons** do not lower graph completeness (research R6): a
   decision to revisit, not a defect. #2093.
