# Data model: spec 1690

All in `waybill-cli/src/scan_fs/catalog/`, `pub(crate)`, not serialised by this feature.

## `FactDecl<T>` (new, `facts.rs`)
| Member | Meaning |
|---|---|
| `id: &'static str` | The fact's identifier. Unique; listed in `DECLARED_FACTS`. |
| `rule: Rule<T>` | How several values become one. |
| `to_json: fn(&T) -> serde_json::Value` | The value's serialised form, for #1485. |

A declaration is a `static` in the module that owns the fact's type. It is the one place a fact is registered, with one line in `DECLARED_FACTS`.

## `Rule<T>` (new)
- `KeepFirst`: the first value in dispatch order (what the archive merge calls parent only).
- `Combine(fn(T, T) -> T)`: fold, in dispatch order (add counts).
- `KeepAll`: no single value; the consumer takes every one.

## `DECLARED_FACTS: &[&str]` (new)
Every declared identifier. The dispatcher rejects an output holding any other.

## `CatalogOutput` (changed)
New private kind: facts, a list of `(id, Box<dyn Any + Send>, to_json)`. New builder `with_fact(&'static FactDecl<T>, T)` where `T: Send + 'static`. Nothing else changes; every cataloger from spec 1689 compiles untouched.

## `CatalogOutputs` (changed)
- `take_fact(&FactDecl<T>) -> Vec<(CatalogerId, T)>`: every value of that fact, with its producer, in dispatch order; removes them.
- `resolve(&FactDecl<T>) -> Option<T>`: `take_fact` then the rule. With `KeepAll` it is a programming error and returns the first (debug assertion).
- `finish()`'s `Remainder` gains `facts`: what nobody took, as `(CatalogerId, id, serde_json::Value)`.

## `CatalogContext` (changed)
New fields `gradle: GradleOptions` and `offline: bool`.

## `GradleOptions` (new, in `package_db/gradle`)
`resolve`, `resolve_buildscript`, `daemon: bool`; `timeout_secs: u64` (default 300); `extra_configurations: Vec<String>`. `Default` is everything off, timeout 300. The parsing the reader has today moves to `catalog/context.rs` (`gradle_options_from_env`, `offline_from_env`), so no file of the gradle reader names a flag-set variable.

`CatalogContext` stops being `Copy` if `GradleOptions` owns a `Vec`; it holds `&'a GradleOptions` instead, so it stays `Copy`.

## Declarations added
`haskell::PARSE_SUMMARY: FactDecl<HaskellParseSummary>` (`KeepFirst`), `pants::RESOLVE_PART: FactDecl<ResolveSummaryPart>` (`KeepAll`), `gradle::SCAN_SUMMARY: FactDecl<GradleScanSummary>` (`KeepFirst`).

## Changed existing types
- `SharedPilotOutput`: loses `haskell`, `pants_jvm`, `pants_jvm_resolve_part`, `gradle` (24 → 20).
- `DbScanResult`: gains `catalog_facts`.
- `gradle::finalize` no longer takes `&mut ScanDiagnostics`.
- `BUILTIN_CATALOGERS` and `PINNED_CATALOGERS`: 15 → 18.
- Unchanged: `ScanDiagnostics`' three fields, `ScanResult`, `ScanArtifacts`, the emitters, `archive/merge.rs`.
