# Feature Specification: `--no-binary-scan` is a cataloger deselection (#1484 part 2)

**Feature Branch**: `1956-no-binary-scan-selection`
**Created**: 2026-12-14
**Status**: Draft
**Input**: #1484 part 2: item 6 (fold `--no-binary-scan` into selection) and item 3 (per-target default sets). Builds on:
- spec 1703: `--catalogers`, tags, `catalogers list`, C255's `deselected` records, C256;
- spec 1718: a cataloger an operator flag keeps out reads as "not produced" (`CatalogerStatus::KeptOut`).

## Context

**An operator can stop waybill reading binaries in two ways, and the documents disagree about what that means.**
- `--no-binary-scan=<mode>`, or `WAYBILL_NO_BINARY_SCAN`, keeps the binary catalogers out as a flag. The scan records the flag (C153 `waybill:binary-scan-suppressed`) and still says the dependency graph is `complete`.
- `--catalogers=-binary,-go_binary` deselects the same catalogers. The scan records each as `deselected` (C255) and the selection itself (C256), and says the graph is `partial`, because a reader that could have found components did not run.

The binaries are equally unread either way, so the second answer is the truthful one (Principle X).

**Measured at `c8961769`** (re-derived at plan time):
1. **A one-crate tree:**
   - `--no-binary-scan=all`: `waybill:graph-completeness` `complete`, plus C153 `all`, and nothing else.
   - `--catalogers=-binary,-go_binary`: `partial`, with reason `cataloger-deselected: binary, go_binary`. C255 has `{"cataloger":"binary","reason":"deselected"}`, the same for `go_binary`, and `{"cataloger":"pass:binary-join","input":"binary","reason":"input-deselected"}`. C256 lists the deselected and the ran sets. The composition that covered the binary tier's ecosystem goes from `complete` to `incomplete`.
2. **What each mode keeps out:** `go` keeps out `go_binary`; `all` keeps out `go_binary` and the binary tier. Role classification, linkage, symbol fingerprints and archive discovery all run inside the binary tier.
3. **51 committed documents carry C153,** across six suites:

   | Suite | Documents |
   |---|---|
   | `binary_tier_cataloger` | 9 |
   | `cataloger_selection` | 6 |
   | `component_passes` | 12 |
   | `file_tier_archive_catalogers` | 6 |
   | `joined_entry_passes` | 15 |
   | `os_readers_on_trait` | 3 |

   No corpus target uses the flag.
