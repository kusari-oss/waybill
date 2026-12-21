# Tasks: A document claims only the dependency information the scan read, and says where what it holds came from (spec 1986)

**Input**: `specs/1986-dependency-claims/`: spec, plan, research R1–R10, data-model, contracts/dependency-claims.md, quickstart, and measurements (`claims-probe.sh`, `lockfile-probe.sh`, `corpus-reach.sh`, `specify-time.md`, `clarify-time.md`).
**Tests**: included. Each story's tests come first, and fail before its change.

**Loop** (plan "Iteration and verification"):
- **After each task:** `cargo nextest run -p waybill --no-fail-fast --color never --bins --test dependency_claims <touched test files>`, plus `cargo clippy --workspace --all-targets`. `waybill-cli`'s unit tests are in its binary, so `--bins` runs them.
- **After each story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building. It is also the census of byte-compared baselines. Regenerate each failing baseline, explain it with `check.py`, then `git restore` it until T030.
- **Predictions:** from the base binary's output against the head's.
- **Before the PR:** `scripts/corpus-diff-local.sh 21bf784`.
- **The gate:** once, at the end.

Research line numbers come from read-only surveys at `21bf784`; re-read each site before changing it. Revert any experiment with `cp` (new mtime), never `git checkout` or `cp -p`. Never pipe a check through `head`. Rebuild `target/debug/waybill` (`cargo build -p waybill --bin waybill`) before scanning with it. Unit-test modules that `.unwrap()` carry `#[cfg_attr(test, allow(clippy::unwrap_used))]`.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Keep main's binary (`21bf784`, `<scratch>/m1985/waybill-main`) as `<scratch>/m1986/waybill-base`, and record its commit in `specs/1986-dependency-claims/measurements/before.md`. With it, offline and with a fresh `HOME`, save these in `<scratch>/m1986/base/` for T029:
  - the output directories of `claims-probe.sh` and `lockfile-probe.sh`;
  - `waybill-cli/tests/fixtures/maven_resolution_rules/online-bom`, offline;
  - the #2117 tree, with and without `--maven-host-repository` (spec "Measured starting point");
  - the quality corpus's `maven-guice` and `python-flask`, with the harness's flags.
