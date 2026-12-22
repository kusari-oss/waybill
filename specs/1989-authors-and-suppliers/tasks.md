# Tasks: A package's authors are its authors, not its supplier; the scanned project's own package is not credited to a registry that did not supply it; creators and authors carry their email in each format's own field (spec 1989)

**Input**: `specs/1989-authors-and-suppliers/`: spec, plan, research R1–R10, data-model, contracts/authors-and-suppliers.md, quickstart, and measurements (`authors-probe.sh`, `specify-time.md`, `plan-time.md`).
**Tests**: included. Each story's tests come first, and fail before its change.

**Loop** (plan "Iteration and verification"):
- **After each task:** `cargo nextest run -p waybill --no-fail-fast --color never --lib --bins --test authors_and_suppliers <touched test files>`, plus `cargo clippy --workspace --all-targets`.
- **After each story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building. It is also the census of byte-compared baselines. Regenerate each failing baseline by name, explain it with `check.py`, then `git restore` it until T031.
- **Predictions:** from the base binary's output against the head's.
- **The gate:** once, at the end.

**Working rules:**
- Research line numbers come from read-only surveys at `09ebaea`; re-read each site before changing it.
- Revert any experiment with `cp` (new mtime), never `git checkout` or `cp -p`.
- Never pipe a check through `head`.
- Rebuild `target/debug/waybill` (`cargo build -p waybill --bin waybill`) before scanning with it, and never while a suite runs.
- Unit-test modules that `.unwrap()` carry `#[cfg_attr(test, allow(clippy::unwrap_used))]`.
- Every scan in a test or probe sets `HOME` to a fresh directory.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Keep main's binary (`09ebaea`, `<scratch>/authors/waybill-main`) as `<scratch>/m1989/waybill-base`. Record the commit and the probe's base output (`specify-time.md`) in `specs/1989-authors-and-suppliers/measurements/before.md`.
- [X] T002 [P] Copy spec 1988's `measurements/{check.py,census.sh,census-diff.py}` to `specs/1989-authors-and-suppliers/measurements/`, with `BASE = "09ebaea"`. Keep `--pair A B` (whole-document masked comparison) and `--controls`. Teach `check.py` this spec's change kinds:
  - a gem, npm, pypi or nuget component's supplier becoming a registry, an `@scope` or none (CycloneDX `supplier.name`, SPDX 2.3 `supplier`, SPDX 3 `suppliedBy` and its `Organization` element);
  - an added CycloneDX `authors[]`, SPDX 2.3 `originator`, SPDX 3 `originatedBy` and `Person` element;
  - an SPDX 3 `externalIdentifier` of type `email` or `urlScheme`;
  - a creator's email or URL moving out of its name (CycloneDX `metadata.authors[]`, `metadata.manufacturer`, annotation annotators; SPDX 2.3 `creators`; SPDX 3 creator agents).
- [X] T003 [P] Create `waybill-cli/tests/authors_and_suppliers.rs` and `waybill-cli/tests/fixtures/authors_and_suppliers/`.
  - **Fixtures:** the probe's trees (`gem/`, `npm/`, `pip/`, `main-npm/`, `main-pypi/`, `main-gem/`, `main-nuget/`, `main-cargo/`), with synthetic `waybill-fixture-*` names. Add:
    - `main-npm-scoped/` (`@waybill-fixture/app`);
    - `main-poetry/` (`[tool.poetry].authors = ["App Author <app@example.invalid>"]`);
    - a `control/` tree with no authors and no own package: an npm lockfile and a dist-info with no `Author`;
    - `metadata.json` with `creators`.

    `npm-no-node-modules` is `npm/` scanned with `node_modules/` copied out.
  - **Helpers:** `scan(tree, extra_args)` in all three formats, `--offline`, fresh `HOME`; then `supplier`, `authors`, `originator`, `originated_by` (names and email identifiers), and the creator readers for each format.
  - **The probe:** add the `control/` tree to `measurements/authors-probe.sh` too.
  - *As built:* the trees are written at run time from constants in the test (no committed `node_modules/` or dist-info fixture exists in the repository, and none is added). The probe's `control/` tree is a dist-info with no `Author`; rerun on the base, the other 19 rows are byte-identical.

