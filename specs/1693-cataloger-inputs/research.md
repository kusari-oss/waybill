# Research: cataloger inputs

Read from `main` at `03af5fe5`. Measurements that need a run are phase 1 tasks and are marked so.

## R1. How an input is declared

**Decision**: `Cataloger::inputs() -> &'static [InputDecl]`, default empty. `InputDecl { producer: CatalogerId, fact: &'static str }`. The consumer names the producer.

**Rationale**: the document must name the producer anyway (clarification 3), so the consumer has to know it. Naming it in the declaration means the dispatcher needs no "who produces this" table and no second declaration on the producer's side.

**Consequence for the spec**: "two catalogers producing the same value" (FR-006, SC-005) cannot be expressed: a consumer asks one named producer. The clause is removed from the spec.

**Alternatives**: a `produces()` list on every cataloger with a uniqueness check. More declarations, one more failure mode, no reader needs it.

## R2. How the value reaches the consumer

**Decision**: a field on `CatalogContext`, `inputs: &Inputs`. `finalize_all` copies the scan's context (`CatalogContext` is `Copy`) for each cataloger with that cataloger's `Inputs`. `ctx.inputs.get(&DECL)` returns `Input<'_, T>`: `Present(&T)`, `NotProduced` (the producer ran and returned no such fact), or `Unavailable`.

**Rationale**: `finalize`'s signature is unchanged, so the 20 migrated catalogers are not edited; only the 9 places that build a context gain one field. `Inputs` holds only what the cataloger declared, so FR-007 holds by construction: `get` of an undeclared fact is `NotProduced`. No assertion: the return value is the rule, and it is tested.

**Borrowing**: the values are borrowed from the outputs already collected (`Box<dyn Any + Send>`, read with `downcast_ref`). The consumer's own output is pushed after its `finalize` returns. One helper does the borrow, `CatalogOutputs::peek_fact(producer, &DECL) -> Option<&T>`; `Inputs` is built from it.

**Alternatives**: a third parameter to `finalize` (24 implementations edited); a shared mutable store (a cataloger could read anything).

## R3. Whether spec 1690's fact channel can carry these values

**Decision**: yes, with one change: `FactDecl::to_json` becomes `Option<fn(&T) -> Value>`. `None` declares an internal fact: it is never serialised, and if nobody takes it, it is dropped rather than listed in `DbScanResult.catalog_facts`.