- [X] T002 [P] Create `waybill-cli/tests/dependency_claims.rs` and `waybill-cli/tests/fixtures/dependency_claims/`, with synthetic `waybill-fixture-*` names.
  - **Trees from the probes:**
    - `maven-declared/`, `pip-requirements/`, `pip-requirements-compiled/` (two pins, one `# via` the other), `pip-pyproject/`, `pip-pyproject-uv/` (the same pin also in `uv.lock`);
    - `pip-dist-info/` (`usr/local/lib/python3.12/site-packages/<pkg>.dist-info/METADATA` with one `Requires-Dist`, a location the pip reader searches, `dist_info.rs:235-247`; `.venv/` is git-ignored);
    - `nuget-reference/`, `nuget-lock/`, `bazel-dep/`;
    - the six `flat-*` lockfile trees and the `graph-*` controls of `lockfile-probe.sh`, plus `flat-stack-lock/` (a `stack.yaml` with a `stack.yaml.lock` pinning one Hackage package);
    - `cargo-lockless/`, `cargo-locked/`, `cargo-workspace/` (a member governed by the root's `Cargo.lock`);
    - `cargo-lock-outside/` (`Cargo.lock` at its top, a member at `member/Cargo.toml`, scanned with `--path …/member`, so the lock is outside the scan root);
    - `gem-lockless/`, `gem-locked/`, `gemspec-lockless/`;
    - `swift-manifest/` (with a `github.com` URL; research R5);
    - `maven-in-tree-repo/` (a repository inside the tree that holds the dependency's POM and JAR).
  - **Helpers,** as in `tests/maven_resolution_rules.rs`: `scan(name, extra_args, env)` in all three formats, `--offline` and a fresh `HOME` by default, with `same_identities_in_all_formats` run on every scan.
    - `deps_claim(cdx, purl) -> Option<&str>`: the aggregate of the dependencies record that lists it.
    - `spdx3_no_assertion(spdx3, purl) -> bool`.
    - `reason(cdx)` and `unnamed(cdx)`, for C105 and C341.
- [X] T003 [P] Copy spec 1985's `measurements/check.py` to `specs/1986-dependency-claims/measurements/check.py` with `BASE = "21bf784"`. Teach it the `compositions` change kind: a ref moving from a `complete` dependencies record to the shared `unknown` one, and a `complete` record emptied. Save the census as `specs/1986-dependency-claims/measurements/census.sh`.

---

## Phase 2: Foundational (blocks every story)

- [X] T004 Add the mark (research R1, data-model).
  - Register `waybill:dependencies-unread` as `KeyKind::Internal` in `waybill-common/src/types/annotation_keys.rs`.
  - Add `DependenciesUnread { List, Declarations }` with `as_str`, plus `mark(entry, kind)`, in `waybill-cli/src/scan_fs/package_db/mod.rs`.
  - Add the merge rule to `waybill-cli/src/resolve/deduplicator.rs`: the merged component keeps the key only if every member had it, and `"list"` wins over `"declarations"`.
  - Unit tests, red first:
    - the key is never emitted in any of the three formats;
    - marked + unmarked gives unmarked;
    - marked + marked gives marked.
- [X] T005 Project the mark in `waybill-cli/src/generate/cyclonedx/compositions.rs` (research R3).
  - Add `EcosystemCoverage.unread`.
  - In `build_compositions`, leave unread refs out of `complete` dependencies records, add them to the shared `unknown` record, and drop a `complete` record that is left empty.
  - Make `dependency_claims()` put unread refs in `unknown`, and `has_complete_record()` agree with what is emitted.
  - Make `root_complete` false when the subject component is marked.
  - Unit tests, red first, for each rule, including a mixed ecosystem (one read and one unread member) and a marked subject.
- [X] T006 Add the reason's sidecar field (research R4).
  - Add `TransitiveEdgesUnresolvable.unread_only` in `waybill-cli/src/generate/graph_completeness/reason_codes.rs`.
  - In `classify_transitive_edges_unresolvable` (`graph_completeness/mod.rs`), name each `"list"`-marked component's ecosystem, and fill `unread_only`.
  - In `degraded_ecosystems` (`compositions.rs`), skip `unread_only`.
  - Unit tests:
    - a marked source-tier component names its ecosystem with the template unchanged;
    - `unread_only` does not degrade the ecosystem;
    - a design-tier cause in the same ecosystem still degrades it;
    - a `"declarations"` mark names nothing.
- [X] T007 Clear the mark in `waybill-cli/src/enrich/deps_dev_graph.rs::enrich_dep_graph` on every seed with an answer and every node it emits. Unit test with a recorded answer.
  - **Checkpoint:** run the full suite. No reader sets the mark yet, so **no baseline may change**. This is the foundation's control.

---

## Phase 3: User Story 1 — a dependency's dependencies are claimed complete only when they were read (P1) 🎯 MVP

**Goal:** FR-001–FR-003. **Independent test:** the T002 trees, in all three formats.

- [X] T008 [US1] Write the tests (red) in `waybill-cli/tests/dependency_claims.rs`.
  - **Should become `unknown`:** spec US1 scenarios 1–3 for `maven-declared`, `pip-requirements`, `pip-pyproject`, `nuget-reference`, `bazel-dep`, the six `flat-*` trees and `flat-stack-lock`. Each has CycloneDX `unknown`, an SPDX 3 `NoAssertionElement` and C105 `transitive-edges-unresolvable: <eco>`, and the project's claim stays `complete`.
  - **Should stay `complete`:** the controls (scenario 4) — `pip-requirements-compiled`, `pip-pyproject-uv`, `pip-dist-info` (spec edge case: `Requires-Dist` read), `nuget-lock`, `maven-in-tree-repo`, the `graph-*` trees and the `ctl-*` locks.
  - **Online (scenario 5):** a wiremock deps.dev answers `:dependencies` for the `maven-declared` dependency, and the claim is `complete`. *As built:* the CLI's graph client always calls `api.deps.dev`, since `WAYBILL_DEPS_DEV_URL` redirects only Maven's `:requirements`. So scenario 5 is covered by T007's unit test, which runs `enrich_dep_graph` against wiremock, and by T029's live guava scan.
- [X] T009 [P] [US1] Maven marks in `waybill-cli/src/scan_fs/package_db/maven.rs` (research R2):
  - the walk returns a per-coordinate "POM read in the tree, edges emitted" set, and `pom_dep_to_entry`'s entry is marked unless it is in that set;
  - mark cache-miss leaves, host-read POMs (`PomSource::Host`), `pom.properties`-only and sidecar-identified JARs, shade ancestors, and an embedded-POM JAR with a dropped followed child;
  - the main-module merge (4642) applies the T004 rule.
- [X] T010 [P] [US1] pip marks in `waybill-cli/src/scan_fs/package_db/pip/{requirements_txt.rs,mod.rs,pipfile.rs}`:
  - mark the pins of a file whose `parse_via` is empty;
  - mark exact `pyproject.toml` pins and `Pipfile.lock` packages;
  - `merge_without_override` applies the T004 rule.
- [X] T011 [P] [US1] NuGet marks in `waybill-cli/src/scan_fs/package_db/nuget/{mod.rs,deps_json.rs,pe_clr.rs}`: a `PackageReference` the lock does not list, `.deps.json` packages, and DLLs.
- [X] T012 [P] [US1] Bazel marks in `waybill-cli/src/scan_fs/package_db/bazel.rs`: every `bazel_dep` and `WORKSPACE` archive.
- [X] T013 [P] [US1] Gradle marks in `waybill-cli/src/scan_fs/package_db/gradle/{lockfile.rs,cache_reader.rs}`: `gradle.lockfile` packages, and cache-tier coordinates whose POM is not cached. Add a test that `--gradle-resolve`'s merge with a lockfile entry leaves it unmarked; a stub `gradlew`, as the existing subprocess tests use, is enough.
- [X] T014 [P] [US1] Marks for `pubspec.lock` (`dart.rs`), `conan.lock` (`conan.rs`), `cabal.project.freeze` and `stack.yaml.lock` (`haskell.rs`), and `Package.resolved` (`swift/lockfile.rs`), all in `waybill-cli/src/scan_fs/package_db/`.
- [X] T015 [US1] **Checkpoint:** T008 passes. *As built:* `measurements/baselines.md` records the census; a design-tier source now abstains in a merge (found here), and a requirements file counts as compiled when any line carries `# via` (`is_compiled`, since `parse_via` drops `-r` parents). Regenerated baselines are kept, not restored, so each later census shows only what is new; `check.py --survey` still compares all of them with the base. Run the full suite, then explain every changed baseline with `check.py`: compositions refs, the SPDX 3 leaf, C104 and C105 only. Write the census into `measurements/baselines.md`, with the controls that did not change.

---

## Phase 4: User Story 2 — a manifest whose dependencies were not emitted is not claimed complete (P2)

**Goal:** FR-004. **Independent test:** the cargo, gem and swift trees.

- [X] T016 [US2] Write the tests (red) in `waybill-cli/tests/dependency_claims.rs`.
  - **Lockless trees:**
    - each gets one C341 record with the contract §3 reason and declaration, and C105 `declarations-unread: 1 <reader>`;
    - in `cargo-lockless` and `gem-lockless`, neither the project nor the root is in a `complete` record;
    - `gemspec-lockless` records its runtime dependency with `file` the gemspec;
    - `cargo-lock-outside`, scanned at `member/`, records its dependency as `cargo-lock-absent` (spec edge case: a `Cargo.lock` outside the scan root is not read).
  - **Controls:**
    - `cargo-locked` and `gem-locked` record nothing and are unchanged;
    - `cargo-workspace`'s member records nothing;
    - with a `Package.resolved`, swift records nothing (its component is `unknown` per T014).
- [X] T017 [US2] Add `CargoLockAbsent`, `GemLockAbsent` and `SwiftResolvedAbsent` to `UnnamedReason`, with `as_str` and `unread_reader`, in `waybill-cli/src/scan_fs/package_db/identity_records.rs`. Extend the unit tests to cover all ten reasons.
- [X] T018 [P] [US2] cargo, in `waybill-cli/src/scan_fs/package_db/cargo.rs`:
  - `parse_cargo_toml` keeps each declaration as written, as `name = <value>` on one line;
  - each manifest no `Cargo.lock` governs records C341 through `CatalogOutput::with_fact`;
  - its main module is marked `"declarations"`.
- [X] T019 [P] [US2] gem, in `waybill-cli/src/scan_fs/package_db/gem.rs`:
  - `parse_gemfile` and `parse_gem_call` keep the call as written;
  - a lockless `Gemfile` and a lockless gemspec's runtime dependencies record C341;
  - the cataloger output gains the fact;
  - the main module is marked `"declarations"`.
- [X] T020 [P] [US2] swift, in `waybill-cli/src/scan_fs/package_db/swift/{manifest.rs,mod.rs}`:
  - a minimal `.package(` scanner takes each call's first string argument, or the call text;
  - `finalize` gets the scan root for `file`;
  - each manifest-only directory records C341;
  - the WARN stays.
- [X] T021 [US2] **Checkpoint:** T016 passes. Run the full suite, then add the C341 and C105 changes to `measurements/baselines.md`.

---

## Phase 5: User Story 3 — an absent imported BOM is named (P3)

**Goal:** FR-005. **Independent test:** `online-bom`, offline and with a 404 or failing deps.dev.

- [X] T022 [US3] Write the tests (red) in `waybill-cli/tests/maven_resolution_rules.rs`:
  - `online-bom` offline gives contract §4's text with `deps.dev was not asked`;
  - with a wiremock deps.dev answering 404, the text says `deps.dev does not know it`; answering 500, it says `the deps.dev lookup failed`;
  - a tree with both an absent parent and an absent BOM keeps the parent's text.
- [X] T023 [US3] In `waybill-cli/src/scan_fs/package_db/maven.rs`:
  - add `EffectivePom.missing_boms`;
  - record a BOM's absence in `build_effective_pom`'s loop, and inherit it from the parent and from imported BOMs;
  - add `missing_bom_reason`, used in `pom_dep_to_entry`'s design-tier branch.
  Unit tests for the text with one and two BOMs.
- [X] T024 [US3] **Checkpoint:** T022 passes. Run the full suite. `docs/reference/sbom-format-mapping.md` row C151 gets the new text in T028.

---

## Phase 6: User Story 4 — a hash from the host's repository is recorded as the host's (P3)

**Goal:** FR-006. **Independent test:** the #2117 tree, with and without the flag.

- [X] T025 [US4] Write the tests (red) in `waybill-cli/tests/maven_resolution_rules.rs`.
  - **The #2117 tree:**
    - with the flag: both hashes, plus C345 `[{"source":"host-repository","from":"<g/a/v/a-v.jar>","decided":["hashes"]}]` in all three formats, with no absolute path;
    - without the flag: no hashes and no C345.
  - **Other cases:**
    - a JAR in a repository inside the tree carries no record;
    - a tree sidecar with the JAR only on the host does not mix roots.
  - **Existing tests:** update spec 1985's C345 assertions (around 432-470) to the array form.
  - **New combined case:** a host parent deciding the version plus a host JAR gives two elements.
- [X] T026 [US4] *As built:* `read_artifact_hash` is replaced by `read_artifact_hashes` (its callers and tests use `.hashes`), and the unused `all_roots` is gone. In `waybill-cli/src/scan_fs/package_db/maven.rs`:
  - `read_artifact_hash` returns `ArtifactHashes`, with the sidecar and the JAR from one root;
  - `management_record` and `managed_record` return the sorted array (data-model), and add the hashes element for `RootKind::Host`.
  
  Elsewhere:
  - `append_management_source` in `waybill-cli/src/generate/cyclonedx/evidence.rs` reads the `version` element;
  - update the parity extractor tests in `waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3}.rs`.
- [X] T027 [US4] **Checkpoint:** T025 passes. Run the full suite, then add the C345 changes to `measurements/baselines.md`.

---

## Phase 7: Polish, verification and the PR

- [X] T028 Docs (research R9).
  - **`docs/reference/sbom-format-mapping.md`:**
    - C105: the new cause, and the cargo, gem and swift readers;
    - C341: three reasons;
    - C345: the array form and `hashes`;
    - C151: the BOM text.
  - **`docs/reference/reading-a-mikebom-sbom.md`:** the reachability section and line 728.
  - **`docs/ecosystems.md`:** for the affected readers, which sources count as read.
  - **`CHANGELOG.md`**, and spec 1986's note at the top of `docs/development/spec-notes.md` "Recent Changes".
- [X] T029 Head against base, in `measurements/after.md`: both probes, the online pair (guava and requests), `online-bom`, the #2117 tree, and the quality corpus's maven-guice and python-flask.
- [X] T030 Regenerate the baselines that changed; `git status` must list only predicted files. Verify with `check.py --controls`, then rerun the census.
- [X] T031 Run `scripts/corpus-diff-local.sh 21bf784`, and record the result in `measurements/corpus-local.md`.
  - **Predicted:** maven-guice's 30 leaves and go-opentelemetry's `codespell` move to `unknown`, with `transitive-edges-unresolvable` naming `maven` and `pypi`; nothing else.
  - **Compare** whole documents, plus the `FAILED` test lists of head.log and base.log. A stale invariant declaration is a failure to explain.
- [X] T032 Run the local quality-corpus harness and the bench fixtures, base against head. Predicted:
  - maven-guice's sbomqs falls inside 6.06–7.06;
  - output-byte deltas stay under the bench threshold.
  
  Then push the branch, dispatch `quality-corpus.yml` (full) and `bench.yml`, re-author any band that moves, replace only bench rows whose output changed, and record it all in `measurements/nightly.md`.
- [X] T033 Gate, once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
- [X] T034 Commit (`Assisted-by: Claude:claude-opus-5-5`) and open the PR "Spec 1986: dependency claims (#2115, #2116, #2117)". Its body gives the predictions and their verification, and "Closes" for each issue fixed. Dispatch `public-corpus.yml` with `regen_goldens` and `-f branch=1986-dependency-claims`. **Tell Mike the PR is not ready to land** until T037.
- [X] T035 Mutations, on plan.md's decision points, while the regeneration runs, in `specs/1986-dependency-claims/measurements/mutations/` with spec 1985's runner.
  - Run the test filter alone first, as a positive control.
  - Revert each mutation with `cp`.
  - Record them in `measurements/mutations.md`, and add a test for any survivor.
- [X] T036 Close-out, before the final run:
  - verify the regenerated goldens (predicted: maven-guice and go-opentelemetry) with a masked whole-document diff, and commit them;
  - re-verify each ticked task's claim against the diff, and each SC's evidence;
  - draft research R10's follow-ups for Mike;
  - commit the close-out as the branch's last commit.
- [ ] T037 Dispatch the final read-only corpus run, and check its log's scanned commit against the branch head. No commits after it.

---

## Dependencies

- **Setup:** T001–T003 have no dependencies; T002 and T003 run in parallel.
- **Foundational:** T004 → T005 → T006 → T007; this blocks every story.
- **US1:** T008 first. Then T009–T014 in parallel (different readers, different files). Then T015.
- **US2:** after Phase 2; independent of US1 except for T016's swift control, which needs T014. T017 → T018–T020 in parallel → T021.
- **US3:** after Phase 2; T022 → T023 → T024. It touches `maven.rs`, so not in parallel with T009 or T026.
- **US4:** after Phase 2; T025 → T026 → T027. It also touches `maven.rs`.
- **Polish:** after all stories, T028 → T037 in order (T028 may start earlier).

## Parallel example

```text
After T007:  T009 maven | T010 pip | T011 nuget | T012 bazel | T013 gradle | T014 dart/conan/haskell/swift
After T017:  T018 cargo | T019 gem | T020 swift
```

## Implementation Strategy

- **MVP = Phase 2 + US1:** no `complete` claim on a dependency list that was not read. This fixes #2115 and the six flat lockfiles.
- **Then US2:** lockless cargo, gem and swift stop claiming completeness and name what they declared.
- **Then US3 and US4:** Maven records only, in sequence, because they share `maven.rs`.
- **One PR,** with the corpus regeneration predicted to change maven-guice and go-opentelemetry only.
