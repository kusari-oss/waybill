# Research: `--no-binary-scan` is a cataloger deselection

Measured at `de2b0e22` (main at `c8961769` plus this spec), with that tree's debug binary and a one-crate tree (`waybill-fixture-nbs`).

## R1. What each form records today

| Invocation | Verdict | C255 | C256 | C153 |
|---|---|---|---|---|
| `--no-binary-scan=all` | `complete` | — | — | `all` |
| `--catalogers=-binary,-go_binary` | `partial`, `cataloger-deselected: binary, go_binary` | `binary` and `go_binary` `deselected`; `pass:binary-join` `input-deselected` on `binary` | `{"deselected":["binary","go_binary"],"ran":[…]}` | — |
| `--no-binary-scan=go` | `complete` | — | — | `go` |
| `--catalogers=-go_binary` | `partial`, `cataloger-deselected: go_binary` | `go_binary` `deselected` | `{"deselected":["go_binary"],…}` | — |

`go_binary` has no consumer, so `go` mode records no `input-deselected` entry. The composition that covered the binary tier's ecosystem goes from `complete` to `incomplete` (spec 1703's rule).

## R2. How the flag works today

`FlagState::new` (`scan_fs/catalog/selection.rs`) turns the mode into `go_binary_off` (both modes) and `binary_tier_off` (`all`). `FlagState::keeps_out` returns the flag's name for those catalogers, which:
- leaves them out of the default set (`default_set`, `parse_among`), so they are never "deselected";
- stops their registration (`package_db/mod.rs`: the `go_binary` branch at ~2501, and the unpinned loop at ~2527);
- gives them `CatalogerStatus::KeptOut` in the dispatcher (`dispatch.rs` ~228), which reads as "not produced" (spec 1718);
- refuses a selection term that adds them (`Contradicts`);
- drops them from tag expansion, so `+evidence:binary` under the flag is a silent no-op.

Everything downstream (registration, C255 `deselected` and `input-deselected`, C256, the verdict, compositions, `--fail-on-lost-reader`, root containment) already handles a deselection: spec 1703 built it, and `--catalogers` exercises it.

## R3. The fold

**Decision:** the flag stops keeping catalogers out, and becomes a set of removals that `Selection` applies after the operator's terms:
- `FlagState::keeps_out` loses its two binary branches. `--no-package-db`, `--file-inventory=off` and the closure keep theirs.
- A new `FlagState::removes(id) -> Option<&'static str>` returns the flag's name (`--no-binary-scan=go` or `=all`, exactly today's strings) for the catalogers the mode removes.
- `Selection::default_for` and `parse_among` remove those catalogers last, so the default set holds them and `deselected()` reports them. A bare list or a `+` term naming one is refused, as today (`Contradicts`, same message). Tag expansion drops them, as today. A `-` term naming one is harmless: the removal is a set operation, recorded once.
- The `go_binary` registration branch keyed on `keeps_out` is removed: the shared pinned-registration helper already skips a deselected cataloger (`package_db/mod.rs` ~2398).

**Rationale:** one rule for "this cataloger does not run by operator choice". Every consumer of the deselection is already built and tested, so the change is confined to how the set is computed.

**Alternatives:**
- *Rewrite the flag into `--catalogers` text before parsing.* Rejected: it would have to merge with the operator's own value (a bare list replaces), and the refusal message would name the text the operator never wrote.
- *Keep `KeptOut` and add records.* Rejected: it would duplicate spec 1703's recording under a second status.

## R4. `--no-binary-scan` with `--no-package-db`

**Measured:** with `--no-package-db`, both `--no-binary-scan=all` and `--catalogers=-binary,-go_binary` record nothing about the binary catalogers, and say `complete`, because `--no-package-db` keeps them out of the default set first. After the fold, the flag's removals act on a set that does not hold them, so nothing is recorded: those documents stay byte-identical (C153 is kept). This satisfies FR-001 (the flag records exactly what `--catalogers` records).

## R5. Archives

**Measured** on a tree holding a tar with a crate in it, under `--catalogers=-go_binary`: the member is opened and scanned, and C255 has one `go_binary` `deselected` entry, not two. The reason line appends `cataloger-deselected: go_binary` to the tree's own reasons. Under `all`, the binary tier, which discovers archives, does not run, so no archive is opened, as today.

## R6. Committed documents that change

All 51 committed documents carrying C153 (six suites: `binary_tier_cataloger` 9, `cataloger_selection` 6, `component_passes` 12, `file_tier_archive_catalogers` 6, `joined_entry_passes` 15, `os_readers_on_trait` 3) were scanned with the flag.

**Predicted:** each changes only in:
- C255 (the deselection entries, plus `input-deselected` for `pass:binary-join` under `all`);
- C256;
- C104/C105 (the verdict and its reason);
- the compositions and their SPDX carriers (E1, the dependency claims).

Exceptions, unchanged: documents also scanned with `--no-package-db` (R4).

T001 lists each document with its mode, its other flags and its predicted fields. A checker compares the regenerated documents against the base with those fields masked. No corpus target uses the flag, so the corpus goldens do not change.

## R7. Tests that change

These assert the flag's old record:
- `selection.rs` unit tests on `kept_out_by` for the binary catalogers;
- the control at `dispatch.rs` ~1319 ("`{mode:?}` keeps `{id:?}` out");
- spec 1718's `KeptOut` tests that use the flag;
- the `no_binary_scan_*` suites, where they pin documents;
- spec 1703's suite, where it says the flag records nothing.

Each is predicted at T001 and changed to the new record, not deleted.

## R8. C153's row

The row says only `go` is recognised, while `BinaryScanMode` emits `go` and `all`. **Decision:** the row gets a `**Values:**` clause (`go`, `all`). A test in `parity::catalog` compares it with `BinaryScanMode`'s annotation values (`as_annotation_value` over its `ValueEnum` variants), in both directions, as spec 1954 does for the vocabularies.

## R9. Documentation

These describe the flag as recording nothing; they are updated:
- `docs/architecture/scanning.md`: lines ~396, ~446, ~449 (the last one says this is the second part of #1484, not done);
- `docs/user-guide/cli-reference.md`: the flag's section and help text, which gain a sentence on the record and the `partial` verdict;
- the CHANGELOG (FR-007).

`docs/reference/archives.md` and the performance notes stay true.

## R10. Iteration

The new practice:
- a subset selected at build time after each step: `--lib --bins` plus `--test` for the six suites in R6, `no_binary_scan_*`, `mapping_doc_bidirectional` and the format regressions;
- the gate as the only full run;
- push, corpus dispatch and PR together;
- mutations of the new logic only (the removal rule, the refusal, tag expansion, the C153 test), with the runner's build restricted the same way.
