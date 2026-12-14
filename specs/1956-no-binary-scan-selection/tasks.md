# Tasks: `--no-binary-scan` is a cataloger deselection (#1484 part 2)

**Input:** `specs/1956-no-binary-scan-selection/`: the spec, the plan, research R1–R10, the data model, `contracts/cli.md` and the quickstart.
**Base:** `main` at `c8961769`.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-004 are tests.

**Rules for every task** (the practice since 2026-12-14):
- **The subset per step is selected at build time:** `cargo nextest run --workspace --no-fail-fast --color never --lib --bins --test cataloger_selection --test binary_tier_cataloger --test component_passes --test file_tier_archive_catalogers --test joined_entry_passes --test os_readers_on_trait --test no_binary_scan_error --test no_binary_scan_us1_registration_skip --test no_binary_scan_us2_help --test no_binary_scan_us3_annotation --test mapping_doc_bidirectional --test cdx_regression --test spdx_regression --test spdx3_regression`.
- **The gate is the only full suite.** Never build while a suite runs.
- **Clippy:** `cargo clippy --workspace --all-targets -- -D warnings`. Never `cargo fmt`.
- **Shell:** Python as `python3 -I -B`. Never pipe a check through `head`. zsh does not word-split `$var`.
- **Mutations:** only on new logic, with the runner's build restricted the same way. Restore with `cp` and check with `cmp`.
- **Code:** no new `unwrap` outside `#[cfg(test)]`, no new dependency. Test trees use synthetic `waybill-fixture-*` names.
- **The end:** push, dispatch the corpus (`-f branch=`) and open the PR in one step. Add the corpus result to the description afterwards. No commit after the corpus run.

## Phase 1: Setup

- [X] T001 Write `specs/1956-no-binary-scan-selection/measurements/documents.tsv`: one row per committed document carrying C153 (51 at the base; find them with `git ls-files` and `grep -l binary-scan-suppressed`). Columns:
  - `path`;
  - `mode` (`go` or `all`, the C153 value);
  - `other_flags` (from the test that writes it, especially `--no-package-db` and `--catalogers`);
  - `predicted_fields`: C255, C256, C104, C105, compositions/E1, or `none` under `--no-package-db` (research R4).

  Below the table:
  - list every test that asserts the flag's old record (research R7), with the assertion it makes and what it becomes;
  - record which `file_tier_archive_catalogers` documents open an archive under `go` mode. Only `go` keeps the binary tier, which finds archives. One that does pins the spec's archive edge case once its baseline is checked; if none does, T008 adds that case (analyze C1).
- [X] T002 Write `specs/1956-no-binary-scan-selection/measurements/check_diff.py`. It compares each regenerated committed document with its base version (`git show <base>:<path>`) as a **whole document**, masking only that document's predicted fields:
  - CycloneDX: the predicted `metadata.properties` entries, and `compositions`;
  - SPDX 2.3: the predicted document annotations;
  - SPDX 3: the predicted annotations and the dependency claims.

  Everything else must be equal: the root, the components, the edges, every other property. It fails when anything outside the predicted fields differs, when a predicted document did not change, or when any other committed document changed. Regenerating overwrites the baselines, so this checker is the only guard against an unpredicted change (analyze U1). Its control must fail on three edits: a component's property, the root (`metadata.component` and its SPDX counterparts), and a property outside the predicted fields.

## Phase 2: User Story 1 — a scan that skipped binaries says so in its verdict (P1) 🎯 MVP

**Goal:** `--no-binary-scan` and `WAYBILL_NO_BINARY_SCAN` record the skipped catalogers as deselected, exactly as `--catalogers` does.

**Independent test:** the quickstart's two scans give the same verdict, C255, C256 and compositions.

- [X] T003 [US1] Write unit tests first in `waybill-cli/src/scan_fs/catalog/selection.rs`'s test module:
  - `go` mode deselects `go_binary`; `all` deselects `go_binary` and `binary`;
  - `default_for` under the flag differs from the default and records both in C256 (`record()`);
  - the removals are applied after bare and `+`/`-` terms;
  - under `--no-package-db` the flag deselects nothing.

  They fail against the base.
- [X] T004 [US1] Implement research R3 in `selection.rs`:
  - `FlagState::removes(id)`, returning today's flag strings;
  - `keeps_out` without its two binary branches;
  - `Selection::default_for` and `parse_among` take out `removes` after the terms;
  - the `Contradicts` check and tag expansion consult `keeps_out` or `removes`.

  Update the module doc comment and `FlagState::new`'s comment. T003 passes.
- [X] T005 [US1] In `waybill-cli/src/scan_fs/package_db/mod.rs`, remove the `go_binary` registration branch keyed on `ctx.flags.keeps_out(ReaderId::GO_BINARY)` (~2501). The pinned helper already skips a deselected cataloger; keep its comment true. Check the unpinned loop's `kept_out_by` comment (~2527). Run the subset.
- [X] T006 [US1] Regenerate the six suites' baselines with their documented `WAYBILL_UPDATE_*` variables. Run `check_diff.py`: only the predicted fields change, every predicted document changes, and no other committed document does. A mismatch is investigated before anything else.
- [X] T007 [US1] Update the tests T001 listed to the new record:
  - the `dispatch.rs` control (~1319);
  - spec 1718's `KeptOut` cases that used the flag;
  - the `no_binary_scan_*` suites;
  - spec 1703's tests that said the flag records nothing.

  Each assertion changes to the new record and none is deleted.
