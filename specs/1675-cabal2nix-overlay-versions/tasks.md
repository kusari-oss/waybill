# Tasks: Haskell versions from repository overlay pins

**Input**: `specs/1675-cabal2nix-overlay-versions/` (plan.md, spec.md, research.md R0–R7, data-model.md, contracts/wire.md, quickstart.md)
**Tests**: requested by the spec:
- per-form fixtures in three formats with `assert_parity`;
- negative controls;
- mutations (FR-012).

US1 decides the outcome. Tasks marked **[A/A′]** build W-1 (`contracts/wire.md`). Tasks marked **[B]** build W-3 instead. Against each task the outcome rules out, write "skipped: outcome (x)". W-2 (unreadable) is built under every outcome.

## Phase 1: Setup

- [X] T001 Record the corpus inputs for the probe in `specs/1675-cabal2nix-overlay-versions/measurements/inputs.md`:
  - each public Haskell target (the 10 non-closure and 5 closure targets in `waybill-cli/tests/corpus_harness_195/manifest.rs`) with its clone URL and pin;
  - the nixpkgs revision each target's `flake.lock` pins (where it has one);
  - the path of the cached `hackage-packages.nix` for that revision under `~/.cache/waybill/nixpkgs/<rev>/`.

  For each target with no cached clone under `~/.cache/waybill/corpus/`, fetch it into a fresh scratchpad directory with `git init` + `git fetch --depth 1 <url> <pin>` + `git checkout FETCH_HEAD`, and record which path was used.

## Phase 2: Foundational

- [X] T002 Write `specs/1675-cabal2nix-overlay-versions/measurements/overlay_pins.py` to research R7, Python 3 stdlib only, run as `python3 -I -B`, with paths taken as arguments and no network.

  For every `.nix` file under each clone, after stripping `#` and `/* */` comments outside strings, list every pin in the four forms (R1) plus string-valued `packageSourceOverrides`. For each pin, record:
  - form, file, attribute, version (`literal` or `non-literal`), src kind (R3);
  - whether a reference reaches it: a cabal2nix file must be named by a `callPackage ./…` or sit in a `packagesFromDirectory { directory = ./…; }` directory, and an inline pin must sit inside an overlay function or an `overrides =`/`extend`/`overrideScope` value;
  - the package-set version, read from the cached `hackage-packages.nix`, or `absent`;
  - the closure-built version, read from the target's `nix-closure-*` golden (`cdx.json`, components walked recursively, every PURL with that name), labelled `waybill-output`.

  It also counts the US1-3 misread cases: non-literal versions, `pname`/`pkg` differing from the attribute, several pins for one name, and unreferenced files. It prints JSON with the run date and every input's sha256.
- [X] T003 Positive control for the probe: on the slacklinker clone at `72af26a7` it must list exactly `nix/deps/slack-web.nix` (2.3.0.0, git) and `nix/deps/tmp-postgres.nix` (1.35.0.0, git), both reached through `packagesFromDirectory`, with closure versions 2.3.0.0 and 1.35.0.0 (research R0). Negative control: on moat it must list no overlay pin. `callPackage ./moat.nix` is the project itself, a package the set does not replace: record how the probe tells it apart, by the attribute not being a dependency name. If either control fails, fix the probe before going further.

## Phase 3: User Story 1 — the overlay shapes and their accuracy are measured (P1)

**Independent test**: re-running `quickstart.md`'s probe command over the recorded inputs reproduces `measurements/overlay-pins.json` byte for byte, apart from the run date.

- [X] T004 [US1] Run the probe over every target from T001. Save the raw JSON as `specs/1675-cabal2nix-overlay-versions/measurements/overlay-pins.json`.
- [X] T005 [US1] Write `specs/1675-cabal2nix-overlay-versions/measurements/overlay-pins.md`. It contains:
  - the per-pin table (target, form, file, attribute, literal?, src, referenced?, package-set version, closure version);
  - the agreement counts per source (overlay vs closure, package set vs closure);
  - the US1-3 misread counts.

  Label every waybill-derived column as read from goldens.
