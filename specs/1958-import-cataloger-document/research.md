# Research: import a cataloger document from a file

Read at `ecd6e5d5` (main at `4a43ff42` plus this spec).

## R1. Where an import joins the scan

**Measured:**
- A scan runs `package_db::read_all_for_scan`, which calls `read_all_with(ctx, &SCAN_CATALOGERS, DECLARED_FACTS)`.
- `read_all_with` already takes any `&[&dyn Cataloger]`; tests pass a list with a synthetic cataloger added.
- `SCAN_CATALOGERS` is the 40 built-in readers, then `licence_files`, then the binary tier.
- The dispatcher (`finalize_all`) captures each cataloger's output, records its status, and the cross-reader passes run after it returns.

**Decision:** each imported document becomes an `ImportedCataloger` implementing `Cataloger`, appended after `SCAN_CATALOGERS`, so its output reaches `finalize_all` like a built-in reader's (FR-011). It:
- registers with `ReaderRegistration::no_walk`;
- claims nothing and reads no claims, so `inputs::admit` accepts it anywhere in the list;
- has no inputs;
- returns its entries from `finalize`.

Built-in findings come first in the entry order, so a plugin does not get the last word on ties.

**The id.** `CatalogerId` is `ReaderId(&'static str)`. An imported id is known only at runtime, so it is leaked once (`Box::leak`), one string per imported document per process. Changing `ReaderId` to own its string would touch every reader's constant and every `as_str` caller. Rejected, because a scan runs once per process.

**Not changed:**
- `read_all` (`repo report`) runs the built-in readers only, as before.
- Archive members' scans get no imports (`ScanRequest::for_member` sets none; FR-013).

## R2. `--no-package-db`

**Measured:** under `--no-package-db` the tree-phase dispatch never runs (`scan_fs/mod.rs`, `if read_package_db`, spec 1957 R1), so an imported cataloger would be silently dropped.

**Decision:** refuse the combination before the scan (exit 1): "--import-catalogers cannot be used with --no-package-db: imported documents join the package readers' pass".

**Alternative rejected:** run imports anyway. That would mean a dispatch with only imports, and `--no-package-db` would no longer mean what it says.

## R3. Reading and validating a document

**Measured.** The v0 types already validate a lot on deserialisation:
- `purl: Purl` (`try_from = "String"`);
- `licenses: Vec<SpdxExpression>`;
- `hashes: Vec<ContentHash>` (algorithm enum, `HexString`);
- the closed values (spec 1954): `lifecycle_scope`, `build_inclusion`, `binary_role`, `sbom_tier`, `evidence_kind`, `confidence`, and the four in `binary`.

There is no `deny_unknown_fields`. `parent_purl` is a plain string.

**Decision.** Reading happens in `scan_cmd`, before the dump directory is created and before the scan, in this order per file:
1. **Size:** `metadata().len()` over the limit is refused before reading (R5).
2. **Read and hash:** the bytes are read and hashed with SHA-256.
3. **Parse:** `serde_json` into the document types, which gain `#[serde(deny_unknown_fields)]` (FR-004). The dump is unaffected, because that attribute only acts on deserialisation.
4. **Semantic checks** (R4), naming `entries[<i>]` and its purl.

The result is an `ImportedDocument { id, sha256, file, entries }`, still holding wire entries with relative paths. Converting to reader entries needs the scan root, which an image scan knows only after extraction, so conversion happens in `finalize` with `ctx.root`.

**Messages.**
- A serde error already gives the line and column, and names an unknown field; the file path is prefixed.
- Each semantic check names the file, the entry index, the purl and the offending value.
- Exit status 1.

## R4. The semantic checks