---

## Phase 2: Foundational (blocks every story)

- [X] T004 One author type (research R1). Create `waybill-cli/src/scan_fs/package_db/authors.rs` and register it in `package_db/mod.rs`. Move from `cargo/host_cache.rs`: `MANIFEST_AUTHORS_KEY`, `Author`, `Author::parse`, `to_json` and `manifest_authors`. Point at it:
  - `cargo/host_cache.rs::registry_src`;
  - `generate/cyclonedx/builder.rs` (near line 1906);
  - `generate/spdx/packages.rs::originator_string` (near line 283);
  - `generate/spdx/v3_agents.rs` (near line 92).

  Move spec 1988's unit tests with them.
  - **Checkpoint:** the subset. No behaviour changes, so no baseline may change.
- [X] T005 The parsers (research R1), in `authors.rs`.
  - **`Author::parse`:** strips a trailing `(url)` (`Name <email> (url)`). A bare `a@x` gives `{name: "a@x", email: "a@x"}`.
  - **`parse_list(s, seps)`:** splits on the given separators, but not inside double quotes, and parses each piece.
  - **`set(entry, &[Author])`:** writes the key when non-empty.
  - **Unit tests:** each form; an empty string; a quoted comma; `,` and `;` lists.
- [X] T006 SPDX 3 author emails (research R5). In `waybill-cli/src/generate/spdx/v3_agents.rs`, an author `Person` whose first-seen author has an email gains `externalIdentifier: [{"type": "ExternalIdentifier", "externalIdentifierType": "email", "identifier": <email>}]`, the shape `v3_document.rs` writes for `packageUrl` (near line 1081). Unit test: one author with and one without an email.
  - **Update** `waybill-cli/tests/cargo_host_reads.rs`'s US2 SPDX 3 expectation (its first author has an email).
  - **Checkpoint:** the subset plus `cargo_host_reads`. Only cargo documents under `--cargo-host-cache` change.
  - *As built:* `v3_agents.rs` has no unit-test module, and a `ResolvedComponent` literal is large, so the email is asserted through `cargo_host_reads.rs` (first author with, second without) and `authors_and_suppliers.rs`. `authors::set` takes the `extra_annotations` map, not the entry. `Author::from_parts(name, email)` is added for fields declared apart (npm objects, pip). A bare `<a@x>` now gives name and email `a@x` (spec 1988's test said name `<a@x>`, no email).

---

## Phase 3: User Story 1 — an installed package's authors are its authors (P1) 🎯 MVP

**Goal:** FR-001–FR-004, FR-010. **Independent test:** the `gem`, `npm`, `npm-no-node-modules` and `pip` trees, all three formats.

- [X] T007 [US1] Write the tests (red) in `waybill-cli/tests/authors_and_suppliers.rs` (spec US1 scenarios 1–5).
  - **gem:** supplier `RubyGems`; CycloneDX `authors == [{"name":"Waybill Fixture Author"},{"name":"Second Author"}]`; SPDX 2.3 `originator == "Person: Waybill Fixture Author"`; SPDX 3 two `Person`s.
  - **npm:**
    - `waybill-fixture-npm` has supplier `npmjs.com` and author `{name: "Waybill Fixture Author", email: "author@example.invalid"}`. In SPDX 2.3 that is `Person: Waybill Fixture Author (author@example.invalid)`; in SPDX 3, a `Person` with an `email` identifier;
    - `@waybill-fixture/scoped` has supplier `@waybill-fixture` and author `Scoped Author`, with its email.
  - **npm with and without `node_modules/`:** the same supplier for every package, and whole documents equal once `authors` / `originator` / `originatedBy`, their `Person`s and the document property `waybill:file-inventory-skipped-build-dirs` are removed (that property is `1` with `node_modules/` on main already; analyze I1).
  - **pip:**
    - `waybill-fixture-pip` has supplier `PyPI` and author `{Waybill Fixture Author, author@example.invalid}`;
    - `waybill-fixture-pip2` has the authors `First Author` and `Second Author`, each with its email. `The Maintainer` appears in no format.
  - **The control tree:** its documents equal the base binary's, masked.
  - **No `waybill:manifest-authors` property or annotation** in any format.
  - **The validators:** `tests/common/cdx_schema.rs` (CycloneDX 1.6), `tests/spdx_schema_validation.rs::validate_spdx_2_3`, and SPDX 3 checked structurally as in `tests/cargo_host_reads.rs`.
  - **Parity:** A5's extractors run on all three formats.
- [X] T008 [P] [US1] gem (research R2), in `waybill-cli/src/scan_fs/package_db/gem.rs`.
  - `GemspecFields.authors` becomes `Vec<String>`.
  - `extract_string_array` returns the elements; `s.author` gives one.
  - `gemspec_to_entry` (near line 819) sets `maintainer: None` and calls `authors::set`.
  - Update the unit tests `parse_gemspec_full_extracts_authors_array`, `…_singular_author`, `…_no_authors_field_is_none` and `gemspec_to_entry_populates_maintainer_from_authors`, renamed for authors.
- [X] T009 [P] [US1] npm (research R2), in `waybill-cli/src/scan_fs/package_db/npm/enrich.rs` and `npm/walk.rs`.
  - `extract_author_string` becomes `extract_author(&Value) -> Option<Author>`: from `author` only (a string through `Author::parse`, or an object's `name`/`email`). The `maintainers` fallback is removed (A2).
  - `walk.rs` (near line 252) sets `maintainer: None` and calls `authors::set`.
  - `enrich_entries_with_installed_authors` skips entries that already carry the key, and calls `authors::set`.
  - Update the unit tests, including `extract_author_falls_back_to_maintainers_array`, which now asserts no author.
- [X] T010 [P] [US1] pip (research R2), in `waybill-cli/src/scan_fs/package_db/pip/dist_info.rs` (near line 319).
  - `Author` + a bare-address `Author-email` gives one author.
  - An `Author-email` with names is `parse_list(…, &[','])`; `Author` is added only when it names no author already listed.
  - `Maintainer`/`Maintainer-email` are not read.
  - `maintainer: None`.
  - **Unit tests:** each combination, including `Author` alone and `Author-email` alone.
- [X] T011 [US1] Mapping and parity (research R7).
  - **`docs/reference/sbom-format-mapping.md` row A5:** the new sources (installed gem, npm and pip metadata, and own-package manifests), and the email comparison.
  - **`waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3}.rs` `*_first_author`:** `name` plus ` <email>` when present. CycloneDX reads `authors[0].email`, SPDX 2.3 the `(email)` of `originator`, SPDX 3 the first `originatedBy` `Person`'s `email` identifier.
  - Run the mapping gate (in the lib target) and the parity suite.
- [X] T012 [US1] **Checkpoint:** T007 passes. Run the full suite, and record each changed baseline in `measurements/baselines.md`. Predicted: none outside this suite and `cargo_host_reads`, since no committed gem, npm, pypi or nuget component has a person supplier (`plan-time.md`). The nix-closure goldens are expected unchanged too: their entries reach the writers through the same `extra_annotations` (research R1), and none has a person supplier; the corpus regeneration (T036) confirms it. Any other change is a finding.

---

## Phase 4: User Story 2 — the scanned project's own package is not credited to a registry (P1)

**Goal:** FR-005, FR-006. **Independent test:** the `main-*` trees, all three formats.

- [X] T013 [US2] Write the tests (red) in `waybill-cli/tests/authors_and_suppliers.rs` (spec US2 scenarios 1–3).
  - **`main-npm`, `main-pypi`, `main-poetry`, `main-gem`, `main-nuget`, `main-cargo`:** the own package has no supplier in any format. Its authors are:
    - `App Author` with `app@example.invalid` for npm, pypi, poetry and cargo;
    - `App Author` with no email for gem and nuget.
  - **`main-npm-scoped`:** supplier `@waybill-fixture`, plus its author.
  - **A registry dependency of `main-npm`** (add one to its lock) keeps `npmjs.com`.
  - **The repository case:** `main-pypi` committed in a temporary git repository, so the repository is the subject and the package is demoted (`waybill:demoted-from-main-module`). It still has no supplier.
  - **Workspace members** (research R3, analyze U2): an npm workspace member, a uv workspace member and a cargo workspace member each carry `waybill:component-role` `main-module` from their reader and so have no registry supplier. Check the role first in each reader's existing workspace fixture; a member emitted without the role is a finding to raise before T014.
  - **The validators,** as in T007.
  - *As built:* the repository case uses `--root-name`/`--root-version`, which is what demotes a main module (`root_selector.rs`; the corpus harness passes `--root-name`, `corpus_harness_195/harness.rs` line 291); a local git repository alone leaves the role `main-module`. Workspace members: the npm member and the cargo member carry `main-module` (asserted). A uv member, checked at close-out on a synthetic uv workspace (no committed fixture has one), is `main-module`, has no supplier and carries its own `pyproject.toml` authors: it is also emitted by `build_pip_main_module_entry` from that file; the uv workspace root is `pkg:generic` (`measurements/after.md`). Found here: the subject promoted to CycloneDX `metadata.component` is written by `generate/cyclonedx/metadata.rs`, not `builder.rs`, and had no `authors`; it now carries them (SPDX 2.3 and SPDX 3 already did, through the shared package and agent writers).
- [X] T014 [US2] The supplier rule (research R3), in `waybill-cli/src/scan_fs/mod.rs`.
  - Add `own_package_supplier(purl, source_type)`: `supplier_from_purl`'s `may_claim_registry` and namespace steps, without its registry table (near line 2540).
  - At the supplier site (near line 1250), an entry whose `waybill:component-role` is `main-module` uses it.
  - **Unit tests:** an npm, pypi, gem and nuget main module give none; a maven and a golang main module keep their namespace; a scoped npm main module keeps `@scope`; a non-main-module entry is unchanged.
- [X] T015 [P] [US2] npm own-package authors (research R4). `waybill-cli/src/scan_fs/package_db/npm/walk.rs::build_npm_main_module_entry` (near line 514), `npm/mod.rs` (near line 817) and `npm/bun_lock.rs` (near line 607) call `authors::set` with `extract_author` of the root `package.json` they already parsed. A builder that has no `package.json` adds nothing.
  - *As built:* only `build_npm_main_module_entry` parses a `package.json`. `npm/mod.rs`'s site synthesizes a nameless nested workspace's component from its directory, and `bun_lock.rs` builds members from `bun.lock`; neither has an `author` to read, so they add none.
- [X] T016 [P] [US2] pypi own-package authors (research R4).
  - **Where:** `waybill-cli/src/scan_fs/package_db/pip/mod.rs::build_pip_main_module_entry` (near line 1029) and its siblings (near lines 1204 and 2574), `pip/uv_lock.rs` (near line 857) and `pip/dist_info.rs` (near line 216).
  - **What:** `[project].authors` (tables `{name?, email?}`; a table with only `email` follows `Author::parse`'s bare-email rule), or else `[tool.poetry].authors` (strings).
  - **Not read:** `[project].maintainers`; `dynamic = ["authors"]` adds nothing.
  - *As built:* one helper, `pyproject_authors`, in `build_pip_main_module_entry` (both table shapes). The sibling near line 2574 is a test helper; `uv_lock.rs` builds workspace members from `uv.lock` alone, but each member's `pyproject.toml` also yields a pip main module, which carries its authors (checked at close-out); `dist_info.rs`'s unpacked-wheel main module takes T010's `dist_info_authors`.
- [X] T017 [P] [US2] gem own-package authors (research R4): `waybill-cli/src/scan_fs/package_db/gem.rs::build_gem_main_module_entry` (near line 1565) reads `s.authors` / `s.author` in its existing line loop and calls `authors::set`. `s.email` is not read.
- [X] T018 [P] [US2] nuget own-package authors (research R4): `waybill-cli/src/scan_fs/package_db/nuget/mod.rs::build_nuget_main_module_entry` (near line 791) reads the MSBuild property `Authors` from its property map, through `parse_list(…, &[',', ';'])`. An unresolved property expression adds nothing.
- [X] T019 [P] [US2] cargo own-package authors (research R4).
  - **What:** `waybill-cli/src/scan_fs/package_db/cargo.rs`'s main-module builders (near lines 838 and 1056) read `[package].authors`.
  - **`authors.workspace = true`:** first find how the reader resolves other inherited `[package]` fields (`git grep -n "workspace = true\|inherit" -- waybill-cli/src/scan_fs/package_db/cargo*`). Resolve authors the same way, or add nothing if no such resolution exists, and record which in `measurements/baselines.md`.
  - *As built:* `WorkspaceContext` already resolved `version.workspace` and `license.workspace` by walk-up; it gains `authors` the same way (`lookup_authors_for_member`). The lockfile-only main-module site (near line 838) has no manifest and adds none.
- [X] T020 [US2] **Checkpoint:** T013 passes. Run the full suite, and record each changed baseline in `measurements/baselines.md`. Predicted: the 44 CycloneDX files listed in `plan-time.md`, and their SPDX siblings. In each, only the own packages lose their registry supplier and gain any authors their fixture's manifest declares. Any other file is a finding.

---

## Phase 5: User Story 3 — creators carry their email in the format's own field (P2)

**Goal:** FR-007, FR-008. **Independent test:** the probe's creator rows, through `--creator` and `--metadata-file`.

- [X] T021 [US3] Write the tests (red) in `waybill-cli/tests/authors_and_suppliers.rs` (spec US3 scenarios 1–4). Each of the following, by flag and by `--metadata-file`, all three formats:
  - `Person: Waybill Fixture Creator <creator@example.invalid>`;
  - `Person: Waybill Fixture Creator (creator@example.invalid)`;
  - `Organization: Waybill Fixture Org (https://example.invalid)`;
  - `Organization: Waybill Fixture Org <ops@example.invalid>`;
  - a second `Organization` (the CycloneDX annotation path);
  - `Person: Plain Name`.

  Assert data-model.md's writer table. Also assert:
  - an `--annotator "Person: A <a@example.invalid>"` gives the same output as the base binary;
  - the SPDX 3 creator IRIs equal the base binary's.

  Run the validators.
  - *As built:* the SPDX 3 IRI is asserted against the base binary's for `Person: Waybill Fixture Creator <creator@example.invalid>` (from the probe: `…/person/Waybill-Fixture-Creator--creator-example.invalid--NGOH6JD5Q6A4NSV4`); the annotator is asserted as written in CycloneDX (`individual.name`) and SPDX 2.3 (`annotator`).
- [X] T022 [US3] `Creator::contact()` (research R6), in `waybill-cli/src/binding/user_metadata/creator.rs`. It returns `(name, email, url)` per data-model.md's creator table; `Creator.name` is unchanged. Unit tests: each row of that table.
- [X] T023 [P] [US3] CycloneDX creators, in `waybill-cli/src/generate/cyclonedx/metadata.rs`.
  - **Near line 1300:** a `Person` gives `metadata.authors[]` `{name, email?}`; the first `Organization` gives `metadata.manufacturer` `{name, url?: [url], contact?: [{email}]}`.
  - **Near line 1981:** the annotation annotators get the same `organizationalEntity` shape.
  - **The `--annotator` path (near line 1995) is unchanged.**
- [X] T024 [P] [US3] SPDX 2.3 creators, in `waybill-cli/src/generate/spdx/document.rs` (near line 855): `Type: name (email)` when there is an email, else `Type: name`. The URL is not written. The annotator path (near line 887) is unchanged.
- [X] T025 [P] [US3] SPDX 3 creators, in `waybill-cli/src/generate/spdx/v3_document.rs` (near line 141): the element's `name` from `contact()`, plus `externalIdentifier` entries for `email` and `urlScheme`. The IRI is still computed from `Creator.name`.
- [X] T026 [US3] Row G5 (research R7).
  - **`docs/reference/sbom-format-mapping.md`:** add G5, "operator-supplied creator": the three formats' slots, `kind:name` plus `<email>` compared, the URL not compared (no SPDX 2.3 slot), and waybill's own entries excluded. Update row 080's text for the email and URL.
  - **`waybill-cli/src/parity/extractors/{mod,cdx,spdx2,spdx3}.rs`:** G5's three extractors, `SymmetricEqual`.
  - Run the mapping gate and the parity suite.
- [X] T027 [US3] **Checkpoint:** T021 passes. Run the full suite, and record each changed baseline in `measurements/baselines.md`. Predicted: only committed documents made with a creator holding an email or URL; find them first with `git grep -n -E -- '--creator|"creators"' -- waybill-cli/tests`, counted with `wc -l`.

---

## Phase 6: Polish, verification and the PR

- [X] T028 Docs:
  - **`docs/ecosystems.md`:** the gem, npm, pip and nuget sections: authors as authors, no maintainers, the own package's supplier;
  - **`docs/reference/cataloger-documents.md`:** a gem, npm or pip entry's authors are in `process_state`, not `maintainer` (research R9);
  - **`CHANGELOG.md`:** under "Changed", one entry each for #2136, #2065 and the creator contact (#1922);
  - **`docs/development/spec-notes.md`:** the spec's note at the top of "Recent Changes".
- [X] T029 Head against base, in `measurements/after.md`:
  - the probe;
  - `check.py --pair` on every tree, all three formats, with the control tree unchanged and the `pip` row as the positive control;
  - every check in quickstart.md.
- [X] T030 [P] The bench fixtures in scope (`plan-time.md`), head against base, in `measurements/after.md`. Predicted:
  - **`pip-poetry-medium`:** 36 suppliers become `PyPI`, with an author each;
  - **`npm-monorepo-medium`:** 3 own packages lose `npmjs.com`, and gain the authors their `package.json` declares;
  - **`gem-bundler-small` and `nuget-solution-medium`:** change only where their manifests declare authors;
  - **the other 8:** identical.
- [X] T031 Regenerate the baselines that changed. `git status` must list only predicted files. Verify with `check.py --controls`, then rerun the census.
- [X] T032 Run `scripts/corpus-diff-local.sh 09ebaea`, and record whole documents and both logs' `FAILED` lists in `measurements/corpus-local.md`. Predicted:
  - `express`, `demo` and `python-flask`'s 4 own packages lose their registry supplier, and `express` gains `TJ Holowaychuk <tj@vision-media.ca>`;
  - on this machine only, express's installed dependencies change (the untracked `node_modules/` in the local clone);
  - nothing else.
- [X] T033 Run the local quality-corpus harness on **every** target, base against head, and record the results in `measurements/quality-bench.md`. Predicted: `sbomqs` and `sbom_bytes` may move on the npm, pnpm, yarn, pip, uv, pants+uv and gem targets, and nothing else moves. Any band that moves is re-authored in `xtask/corpus/quality-corpus.toml` in this PR.
- [ ] T034 The public artifacts, each only with Mike's approval:
  - **the nuget own package's registry `website` link** (research R9): an issue, if Mike wants it tracked; draft it in `<scratch>/m1989/issues/nuget-own-website.md`, with the probe's row;
  - **after the land,** a #1922 comment on what remains (A5): the distro readers' contact data and deps.dev `links[]`.
  - *As built:* the nuget issue was filed with Mike's approval as #2137. The #1922 comment waits for the land.
- [X] T035 Gate, once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
  - *Result:* `GATE_RESULT=pass`; clippy `-D warnings` clean; `Summary [ 106.913s] 11909 tests run: 11909 passed, 63 skipped`; doctests `waybill`, `waybill_common`, `xtask` ok.
- [X] T036 Commit (`Assisted-by: Claude:claude-opus-5-5`) and push.
  - **Before the PR:** dispatch `quality-corpus.yml` and `bench.yml` on the branch.
  - **The PR:** "Spec 1989: authors and suppliers (#2136, #2065, #1922)". Its body gives the predictions and their verification, and "Closes #2136", "Closes #2065", "Refs #1922".
  - **Then:** dispatch `public-corpus.yml` with `regen_goldens` and `-f branch=1989-authors-and-suppliers`. Predicted: the `npm-express`, `pants-example-javascript` and `python-flask` goldens change in their own packages' supplier, plus `express`'s author, in all three formats, and nothing else. *Corrected at T032* (`measurements/corpus-local.md`): `rust-ripgrep` too, its 10 workspace crates gaining their `Cargo.toml` authors (FR-006), which the plan-time count of own packages with a registry supplier could not see.
  - **Tell Mike the PR is not ready to land** until T039.
  - *As built:* commit `d290f9db7`; quality corpus run 51100193545 and bench run 51100200041 dispatched on it; PR #2138; `regen_goldens` run 51100272201 (`-f branch=1989-authors-and-suppliers`).
- [X] T037 Mutations, on plan.md's decision points, while the regeneration runs, in `specs/1989-authors-and-suppliers/measurements/mutations/` with spec 1988's runner.
  - Run the test filter alone first, as a positive control.
  - Revert each mutation with `cp`.
  - Record them in `measurements/mutations.md`, and add a test for any survivor.
- [X] T038 Close-out, before the final run:
  - verify the regenerated goldens with a masked whole-document diff against the prediction, and commit them;
  - re-verify each ticked task's claim against the diff, and each SC's evidence;
  - compare T036's CI quality and bench results with T030 and T033's local predictions, and record the comparison;
  - commit the close-out as the branch's last commit.
- [ ] T039 Dispatch the final read-only corpus run, and check its log's scanned commit against the branch head. Record the result in the PR description. No commits after it.

---

## Dependencies

- **Setup:** T001 first. T002 and T003 run in parallel.
- **Foundational:** T004 → T005 → T006. They block every story.
- **US1:**
  - T007 first; then T008, T009 and T010 in parallel (different readers); then T011 → T012.
- **US2:**
  - **Order:** after T005. T013 → T014; then T015–T019 in parallel (different builders); then T020.
  - **Overlap with US1:** T015 uses T009's `extract_author`, and T017 shares `gem.rs` with T008, so T008 and T009 come first.
- **US3:** after T004; independent of US1 and US2. T021 → T022; then T023, T024 and T025 in parallel; then T026 → T027. It may run before US2.
- **Polish:** after all stories, T028 → T039 in order. T028, T030 and the T034 draft may start earlier.

## Parallel example

```text
US1, after T007:   T008 gem | T009 npm | T010 pip
US2, after T014:   T015 npm | T016 pypi | T017 gem | T018 nuget | T019 cargo
US3, after T022:   T023 CycloneDX | T024 SPDX 2.3 | T025 SPDX 3
```

## Implementation Strategy

- **MVP = US1:** installed packages stop naming people as suppliers (#2136), and the supplier no longer depends on whether `node_modules/` was present.
- **Then US2:** the project's own package stops claiming a registry (#2065), and carries its manifest's authors. This is the larger baseline churn (44 CycloneDX files).
- **Then US3:** creators' emails and URLs in native fields (#1922's creator half).
- **One PR.** The corpus regeneration is predicted to change three targets' own packages only.
