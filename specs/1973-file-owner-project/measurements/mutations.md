# Mutations (T021)

`measurements/mutations.py` on the PR head `6d387baf8`: each decision point broken alone, the named tests run with `cargo nextest run -p waybill --lib --bins --test file_owners -E <filter>`, the file then restored by copy. Sources were unmodified afterwards (`git status`).

| | decision point | result | killed by |
|---|---|---|---|
| m01 | `flake_owners` walks up | killed | `nix::tests::a_project_above_the_flake_owns_it_when_nothing_nearer_does` |
| m02 | every main module of the directory, not the best | killed | `us1_every_project_in_the_flakes_directory_owns_it` |
| m03 | the submodule when it is the only project | killed | `us1_a_submodule_owns_a_flake_in_its_directory` |
| m04 | no owner gives the subject's anchors | killed | `us1_a_flake_with_no_project_is_the_subjects`, a nix unit test |
| m05 | `project_dir` reads the reader's hint | killed | 3 unit tests, `us1_a_crate…`, both `us4_` tests |
| m06 | an archive member ignores its hint | killed | `s1973_an_archive_member_ignores_its_hint`, root selection's cargo-hint test |
| m07 | spec 1642's directory preference | killed | `s1973_a_recorded_directory_is_preferred_to_a_lockfile` |
| m08 | the pip reader's requirements test | killed | a unit test, `us3_…` |
| m09 | `depends` names the package URL | killed | `each_node_names_its_own_targets_package_url`, `us2_…` |
| m10 | flake anchors on the non-runtime list | **survived** | equivalent on every tree (below) |
| m11 | `pass:nix-flake-inputs` after the CMake passes | killed | only the pass-order test (`s1717_the_built_in_list_is_admitted_in_its_order`) |

**m10.** `scope_propagation::anchor_seeds` already drops any candidate whose own lifecycle scope is non-runtime (`is_runtime_seed_candidate`), and every flake input carries `LifecycleScope::Build`. So a flake anchor is never a runtime seed, listed or not. Research R5's reason for listing it (it would otherwise seed runtime reach) was wrong and is corrected. The entry is kept: it states spec 1642's rule for anchors from a build-only file, and would matter only if a flake input's final scope became runtime, which no reader does today.

**m11.** No suite tree has a CMake project that a submodule or record absorbs beside a flake, so only the order test pins the position. The reason for the position is recorded in `plan.md` (US1) and in the pass list's comment.

**m01, and the suite's single-project trees.** In `flake-under-project` and `flake-above-project` the one crate is the document's subject, so "the crate owns the flake" and "the subject owns it" give the same edge. The suite tests pass under m01, and the unit tests decide. A second, unrelated project in those trees would make the subject the placeholder and separate the two; not done, because their baselines were saved at the base.
