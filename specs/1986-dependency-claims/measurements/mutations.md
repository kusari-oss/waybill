# Mutations (T035, 2026-12-21)

32 mutations on plan.md's decision points (`mutations/mutations.py`, run by `mutations/run.py`, spec 1985's runner). Each applies one change, runs the spec's suites, the suites whose assertions it changed and the baseline suites it regenerated, records the verdict, and reverts with a fresh copy (`results.tsv`). The test selection alone, with no mutation, passed 906 of 906 tests: the positive control.

**First run:** 29 killed, 3 survived.

| ID | Mutation | Why it survived | Test added | Rerun |
|---|---|---|---|---|
| R02 | A coordinate the walk did not emit counts as read | No test checked the claim of a dependency whose POM is only in the host's repository | `spec1986_hashes_from_the_hosts_repository_are_recorded` asserts that claim is `unknown` | KILLED |
| R04 | A JAR whose embedded POM names a dependency with no JAR counts as read | Observable only beside a source-tier twin that stays a separate component; same-version twins merge into one analyzed component, which the older analyzed-tier rule degrades anyway | `a_jars_embedded_pom_is_read_only_when_every_dependency_has_an_edge`: a `gradle.lockfile` pins 1.0.0, the JAR is 2.0.0; a dropped child gives `unknown`, none gives `complete` | KILLED |
| D02 | A `Cargo.toml` a lock governs is lockless | A governed manifest's crate is normally in the lock, so the merge branch is taken | fixture `cargo-lock-stale` (a sibling lock listing only the dependency) in `us2_a_locked_manifest_records_nothing` | KILLED |

**Final:** 32 of 32 killed. The run was interrupted once by a terminal crash during R12. `dart.rs` was restored from the runner's copy (`cp`), the tree diff checked empty, and R12 onward resumed.