- [X] T008 [US1] Add `s1956_the_flag_and_the_selection_agree` to `waybill-cli/tests/cataloger_selection.rs`. It scans one synthetic tree with `--no-binary-scan=all`, with `--catalogers=-binary,-go_binary`, and with `WAYBILL_NO_BINARY_SCAN=all`, in all three formats. The documents must be equal apart from C153 and per-run fields (serial number, timestamps), and the `go` mode must match `--catalogers=-go_binary` the same way. Two more cases:
  - **Archives,** unless T001 found a checked baseline that covers it: a tree holding a tar with a crate in it, scanned with `--no-binary-scan=go`, opens the member and records one `go_binary` `deselected` entry (analyze C1).
  - **Images:** if a suite has an image-tarball fixture, the same comparison on it; otherwise the spec's image edge case cites measurement 4 as the reason no separate test is needed (analyze C2).

  Run the subset. Commit.

**Checkpoint:** the verdict, C255, C256 and the compositions match `--catalogers`.

## Phase 3: User Story 2 — existing commands keep working (P1)

**Goal:** the flag's syntax, refusals and exit status behave as before.

**Independent test:** the contract's combination table (`contracts/cli.md`), each case pinned.

- [X] T009 [US2] Add tests in `selection.rs`. Each must fail when its rule is broken:
  - `+binary` and a bare list naming `binary` are refused under `all`, and `+go_binary` under `go`, with the messages `contracts/cli.md` gives (analyze I2);
  - `+evidence:binary` under `all` runs without `binary`;
  - `-binary` under `all` gives one deselection.
- [X] T010 [US2] In `cataloger_selection.rs`:
  - `--no-binary-scan=all --fail-on-lost-reader` exits 0 on a tree that loses nothing;
  - `--no-package-db --no-binary-scan=all` gives a document equal to `--no-package-db` alone apart from C153 (research R4).
- [X] T011 [US2] Update the flag's help text in `waybill-cli/src/cli/scan_cmd.rs` (`no_binary_scan`'s doc comment, the `--help` source) per `contracts/cli.md`, and the INFO line that names what is skipped. If `no_binary_scan_us2_help` pins the help wording, update its expected text in the same step (analyze U2). Run the subset. Commit.

## Phase 4: User Story 3 — the catalog describes C153 as emitted (P3)

**Goal:** C153's row lists `go` and `all`, held equal to the flag.

**Independent test:** `cargo nextest run -p waybill --lib -E 'test(s1956_c153)'`.

- [X] T012 [US3] In `docs/reference/sbom-format-mapping.md`, replace C153's claim that only `go` is recognised with `**Values:** \`go\`, \`all\`.`. In `waybill-cli/src/cli/scan_cmd.rs`'s tests (the library cannot see `cli`), add `s1956_c153_values_equal_the_flag`: `catalog_values(raw, "C153")` equals `BinaryScanMode::value_variants()` mapped through `as_annotation_value`, in both directions. Run the subset. Commit.

## Phase 5: Polish and cross-cutting

- [X] T013 Update:
  - `docs/architecture/scanning.md` (~396, ~446, ~449: the flag is a deselection now; the part 2 note becomes done);
  - `docs/user-guide/cli-reference.md`'s `--no-binary-scan` section;
  - the CHANGELOG (`Unreleased`, `Changed`): the verdict change for existing users, and why;
  - the `CLAUDE.md` "Recent Changes" entry, by hand.
- [X] T014 Write `specs/1956-no-binary-scan-selection/measurements/mutate.py` (spec 1955's runner, with `--lib --bins --test …` instead of `-E`) and `mutations.md`. Mutate new logic only:
  - `removes` returning nothing under `go`;
  - removals applied before the terms;
  - the refusal not consulting `removes`;
  - tag expansion not consulting `removes`;
  - the `go_binary` registration ignoring deselection;
  - the C153 test in one direction.
- [ ] T015 Run the gate; confirm no Cargo file changed against `main`.
- [ ] T016 Push, dispatch the corpus with `-f branch=1956-no-binary-scan-selection`, and open the PR (`Refs #1484`), all in one step. When the corpus reports, check its `scanned commit:` line and add the result to the description.

  After the land:
  - sync `main`;
  - comment on #1484 with item 3's measurement, and close it if nothing remains;
  - update memory.

## Dependencies

- **T001–T002** come before any code change.
- **US1 (T003–T008)** comes first; US2's tests run against its implementation.
- **US2 (T009–T011)** needs T004.
- **US3 (T012)** is independent of US1 and US2. It touches `parity/catalog.rs` and the catalog only, but it builds, so it must not overlap a running suite.
- **Polish:** T013 at any time after T008; T014 after T012; then T015 → T016.

## Parallel opportunities

T001 and T002 are writing, not building. T013's documentation can be written while a suite runs. Code tasks run in sequence.

## Implementation strategy

**MVP:** US1 makes the verdict truthful. US2 pins what must not change, and US3 corrects one catalog row.