**Why the change is needed**: `Fact::new` serialises eagerly, and an untaken fact is surfaced as JSON. `SubmoduleDirs` is a map of absolute canonical paths ("Not a wire field", `git_submodule/mod.rs:174`); `installed_lib::Phase1` and `cmake::FetchCoverage` are working state. Serialising them would cost time on every scan and put host paths one missed `take` away from a document (#1843 is that defect elsewhere).

| Fact | Declared in | Type | Kind | Taken by |
|---|---|---|---|---|
| `git-submodule-coverage` | `git_submodule` | `SubmoduleCoverage` | document (C222) | `read_all` → `diagnostics.git_submodule_coverage` |
| `git-submodule-dirs` | `git_submodule` | `SubmoduleDirs` | internal | cmake (input); `read_all` → `diagnostics.git_submodule_dirs` |
| `installed-lib-records` | `installed_lib` | `Phase1` | internal | `read_all` → `DbScanResult.installed_lib_records` |
| `cmake-declared-downloads` | `cmake_download` | `String` (the wire value) | document (C229) | `read_all` → `diagnostics.cmake_declared_downloads` |
| `cmake-fetch-coverage` | `cmake` | `FetchCoverage` | internal | `read_all`, which goes on editing it |

`git-submodule-coverage` and `cmake-declared-downloads` are returned only when today's value is `Some`, so an absent fact resolves to `None` as the field does now. `git-submodule-dirs` is always returned (empty with no `.gitmodules`), so cmake sees `Present` and empty, not `NotProduced`.

**Alternatives**: a second channel for internal values. Two channels with the same shape; rejected.

## R4. The pre-walk check

**Decision**: `inputs::admit(catalogers) -> (Vec<&dyn Cataloger>, Vec<CatalogFailure>)`, called at the top of `run_shared_walker_pilot`. For each cataloger in list order, each declared producer must be an earlier, admitted-or-not entry of the list. If one is missing, or at the same or a later position, the cataloger is rejected: one WARN, a `registration-failed` record, and it is absent from the list passed to `build_pilot_registry` and `finalize_all`.

A producer that is listed earlier but was itself rejected is not a reason to reject its consumer: the consumer runs and the input is `Unavailable` (clarifications 1 and 2). So for a mutual pair the first is rejected and the second runs without its input.

**The WARN**: a new log line, emitted only for a list that no built-in configuration produces. FR-014 (no existing line changes) holds.

## R5. A lost producer

**Decision**: `finalize_all` keeps `degraded: HashSet<CatalogerId>`: every cataloger that failed, was rejected, or ran with an `Unavailable` or degraded input. For each declared input of the cataloger about to run:

| Producer | State given | Record |
|---|---|---|
| ran, not degraded | `Present` or `NotProduced` | none |
| failed or rejected | `Unavailable` | `input-unavailable`, `input: <producer>` |
| ran, degraded | `Present` or `NotProduced` | `input-unavailable`, `input: <producer>` |

The record is added whether or not the consumer reads the input. If the consumer then returns an error, its own failure record is added as well.

**Completeness**: a new `ReasonCode::CatalogerInputUnavailable { catalogers, ecosystems }`, wire `cataloger-input-unavailable: <catalogers>`, graph completeness `unknown`. `compositions.rs` treats it as it treats `CatalogerFailed`: each covered ecosystem `unknown`, root lowered to `unknown`. `Reason::InputUnavailable.is_known_gap()` is `false`; `failures::catalogers_of`/`ecosystems_of` gain a third selector so `cataloger-failed` does not list a cataloger that ran.

**Why a separate code** (a spec edit, recorded in Clarifications): `cataloger-failed: cmake` would say cmake's results are not in the document. They are.

## R6. Finalize order and output order

Today `finalize_all` runs the 20 catalogers in list order, and then the pilot finalizes pip, git_submodule, installed_lib and cmake by hand, in that order (`package_db/mod.rs:3003`–`3071`). Appending the four to `BUILTIN_CATALOGERS` in that order keeps every `finalize` call in the position it has now, so warnings keep their order. git_submodule precedes cmake, which is the one edge.

Output order is separate: the four join `PINNED_CATALOGERS` and `read_all` takes their entries where it reads the fields today (pip at `:1952`, cmake at `:2281`, git_submodule at `:2288`). Their walker registrations stay at their current positions in `build_pilot_registry`.

## R7. What "no caller outside the interface" covers

Each reader's `registration`, `extract_*` and `finalize` become module-private, as in specs 1689–1692. Other functions of the same modules stay public where later passes use them: `pip::collect_record_owners`, `installed_lib::resolve::*`, `cmake::fetches::merge_into_existing`, `cmake::projects::mark_vendored`. They are passes over the scan's result, not the reader.

## R8. `covers()`

Each of the four declares the PURL types its entries carry. **Phase 1 task**: list the types from the baseline documents rather than from reading the code. installed_lib returns no entries; it declares the types its later resolution emits.

## R9. Archives, split, edit

A scan inside an archive is its own `scan_path` call with its own dispatcher (spec 1683), so inputs cannot cross. The archive merge already carries C255 records; the `input` field passes through unchanged (a cataloger id, not a path). `--split` and `sbom edit` keep document-scope rows (measured in spec 1692).

## R10. To measure in phase 1

- Why pip was not in spec 1689's list (expected: no reason; its finalize takes four scan-wide arguments and returns entries).
- What cmake emits when `git` is missing or fails: whether git_submodule reports through coverage counts only.
- The registry-build fallback: which of the four readers' values it drops today.
