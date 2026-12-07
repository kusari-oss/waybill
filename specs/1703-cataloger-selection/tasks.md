# Tasks: Let operators select which catalogers run (part 1)

**Input**: `specs/1703-cataloger-selection/` (spec, plan, research, data-model, contracts/cli.md, quickstart)
**Base commit**: `8c850bf8`. Tests are requested by the spec (SC-001 to SC-007).

**Rules for every task:**
- Fixture names are `waybill-fixture-*`. No host path in a committed file.
- Never pipe a check through `head`. Run Python as `python3 -I -B`.
- A mutation is reverted with `cp` and confirmed with `cmp`, and its edit must compile.
- Predict before measuring. Every prediction is written into the measurement file before the run, then marked held or failed.
- Every `match` on `Loss`, `Reason` or `ReasonCode` stays exhaustive. No wildcard arm is added.
- Baselines are saved at the base source and compared byte for byte. Masks cover the scan root, its real path, and its slash-stripped spellings.

## Phase 1: Setup

- [X] T001 Build the base-commit release binary as `target/release/waybill-base-1703`. Record the commit, toolchain and OS in `specs/1703-cataloger-selection/measurements/environment.md`.

## Phase 2: Foundational — measure at the base commit (blocks every story)

No source file under `waybill-cli/src` changes in this phase, except the throwaway probe in T002, which is reverted.

- [X] T002 FR-001: write `measurements/emissions.md`.
  - For each of the 43 catalogers (40 in `builtin::BUILTIN_CATALOGERS`, the binary tier, the file tier, the Nix closure read): record its wire id, phase, list, `covers()`, `inputs()`, `claims()` and `reads_claims()`, from the code.
  - Then measure what each emits on the format fixtures and the cached corpus targets: the distinct PURL types, `waybill:sbom-tier` values, and the kind of evidence (manifest, lockfile, installed-db, binary, archive, file).
  - Attribute components to catalogers with a throwaway debug log in `finalize_all` that prints each output's cataloger id and its entries' PURL type and tier. Revert it with `cp` and confirm with `cmp`.
  - List every cataloger that emits nothing on any tree, with the reason.
  - End with the proposed tag table: the ecosystem, tier and evidence tags for each cataloger, from what it emits (spec FR-005), with the tier vocabulary as measured.
  - For each cataloger whose emitted ecosystems exceed `covers()` (at least the binary tier, the file tier and the Nix closure read), decide whether `covers()` gains them, since FR-009a's `incomplete` marking reads `covers()`.
- [X] T003 FR-002: write `measurements/dependencies.md`.
  - List every producer→consumer edge: declared inputs (`InputDecl`), path claims (`ClaimKind` producers → `reads_claims` consumers), and any internal fact that a later step of `read_all` or `scan_path` reads.
  - For each edge, record what the consumer does today without it. Measure it by leaving the producer unregistered in a test build, and record the C255 entries and the verdict.
  - Confirm or refute research R1: an unregistered producer's consumers get `input-unavailable` and the verdict becomes `unknown`.
- [X] T004 FR-003, research R7: write `measurements/flags.md`.
  - Search `waybill-cli/src/cli/scan_cmd.rs` for every flag that turns a cataloger on or off or changes what one does: `--no-binary-scan` (each mode), `--no-package-db`, `--file-inventory`, `--nix-closure`, `--nix-eval`, `--gradle-resolve`, `--helm-render`, `--include-legacy-rpmdb`, and any others found.
  - For each, predict first, then check in the code and with a scan: is it a selection of catalogers, or a feature inside one?
  - For each, record what it does to the default set (spec FR-006a).
  - Finish R7's table of contradicting pairs from the result, including whether `+nix_closure` without `--nix-closure` can be honoured.