- [X] T006 [US1] Name the outcome in `measurements/overlay-pins.md` by FR-004, and quote the deciding rows:
  - **A**: every comparable pin agrees and reachability was answered;
  - **A′**: no comparable pin;
  - **B**: any disagreement, or reachability unanswerable.

  Note whether any pin is a boot library (spec edge case). If one is, stop and raise it before T009.

## Phase 4: User Story 2 — a scan reports the overlay's version (P2)

**Goal**: an overlay pin's version reaches the component in all three formats, with C169 provenance (W-1), or under B a C172 disagreement (W-3).

**Independent test**: `cargo nextest run -p waybill --color never -E 'test(s1675)'`. Each per-form fixture emits W-1 (or W-3) in CycloneDX, SPDX 2.3 and SPDX 3, and `assert_parity` passes.

### Tests for User Story 2 (write first; they must fail on main)

- [X] T007 [P] [US2] Create fixtures under `waybill-cli/tests/fixtures/nix_haskell/`, each a copy of `resolvable/` (its `flake.lock` pins the revision `nix_haskell_resolution_m926.rs` seeds). Each overrides `waybill-fixture-liba` (package set 1.2.3) at 1.5.0:
  - `overlay_callpackage/`: `flake.nix` with `overrides = hfinal: hprev: { waybill-fixture-liba = hfinal.callPackage ./nix/deps/waybill-fixture-liba.nix { }; }`, and a cabal2nix file with no `src` and a valid base32 `sha256`;
  - `overlay_directory/`: `packagesFromDirectory { directory = ./nix/deps; }`, with a git-sourced file (`src = fetchgit { url = "https://example.invalid/waybill-fixture-liba"; rev = "<40 hex>"; sha256 = …; }`);
  - `overlay_callhackage/`: inline `hprev.callHackage "waybill-fixture-liba" "1.5.0" { }`;
  - `overlay_callhackagedirect/`: inline `hprev.callHackageDirect { pkg = "waybill-fixture-liba"; ver = "1.5.0"; sha256 = …; } { }`.

  Give `waybill-fixture-liba.nix` a `libraryHaskellDepends` that differs from the package set's, so R2's relation swap is observable.
- [X] T008 [US2] Create `waybill-cli/tests/nix_haskell_overlay_pins.rs` with the m926 suite's `seed_cache`/scan pattern, three formats, and `common::parity::assert_parity`. One test per T007 fixture. Each asserts:
  - a CONTROL: the package-set version 1.2.3 is in the seeded cache;
  - the component's version and PURL are 1.5.0;
  - C169 is W-1 with the right `form`, `file`, `src` and `superseded: "1.2.3"`;
  - the hash rule: the Hackage-sourced file and `callHackageDirect` carry the decoded SHA-256, while the git file and `callHackage` carry none;
  - git src gives `vcs_url` and a `vcs` reference;
  - the transitive closure follows the overlay file's relations, not the package set's;
  - no C172 is present.

  Plus `s1675_a_pin_at_the_package_set_version_records_provenance_only`: same version, W-1 without `superseded`. Run the file and confirm every test fails on main.

### Implementation for User Story 2

- [X] T009 [US2] Create `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/overlay_pins.rs` with `OverlayPin`, `PinVersion::{Literal, NonLiteral}`, `PinSrc::{Hackage, Git { url, rev }, Other}`, `PinForm` and `OverlayPins` (data-model.md), and `pub(crate) fn read(rootfs: &Path, exclusions) -> OverlayPins`.
  - Enumerate `.nix` files with `scan_fs::walk::safe_walk`, and add no `fn walk*` (walker audit).
  - Strip comments with `haskell::nix_refs::strip_comments`, and resolve relative paths with `haskell::nix_refs::resolve`, refusing anything outside the root.
  - Parse with `regex`, as `package_set.rs` does.
  - Detect overlay context with a brace-matching helper that accepts an enclosing `<a>: <b>: {` or an `overrides =`/`extend`/`overrideScope` value.
  - Decode `sha256` with `nix_base32` (32 bytes, else `None`).
  - Read relations and license through the existing `package_set` helpers (make them `pub(crate)` if needed, with no behaviour change).

  Declare the module in `haskell_packages/mod.rs`.
