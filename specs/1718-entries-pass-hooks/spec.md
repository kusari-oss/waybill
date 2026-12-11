# Feature Specification: Cataloger pass hooks, part 2b: the outer function's entries stage

**Feature Branch**: `1718-entries-pass-hooks`
**Created**: 2026-12-11
**Status**: Draft
**Input**: #1483 item 5, part 2b. Builds on spec 1717 (part 2a: the components stage as declared passes, `Pass::inputs()`, and one input rule, `inputs::input_state`), spec 1704 (the `Pass` interface and `FixedPoint`), spec 1703 (operator selection, `FlagState::kept_out_by`) and spec 1699 (the binary tier as a cataloger).

## Context

The scan's outer function, `scan_fs::scan_path_with`, has two stages of cross-cataloger work.
- **The components stage**, after the conversion to components, became 14 declared passes in spec 1717.
- **The entries stage** is this spec. It starts where the binary tier's entries join the readers' entries, and ends before the conversion. It still calls each step by name.

**Measured at `5d6bb9b0`** (main after spec 1717):

1. **Where the stage is.** It is `scan_fs/mod.rs` lines 821–979, inside `if read_package_db` (line 705), so `--no-package-db` scans never run it. Spec 1717's inventory (`specs/1717-outer-pass-hooks/measurements/steps.md`, section 2, made at `e361764e`) lists 20 steps. They are unchanged, about six lines later. In order:
   - the binary tier's entries join (`db_entries.extend`), and its archives are held back;
   - C228 is computed from the embedded findings; an INFO line reports skipped test inputs;
   - installed-library resolution (`installed_lib::resolve::resolve`); its records are **spliced in ahead of** the binary entries;
   - `library_identity::reconcile`, then `reconcile_fingerprints`;
   - `file_package_owners`;
   - TheRock's join; `join_bundled`; `binary::owned::attach` (C230);
   - `vendored_owners`; TheRock's sysdeps owners merged into `file_owners`;
   - `contain_listed`; licence attachment;
   - `test_scope::Inputs`;
   - the archives' own entries, **last**;
   - `inventory_evidence`.
2. **They hand values down a chain.** Resolution's attributions feed `file_package_owners`. `file_owners` is then extended by `vendored_owners` and TheRock's join, and read by `contain_listed`. Resolution's coverage becomes C225, after `file_package_owners` sets its containment field.
3. **What they read from catalogers.**
   - The binary tier: its entries, which `read_all` holds apart, and its facts `binary::{OWNED, ARCHIVES, EMBEDDED_FINDINGS, TEST_INPUTS}`.
   - `installed_lib::RECORDS` and `licence_files::FILES`.
   - TheRock's join reads entries the `therock` cataloger produced, plus the binary tier's findings.
   - `reconcile`, `reconcile_fingerprints` and `join_bundled` read only the entries.
4. **A cataloger a flag keeps out is "lost" inside the dispatch.**
   - `finalize_all` gives an unregistered cataloger that was not deselected `CatalogerStatus::Lost` (`catalog/dispatch.rs:224`). That covers `go_binary` under `--no-binary-scan=go|all` and the binary tier under `--no-binary-scan=all`.
   - A consumer would then read `Unavailable` and be recorded `input-unavailable`.
   - Nothing reads either cataloger today, so no document shows it (spec 1717 `measurements/input-rule.md`).
   - `FlagState::kept_out_by` (`catalog/selection.rs:47`) already defines which catalogers each flag keeps out.
5. **Degraded producers appear in committed baselines.** In spec 1704's baselines `dedup-deselect-opkg` and `dedup-deselect-ipk_file` (`tests/fixtures/cataloger_pass_hooks/`), C255 already records `binary` and `licence_files` as `input-deselected`: both read the claims of the deselected reader. Under spec 1717's rule, a pass that declares either one as an input is recorded too, so both baselines change (FR-006, as clarified).
   - **A lost reader degrades them the same way, as `input-unavailable`.** Committed documents recording `binary` or `licence_files` as degraded: 42 files, 14 scans in three formats. They are spec 1704's two deselection scans, spec 1696's 9 unreadable-database scans (`os_readers_on_trait/*-after`), spec 1699's 3 lost-claimer scans (`binary_tier_cataloger/`), and the **rpm format golden** (`tests/fixtures/golden/*/rpm.*`).
   - On the `input-unavailable` scans, a pass entry also extends the existing `cataloger-input-unavailable` reason (C105) with the pass's name. The verdict is already `unknown` and does not change.
