# Tasks: A cargo project's document depends only on its tree, unless the operator opts in to the host's cargo caches; what a cache contributes is recorded as the host's; an image's crates are never described from the scanning host (spec 1988)

**Input**: `specs/1988-cargo-host-reads/`: spec, plan, research R1–R9, data-model, contracts/cargo-host-reads.md, quickstart, and measurements (`cargo-host-probe.sh`, `strip-supplier.py`, `specify-time.md`, `plan-time.md`).
**Tests**: included. Each story's tests come first, and fail before its change.

**Loop** (plan "Iteration and verification"):
- **After each task:** `cargo nextest run -p waybill --no-fail-fast --color never --lib --bins --test cargo_host_reads <touched test files>`, plus `cargo clippy --workspace --all-targets`.
- **After each story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building. It is also the census of byte-compared baselines. Regenerate each failing baseline by name, explain it with `check.py`, then `git restore` it until T021.
- **Predictions:** from the base binary's output against the head's.
- **The gate:** once, at the end.

**Working rules:**
- Research line numbers come from read-only surveys at `32bbb97`; re-read each site before changing it.
- Revert any experiment with `cp` (new mtime), never `git checkout` or `cp -p`.
- Never pipe a check through `head`.
- Rebuild `target/debug/waybill` (`cargo build -p waybill --bin waybill`) before scanning with it, and never while a suite runs.
- Unit-test modules that `.unwrap()` carry `#[cfg_attr(test, allow(clippy::unwrap_used))]`.
- Every scan in a test or probe sets `HOME` to a fresh directory and removes or sets `CARGO_HOME` and `XDG_CACHE_HOME`.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Keep main's binary (`32bbb97`, `<scratch>/waybill-main`) as `<scratch>/m1988/waybill-base`. Record the commit, and the probe's base output (`specify-time.md`), in `specs/1988-cargo-host-reads/measurements/before.md`.
- [X] T002 [P] Copy spec 1987's `measurements/{check.py,census.sh,census-diff.py}` to `specs/1988-cargo-host-reads/measurements/`, with `BASE = "32bbb97"`. Teach `check.py` this spec's change kinds:
  - a cargo component's supplier becoming `crates.io` (CycloneDX `supplier.name`, SPDX 2.3 `supplier`, SPDX 3 `suppliedBy` and its `Organization` element);
  - an added CycloneDX `authors[]`, SPDX 2.3 `originator`, SPDX 3 `originatedBy` and `Person` element;
  - C340's new value.

  Keep `--pair A B` (whole-document masked comparison) and `--controls`.
- [X] T003 [P] Create `waybill-cli/tests/cargo_host_reads.rs` and `waybill-cli/tests/fixtures/cargo_host_reads/`, with synthetic `waybill-fixture-*` names.
  - **Fixtures, from `cargo-host-probe.sh`:** `tree/` (`Cargo.toml`, `Cargo.lock`, `src/main.rs`), and `cargo-home/` holding `registry/src/index.crates.io-0000000000000000/waybill-fixture-dep-1.0.0/Cargo.toml` (`authors = ["Waybill Fixture Author <author@waybill-fixture.example>", "Second Author"]`) and `git/checkouts/waybill-fixture-git-0000000000000000/0123456/` (`.cargo-ok`, `.git/HEAD`, `Cargo.toml` with `license = "MIT"`). Also an alternate registry's directory, `registry/src/example.com-0000000000000000/waybill-fixture-dep-1.0.0/Cargo.toml`, with other `authors` (research R3).
  - **Helpers,** as in `tests/jvm_host_reads.rs`: `scan(source, home, extra_args)` in all three formats, `--offline`, with `Home::{Empty, Home(cargo-home copied to HOME/.cargo), CargoHome(copied, HOME empty)}`, and normalized whole-document comparison of the three formats.
  - **The image:** a `docker save` tarball of `tree/` at `/app`, built at run time with the `tar` crate (already a `waybill-cli` dependency), as `cargo-host-probe.sh` builds it.
  - `supplier(cdx, name)`, `authors(cdx, name)`, `licences(cdx, name)`, `c340(cdx, name)`, and the SPDX 2.3 `originator` and SPDX 3 `originatedBy` readers.
