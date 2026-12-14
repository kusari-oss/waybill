# Research: a serialised document per cataloger

Read at `e404c44f` (main at `8ff5c2a6` plus this spec).

## R1. Where a cataloger's output is captured

**Measured:** every cataloger's output passes through `dispatch::finalize_all` (the tree phase, including the binary tier, `SCAN_CATALOGERS`) or `finalize_unwalked` (the scan-wide Nix closure read and the resolved-phase file tier). For one cataloger, `finalize_all`:
1. validates the output: an undeclared fact or claim kind discards it;
2. **moves** its path claims into the scan-wide unions and its known gaps into C255;
3. prepends the entries it pushed during the walk (`rpm_file`, `ipk_file`);
4. stores it.

Its status (`CatalogerStatus`) and its C255 records are final when its iteration ends. Each failure names its own cataloger, and passes record under `pass:` names, which are not catalogers.

**Decision:**
- After step 1, merge the walk-pushed entries first (moving step 3 earlier changes nothing, because claims and gaps do not depend on it), then capture the output before step 2 takes its claims and gaps.
- At the end of the cataloger's iteration, assemble its document from that capture, its final status and its C255 records.
- A cataloger that was not registered (deselected, kept out, lost) or that failed gets a document with its status and records and no content.
- `finalize_unwalked` does the same.

This is "as the cataloger returned it, before any cross-reader pass" (clarification 3): the passes run after `finalize_all` returns.

**A cataloger no dispatcher sees** (amended at analyze, U1). Under `--no-package-db` the tree-phase dispatch never runs (`scan_fs/mod.rs`, `if read_package_db`), so the 41 tree-phase catalogers, the binary tier included, reach no capture point. After the scan, `scan_cmd` adds a `kept-out` document for each cataloger in the four lists that has none and that `FlagState::kept_out_by` keeps out. A cataloger with no document and no such flag is a defect: a test fails on it.

**Rationale:** one capture point per phase, inside the code that already knows each cataloger's status, claims and gaps.

## R2. How capture is requested

**Decision:** `CatalogContext` gains `dump: Option<&DumpSink>`, where `DumpSink` collects `CatalogDocument`s behind a mutex. `None` everywhere a scan is not asked to dump:
- the 16 places that construct a context literally get `dump: None`;
- `ScanRequest::for_member` sets `None`, so archive members are not dumped (decided).

`scan_cmd` creates the sink when the option is given and passes it to the scan and to its resolved-phase run.

**Alternative:** always capture, and return the documents on `DbScanResult`/`ScanResult`. Rejected, because every scan would clone every entry for nothing.

## R3. The wire type

**Decision:** a new module `scan_fs/catalog/document.rs` defines `CatalogDocument` and its parts, with serde derives, converted from a captured output. The internal structs (`CatalogOutput`, `PackageDbEntry`) gain no derives, so they stay free to change (decided).

**How the single-ecosystem fields are carried** (left to plan by the design chat). An entry has:
- **common fields:**
  - identity, version, `arch`;
  - source paths;
  - the declared dependency names, with `depends_ecosystem`;
  - `maintainer`, scope, requirement ranges, `source_type`, licences, hashes;
  - tier, evidence kind, confidence, `raw_version`, `parent_purl`, `binary_role`, `build_inclusion`;
