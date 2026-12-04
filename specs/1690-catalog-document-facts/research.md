# Research: spec 1690 (document facts, slice 2a)

Read from the code at `main` `a096899f` on 2026-12-04. Items marked **to measure** are FR-001 to FR-003 tasks.

## R1. The slice is three readers; git_submodule waits

`git_submodule::finalize` returns `(entries, Option<SubmoduleCoverage>, SubmoduleDirs)`. `SubmoduleDirs` is read by `cmake::finalize` inside the same walker pass (`package_db/mod.rs`, the cmake block) and by `cmake_search_pair::pair`, `cmake::projects::mark_vendored` and `declared_attach::OwnerIndex::build` in `scan_path`.

**Decision:** git_submodule is out of this slice (spec A1, FR-012). Its directories are an input from one cataloger to another, which is slice 2c's "declared inputs", where cmake moves as well.

**Alternatives rejected:**
- *A module function that hands the directories out beside the trait.* It is the direct call the reachability test exists to forbid.
- *Carry the directories as a fact.* It would work mechanically, but it makes the fact channel a second, undeclared way to pass inputs between catalogers, ahead of the slice that designs that.

## R2. The three readers' side outputs

| Reader | `finalize` today | Side output | Where `read_all` puts it |
|---|---|---|---|
| haskell | `(rootfs, paths, _include_dev, exclude_set) -> (Vec<PackageDbEntry>, Option<HaskellParseSummary>)` | `HaskellParseSummary` (`Debug, Clone, PartialEq, Eq, Default`) | the pilot writes `diagnostics.haskell_parse_summary` |
| pants_jvm | `(marker, scan_root) -> (Vec<PackageDbEntry>, Option<ResolveSummaryPart>)` | `ResolveSummaryPart` (`Debug, Clone, PartialEq, Eq`) | `SharedPilotOutput.pants_jvm_resolve_part`; `read_all` merges it with the pants reader's part through `PantsResolveSummary::merge` into `diagnostics.pants_resolve_summary` |
| gradle | `(paths, rootfs, _exclude_set, &mut ScanDiagnostics) -> Vec<PackageDbEntry>` | `GradleScanSummary` (`Debug, Clone`), written to `diagnostics.gradle_scan_summary` at `gradle/mod.rs:360` | already in `diagnostics` |

Downstream of `read_all` all three are copied `ScanDiagnostics` → `ScanResult` → `ScanArtifacts` and read by the three emitters as typed values. That path is unchanged (spec FR-009). The archive merge treats all three as parent-only (`archive/merge.rs:255-257`).

**To measure (FR-001):** whether gradle writes `diagnostics.gradle_scan_summary` on every path or only some (so "no fact" equals "field left `None`"), and every other read of `diagnostics` inside `gradle::finalize`.

## R3. The fact channel

```rust
// scan_fs/catalog/facts.rs
pub(crate) struct FactDecl<T> {
    pub id: &'static str,
    pub rule: Rule<T>,
    pub to_json: fn(&T) -> serde_json::Value,
}
pub(crate) enum Rule<T> { KeepFirst, Combine(fn(T, T) -> T), KeepAll }
pub(crate) const DECLARED_FACTS: &[&str] = &[ /* every FactDecl::id */ ];
```