- [X] T005 FR-004: write `measurements/native-audit.md`.
  - Audit CycloneDX 1.6 (`metadata.tools.components`, `metadata.tools.services`, `compositions`), SPDX 2.3 (`creationInfo.creators` `Tool:` entries) and SPDX 3 (`CreationInfo.createdUsing`, `Tool` elements) for a native way to record which catalogers ran and which were left out.
  - Cite the schema and the specification text for each.
  - Decide: native construct, row, or both (the row as a parity bridge).
- [X] T006 Research R3: confirm that a pinned cataloger (one in `PINNED_CATALOGERS`) can be left unregistered without shifting any other cataloger's entries. Deselect one by hand in a test build, scan a tree it does not touch, and compare the documents with the base scan. Record the result in `measurements/dependencies.md`.
- [X] T007 FR-013: write `measurements/split.md`. From T002 to T006, confirm or revise research R6's split. **If the split changes, stop and report before any code.**
- [X] T008 Save the baselines at the base source, in `waybill-cli/tests/fixtures/cataloger_selection/`, through `waybill-cli/tests/cataloger_selection.rs` with an update switch. For each, save the three formats, the warnings and the exit status:
  - a multi-ecosystem tree (`waybill-fixture-*` npm, pypi, cargo and an OS database), scanned with no selection;
  - the same tree under each `--no-binary-scan` mode (`go`, `all`: the only two, measurements/flags.md).

  Commit phase 2 with no source change.

## Phase 3: User Story 1 — see what catalogers exist (P1)

**Goal**: `waybill catalogers list [--json]`.
**Independent test**: the listing's identifiers equal the registry's, in both forms.

- [X] T009 [US1] `waybill-cli/src/scan_fs/catalog/mod.rs`:
  - add `Tag` (`Ecosystem`, `Tier`, `Evidence`, each with a `&'static str`) and its `key:value` rendering;
  - add `Cataloger::tags() -> &'static [Tag]` with no default, so every cataloger must declare its tags.
- [X] T010 [US1] Give each of the 43 catalogers its tags from T002's table, in its own module, and apply T002's `covers()` decisions.
- [X] T011 [US1] `waybill-cli/src/scan_fs/catalog/builtin.rs`: add `ALL_CATALOGERS`, every cataloger in all four lists, deduplicated, each with its phase, its list and whether it is in the default set. Add a test that checks it against the four lists, so a cataloger added to a list but not to `ALL_CATALOGERS` fails.
- [X] T012 [US1] Add `waybill-cli/src/cli/catalogers_cmd.rs` and the `Catalogers { List { json } }` noun in `waybill-cli/src/main.rs`, implementing `contracts/cli.md`'s human and `--json` forms, sorted by id. `inputs` names producers, plus `"claims"` for a claims reader.
- [X] T013 [US1] Tests in `waybill-cli/tests/cataloger_selection.rs`:
  - SC-001: the `--json` ids equal `ALL_CATALOGERS`' ids;
  - the human form lists the same ids;
  - every tag is `key:value` with a known key;
  - every tag value is in the measured vocabulary.
- [X] T014 [US1] Tag consistency test (research R4): on T002's measurement trees, every component a cataloger emits has its PURL type among the cataloger's ecosystem tags and its tier among its tier tags. Write it as a **unit test inside the library** (in `waybill-cli/src/scan_fs/catalog/`), because it uses a `#[cfg(test)]` attribution hook in `dispatch.rs` that an integration test cannot see.

## Phase 4: User Story 2 — choose which catalogers run (P1)

**Goal**: `sbom scan --catalogers <terms>`.
**Independent test**: with no selection, documents are byte-identical. Removing or keeping an ecosystem changes exactly its components. Unknown terms are refused.

- [X] T015 [US2] Add `waybill-cli/src/scan_fs/catalog/selection.rs`:
  - `Selection { mode, selected, deselected, added }`;
  - `Selection::parse(&str, &ALL_CATALOGERS) -> Result<Selection, SelectionError>`, with errors for unknown terms (all listed), a mix of bare and prefixed terms, and an empty term;
  - `Selection::default_set(&flags)`: the catalogers this invocation's other flags would run (spec FR-006a).

  Bare terms replace the default set; `+` / `-` terms apply in order; a tag expands to every cataloger carrying it. Unit tests cover each rule and each error.
