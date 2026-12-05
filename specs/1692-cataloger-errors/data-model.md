# Data model

## CatalogError (`catalog/mod.rs`)

| Field | Type | Notes |
|---|---|---|
| kind | `ErrorKind { Recoverable, Fatal }` | chosen by the cataloger |
| reason | `Reason` | closed enum |
| file | `Option<PathBuf>` | the file the error is about, as the reader knows it |
| message | `String` | log and terminal only; never emitted |

Constructors: `recoverable(reason, message)`, `fatal(reason, &source)`, `.at(path)`. A fatal error displays its source's text and has no `source()`.

## Reason

| Variant | Wire | Produced by |
|---|---|---|
| `UnsupportedLockfileVersion` | `unsupported-lockfile-version` | cargo (fatal), npm (recoverable) |
| `UndeclaredFact` | `undeclared-fact` | dispatcher |
| `RegistrationFailed` | `registration-failed` | registry construction |

A new variant is a reviewed addition, listed in the catalog document's C255 row.

## CatalogFailure (`catalog/failures.rs`)

| Field | Type | Notes |
|---|---|---|
| cataloger | `CatalogerId` | |
| reason | `Reason` | |
| file | `Option<String>` | scan-root-relative, `/`-separated; `<archive>!/<member>` after an archive merge |
| ecosystems | `Vec<&'static str>` | from `covers()`; not emitted in the row |

Order: cataloger, reason, file. Identical records collapse to one.

Only recoverable losses become a `CatalogFailure`; a fatal error never reaches a document.

## Flow

```text
finalize / registration ──► CatalogOutputs.failures ──► DbScanResult.cataloger_failures
   ──► ScanResult (archive merge appends the child's) ──► scan_cmd
        ├─► wire string ──► ScanArtifacts.cataloger_failures ──► C255 in three formats
        ├─► ReasonCode::CatalogerFailed ──► graph completeness ──► coverage (per ecosystem)
        └─► cataloger_failed: bool ──► coverage.root_complete
```

## ReasonCode::CatalogerFailed (`graph_completeness/reason_codes.rs`)

`{ catalogers: Vec<String>, ecosystems: Vec<String> }`, both sorted and deduplicated. Names the ecosystems in `inventory_signal` and `degraded_ecosystems`.

## Cataloger

`fn covers(&self) -> &'static [&'static str]`, default `&[]`.

## cargo::DIVERGENCES

`FactDecl<Vec<DivergenceRecord>>`, `Rule::KeepFirst`.
