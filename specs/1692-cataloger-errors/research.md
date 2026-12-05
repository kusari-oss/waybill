# Research: cataloger errors

Read from the code at `67ecc702` unless marked *to measure*. Items marked so are Phase A tasks, not assumptions the design rests on.

## R1. The error type

**Decision**: `CatalogError { kind: ErrorKind, reason: Reason, file: Option<PathBuf>, message: String }`, built only through `CatalogError::recoverable(reason, message)` and `CatalogError::fatal(reason, &source_error)`, with `.at(path)`. `CatalogError::new` is removed.
**Rationale**: FR-011 wants a check that no reader builds an error without a kind and a reason. Making that unrepresentable is stronger than a source scan (Principle IV). The reachability test keeps a control that the string `CatalogError::new(` occurs nowhere.
**Alternatives**: a source scan for constructor calls (the FR-010c approach): weaker, and it has to parse call sites.

## R2. The fatal path

Today: `cargo::finalize` → `Err(CargoError)` → `?` in `read_all` → `PackageDbError::Cargo` (`#[error(transparent)]`) → `ScanError` → anyhow, rendered once (#748, test at `scan_fs/mod.rs:3206`).
**Decision**: `finalize_all` returns `Result<CatalogOutputs, CatalogError>` and stops at the first fatal error in list order. `PackageDbError` gains `Catalog(CatalogError)`, transparent. A fatal `CatalogError` displays exactly its source's text and returns no `source()`, so the chain has the same two links as today.
**Alternatives**: keep `PackageDbError::Cargo` and downcast inside the dispatcher: leaks a reader's type into the interface.
*To measure*: stderr and exit status at the base commit; what a fatal error inside an opened archive's sub-scan does today.

## R3. How the records reach the emitters

**Decision**: a named field, as spec 1683's C252 `archives_not_opened`: `CatalogOutputs.failures` → `DbScanResult.cataloger_failures` → `ScanResult` → `scan_cmd` renders one JSON string → `ScanArtifacts.cataloger_failures: Option<&str>` → the three emitters and the parity extractor.
**Rationale**: the records are produced by the dispatcher, not by a cataloger, and emitters do not read the fact channel yet (#1834). C252 is the same shape (a document-scope JSON array that also caps completeness) and names every call site.
**Row**: C255 `waybill:cataloger-failures` (C254 is the last row today). Value: a JSON array of `{"cataloger","reason","file"?}`, sorted by cataloger, then reason, then file. Absent when empty.

## R4. Completeness

`coverage()` (`compositions.rs:205`) derives per-ecosystem degradation from graph-completeness reason codes (`inventory_signal`, `degraded_ecosystems`), so the two cannot disagree. The root claim is `root_claim_complete(integrity, components, closure_read_partial)`.
**Decision**:
- New `ReasonCode::CatalogerFailed { catalogers, ecosystems }`, built from the failure records and passed to `compute_graph_completeness` beside `unread_manifests`. Explicit arms in `inventory_signal` (names the ecosystems) and `degraded_ecosystems`.
- `coverage()` gains `cataloger_failed: bool`; when set, `root_complete` is false. This is the document-level claim of the clarification: the root's own `dependencies: complete` record in CycloneDX, the root's `complete` in SPDX 3, and one input of row E1.
- The root's `assemblies` aggregate (`incomplete_first_party_only`, derived from trace integrity) is not changed.
**Consequence for FR-008**: under spec 1677's existing ladder a degraded ecosystem is `incomplete` when it has a resolved component and `unknown` when it has only declarations. A failure therefore never leaves `complete`, and never raises `unknown` to `incomplete`. The spec's FR-008 is worded to match.
**Alternatives**: a second boolean into `coverage()` per ecosystem, bypassing reason codes: reintroduces the two-sources disagreement spec 1677 removed.

## R5. What a cataloger covers

**Decision**: `Cataloger::covers(&self) -> &'static [&'static str]`, PURL types, default empty. All 20 built-ins implement it; a test fails for a built-in that returns none or names an unknown type. A failure whose cataloger covers nothing (a test cataloger) withholds the root claim only. A reader not yet on the trait whose registration failed gets its ecosystems from a table in the registry if Phase A finds such a failure can happen; otherwise it too withholds the root claim only (spec FR-010).
**Rationale**: a failed cataloger returned no entries to infer from (assumption A3).

## R6. Registration failures

`build_pilot_registry`'s `register` closure logs "reader registration failed; falling back to empty" and returns `None`, for trait catalogers and plain readers alike. `finalize_all` then skips an identifier with no registration.
**Decision**: the closure records a failure (`registration-failed`) for any reader, by its `ReaderId`. The warning is unchanged.
*To measure*: whether any built-in registration can return `Err`.

## R7. npm

Today (`package_db/mod.rs:2021`): on `LockfileV1Unsupported` one warning with its own text, no npm entries.
**Decision**: npm's `finalize` logs that warning itself, unchanged, and returns `recoverable(UnsupportedLockfileVersion, …).at(path)`. The dispatcher's generic warning ("cataloger failed; its results are not in the document") is then also logged: one new line on this tree. Pinned position.

## R8. cargo's divergences

**Decision**: `cargo::DIVERGENCES: FactDecl<Vec<DivergenceRecord>>`, `Rule::KeepFirst`, listed in `DECLARED_FACTS`; `read_all` extends `diagnostics.divergence_records` from it at the place it does today. Pinned position.
*To measure*: that `DivergenceRecord` has or can derive the serialised form a declaration needs.

## R9. Archives, split, edit

- `archive/merge.rs` destructures the scan result exhaustively, so the new field forces a rule: the child's records are appended, each file rewritten to `<archive>!/<member>` by the mount.
- *To measure*: that `--split` documents and `sbom edit` output keep a document-scope row of this kind (C252 is the comparison).

## R10. The file path

One function: strip the scan root (as given, then canonicalised) from the error's path and join with `/`. A path not under the root yields no `file`. The dispatcher applies it, so a reader passes the path it has.
