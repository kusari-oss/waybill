# Research: the last readers called directly

Read at `main` `18f4e022`. "Read" means read in the source; phase 1 runs what is marked "measure". Nothing here is a measurement yet.

## R1. Yocto image manifest

**Decision**: `YoctoManifestCataloger`, identifier `yocto_manifest`, covers `opkg`, no claims, registered with `ReaderRegistration::no_walk`. `finalize` calls `yocto::manifest::read(ctx.root)`.

**Rationale**: the reader looks at one fixed path (`build/tmp/deploy/images`) and returns entries. Listed after `OpkgCataloger` and before the walk's catalogers, where it ran; its entries are taken right after the five OS-package readers', as today.

## R2. pants

**Decision**: `PantsCataloger`, identifier `pants`, covers `pypi`, no claims. `finalize` calls `read_with_summary(ctx.root)` and returns the entries with the part, when there is one, as the existing fact `pants::RESOLVE_PART`. It is listed before `PantsJvmCataloger` and every other producer of that fact.

**Rationale**: `read_all` merges the parts with this reader's first and a comment that it leads because the reader is not a cataloger. Facts are taken in list order, so listing it first keeps the order without a special case, and `read_all`'s merge becomes one `take_fact`.

**Measure**: whether the order of parts changes the merged summary (FR-003); whether the reader walks the tree itself and what it reads; every path that drops its output.

**Alternative**: keep a hand-merged leading part. Rejected: it is the special case this slice removes.

## R3. Helm

**Decision**: `HelmCataloger`, identifier `helm`, no claims, `no_walk`. `covers` is the three PURL types its entries carry: `helm` (charts), `docker` (tagged images) and `oci` (digested images). A chart that cannot be read therefore withholds the completeness claim for all three. `finalize` calls the reader with `ctx.helm` and returns entries plus the internal fact `helm::EXTRACTION_MODE`; `read_all` copies the fact to `diagnostics.helm_extraction_mode`, which the scan command and the emitters read.

**Options**: `HelmOptions { render, timeout }` on the context, built once by `context::helm_options_from_env` from `WAYBILL_HELM_RENDER` and `WAYBILL_HELM_RENDER_TIMEOUT_SECS`, with the present parsing (`1` or `true`; seconds clamped to 1 to 3600, default 60, a bad value falls back to the default). `helm.rs` names neither variable.

**Errors** (clarify 1): the chart-reading errors become `CatalogError::recoverable(Reason::UnreadableInput, …)`, with the path the variant carries. Read: the variants are an unreadable `Chart.yaml`, an unparsable `Chart.yaml`, an unparsable `Chart.lock`, a subchart tarball that cannot be processed, and an invalid `--helm-chart` tarball. Phase 1 runs each and records which actually reach the caller (the lock variant is logged and skipped, by its comment). A failed render is untouched: warning, unrendered result, the fact says `unrendered`.

**Rationale for the existing reason**: "the input is there and could not be read" is what `unreadable-input` means since spec 1696.

## R4. Order and entry positions

| Reader | Finalize position in the list | Entries taken |
|---|---|---|
| yocto manifest | after `OpkgCataloger` | after the five OS-package readers' |
| pants | before `PantsJvmCataloger` | where `pants::read_with_summary` is called (after pip's) |
| helm | after `GoBinaryCataloger`, before `MavenCataloger` | where `helm::read` is called (after the rpm-file and ipk-file entries) |

None of the three claims files or reads claims, so the claims order rule (spec 1696) is unaffected. Helm sits between the two readers of claims in today's order; nothing in it depends on that.

## R5. The Berkeley DB stub and its flag (clarify 2)

**Decision**: delete `package_db/rpmdb_bdb.rs` and its call. Keep the global flag and `WAYBILL_INCLUDE_LEGACY_RPMDB`. Its help text says it currently has no effect and that a Berkeley DB rpm database is recorded in the document as a known gap. When set, the scan command logs one warning with the same statement. The value is not passed further: `CatalogContext.include_legacy_rpmdb` and the matching `scan_path` parameter are removed.

**Rationale**: a value threaded through four layers to a function that ignores it is how the flag came to look implemented. With the stub gone nothing reads it.

**Read**: the value passes through `main.rs`, `sbom_cmd.rs`, `scan_cmd.rs` (where it is already discarded once with `let _`), `scan_path`, the context, and `read_all`.

**Alternative**: keep the field for a future reader. Rejected: #1863 tracks that; a reader that is written will add what it needs.

## R6. What `read_all` still does (FR-005)

**Decision**: after phase 6, list every remaining step in `measurements/read-all-steps.md` with a class: reads `os-release`; runs the dispatcher; takes entries at pinned places; copies facts to diagnostics fields; merges or enriches across readers (cross-reader passes); builds the result. The list is written from the code as it stands, not from this plan.

**Rationale**: it is #1484's starting point and the spec asks for it committed.

## R7. Agent context

`update-agent-context.sh` is not run: on spec 1696 it deleted about 35 lines of `CLAUDE.md`'s Recent Changes. The `CLAUDE.md` line is written by hand at the end.