- **A cataloger returns a fact with** `CatalogOutput::with_fact(&DECL, value)`. The value is held as `Box<dyn Any + Send>` beside its identifier and its `to_json` function pointer.
- **A consumer reads it with** `CatalogOutputs::take_fact(&DECL) -> Vec<(CatalogerId, T)>` (one per producing cataloger, in dispatch order) or `resolve(&DECL) -> Option<T>`, which applies the rule: `KeepFirst` returns the first, `Combine` folds, `KeepAll` is read with `take_fact`.
- **Typed, with no central enum.** The declaration's type parameter ties the identifier to the value type at compile time; a consumer cannot read a fact as the wrong type. A `CatalogOutput` field that names reader types would break spec 1689's FR-008 and need an edit per fact.
- **Undeclared facts (FR-006).** The dispatcher checks every fact identifier in an output against `DECLARED_FACTS`. An output holding an undeclared one is treated as a failed cataloger (one WARN, nothing kept). A test asserts that `DECLARED_FACTS` has no duplicates and holds every built-in declaration's identifier.
- **Stamping (FR-007).** Facts live inside the stamped output, so `take_fact` returns the producing cataloger with each value.
- **Serialisable (FR-008) without a serde cascade.** None of the three types derives `Serialize`, and `GradleScanSummary` nests several types. The declaration carries `to_json` instead. Nothing calls it in production yet (#1485 will); tests call it for every declaration.
- **FR-004 holds by construction.** `with_fact` is one more builder method on a type whose fields are private; no existing cataloger is edited.

- **`resolve` on a `KeepAll` fact** is a programming error, guarded by a debug assertion (it returns the first value). Accepted for now: one fact uses `KeepAll`, and its one consumer is ten lines from its declaration. A separate declaration type without `resolve` is the fix if a second such fact appears.

**Alternatives rejected:**
- *`serde_json::Value` as the value.* `read_all` would have to deserialise back into the typed structures the emitters read, and a lossy round trip would break byte identity silently.
- *An enum of fact types.* Central, reader-specific, and edited per fact.

## R4. The three declarations

| Declaration | `T` | Rule | Named by the archive merge today |
|---|---|---|---|
| `haskell::PARSE_SUMMARY` | `HaskellParseSummary` | `KeepFirst` | parent only |
| `pants::RESOLVE_PART` | `ResolveSummaryPart` | `KeepAll` | (the merged summary is parent only) |
| `gradle::SCAN_SUMMARY` | `GradleScanSummary` | `KeepFirst` | parent only |

- **pants.** The fact is the *part*, not the merged summary: `read_all` takes every part from the channel, chains the pants reader's own part in front (it is not a cataloger), and calls `PantsResolveSummary::merge` as today. Order into `merge` does not matter (it sorts and dedups; counts add), **to confirm** in FR-001.
- **The add-counts rule** has no user among the three. `Rule::Combine` is exercised by the synthetic cataloger (spec US2 scenario 2).

## R5. gradle's options (FR-014, FR-015)

Today `gradle::finalize` builds `GradleLadderConfig` from five `WAYBILL_GRADLE_*` variables and `WAYBILL_OFFLINE` (`gradle/mod.rs:208-223`). `cli/scan_cmd.rs` sets them from flags (`set_var`, around line 363).

**Decision:** `CatalogContext` gains `gradle: GradleOptions` (resolve, resolve_buildscript, daemon, timeout_secs, extra_configurations) and `offline: bool`. They are filled once, where the context is built (`scan_path` and `report/mod.rs`), by the same parsing the reader uses today, moved without rewriting into the catalog module (`catalog::context::gradle_options_from_env()` and `offline_from_env()`). The `GradleOptions` type stays in the gradle module; the reader's files name none of the variables, which makes SC-007 a plain search.

- **A hand-set `WAYBILL_GRADLE_*` variable has no effect, before and after** (measured, `measurements/gradle-options.md`): `GradleCliFlags::export_env` writes all five on every scan, from the flags or their defaults. The values the constructor reads are therefore always the scan command's.
- **The scan command's `set_var` calls stay.** Passing the flags to `scan_path` as arguments means changing its signature and its call chain, which is the rest of #1833; recorded as a follow-up. What this feature removes is a *cataloger* reading the environment.
- **`report/mod.rs`** sets `WAYBILL_OFFLINE` itself before calling `read_all`; it builds its context after that, so `offline` is true there as today.
- gradle's test-only cache variable and `GRADLE_USER_HOME`/`HOME`/`PATH` are not flag-set and stay (spec A4).

## R6. Order and positions

- **Registration positions** (of 31): haskell 1, gradle 9, pants_jvm 14. Kept through `pinned(..)`, as in spec 1689.
- **Splice positions:** haskell last among the pinned splices; gradle and pants_jvm at their current lines. Kept through `take_entries(id)`.
- **`BUILTIN_CATALOGERS`** is in the old finalize order, so haskell goes first, gradle between kotlin_dsl and gem, pants_jvm between nuget and pants_shell.
- **`PINNED_CATALOGERS`** gains the three; the "unpinned land after haskell" place is unchanged (haskell's splice is still the last pinned one).

## R7. What `read_all` does with the facts

After the dispatcher has run, at the places the values are set today:
- `diagnostics.haskell_parse_summary = catalog.resolve(&haskell::PARSE_SUMMARY)`;
- `diagnostics.pants_resolve_summary = PantsResolveSummary::merge(python_part.into_iter().chain(catalog.take_fact(&pants::RESOLVE_PART).into_iter().map(|(_, p)| p)))`;
- `diagnostics.gradle_scan_summary = catalog.resolve(&gradle::SCAN_SUMMARY)`.

Facts nobody takes (a synthetic cataloger's) are returned on a new `DbScanResult.catalog_facts` so a test can read them (US2), as components are since spec 1689. `scan_path` does not consume them.

## R8. Baselines (FR-003, to measure)

- Format and corpus goldens as in spec 1689.
- **Per reader, a document carrying its row.** To find: which committed goldens carry the haskell parse-summary row, the Pants resolve-ownership row and the gradle resolution rows (the corpus has Haskell and Pants targets; gradle's summary may appear only with `--gradle-resolve`). Where no golden carries one, a synthetic `waybill-fixture-*` tree is scanned at the base commit and its three documents saved, as spec 1689 did for malformed manifests.
- **Merged archive:** a tree holding a tar whose contents exercise each reader, scanned at the base commit.
- **gradle options:** each flag and each hand-set variable, with the resulting document and the reader's logged configuration, at the base commit.
- **Flags per fixture.** If a reader's row appears only with a flag (gradle's may need `--gradle-resolve`), the fixture is scanned with that flag and the flags are saved beside the documents.

## R9. Unchanged

No new dependency. No emitted row. The emitters, `ScanResult`, `ScanArtifacts`, `archive/merge.rs` and `scan_cmd`'s later steps are not edited. `SharedPilotOutput` loses haskell's and pants_jvm's fields (3: `haskell`, `pants_jvm`, `pants_jvm_resolve_part`) and gradle's (1).