- a `binary` object for the binary-only fields (`binary_class`, `binary_stripped`, `linkage_kind`, `binary_packed`, `buildinfo_status`, `detected_go`), present only when one is set;
- an `ecosystem` object for the fields one ecosystem uses (`npm_role` (npm), `co_owned_by` and `shade_relocation` (Maven)), present only when one is set;
- `annotations` (catalogued keys and keys outside `waybill:`) and `process_state` (spec 1955's internal keys; clarification 1).

**Measured:** `npm_role`, `co_owned_by`, `shade_relocation` and `binary_stripped` are each written in one file. `detected_go` is written in 3, `depends_ecosystem` in 4. `depends_ecosystem` names the ecosystem a dependency name resolves in, a general concept, so it stays common.

**Components and relationships** use their existing serde form (`ResolvedComponent` and `Relationship` already derive it: they are the plugin boundary of specs 1954–1955). Internal keys move to `process_state` there too. No built-in cataloger produces components today, so this part is exercised only by unit tests.

## R4. Paths

**Measured:**
- Readers record absolute host paths, and main modules as `path+file://<absolute dir>`.
- The SBOMs' rule (`sbom_path::normalize_sbom_path_relative`) strips the scan-root prefix and any leading `/`. A path outside the root therefore keeps its host structure: spec 1697 found a Helm subchart's random temporary directory leaking that way.
- `emitted_source_files` rewrites `path+file://` markers against both spellings of the root (canonical, and as given).

**Decision:** one function, `document::relative`, for every path in a document:
- under the scan root (either spelling) → relative, with `/` separators; the root itself is `.`;
- a `path+file://` marker → `path+file://<relative>`;
- anything else absolute → `outside-scan-root:<file name>`. That is deterministic and carries no host structure. The tests count how often it occurs.

Path claims go through the same function, and their inode numbers are dropped.

## R5. Status and records

**Decision:** `status` is `CatalogerStatus` in kebab-case: `ran`, `degraded`, `input-deselected` (for `DeselectedDegraded`, after its C255 reason), `lost`, `deselected`, `kept-out`. `records` holds the cataloger's C255 entries (`reason`, and `file` and `input` where present), so known gaps are there with their files. Spec FR-001's "known gaps" are records whose reason is a known gap.

## R6. Determinism

**Decision:**
- entries sorted by (PURL, source path, name, version);
- each entry's dependency names sorted and de-duplicated (their order carries no meaning: resolution looks names up);
- claims sorted;
- facts sorted by id;
- records in dispatcher order (fixed);
- components sorted by PURL;
- maps already ordered.

No timestamps. The waybill version comes from `version::stated()`, the placeholder in tests (spec 1691).

**Check:** the tests scan one tree twice and compare the dumps byte for byte.

## R7. The option

**Decision:** `sbom scan --dump-catalogers <DIR>`. Its help says `[unstable]` and that the format may change until #453.
- **Before the scan:** a path that exists and is not a directory is refused (exit 1); a missing directory is created.
- **After the scan, before the SBOMs are written:** each document is written to `<DIR>/<cataloger-id>.json` (identifiers are safe file names) as a temporary file renamed into place. A failure ends the scan with a message naming the file, before any SBOM is written (fail closed).

## R8. The schema

**Decision:**
- `docs/reference/cataloger-document.schema.json` (JSON Schema 2020-12), hand-written.
- Closed values (status, and spec 1954's vocabularies) are enumerated in it, and a unit test holds those enumerations equal to `CatalogerStatus` and the `vocab` texts.
- The integration test validates every dumped document with the existing dev-dependency `jsonschema`.

## R9. Reader goldens

**Decision:** a new suite `tests/cataloger_documents.rs`, using one synthetic tree:

| Cataloger | Source | Kind |
|---|---|---|
| cargo | `Cargo.toml` + `Cargo.lock` | lockfile |
| pip | `requirements.txt` | manifest |
| dpkg | `var/lib/dpkg/status` + `os-release` | installed database |
| binary tier | an ELF shared library | binary |

Their four documents are goldens (`WAYBILL_UPDATE_CATALOGER_DOCUMENTS`). The same scan checks:
- all documents validate against the schema;
- none holds an absolute path, an inode, a timestamp, or an internal key in `annotations`;
- determinism;
- documents for a deselected and a kept-out cataloger;
- the SBOMs are identical with and without the option.

## R10. Iteration

The practice since 2026-12-14:
- a build-time-selected subset per step: `--lib --bins --test cataloger_documents` plus the format regressions;
- the gate as the only full suite;
- push, corpus dispatch and PR together;
- mutations of new logic only.
