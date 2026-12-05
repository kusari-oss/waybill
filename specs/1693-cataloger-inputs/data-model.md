# Data model

## InputDecl (`catalog/inputs.rs`)

| Field | Type | |
|---|---|---|
| `producer` | `CatalogerId` | the cataloger asked |
| `fact` | `&'static str` | a fact identifier in `DECLARED_FACTS` |

`Cataloger::inputs() -> &'static [InputDecl]`, default `&[]`.

## Input<'a, T>

| Variant | Meaning |
|---|---|
| `Present(&'a T)` | the producer returned the fact |
| `NotProduced` | the producer ran and returned no such fact |
| `Unavailable` | the producer failed or was rejected |

`Inputs::get<T>(&self, decl: &FactDecl<T>) -> Input<'_, T>`. An undeclared fact is `NotProduced`.

## CatalogContext

`+ inputs: &'a Inputs<'a>`. `Inputs::NONE` for a context built outside the dispatcher.

## FactDecl<T> (`catalog/facts.rs`)

`to_json: Option<fn(&T) -> Value>`. `None` = internal: no JSON is built; an untaken one is dropped by `CatalogOutputs::finish`.

`DECLARED_FACTS` 4 → 9 (research R3).

## Reason

`+ InputUnavailable`, wire `input-unavailable`, `is_known_gap() == false`.

## CatalogFailure (`catalog/failures.rs`)

`+ input: Option<&'static str>`: the producer's id; `Some` only with `Reason::InputUnavailable`.

Wire: `{"cataloger", "reason", "file"?, "input"?}`. Sort: cataloger, reason, file, input.

Selectors: known gap; failure (not known gap, not `InputUnavailable`); input unavailable.

## ReasonCode::CatalogerInputUnavailable (`graph_completeness/reason_codes.rs`)

`{ catalogers, ecosystems }`; wire `cataloger-input-unavailable: <sorted, comma-separated>`; completeness `unknown`. C105: 16 → 17 codes.

## Dispatcher state (`finalize_all`)

`degraded: HashSet<CatalogerId>`: failed, rejected, or ran with an unavailable or degraded input.

## Flow

```text
admit(list) ──rejected──► registration-failed records
   │ admitted
build_pilot_registry ─► walk ─► finalize_all:
   for each cataloger, in list order:
     inputs  = declared facts, borrowed from earlier outputs
     records = one input-unavailable per unavailable or degraded producer
     finalize(ctx with inputs)
read_all: take entries at the pinned places; take facts into the fields they had
```

## SharedPilotOutput

Removed: `pip`, `git_submodule`, `git_submodule_coverage`, `git_submodule_dirs`, `installed_lib`, `cmake`, `cmake_declared_downloads`, `cmake_fetches`. 18 → 10 fields.