4. **The default cataloger set is the same for directory and image scans.** Scan mode changes how some readers behave (npm, the binary tier's installed-tree check, declared attachments), but never which catalogers run. `waybill catalogers list` takes no target.
5. **C153's catalog row is stale.** It says only `go` is recognised, but `all` is emitted.

## Decisions already made (2026-12-14)

- **Item 6:** `--no-binary-scan` becomes a deselection. Its documents then match `--catalogers`: `partial`, with the C255 and C256 records and the `incomplete` compositions. C153 stays, with the same values.
- **Item 3 is dropped.** There is no target-specific default to express (measurement 4). The finding is recorded on #1484.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A scan that skipped binaries says so in its verdict (Priority: P1)

An operator runs `sbom scan --no-binary-scan=all` on a tree. A consumer reads the document's dependency-graph verdict and decides how far to trust it.

**Why this priority:** a document that says `complete` when a reader that could find components never ran misleads every consumer that trusts the verdict. This is the change.

**Independent test:** scan one tree three ways and compare the documents: `--no-binary-scan=all`, `--catalogers=-binary,-go_binary`, and both together.

**Acceptance scenarios:**
1. **Given** a tree, **when** it is scanned with `--no-binary-scan=all`, **then** the verdict is `partial` with reason `cataloger-deselected: binary, go_binary`. C255 records both catalogers as `deselected`, and records `input-deselected` for each pass that reads the binary tier. C256 records the selection. C153 still says `all`.
2. **Given** the same tree, **when** it is scanned with `--no-binary-scan=go`, **then** only `go_binary` is deselected, and the verdict and records say so.
3. **Given** the same tree, **when** it is scanned with `--no-binary-scan=all` and with `--catalogers=-binary,-go_binary`, **then** the two documents are identical apart from C153 and any fields that vary per run.
4. **Given** `WAYBILL_NO_BINARY_SCAN=all` instead of the flag, **then** the document is the same as with the flag.

---

### User Story 2 - Existing commands keep working (Priority: P1)

An operator's scripts pass `--no-binary-scan` or set `WAYBILL_NO_BINARY_SCAN`.

**Why this priority:** the flag is public. Its meaning (which catalogers do not run) is unchanged; only the verdict changes.

**Independent test:** the flag, its two modes and the variable are accepted as before. The help text names the change. A selection that adds back what the flag removes is refused as before.

**Acceptance scenarios:**
1. **Given** `--no-binary-scan=go` or `=all`, **then** the same catalogers are skipped as before, and the same components are in the document.
2. **Given** `--no-binary-scan=all --catalogers=+binary`, or a bare list naming `binary` or `go_binary`, **then** the scan is refused before anything runs (exit 1), naming the contradiction, as today.
3. **Given** `--no-binary-scan=all --catalogers=-binary`, **then** the scan runs and records `binary` as deselected once.
4. **Given** `--fail-on-lost-reader`, **then** the flag's deselections do not make the exit status 3: a choice is not a loss (spec 1703).

---

### User Story 3 - The catalog describes C153 as emitted (Priority: P3)

A consumer reads C153's row to learn its values.

**Independent test:** the row lists `go` and `all`.

**Acceptance scenarios:**
1. **Given** the catalog, **then** C153's row lists both values the flag emits, and a test keeps the row equal to the flag's values.

### Edge Cases

- **Both the flag and `--catalogers` name the binary catalogers:** a removal is never a contradiction, so it is recorded once.
- **`--no-binary-scan` with `--no-package-db`:** `--no-package-db` already keeps the binary tier and `go_binary` out, and records nothing. Measured at plan (research R4): `--catalogers=-binary,-go_binary` records nothing in that combination either, so the flag's documents stay unchanged apart from C153.
- **An image scan:** the same records as a directory scan.
- **An archive member's scan** inherits the parent's flags. Its deselections must not be recorded twice.
- **The root:** deselection is not a loss, so root selection does not change (spec 1695).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `--no-binary-scan=go` MUST deselect `go_binary`. `--no-binary-scan=all` MUST deselect `go_binary` and `binary`. `WAYBILL_NO_BINARY_SCAN` MUST do the same. A deselection here is exactly what `--catalogers` records: C255 `deselected`, `input-deselected` for consumers, C256, the graph-completeness reason `cataloger-deselected`, and the compositions.
- **FR-002**: The flag's modes, its environment variable, and C153 and its values MUST stay. The help text MUST say that the flag records the skipped catalogers as deselected, and that the document is then `partial`.
- **FR-003**: A selection that adds back a cataloger the flag removes MUST still be refused before the scan runs. A selection that also removes it MUST be recorded once.
- **FR-004**: `--fail-on-lost-reader` and root selection MUST treat the flag's deselections as choices, not losses.
- **FR-005**: Documents MUST change only for scans that set the flag or the variable. Every committed document scanned without them stays byte-identical, and so do the corpus goldens. Each of the 51 affected documents' diffs MUST be predicted before regeneration.
- **FR-006**: C153's catalog row MUST list the values the flag emits (`go`, `all`), and a test MUST keep the row and the flag's values equal.
- **FR-007**: The CHANGELOG MUST tell existing `--no-binary-scan` users that their documents now say `partial`, and why.
- **FR-008**: Zero new Cargo dependencies. Test trees use synthetic `waybill-fixture-*` names.

### Key Entities

- **The selection a scan runs with:** the catalogers that run and those deselected. The flag now contributes deselections to it.
- **C153** `waybill:binary-scan-suppressed`: the flag's own record, kept beside the deselection records.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A scan with `--no-binary-scan=all` and one with `--catalogers=-binary,-go_binary` of the same tree give the same verdict, C255, C256 and compositions.
- **SC-002**: The 51 affected committed documents change exactly as predicted, and no other committed document or corpus golden changes.
- **SC-003**: Each mode, the variable, the refusal of a contradicting selection, and `--fail-on-lost-reader`'s exit status are each pinned by a test.
- **SC-004**: Mutations of the new logic (the mode-to-deselection mapping, the deduplication with `--catalogers`, and the C153 row test) are each killed or explained.

## Assumptions

- **A deselected cataloger** is recorded the way spec 1703 defined it. This spec adds no new reason code or catalog row.
- **The binary tier's `input-deselected` consumers** are the ones `--catalogers=-binary` already records. Which passes those are is measured at plan.
- **`--no-package-db` and `--file-inventory=off`** keep their kept-out treatment. Whether they should become deselections is a separate question, not raised here.
- **Item 3's finding** is recorded on #1484 as a comment when this spec lands.

## Out of Scope

- Per-target default sets (item 3, dropped: measurement 4).
- Changing `--no-package-db`, `--file-inventory=off` or the Nix closure's opt-in into deselections.
- Removing the flag or C153.