6. **`FixedPoint::BinaryJoin`** is named, and mapped to `Place::Components` (`catalog/passes.rs:71`), but no list holds it yet.

## Clarifications

### Session 2026-12-11

- Q: When an entries-stage pass's input is deselected, lost or degraded, how many C255 entries does the stage add: one per pass that reads the cataloger's output, one where its output joins the stage, or none for a degraded producer? → A: **One where each cataloger's output joins the stage (B).** A `binary-join` pass takes the binary tier's entries and facts into the stage's state and is the only pass that declares the binary tier; later passes read that state. A `-opkg` or `-ipk_file` scan gains two entries: `pass:binary-join` for `binary`, and the licence pass for `licence_files`.
- Q (follow-up, after measuring): a lost reader degrades the binary tier and `licence_files` too, so B changes 14 committed scans (42 files, the rpm format golden among them), not 2, and extends C105's `cataloger-input-unavailable` reason on the 12 lost-reader scans. Does B stand? → A: **Yes, keep B.** The changes are predicted per scan (SC-002); this amends the input's "byte-identical on every committed baseline and the format goldens" for those 14 scans only.
- Q: Which steps become passes: every step, the steps that edit the entries or hand a value to a later step, or only the joins? → A: **The steps that edit the entries or write a value a later step reads (B).** Summaries of the finished state (C228's count, the coverage `.wire()` copies, `test_scope::Inputs`, `inventory_evidence`) are computed from the final state after the passes run, and are not passes.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A cataloger a flag keeps out reads as not produced (Priority: P1)

An operator who runs `--no-binary-scan=all` asked for no binary scan. A step that would read the binary tier's output must see "not produced", as it does under `--no-package-db`, and nothing records the absence as a loss. Today the dispatcher would report that cataloger as lost to anything that read it.

**Why this priority**: it must land before any pass declares the binary tier as an input, or every `--no-binary-scan=all` scan would turn `unknown`.

**Independent Test**: dispatcher unit tests, one per flag. A consumer of a cataloger the flag keeps out reads `NotProduced` and records nothing; a deselected or failed producer still reads as before (controls). Every committed `--no-binary-scan` document is byte-identical.

**Acceptance Scenarios**:

1. **Given** `--no-binary-scan=all`, **When** a consumer reads the binary tier, **Then** it sees `NotProduced` and C255 gains no entry.
2. **Given** `--no-binary-scan=go`, **When** a consumer reads `go_binary`, **Then** the same.
3. **Given** `--catalogers=-binary`, **When** a consumer reads the binary tier, **Then** it sees `Unavailable` and is recorded `input-deselected`, as today.
4. **Given** no flag, **When** a producer fails, **Then** its consumer sees `Unavailable` and is recorded `input-unavailable`, as today.

---

### User Story 2 - The entries stage's passes are declared, not called (Priority: P1)

A maintainer (and, later, a plugin author) reads the entries stage as one ordered list of declared passes: what each reads and writes, and which catalogers' output it needs. The outer function calls none of them by name.

**Why this priority**: it is the feature. It finishes #1483 item 5's part 2, and part 3 builds on it.

**Independent Test**: every committed baseline tree, the format goldens and the corpus targets are scanned at the base commit and on this branch. Every document is byte-identical except the C255 entries FR-006 allows. A search of the entries stage at the base commit finds its steps by name (positive control); on this branch it finds none.

**Acceptance Scenarios**:

1. **Given** any scan without a deselection, **When** it runs on this branch, **Then** its documents are byte-identical to the base commit's.
2. **Given** `--no-binary-scan=all`, `--no-binary-scan=go` or `--no-package-db`, and no producer deselected or lost, **When** it runs, **Then** its documents are byte-identical too.
3. **Given** a scan that deselects, or loses, a cataloger an entries-stage pass reads, **When** it runs, **Then** its documents differ from the base commit's only by the C255 entries FR-006 allows.
4. **Given** the built-in list, **When** two adjacent passes are swapped and the dependency between them is real, **Then** a test fails; that test passes with the order restored.

---

### Edge Cases

- **The binary tier did not run** (`--no-binary-scan=all`). Today the stage still resolves installed-library records against an empty binary slice. It also computes the test-scope pass's `installed_tree` from the records, not from the tier. Both must still happen.
- **The binary tier was deselected** (`--catalogers=-binary`). Its output is `Unavailable`. Passes that read it behave as the stage does today when that output is empty.
- **A producer ran degraded** (`-opkg`, `-ipk_file`, or another claims producer, or `-pip`). The binary tier still produced output, and the stage reads it (`Readable`). FR-006 records it once, at `pass:binary-join`; the passes after it read the stage's state, not the cataloger.
- **An opened archive member** runs `scan_path_with` with its own statuses, so its pass entries are recorded as its cataloger entries are, and merged with the archive path. This is unchanged from spec 1717.
- **Entry order is data.** Records are spliced ahead of the binary entries, so an identical embedded-version match merges into the record, keeping its tier (spec 1531). The archives' own entries go last, after every pass over the binary entries (spec 1683).
- **INFO lines** (skipped test inputs, vendored owners, contained binaries) keep their text and conditions.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A cataloger that an operator flag keeps out, as `FlagState::kept_out_by` defines, MUST read as `NotProduced` to its consumers, with nothing recorded. That definition is the one used; no second list is kept. A deselected cataloger MUST still read `Unavailable` and record `input-deselected`; a lost one `Unavailable` and `input-unavailable`.
- **FR-002**: The entries stage's steps that edit the entries, or write a value a later step reads, MUST run as declared passes, in their base order, from a list admitted by spec 1704's `admit`. That covers the binary join, installed-library resolution with its splice, both reconciliations, `file_package_owners`, TheRock's join, `join_bundled`, owned binaries, vendored owners, the sysdeps merge into `file_owners`, `contain_listed`, licence attachment and the archives' entries. The summaries (C228's count, the coverage `.wire()` copies, `test_scope::Inputs`, `inventory_evidence`) are computed from the stage's final state after the passes run. Any that moves relative to today MUST be shown to read nothing a pass between its old and new positions writes. A refused built-in list is a programming error, as in parts 1 and 2a. The stage's place, either a new `Place` or the components place with a second state, is decided at plan; `Place::Entries` stays `read_all`'s.
- **FR-003**: `scan_path_with` MUST call no entries-stage pass by name; the summaries are not passes and may stay inline. `tests/cataloger_reachability.rs` MUST check this, with the base commit's call lines copied in as the control.
- **FR-004**: Each pass MUST declare the catalogers whose output it reads directly: a fact, or the binary tier's held-apart entries. A cataloger's output enters the stage at one pass, which declares that cataloger; every later pass reads the stage's state instead. In particular, one `binary-join` pass takes the binary tier's entries and its facts (`OWNED`, `ARCHIVES`, `EMBEDDED_FINDINGS`, `TEST_INPUTS`) into the state, and it is the only pass that declares the binary tier. Values handed along the chain (resolution's coverage, attributions and test declarations; `file_owners`; TheRock's outcome) MUST be declared resources of the stage's state, written by one pass and read by later ones.
- **FR-005**: A pass whose input is `NotProduced` or `Unavailable` MUST still run and behave as the stage does today when that cataloger's output is empty. Its documents MUST NOT change, apart from FR-006's entries.
- **FR-006**: When an entries-stage pass's input is deselected, lost or degraded, C255 MUST record it by spec 1717's rule (`{"cataloger":"pass:<name>","input":"<producer>","reason":"input-deselected"|"input-unavailable"}`), **once per cataloger, at the pass where its output joins the stage** (FR-004). A scan that degrades the binary tier and `licence_files` (`-opkg`, `-ipk_file`) gains exactly two entries: `pass:binary-join` with input `binary`, and the licence pass with input `licence_files`. No other pass records the binary tier.
- **FR-007**: `FixedPoint::BinaryJoin` MUST be held by the stage's list at the point where the binary tier's entries join. A pass listed before the point and declared `before` it MUST run before them. A pass listed after one that writes what it reads, and declared `before` the point, MUST be refused as a cycle, by spec 1704's rule that the list is the data flow.
- **FR-008**: The two entry-order dependencies MUST be preserved: records spliced ahead of the binary entries, and archive entries last. Each MUST be pinned by a test that fails when the order changes, with the reversed order as its control.
- **FR-009**: Order MUST be measured before it is declared: each adjacent pair swapped once, with one full suite each. A dependency that changes a document MUST be pinned by a test. A pair whose order changes nothing MUST NOT be anchored without a stated reason. This is a one-off measurement, not a gate.
- **FR-010**: Whether any step can fail MUST be determined from the code. A pass that can fail is declared `may_fail` and records `pass-failed`; one that cannot is not.
- **FR-011**: Every INFO line and warning the stage emits MUST keep its text and the condition it is emitted on.
- **FR-012**: Baselines MUST be saved at the base commit, before any code changes, for a new suite. Its trees hold installed-library records with their binaries, licence files, a vendored-tree library, a binary under a test-input directory and an archive. Its variants are default, `--no-binary-scan=all`, `--no-binary-scan=go`, `--no-package-db`, `--catalogers=-binary`, `--catalogers=-licence_files` and `--catalogers=-installed-lib`.
  - **Already pinned by committed baseline suites, which the full gate runs:** TheRock manifests, Python-owned binaries and claims-producer deselections (research R9; T001 names the suite for each).
  - **Each pass must be shown to be exercised** by some committed tree (SC-005). A pass no tree exercises gets one in the new suite.
  - Synthetic `waybill-fixture-*` trees only.
- **FR-013**: Zero new Cargo dependencies.

### Key Entities

- **Entries-stage state**: the entries; the binary tier's held-apart entries and facts; installed-library records; licence files; the OS claims; the root and the scan mode; the chain's intermediate values; and the stage's outputs (C225, C228, C230, licence coverage, `test_scope::Inputs`, `inventory_evidence`). Each is a declared resource.
- **Entries-stage pass**: one step that edits the entries or writes a value a later step reads, with its reads, writes and cataloger inputs. At most one pass declares a given cataloger (FR-004).
- **Stage summary**: a document field computed from the stage's final state after the passes (C228, C225 and C230 wire forms, `test_scope::Inputs`, `inventory_evidence`). Not a pass.
- **Kept-out cataloger**: one an operator flag excluded. It is distinct from a deselected cataloger (the operator chose it in `--catalogers`) and from a lost one (it failed).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The reachability search finds every entries-stage call at the base commit (its count recorded) and 0 on this branch.
- **SC-002**: Every committed baseline, the format goldens and the corpus goldens are byte-identical, apart from the C255 entries (and, for `input-unavailable`, the C105 reason names) that FR-006 allows on scans that deselect or lose a producer. Each such change is predicted before the code changes. At `5d6bb9b0` that is the 14 scans of Context item 5 (42 files, the rpm format golden among them): two entries each, except `lost-claimer-no-binary-scan-all`, where the binary tier is kept out (US1), so it gets only the licence pass's entry.
- **SC-003**: No `--no-binary-scan=all` or `--no-binary-scan=go` document gains a C255 entry whose input is a kept-out cataloger. A unit test shows a kept-out producer read as `NotProduced`, with a deselected producer as its control.
- **SC-004**: Every adjacent pair is swapped once. Each swap that changes a document has a test that fails on it and passes on the base order, and each test's control shows it exercises the dependency.
- **SC-005**: Mutating each new rule (kept-out status, each declared input, the two entry-order dependencies, the recording) makes at least one test fail. So does removing each of the 13 passes from the list, one at a time, which shows that some committed tree exercises it. Any survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test.
- **SC-006**: ROCm SDK scan time is within noise of the base commit: 3 rounds, alternating order.

## Assumptions

- The inventory is re-derived at plan time from `5d6bb9b0`; this spec's line numbers are a starting point.
- Passes that read only the entries (`reconcile`, `reconcile_fingerprints`, `join_bundled`, `inventory_evidence`) declare no cataloger input. Entries from a deselected cataloger are simply absent, as they are today.
- TheRock's join reads the `therock` cataloger's entries, not a fact. Whether it declares `therock` as an input is decided by FR-004's "reads directly" at plan.
- A pass that can fail is not expected; FR-010 checks.
- Part 3 (the scan command's passes, `ClosureJoin`, `ResolvedPhase`) and removing the redundant `source-files-union` run are out of scope.
