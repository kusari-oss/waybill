# Research: the binary tier behind the cataloger interface

Read at `1593b881`. "Read" means read in the code; each is measured in phase 1 before any code.

## R1. The call today

`scan_path` (`scan_fs/mod.rs`), inside the block that runs when package readers are enabled:

1. `read_all` returns the readers' entries, both claim sets (all, OS-only), the `RECORD` owners, the installed-library records, and the lost-reader list.
2. `scan_path` reads `WAYBILL_INCLUDE_TEST_BINARIES` from the environment.
3. It computes: `installed_tree` (an image; or OS claims are non-empty; or an installed record exists), `skip_test_inputs`, `installed_prefixes`, `embedded_names`. The last three use `installed_lib::resolve` with the records and the OS claims.
4. `binary::read(root, all claims, RECORD owners, exclusions, --no-binary-scan mode, test-input context, embedded-path context)` returns entries, owned binaries and archive findings, and fills the embedded-path findings and the skipped list.
5. After it: C228 from the findings; one INFO line about skipped test inputs; `installed_lib::resolve::resolve` (records, OS claims, the binary entries, the findings) whose entries are spliced in *before* the binary entries; `library_identity::reconcile` and `reconcile_fingerprints`; `binary::owned::attach`; the inputs of `test_scope`; the archive components appended.

`binary::read` returns no `Result`.

## R2. The cataloger

**Decision**: `BinaryTierCataloger` in `binary/mod.rs`.

| Declaration | Value |
|---|---|
| `id` | `ReaderId::BINARY_TIER` |
| `registration` | `ReaderRegistration::no_walk` (the tier walks the tree itself, as today) |
| `reads_claims` | `true` |
| `inputs` | `pip::RECORD_OWNERS` from the pip cataloger; `installed_lib::RECORDS` from the installed-library cataloger |
| `claims` | `ClaimKind::None` |
| `covers` | the empty list. It is read when the tier is recorded in C255, which happens on every scan that loses a claiming reader. An empty list lowers no ecosystem on the tier's account; the ecosystems of the lost reader and of maven and go_binary are lowered already. Phase 1 confirms on one tree that the compositions are then unchanged |

`finalize`: steps 2 to 4 of R1, with `ctx.claims` (all), `ctx.os_claims` (new), the two inputs, `ctx.scan_mode`, `ctx.no_binary_scan`, `ctx.include_test_binaries` (new). An input that is `NotProduced` or `Unavailable` is the empty value, which is what today's call gets when the producer contributed nothing.

**Returns**: its entries, and internal facts (no serialised form): `binary::OWNED`, `binary::ARCHIVES`, `binary::EMBEDDED_FINDINGS`, `binary::TEST_INPUTS` (the skipped list and `installed_tree`, which `test_scope` needs later).

**Alternatives**: several catalogers; moving the joins (both rejected at clarify).

## R3. The interface change

`CatalogContext.claims` is the union of every claim made before the reader. The tier also needs the OS-only union, to compute the three values exactly as today. **Decision**: `CatalogContext.os_claims: &PathClaims`, filled for a cataloger that declares `reads_claims`, empty otherwise, from the `ClaimUnions.os` the dispatcher already keeps. The two existing claim readers ignore it.

A lost claiming cataloger is already recorded against every claims reader as `input-unavailable` (spec 1696); the tier gets that by declaring `reads_claims`, with no new code. Spec 1696 measured that this makes such a scan `unknown`; that is already true of every scan that loses an OS reader, because maven and go_binary read claims on every scan, so the tier adds an entry and changes no verdict. It also adds its name to the completeness reason, which lists the catalogers. This happens on every scan that loses a claiming reader, with or without a binary in the tree, so committed baselines of earlier specs change too; phase 1 finds and predicts each.

## R4. Which list holds it

`read_all(ctx)` runs `BUILTIN_CATALOGERS`. `repo report` calls it and does not run the binary tier today.

**Decision**: `BUILTIN_CATALOGERS` stays the 40 package readers. `builtin::SCAN_CATALOGERS` is that list with the binary tier appended, and `scan_path` calls `read_all_with(ctx, SCAN_CATALOGERS)`. `inputs::admit` and the claims-order rule apply to it as to any list (the tier is last, after every claimer and both its producers).

**Alternative**: a context flag that turns the cataloger off. Rejected: every caller would have to know to set it.

## R5. `read_all`'s result

`DbScanResult` gains `binary_entries`, `owned_binaries`, `archive_findings`, `embedded_findings`, `binary_test_inputs`. `read_all_with` takes the tier's entries by identifier before its passes over `entries`, and resolves the four facts. With the default list all five are empty. The `debug_assert` in `scan_path` about untaken facts stays true, because every fact is taken.

## R6. Losses

Read: `--no-binary-scan=all` returns nothing and is stated in the document already. Per-binary failures are skipped inside the tier. No whole-tier loss was found by reading. Phase 1 searches for one (an unreadable root, a walk that fails, a panic) and lists the per-binary paths for #1864.

## R7. Timing

`measurements/timing.sh`: release build of base and branch; alternate five runs each on (a) the largest cached corpus checkout that has binaries, chosen in phase 1 by counting, and (b) a synthetic tree of ELF files written by a script; report minimum, median, maximum. The criterion is the branch's median inside the base's minimum-to-maximum range.

## R8. Baselines

Trees, written by the test or copied from fixtures already in the repository (phase 1 searches `tests/fixtures` and existing tests for each kind before writing a new one): ELF binaries; the same with a dpkg database owning some; a Go binary; a Rust binary with an embedded dependency list; a Python wheel's native library listed in `RECORD`; an installed C library with a pkg-config record; a tar holding a binary; `--no-binary-scan=go` and `=all`; `--no-package-db`; a symbolic link to a binary; a test-input directory; a tree with no binary; and one tree with a lost claiming reader (the only one predicted to change).