- [X] T016 [US2] `waybill-cli/src/cli/scan_cmd.rs`: add `--catalogers` as a plain string (no clap `value_parser`, which would exit 2) and parse it after clap, before any other scan work. On error, print `contracts/cli.md`'s message and exit 1, with no document written.
- [X] T017 [US2] Contradiction checks (clarification Q3), from T004's table: refuse before the scan, exit 1, with `--catalogers: <term> contradicts <flag>`. One test per pair. One test that a `-` term naming a flag-enabled cataloger (`-nix_closure` with `--nix-closure`, stub `nix` only) is **not** refused and is recorded as a deselection.
- [X] T018 [US2] Carry the selection in `CatalogContext.selection` and `ScanRequest`:
  - `ScanRequest::for_member` keeps it;
  - `read_all_with`, `run_unwalked` and `run_resolved` register only selected catalogers;
  - `build_pilot_registry` skips deselected ones exactly as it skips go_binary under `--no-binary-scan`.

  `repo report` passes the default set.
- [X] T019 [US2] Tests:
  - SC-005: no selection, and a selection equal to the default set, are byte-identical to T008's baseline;
  - SC-002: `-<npm reader>` removes exactly the npm components;
  - `ecosystem:pypi` keeps exactly the pypi components;
  - SC-003: an unknown id, an unknown tag, a mixed value and an empty term are each refused with exit 1 before any cataloger runs (no document, no reader log line);
  - an archive member's scan uses the selection;
  - removing every cataloger with `-` terms runs, finds nothing, exits 0, and records an empty `ran`;
  - deselecting a pinned cataloger leaves every other cataloger's components identical to the default scan.

## Phase 5: User Story 3 — deselecting a dependency is honest (P2)

**Goal**: deselection is recorded as the operator's choice: `partial`, never `unknown`.
**Independent test**: each producer T003 found, when deselected, gives `deselected` + `input-deselected` and `partial`. The same producer failing still gives `unknown`.

- [X] T020 [US3] `waybill-cli/src/scan_fs/catalog/failures.rs`:
  - add `Reason::Deselected` (wire `deselected`) and `Reason::InputDeselected` (wire `input-deselected`);
  - add `Loss::Chosen`, with `Loss::of` mapping both reasons to it;
  - fix every exhaustive match the new variant breaks, and record each decision in `measurements/loss-matches.md`.
- [X] T021 [US3] `waybill-cli/src/scan_fs/catalog/dispatch.rs`: `finalize_all` (and `finalize_unwalked`, `run_resolved`) take the deselected set. For each deselected cataloger, record a `deselected` entry. For a consumer whose producer is deselected, record `input-deselected` instead of `input-unavailable`. A producer lost for any other reason is unchanged.
- [X] T022 [US3] `waybill-cli/src/generate/graph_completeness/`: add `ReasonCode::CatalogerDeselected { catalogers, ecosystems }`, wire `cataloger-deselected: <ids>`, naming only catalogers in the default set that did not run. `apply_cataloger_failures` maps `Loss::Chosen` `deselected` entries to it, with completeness `partial`. `input-deselected` adds no reason code. Update C105's count of codes.
- [X] T023 [US3] `waybill-cli/src/generate/cyclonedx/compositions.rs` and the SPDX equivalents: each ecosystem in a `CatalogerDeselected` that is present in the document is `incomplete`, never `unknown`. No composition is added for an absent ecosystem. Root coverage follows the known-gap rule.
- [X] T024 [US3] `waybill-cli/src/generate/root_selector.rs`: `mark_uncontained` treats `Loss::Chosen` as no loss. In `scan_cmd.rs`, `lost_reader_status` (`--fail-on-lost-reader`) treats it as not lost.
- [X] T025 [US3] Tests:
  - SC-004: for each producer in T003's list, deselecting it gives `input-deselected` on its consumers, completeness `partial`, and no `unknown` in any of the three formats;
  - a test-only forced failure of the same producer still gives `input-unavailable` and `unknown`;
  - SC-004a: each ecosystem a deselected cataloger covers that is present in the document is `incomplete` in all three formats, and an absent one gets no composition;
  - the reason code names only catalogers in the default set: `ecosystem:pypi` without `--nix-closure` does not name `nix_closure`;
  - the inferred root is the same as in a scan of the same tree without the deselected ecosystem's files;
  - `--fail-on-lost-reader` exits 0 after a deselection.