- **Schema:** exactly `waybill-cataloger-document/v1` (FR-003). v0 is refused with a message saying the format moved to v1.
- **Status:** `ran` (FR-010).
- **Sections:** `records`, `components`, `relationships`, `claims` and `facts` must be absent or empty, and so must every entry's `process_state` (FR-010). The message names the section. An empty list holds nothing, so it is accepted.
- **Cataloger id:**
  - it matches the schema's pattern `^[a-z0-9_-]+$`;
  - it is not a built-in id (`builtin::ALL_CATALOGERS`);
  - it is not another import's;
  - it is not reserved: `waybill`, `cdx` or `spdx` (FR-006). These are reserved because the id becomes a key prefix: `waybill:` is waybill's own, and `cdx:` and `spdx:` look like the formats' own namespaces (CycloneDX's property taxonomy uses `cdx:`).
- **Annotation keys** (FR-007, clarification 3): split each key at its first `:`.
  - **No colon:** a bare key, emitted as `<id>:<key>`.
  - **Prefix equal to the id:** accepted as written.
  - **Prefix `waybill`:** refused, internal keys included.
  - **Any other prefix:** refused.

  Values are any JSON, as for built-in annotations.
- **Paths:** `source_path` and `extra_source_paths`, including the inside of a `path+file://` marker (FR-008).
  - Refused when empty or absolute (a leading `/`, or a Windows drive or UNC prefix).
  - Refused when containing a `..` segment.
  - Refused when written `outside-scan-root:<name>`: that is the dump's form for a path that has none under the root, and an import must name a real one.
  - `.` is the root itself.
- **`parent_purl`:** when present, it must parse as a purl.
- **`role`:** the only value is `main-module` (clarification 2); the type enforces it.

## R5. The size limit

**Measured** (`measurements/dump_sizes.sh`, results in `dump_sizes.tsv`):
- the dump on all 18 cached corpus trees, the real trees available locally;
- the largest document is **243,134 bytes**: the Go cataloger, 334 entries;
- the next largest are npm (226,816 bytes, 369 entries) and npm again (168,665 bytes, 303 entries).

**Not measured:** the ROCm SDK fixture, the largest tree waybill is tested on. Its disk image was not mounted. A prediction, not a measurement: its binary tier, with roughly 3,000 components each carrying two hashes, would be a few megabytes.

**Decision:** 64 MiB, about 270 times the largest measured document. Plugins are trusted; the limit catches a mistake, such as naming the wrong, huge file, before it is read into memory. It is a constant with no flag. A real document over it is a reason to raise it, with the measurement that shows the need.

## R6. The role field and format v1

**Measured:**
- `waybill:component-role` (C40) is read by root selection, `--split` and graph completeness (59 source files mention it).
- Its values include `main-module`, `workspace-root` and `build-tool`.
- Of the four reader goldens, only cargo's main module carries the annotation.

**Decision:**
- `Entry` gains `role: Option<Role>`, where `Role` is an enum with one value, `main-module`.
- **Dump:** `Entry::of` moves `waybill:component-role` = `main-module` from the annotations into `role`. Other role values stay as annotations.
- **Import:** `role` writes `waybill:component-role` = `main-module` onto the reader entry.
- **Format:** `SCHEMA` becomes `waybill-cataloger-document/v1`; the schema file gains `role`.
- **Goldens:** the four reader goldens change in `schema`, and cargo's main module moves its role (FR-023).

**Root selection, measured at analyze (U2).** In `generate/root_selector.rs`, `infer_root` makes a single main module the root whatever its ecosystem. With several, the ladder applies: workspace root, then longest common path, then `ECOSYSTEM_PRIORITY`, where `generic` comes last, after `golang`, `cargo`, `maven`, `npm`, `pip` and `gem`. An imported `pkg:generic` main module is therefore the root when it is the only one. No change is needed.

**Corrected at T011 (measured).** The note above said that beside a built-in main module the ladder would choose the built-in one by ecosystem priority. Scanning showed otherwise. A cargo crate in `rs/` beside an imported main module in `deps/` gives the synthetic placeholder root (`synthetic-placeholder`, confidence 0.3), and so does a cargo crate beside an npm package in `web/`, with no import. Main modules in sibling directories are not decided by ecosystem priority. The import follows the same rules: it gets what two built-in main modules get.

## R7. Provenance

**Measured.** De-duplication (`resolve/deduplicator.rs`) merges a loser's annotations first-wins (`entry().or_insert`). Two keys are exceptions: the Pants resolve set is unioned, and its namespace must agree.

So if an imported entry and a built-in one share a purl:
- the built-in winner, which has no provenance key, gains the import's (`or_insert`);
- two imports of one purl would keep only the first's.

**Decision.**
- **C325 `waybill:imported-by`** (component scope): a JSON array of `{"cataloger": <id>, "sha256": <hex>}`, sorted.
  - Written by the conversion on every imported entry.
  - Added to the de-duplication union list, so every import that contributed is named (FR-014).
  - Catalogued in `annotation_keys::COMPONENT_KEYS`; waybill writes it, and an import may not.
- **C326 `waybill:imported-documents`** (document scope): the same shape, one item per imported document, sorted by cataloger (FR-015).
  - A `DocumentFact` declared beside `ImportedDocument`, with archive rule `ParentOnly`.
  - Inserted into the scan's `DocumentFacts` by `scan_path_with`, which receives the imports.
- Both rows are `SymmetricEqual`, with three extractors each (FR-016). The file path is not recorded: it is a host path, and the digest identifies the document.

## R8. Cataloger records

**Measured:**
- C256 (`waybill:catalogers-selected`) already reserves `added`: "those that ran from outside the default set". It is present only when the set that ran differs from the default.
- `Selection` holds `selected` and `default` sets of `CatalogerId`.

**Decision:** `Selection::with_imports(ids)` adds the imported ids to `selected`. A scan with an import therefore has C256 with `added: [<ids>]`, and `ran` includes them (FR-012). Statuses and the dump need nothing new, because the imported cataloger goes through `finalize_all`.

An import cannot fail during the scan (it was validated before). A `CatalogError` from its `finalize` is impossible by construction.

## R9. The stderr line

**Measured:** the default log filter is `info` (`main.rs`), so a `WARN` reaches stderr.

**Decision:** one `tracing::warn!` per imported document, after validation and before the scan: `importing cataloger document <path> as cataloger <id> (sha256 <hex>); its contents were not produced by waybill and are accepted as written` (FR-017).

## R10. The option

**Decision:** `sbom scan --import-catalogers <FILE>`, repeatable (`ArgAction::Append`), with no environment variable, mirroring `--dump-catalogers <DIR>`. Its help says `[unstable]` and links to the trust section. It applies to `--path` and `--image` scans.

## R11. The trust warning and its test

**Decision.**
- **The warning section:** `docs/reference/cataloger-documents.md` gains a section `## Trust`, with User Story 4's four statements.
- **Where it is required:** every Markdown file under `docs/`, `examples/`, and `README.md` and `CHANGELOG.md`, that mentions `--import-catalogers` must contain the warning section itself or a link to it (`cataloger-documents.md#trust`).
- **The checker:** a function that takes a file's text and returns whether it complies, unit-tested on two synthetic texts (one compliant, one not) as the control.
- **The scan test:** an integration test runs the checker over every such file.
- **Help text:** a unit test checks that `--import-catalogers`' help mentions the trust section.

## R12. The example plugin

**Decision** (clarification 5). Layout:

```text
examples/plugins/waybill-fixture-deps/
├── README.md                      # the warning first, then what it does and how to run it
├── waybill_fixture_deps.py        # Python 3, standard library only
├── project/waybill-fixture.deps   # the contrived manifest
└── expected/waybill-fixture-deps.json   # the committed output
```

**The contrived format** is one package per line: `name version owner`, with `#` comments, and a first line `project <name> <version>`. Parsing it needs nothing beyond `str.split`, so it works on any Python 3; Python's `tomllib` would need 3.11.

**The script writes a v1 document to stdout:**
- the project as an entry with `role: main-module`, depending on every package;
- each package as an entry with `pkg:generic/<name>@<version>`;
- the owner as the bare key `owner`, which waybill emits as `waybill-fixture-deps:owner`.

**Tests** (`tests/example_plugin.rs`):
1. **Import:** scan `project/` with `--import-catalogers expected/…json` in all three formats. Check:
   - the packages and their owner key are present;
   - the root is the project;
   - every imported component carries C325, and the document carries C326.
2. **Reproduction:** when `python3` is on `PATH`, run `python3 -I -B waybill_fixture_deps.py project` and compare stdout with the committed output byte for byte. Without it, fail when `CI` is set on Linux or macOS (those runners have Python, so a skip there would exercise nothing); elsewhere print `S1958-PYTHON-ABSENT` and return.

## R13. Unchanged SBOMs

Without the option nothing new runs: no imported catalogers, no C325, no C326, and C256 as before. The committed SBOM baselines must pass unchanged (FR-022). The dump goldens change by R6.

## R14. Iteration

The practice since 2026-12-14:
- a build-time-selected subset per step (`--lib --bins --test cataloger_documents --test imported_documents --test example_plugin` plus the format regressions);
- the gate as the only full suite;
- push, the corpus dispatch and the PR together;
- mutations of new logic only.