- [X] T004 **Asked Mike** about research R9 (`cargo metadata` on online scans reads the host's cargo home): tracked separately (analyze C1, 2026-12-21). `spec.md` (Clarifications, Constraints, FR-002, Out of Scope) and `research.md` R9 record it; its issue is drafted in T024.

---

## Phase 2: Foundational (blocks every story)

- [X] T005 The cargo home (research R2). Create `waybill-cli/src/scan_fs/package_db/cargo/host_cache.rs` with `pub(crate) fn cargo_home() -> Option<PathBuf>` (`$CARGO_HOME` if non-empty, else `$HOME/.cargo`, else `%USERPROFILE%\.cargo`), moved from `cargo/git_checkout.rs` (lines 31–37), which now calls it. Register the module in `cargo.rs`. Unit tests under `EnvGuard`: each of the three sources, and an empty `CARGO_HOME` ignored.
  - **Checkpoint:** the subset. No behaviour changes, so no baseline may change.

---

## Phase 3: User Story 1 — a default cargo scan gives one document per commit (P1) 🎯 MVP

**Goal:** FR-001, FR-002. **Independent test:** `tree/` with an empty `HOME`, a warm `HOME`, and a warm `CARGO_HOME`, without the flag.

- [X] T006 [US1] Write the tests (red) in `waybill-cli/tests/cargo_host_reads.rs`. Without the flag, `tree/`'s documents are equal (normalized, all three formats) in the three `Home` cases. In each: `dep`'s supplier `crates.io` and no authors; `git` with no licence; no C340.
- [X] T007 [US1] The gate (research R1).
  - **`waybill-cli/src/scan_fs/package_db/cargo/configured.rs`:** `CargoOptions.host_cache: bool`; `CARGO_OPTIONS_OFF` false.
  - **`waybill-cli/src/cli/scan_cmd.rs`:** `--cargo-host-cache` (`#[arg(long)]`, help as in `contracts/cargo-host-reads.md`), copied into the `CargoOptions` built near line 3689.
- [X] T008 [US1] The reads behind the gate (research R1, R3).
  - **`waybill-cli/src/scan_fs/package_db/cargo.rs`:** remove the `registry_cache_authors` call from the entry builder (near line 732; `maintainer` stays `None` for crates.io packages). In `finalize` (near line 524), replace `if ctx.scan_mode == ScanMode::Path { git_checkout::apply(..) }` with one block under `ctx.scan_mode == ScanMode::Path && ctx.cargo.host_cache` that calls `git_checkout::apply` and `host_cache::registry_src::apply`.
  - **`host_cache.rs`:** `registry_src::apply(entries, &cargo_home)`, moving `registry_cache_authors` and `parse_authors_from_cargo_toml` from `cargo.rs`. For now it sets `maintainer` as today; US2 (T011) changes the field. Match only crates.io's index directories (`index.crates.io-*`, `github.com-1ecc6299db9ec823`), and only entries for which `cargo::from_crates_io(purl, source_type)` holds.
  - **Unit tests:** the index-directory match (the alternate registry's directory is not read); a crate with no `authors` gives nothing.
- [X] T009 [US1] The existing tests that drive a host read get `--cargo-host-cache`:
  - `waybill-cli/tests/cargo_source_identity.rs::s1971_us1_registry_cache_authors_for_crates_io_only` (its expectation changes in T013);
  - `waybill-cli/tests/repository_document.rs`'s `us5_*` checkout tests (`cached_checkout`, near line 646).

  `git grep -n -E 'registry/src|git/checkouts' -- waybill-cli/tests` lists every site; count them with `wc -l` and record the list in `measurements/baselines.md`.
- [X] T010 [US1] **Checkpoint:** T006 passes. Run the full suite. Predicted: no committed baseline changes, because the tests that warm a cache now pass the flag and every other test's `HOME` is fake or holds no matching crate. Any baseline that changes held a developer's host value: record it in `measurements/baselines.md`.

---

## Phase 4: User Story 2 — what a cargo cache contributes is recorded, in the right field (P1)

**Goal:** FR-003, FR-004, FR-005. **Independent test:** `tree/` with the flag, warm `HOME` and warm `CARGO_HOME`.

- [X] T011 [US2] Write the tests (red) in `waybill-cli/tests/cargo_host_reads.rs` (spec US2 scenarios 1–3), for warm `HOME` and warm `CARGO_HOME`, with the flag:
  - **`dep`:** supplier `crates.io` in all three formats. CycloneDX `authors == [{"name":"Waybill Fixture Author","email":"author@waybill-fixture.example"},{"name":"Second Author"}]`; SPDX 2.3 `originator == "Person: Waybill Fixture Author (author@waybill-fixture.example)"`; SPDX 3 `originatedBy` two `Person` elements with those names. C340 `{"cache":"cargo-registry-src","fields":["authors"]}`. No `waybill:manifest-authors` property or annotation in any format.
  - **`git`:** licence `MIT` and C340 `cargo-git-checkout`, as today.
  - **The flag with an empty cargo home:** the document equals the no-flag document (spec Edge Cases).
  - **No absolute path** (`cargo-home`, `.cargo`) in any format.
  - *As built:* the SPDX 3 validator is an installed Python tool that its suites skip without; this suite checks SPDX 3's `Person` and `Organization` elements structurally, and runs A5's and C340's parity extractors on all three formats.
  - **The validators:** `tests/common/cdx_schema.rs` for CycloneDX 1.6, the SPDX 2.3 schema check of `tests/spdx_schema_validation.rs::validate_spdx_2_3`, and `tests/common/spdx3_validate.rs` for SPDX 3, on the flag's documents.
- [X] T012 [US2] The internal key (research R4).
  - **`waybill-common/src/types/annotation_keys.rs`:** `("waybill:manifest-authors", Internal)`, beside `waybill:licence-sources`.
  - **`host_cache.rs`:** `registry_src::apply` stops setting `maintainer`. It sets the key to a JSON array of `{name, email?}` (parse `Name <email>`; anything else is a name; empty strings dropped), and C340 `{"cache":"cargo-registry-src","fields":["authors"]}` through `git_checkout::HOST_CACHE_FACTS_KEY`.
  - **Unit tests:** the parse (with and without email, extra whitespace, an empty string); the key is `KeyKind::Internal`.
- [X] T013 [US2] The writers (research R4).
  - **CycloneDX** (`waybill-cli/src/generate/cyclonedx/builder.rs`, beside the supplier, near line 1897): component `authors[]` from the key.
  - **SPDX 2.3** (`waybill-cli/src/generate/spdx/packages.rs`, `originator` near line 722): `Person: <name>` or `Person: <name> (<email>)` for the first author. Update `supplier_string`'s comment, which names this as future work.
  - **SPDX 3** (`waybill-cli/src/generate/spdx/v3_agents.rs::build_agents`): one `Person` element per distinct author name, its IRI pushed to `originated_by`.
  - Update `cargo_source_identity.rs::s1971_us1_registry_cache_authors_for_crates_io_only` to the new fields (supplier `crates.io`, authors present).
  - **Unit tests** for each writer, including a component with no key (no field emitted).
  - *As built:* the writers are tested through `cargo_host_reads.rs`: US1 and US3 (no key, no field in any format) and US2 (one and two authors, with and without email, in all three formats). `root_selector.rs::s1955_the_internal_filter_reads_the_list` lists the new internal key.
- [X] T014 [US2] The mapping and parity (research R4, R5).
  - **`docs/reference/sbom-format-mapping.md`:** row A5 (`author (person)`) states the three fields, the first-author limit of SPDX 2.3, and that cargo's registry read under the flag is the only source today. Row C340 gains `cargo-registry-src` / `["authors"]`.
  - **`waybill-cli/src/parity/extractors/{mod,cdx,spdx2,spdx3}.rs`:** A5's three extractors, today `empty`, read the first author's name; `SymmetricEqual`.
  - **A parity-suite test** that CycloneDX `authors[]` and SPDX 3 `originatedBy` carry the same full list of names, since A5's extractor compares the first author only (analyze I2).
  - Run the mapping gate (in the lib target) and the parity suite.
- [X] T015 [US2] **Checkpoint:** T011 passes. Run the full suite, and record each changed baseline in `measurements/baselines.md`. Predicted: only T009's tests' expectations.

---

## Phase 5: User Story 3 — an image's crates are never described from the scanning host (P1)

**Goal:** FR-006. **Independent test:** the image built from `tree/`, warm `HOME`, with and without the flag.

- [X] T016 [US3] Write the test in `waybill-cli/tests/cargo_host_reads.rs`: the image scanned with a warm `HOME` equals the image scanned with an empty `HOME` (normalized, all three formats), with and without the flag. The image also holds `/root/.cargo/registry/src/index.crates.io-0000000000000000/waybill-fixture-dep-1.0.0/Cargo.toml` with `authors`, which stays unread (spec Edge Cases). `dep`'s supplier is `crates.io` and it has no authors; `git` has no licence; no C340. Run it on the base binary first, where it fails (the registry read runs in image scans).
- [X] T017 [US3] **Checkpoint:** T016 in `waybill-cli/tests/cargo_host_reads.rs` passes on the head (T008's scan-mode condition). Subset only: this story adds no code beyond T008.

---

## Phase 6: Polish, verification and the PR

- [X] T018 Docs (research R8):
  - **`docs/ecosystems.md`:** the cargo section: the flag, the two caches, directory scans only, authors as authors;
  - **`CHANGELOG.md`:** under "Changed", a cargo scan no longer reads the host's cargo home by default, and a crate's manifest authors are authors, not its supplier (#2130, #2023);
  - **`docs/development/spec-notes.md`:** the spec's note at the top of "Recent Changes".
- [X] T019 Head against base, in `measurements/after.md`:
  - **the probe:** add rows with `--cargo-host-cache` (warm `HOME`, warm `CARGO_HOME`, the image) to `cargo-host-probe.sh`, and print `authors`;
  - **`check.py --pair`** on the no-flag documents across the `HOME` cases, all three formats, with its positive control;
  - every check in quickstart.md.
- [X] T020 [P] The corpora's cargo targets on this machine, head against base: `rust-ripgrep` and `rust-zizmor` from the quality corpus's clones, empty and warm `HOME`, all three formats. Predicted: the head's empty and warm documents are equal; the head's equals the base's empty-`HOME` document. Record in `measurements/after.md`.
- [X] T021 Regenerate the baselines that changed. `git status` must list only predicted files. Verify with `check.py --controls`, then rerun the census.
- [X] T022 Run `scripts/corpus-diff-local.sh 32bbb97`, and record in `measurements/corpus-local.md` whole documents and both logs' `FAILED` lists. First find the public corpus's `rust-ripgrep` pin. Predicted: `rust-ripgrep` changes only in the cargo suppliers its base run took from this machine's cache, each becoming `crates.io`.
- [X] T023 Run the local quality-corpus harness on **every** target, and the bench fixtures, base against head. Record in `measurements/quality-bench.md`. Predicted: no metric changes (isolated `HOME`), and the bench's bytes unchanged. Any band that moves is re-authored in `xtask/corpus/quality-corpus.toml` in this PR.
- [ ] T024 The public artifacts, each only with Mike's approval (all three drafted, none filed; awaiting Mike):
  - the correction to #2130 (`<scratch>/m1988/2130-correction.md`): its checkout read is recorded (C340);
  - research R9's issue (T004 kept `cargo metadata` out of scope): draft in `<scratch>/m1988/issues/cargo-metadata.md`, with a measurement of an online scan with an empty and a warm cargo home;
  - the gem reader's `authors` as supplier (research R8), if Mike wants it tracked.
- [X] T025 Gate, once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
- [X] T026 Commit (`Assisted-by: Claude:claude-opus-5-5`) and push.
  - **Before the PR:** dispatch `quality-corpus.yml` and `bench.yml` on the branch.
  - **The PR:** "Spec 1988: cargo host reads (#2130, #2023)". Its body gives the predictions and their verification, and "Closes #2130", "Closes #2023".
  - **Then:** dispatch `public-corpus.yml` with `regen_goldens` and `-f branch=1988-cargo-host-reads`. Predicted: the `rust-ripgrep` goldens change in `shlex@1.3.0`'s supplier only, to `crates.io`, in all three formats.
  - **Tell Mike the PR is not ready to land** until T029.
- [X] T027 Mutations, on plan.md's decision points, while the regeneration runs, in `specs/1988-cargo-host-reads/measurements/mutations/` with spec 1987's runner.
  - Run the test filter alone first, as a positive control.
  - Revert each mutation with `cp`.
  - Record them in `measurements/mutations.md`, and add a test for any survivor.
- [X] T028 Close-out, before the final run:
  - verify the regenerated goldens with a masked whole-document diff against the prediction, and commit them;
  - re-verify each ticked task's claim against the diff, and each SC's evidence;
  - compare T026's CI quality and bench results with T023's local predictions, and record them;
  - commit the close-out as the branch's last commit.
- [ ] T029 Dispatch the final read-only corpus run, and check its log's scanned commit against the branch head. Record the result in the PR description. No commits after it.

---

## Dependencies

- **Setup:** T001 first. T002 and T003 run in parallel. T004 before T008.
- **Foundational:** T005 blocks every story.
- **US1:** T006 → T007 → T008 → T009 → T010.
- **US2:** after US1 (the registry read reaches the writers only through the gate). T011 → T012 → T013 → T014 → T015.
- **US3:** after T008. Independent of US2; T016 → T017, and may run before US2.
- **Polish:** after all stories, T018 → T029 in order. T018, T020 and T024 may start earlier.

## Parallel example

```text
Setup:        T002 checkers | T003 fixtures + helpers
After T008:   US3 (one test)  |  US2 (writers, mapping)
Polish:       T020 corpora | T018 docs
```

## Implementation Strategy

- **MVP = US1 with US3:** the gate alone makes every default cargo document host-independent, and keeps an image's crates from the scanning host (#2130's harm, and the `rust-ripgrep` golden).
- **Then US2:** under the opt-in, authors appear as authors and every host fact carries C340.
- **One PR.** The corpus regeneration is predicted to change `rust-ripgrep`'s `shlex@1.3.0` supplier only.
