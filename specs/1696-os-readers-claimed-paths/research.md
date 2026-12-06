# Research: the OS-package readers, maven and go_binary as catalogers

Read at `main` `d3793c98`. "Read" means read in the source; "measure" means phase 1 runs it. Nothing here is a measurement yet.

## R1. How claimed paths travel between catalogers

**Decision**: claims are declared on both sides, separately from spec 1693's fact inputs.

- A producer declares `claims() -> ClaimKind` (`None`, `Os`, `Other`) and returns claims with `with_os_claims` or `with_claims`.
- A reader declares `reads_claims() -> bool`. At `finalize` its context holds the union (OS and other) of the claims of every cataloger that finalized before it.
- `admit` rejects a claims reader listed before any cataloger that declares claims (spec 1693's rule: a producer is listed before its consumer).
- For each cataloger listed before the reader that declares claims and is lost or degraded, the dispatcher records `{cataloger: <reader>, input: <producer>, reason: input-unavailable}`.

**Rationale**: a spec 1693 input is one fact from one producer, and `admit` rejects a cataloger that names one fact twice (`inputs.rs`). Claims come from six producers today (dpkg, apk, pacman, opkg, rpm, and the `.ipk` archive reader). Per-producer declarations would make every new OS-package reader an edit in maven and go_binary, which is what #1483 removes. Declaring on the producer keeps the lost-producer record exact: only catalogers that could have claimed are named.

**Alternatives considered**:
- *One input per producer, extending inputs to allow a repeated fact.* Works, but the consumer lists producers by name.
- *An aggregating cataloger that reads every producer and emits one union fact.* Not a reader: no walk, no ecosystem, and every loss would be reported one step removed.
- *Hand every cataloger every earlier claim.* Breaks spec 1693 FR-007 (a cataloger sees only what it declared) and hides who depends on claims.

## R2. Where the two claim sets are built

**Decision**: the dispatcher keeps two running unions, `os` and `all`. An accepted output's claims are moved into them (OS claims into both). A failed cataloger contributes nothing. `take_claims` returns both; `read_all` assigns them to the result's four fields.

**Rationale**: both sets leave `read_all` and are read by the binary tier, the test-scope pass and the archive merge (read: `scan_fs/mod.rs`, `test_scope.rs`, `archive/merge.rs`). Per-cataloger storage would need a copy per reader of claims.

**Open, measured in phase 1**: whether anything needs claims by cataloger after dispatch (read: nothing does).

## R3. A cataloger that does not walk

**Decision**: the OS readers register with an empty pattern set, no callbacks and no state, and do all their work in `finalize` from fixed paths under the root.

**Rationale**: `ReaderRegistration` allows it (`patterns` is a `GlobSet`, callbacks are optional). They need six new `ReaderId` constants, added to the identifier list.

**Measure**: that an empty-pattern registration costs nothing in the walk (timing).

## R4. `os-release` values

**Decision**: `CatalogContext` gains `os_id: Option<&str>` (the lowercased `ID`, `None` when missing or empty) beside the existing `distro_version`. Each reader applies its own default (`debian`, `alpine`, `arch`). `read_all` goes on reading `os-release` once and recording the missing-field diagnostics.

**Rationale**: the three namespaces are one value with three defaults (read: `read_all`). Recording the diagnostics is not a reader's job.

## R5. What else the moved readers take and return

| Reader | Takes besides the context | Returns besides entries and claims | Carried as |
|---|---|---|---|
| opkg | nothing | the sysroot-or-rootfs ambiguity | internal fact `opkg::SCAN_AMBIGUITY`; `read_all` records it |
| maven | claims | the scan-target coordinate | internal fact `maven::SCAN_TARGET_COORD` |
| go_binary | claims; pip's record owners | the set of main modules | internal fact `go_binary::MAIN_MODULES`; input `pip::RECORD_OWNERS` |
| pip (already a cataloger) | | record owners, today computed by a direct call | internal fact `pip::RECORD_OWNERS`; `read_all` takes it for the result field |

All four are internal facts (`to_json: None`, spec 1693): each feeds a named field that exists today.

**Consequence**: go_binary declares one spec 1693 input (pip). If the pip cataloger is lost, go_binary runs with no record owners and is recorded `input-unavailable: pip`. pip returns no error today, so no document changes.

## R6. Order

**Decision**: `BUILTIN_CATALOGERS` gains dpkg, apk, alpm, brew, opkg at the front and rpm, go_binary, maven at the end, which is the order they run in today relative to each other and to the existing catalogers. Their entries are taken in `read_all` at the lines where the direct calls are, so entry order is unchanged.

**Known difference**: the first five ran before the tree walk and will finalize after it. FR-004 measures whether any output depends on that.

## R7. The legacy rpm database reader

**Finding**: `rpmdb_bdb::read` is a stub that returns an empty list whatever its arguments. There is nothing to move.

**Decision**: left where it is, listed in `measurements/hand-called.md`. The spec's acceptance scenario for it is dropped.

## R8. Read errors (FR-017, FR-018)

**Decision**: a new reason `Reason::UnreadableInput`, wire `unreadable-input`, a failure (not a known gap), with the database path as the record's file. Completeness uses the existing `CatalogerFailed` reason code.

**Read so far** (phase 1 runs each):

| Reader | Absent database | Error path |
|---|---|---|
| dpkg | empty, no error | the status file exists and cannot be read as UTF-8 text |
| apk | empty, no error | the installed file exists and cannot be read as UTF-8 text |
| pacman | empty, no error | to be measured |
| Homebrew | to be measured | `read` returns `Result`; whether any path returns an error is measured |
| opkg | returns no `Result` | none visible to the caller; inner skips measured |
| rpm (sqlite) | returns no `Result` | inner warnings; measured |

**Measured (`measurements/os-readers.md`)**: six reachable whole-reader drops: dpkg, apk and opkg on a database file that is not text; pacman on a directory that cannot be listed; rpm on a file that is not a sqlite database; rpm on a Berkeley DB database. The last is unsupported input, a known gap, and gets a second new reason, `unsupported-database-format`. Homebrew has none. No reader returns an error for an absent database.

**Rationale for a new reason over reusing one**: none of the four existing reasons means "the input is there and could not be read", and a consumer of C255 needs to tell it from a registration fault.

## R9. An output that claims without declaring

**Decision**: discarded whole, with one WARN and a C255 record under the existing `undeclared-fact` reason, whose catalog description becomes "a fact or path claims the cataloger did not declare".

**Rationale**: R1's lost-producer record is complete only if every cataloger that claims declares it. No built-in can reach this; a test asserts it.

**Alternative**: a debug assertion only. Rejected: a release build would then accept the claims and under-report losses.