## Phase 6: The document record (US2, FR-010)

- [X] T026 [US2] Implement T005's decision:
  - add the row `waybill:catalogers-selected` (`{"added", "deselected", "ran"}`, sorted, keys sorted), document-scope, in CycloneDX, SPDX 2.3 and SPDX 3;
  - use a native construct too, if T005 found one;
  - emit it only when `ran` differs from the default set.
- [X] T027 [US2] Add the row in `docs/reference/sbom-format-mapping.md` (next C number) with its extractors in `waybill-cli/src/parity/extractors/`, in the same change. Run the lib-target mapping gate.
- [X] T028 [US2] Tests:
  - the row is present in all three formats with equal values (parity) after `-<id>`, after `ecosystem:<x>`, and after a `+<id>` that is outside the default set (`added` non-empty);
  - the row is absent with no selection, and with a selection equal to the default set;
  - equivalent expressions give byte-identical records.

## Phase 7: User Story 4 — existing flags keep working (P3)

- [X] T029 [US4] Test SC-006: each `--no-binary-scan` mode gives documents byte-identical to T008's baselines. The flag's code path is unchanged in part 1 (research R6).

## Phase 8: Polish

- [X] T030 Mutations, recorded in `measurements/mutations.md`. Each must be caught by a test:
  - selection parsing: ignore `-`, ignore order, accept unknown terms, accept mixed values;
  - expanding a tag to one cataloger only;
  - `for_member` dropping the selection;
  - `finalize_all` recording `input-unavailable` for a deselected producer;
  - `Loss::Chosen` mapped to `KnownGap`;
  - completeness `unknown` for a deselection;
  - `mark_uncontained` counting `Chosen`;
  - the row emitted with no selection;
  - the contradiction check skipped.
- [X] T031 Docs:
  - the selection option and the listing in the user guide;
  - `docs/architecture/scanning.md` (selection, the `Chosen` class);
  - `CHANGELOG.md`;
  - CLAUDE.md's Recent Changes entry for 1703, written by hand (the agent-context script truncates the list);
  - `quickstart.md` verified by running it.
- [ ] T032 Run the pre-PR gate through `scripts/gate.sh` with both `--expect` patterns. Read the log's last lines. Confirm FR-014: `git diff 8c850bf8 -- Cargo.lock '*/Cargo.toml'` shows no new dependency.
- [ ] T033 Open the PR. The body ends with the attribution line, and part 2 (per-target defaults, folding `--no-binary-scan`) is listed as remaining. Get CI green, enumerating every job's conclusion.
- [ ] T034 Corpus: `gh workflow run public-corpus.yml -f branch=1703-cataloger-selection -f regen_goldens=true`. Check the `scanned commit:` line, and that all 84 goldens are unchanged.

## Dependencies

- Phase 2 blocks everything, and T007 can stop the work.
- US1 (Phase 3) before US2: selection resolves against `ALL_CATALOGERS` and tags.
- US2's T015 to T019 before US3, which needs the deselected set.
- Phase 6 needs US3's record of the deselection.
- US4 can run any time after T018.

**Parallel**: T002 to T005 touch separate files, as do T012 with T015, and T022 with T023.

## Implementation strategy

The MVP is US1 plus US2 (T009 to T019): listing and selection, with honest deselection records following in US3 before the PR. The PR is one change. Part 2 is a separate spec.