- [X] T010 [P] [US2] Unit tests in `overlay_pins.rs` (`#[cfg(test)]` with the crate's `allow(clippy::unwrap_used)` convention). Cover:
  - each form;
  - comments hiding a pin;
  - a `#` inside a string;
  - a path outside the root;
  - an inline pin outside any overlay (ignored);
  - an unreferenced file (ignored);
  - `fetchFromGitHub { owner; repo; rev; }` → `Git` with `https://github.com/<owner>/<repo>`;
  - a non-literal `version` → `NonLiteral`;
  - the project's own `haskellPackages.callPackage ./<project>.nix { }` outside any overlay → no pin;
  - `packagesFromDirectory` inside `override (oldArgs: { overrides = lib.foldr lib.composeExtensions (oldArgs.overrides or (_: _: { })) [ … ]; })` → pins, and the same inside `lib.composeManyExtensions [ … ]` → pins (the two public shapes, research R0, with synthetic names);
  - two pins for one name → ambiguous;
  - string vs path `packageSourceOverrides` values.
- [X] T011 [US2] In `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/package_set.rs`:
  - add `origin: Option<OverlayOrigin>` and `overlay_unread: Option<(UnreadReason, Vec<String>)>` to `PackageSetEntry` (data-model.md), defaulting to `None` at every existing constructor;
  - add `PackageSet::apply_overlay_pins(&mut self, pins: &OverlayPins) -> usize`, which:
    - overwrites `version`, `runtime_relations`, `source_hash` (R3: only `Hackage` src or `callHackageDirect`, else `None`) and `license` (when the pin declares one);
    - sets `origin` with `superseded` = the prior version when it differs;
    - inserts an entry when the set lacks the attribute;
    - sets only `overlay_unread` for ambiguous or non-literal pins.

  Unit-test it beside `apply_evaluated_versions`'s tests: precedence, superseded, insert, unread.
- [X] T012 [US2] In `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/mod.rs` `enrich`, call `overlay_pins::read` and `apply_overlay_pins` after `apply_version_rebinds` and after `apply_evaluated_versions` (R2). This applies to the declared and transitive passes alike. Log one INFO line with the counts applied, unread and inserted.
- [X] T013 [US2] [A/A′] In `apply_resolved` (`haskell_packages/mod.rs`), when the entry has `origin`:
  - write C169 as W-1, including `confidence: "static-read"` only under outcome A′;
  - for `Git` src, build the PURL with `vcs_url=<VcsSource::location()>` and push the `vcs` external reference via the closure tier's `VcsSource` (`nix/closure/emit.rs`), recording the rename through the existing `renames` list (#980);
  - never write C172 for an applied pin.

  Thread `ResolvedFacts` with an `origin: Option<&OverlayOrigin>` field, not a new argument.
- [X] T014 (skipped: outcome A, `measurements/overlay-pins.md`) [US2] [B] Under outcome B, skip T011's version overwrite, keep the package-set version, and in the disagreement path add a C172 entry naming the pin's file and version by spec 1666's wording rules, counted in C174 `disagreements`. Re-cut T008's assertions to W-3.
- [X] T015 [US2] Make T008 pass. Then run `cargo nextest run -p waybill --color never -E 'binary(nix_haskell_resolution_m926) | binary(nix_closure_hackage_identity) | binary(haskell_optional_closure_us2)'`, and confirm nothing else moved.

- [X] T015a [US2] Add `overlay_with_eval/` and `s1675_an_overlay_pin_outranks_an_evaluated_version` to `waybill-cli/tests/nix_haskell_overlay_pins.rs`. Seed the `--nix-eval` result the way the m1034 tier's tests do, at 1.3.0 for `waybill-fixture-liba`, with the parsed set at 1.2.3 and the pin at 1.5.0. Assert the version is 1.5.0, C169 `superseded` is 1.3.0, and `assert_parity` passes. This is the test M5 (T020) must fail.
- [X] T015b [US2] Add `overlay_with_freeze/` (a `cabal.project.freeze` pinning `waybill-fixture-liba ==1.1.0`, plus an overlay pin at 1.5.0) and `s1675_a_local_pin_outranks_an_overlay_pin`. Assert the version is 1.1.0, C169 has no `repository-overlay` source, and the main module's annotations equal those from the `resolvable` fixture (FR-010).
- [X] T015c [US2] Add `overlay_inserts/` (a pin for `waybill-fixture-overlayonly`, a name the seeded set lacks, declared in the `.cabal`) and `s1675_a_package_only_the_overlay_carries_gets_its_version`. Assert the version comes from the pin, W-1 is present without `superseded`, there is no C151 and no `absent-from-package-set` reason, and `assert_parity` passes.

- [X] T015d [US2] (added 2026-12-01, FR-009 revised) The closure-identity pass receives the pinned set. Add `HackageIdentity::ConfirmedRepositoryOverlay { attribute, vcs }` (C201 `confirmed-repository-overlay`) in `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/closure_identity.rs`, with a `vcs_url` PURL for a git pin and `is_confirmed_wire` shared with `nix/closure/static_link.rs`. Tests in `waybill-cli/tests/closure_haskell_overlay.rs`: declared and built → one component with the pin's identity; built only → `confirmed-repository-overlay`. Mutation M6 (pre-overlay set) fails the second.

## Phase 5: User Story 3 — an unreadable overlay is disclosed, never guessed (P3)

**Goal**: W-2 for non-literal and ambiguous pins; no effect from unreferenced files or inline pins outside an overlay.

**Independent test**: the US3 fixtures keep version 1.2.3 and carry `overlay-unread` with the file names, and the negative controls are byte-identical to the `resolvable` fixture's output.

- [X] T016 [P] [US3] Create fixtures under `waybill-cli/tests/fixtures/nix_haskell/`:
  - `overlay_nonliteral/` (`version = "1.${minor}.0";`);
  - `overlay_two_pins/` (two files bound to `waybill-fixture-liba`);
  - `overlay_unreferenced/` (a cabal2nix file nothing names);
  - `overlay_outside/` (a `callHackage` in a plain `let` binding, outside any overlay).
- [X] T017 [US3] Add tests to `waybill-cli/tests/nix_haskell_overlay_pins.rs`:
  - `s1675_a_non_literal_version_is_disclosed_not_used` and `s1675_several_pins_are_disclosed_not_used`: version 1.2.3, C169 `source: "nixpkgs"` with `overlay-unread` naming the file(s) sorted, in three formats with `assert_parity`;
  - `s1675_an_unreferenced_file_changes_nothing` and `s1675_a_pin_outside_an_overlay_changes_nothing`: the canonical document (serial number and timestamp removed, as m926's `canonical()` does) is equal to the `resolvable` fixture's.
- [X] T018 [US3] In `apply_resolved`, write W-2's `overlay-unread` field into the m926 C169 object when the entry has `overlay_unread`, and make T017 pass.

## Phase 6: Polish and cross-cutting concerns

- [X] T019 [P] Update C169's row in `docs/reference/sbom-format-mapping.md` with the W-1 and W-2 fields and the `vcs_url` rule for git src. Confirm the C169 parity extractor compares the whole object (`waybill-cli/src/parity/extractors/`). If it compares named fields only, extend it in the same change (memory `feedback_sbom_format_mapping_extractor_gate`).
- [X] T020 Mutation tests (FR-012), each applied with copyfile and restored with copyfile + utime, never `git checkout`. Record each failing test:
  - M1: accept unreferenced files;
  - M2: accept inline pins outside an overlay;
  - M3: accept non-literal versions;
  - M4: attach the git `sha256` as a source hash;
  - M5: apply pins before `apply_evaluated_versions` (fails T015a).
- [X] T021 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`, with no `+toolchain`. Quote the `Summary` line and the doctest lines.
- [X] T022 Push the branch. Dispatch `gh workflow run public-corpus.yml --ref 1675-cabal2nix-overlay-versions -f branch=1675-cabal2nix-overlay-versions -f regen_goldens=true`. Download the artifact into a fresh scratchpad directory, confirm its file set equals the committed one, and list every differing file. Expected: `nix-closure-slacklinker` only (R5). Diff it normalized and sorted (memory `feedback_verify_golden_churn_normalized`), and explain every changed line against `measurements/overlay-pins.md`. Any other changed target is a finding: stop and record it.
- [X] T023 Install the regenerated goldens from T022, and re-run the gate (T021) if anything beyond goldens changed.
- [X] T024 Add the 1675 line to the top of Recent Changes in `CLAUDE.md` by hand. It states the outcome, the forms, the W-1/W-2 shape, the measured golden change, and **Zero new Cargo dependencies**. Mark every task `[X]` only after verifying its claim (memory `feedback_a_task_can_be_unimplemented_not_unticked`). Add a "Close-out notes" section here for anything skipped or changed.
- [X] T025 Before every commit, push and PR, grep the full diff and the PR body for any identifier outside the public corpus and `waybill-fixture-*` names. Commit with the `Assisted-by: Claude:claude-opus-5-5` trailer only, and open one PR with "Refs #1763, #1457".

## Dependencies

- T001 → T002 → T003 → T004 → T005 → T006: the outcome gates T013/T014.
- T007 and T016 (fixtures) can start any time after T006.
- T009 → T010; T009 → T011 → T012 → T013 (A/A′) or T014 (B) → T015 → T015a, T015b, T015c (parallel).
- T018 depends on T011 and T012. T017 depends on T016.
- T019 is parallel with T020. T021 runs after all code tasks. T022 runs after T021. T023 → T024 → T025.

## Parallel opportunities

- T007 ∥ T016 (fixture files only).
- T010 ∥ T011 once T009 exists (different files).
- T019 ∥ T020.

## Implementation strategy

1. US1 first: the probe and the named outcome are the MVP and decide the shape of everything after them.
2. US2 for the version fix itself, under the named outcome.
3. US3 for the guardrail, which every outcome needs.
4. Then polish, the gate, corpus regeneration and one PR.

## Close-out notes

- **Outcome A** (`measurements/overlay-pins.md`). T014 (outcome B) was skipped.
- **Fixtures generated in-test.** T007 and T016 build their projects in `nix_haskell_overlay_pins.rs` (copying `resolvable/`'s flake files) rather than committing `overlay_*` directories. Same coverage, with no copied fixture trees to keep in step.
- **Found during implementation, and in the record:**
  - (1) The probe's overlay span ended at a `let`'s first `;`.
  - (2) `stdenv.mkDerivation` files were read as cabal2nix files.
  - (3) A binding right after `let` was missed (mutation M1).
  - (4) A `directory` given through a filter (`lib.sourceFilesBySuffices ./d [ ".nix" ]`) was not read.
  - (5) The reader panicked on non-ASCII text in an overlay (byte-indexed slice). Fixed, with a test that reproduces the panic.

  None of these changed a public count.
- **Mutations M0–M6** each fail their intended test. M0 (no pins read) is the "fails on main" check; M6 (pre-overlay set for closure identity) covers the FR-009 revision.
- **FR-009 revised** (R8, T015d): closure members are confirmed against overlay pins. A declared-and-built member merges earlier and carries no C201; a built-only one is `confirmed-repository-overlay`.
- **Corpus:**
  - Run 46583655452 (0f621cba) and run 46586536331 (c52fd0fb) are byte-identical. Of 87 goldens, 3 differ: `nix-closure-slacklinker` only, every line explained by its two overlay pins.
  - Merged survivors take the declared side's tier (`source`) and evidence, as 64 of 66 declared-and-built components already did.
- **Follow-up candidates:**
  - `callCabal2nix` inside overlays (11 in the corpus) takes its version from a fetched `.cabal`, so no static reader sees it.
  - Poetry-style bare versions are out of scope here.
