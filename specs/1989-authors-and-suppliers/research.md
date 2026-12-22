# Research: authors and suppliers (spec 1989)

Read-only surveys at main `09ebaea`. Line numbers are from that commit; re-read each site before changing it. Measurements are in `measurements/specify-time.md` and `measurements/plan-time.md`.

## R1. One author type for every reader

- **Today:** spec 1988 put the author type in the cargo reader's host-cache module (`scan_fs/package_db/cargo/host_cache.rs`):
  - `MANIFEST_AUTHORS_KEY` (`waybill:manifest-authors`, `KeyKind::Internal`);
  - `Author { name, email }` with `Author::parse` (`Name <email>`, else a name);
  - `manifest_authors(annotations)`.

  The three writers reach it through `crate::scan_fs::package_db::cargo::host_cache::…`: `generate/cyclonedx/builder.rs` line 1906, `generate/spdx/packages.rs` line 283, `generate/spdx/v3_agents.rs` line 92.
- **Decision:** move all three into `scan_fs/package_db/authors.rs`, shared by every reader and the writers. Add:
  - **`set(entry, authors)`:** writes the key when the list is non-empty; an empty list adds nothing.
  - **`Author::parse`, extended:** a trailing `(url)` is stripped (npm's string form, `Name <email> (url)`), and a bare email gives an author whose name is the email (spec Edge Cases).
  - **`parse_list(s)`:** comma-separated `Name <email>` entries, for pip `Author-email` and csproj `<Authors>`. A comma inside double quotes does not split.

  The cargo module keeps only the cargo home and the registry read.
- **Rationale:**
  - **One rule:** every reader's authors follow one rule (A1), and the writers stop naming a cargo module for every ecosystem.
  - **No struct changes:** the key is already internal and already reaches the writers through `extra_annotations`, which the nix closure path copies too (`nix/closure/contents.rs` line 516). A native field would touch about 200 struct literals (spec 1988 R4).
- **Alternatives:** a native `authors` field on `PackageDbEntry` and `ResolvedComponent` (above).

## R2. Installed packages: the three readers (US1)

Each reader stops setting `maintainer` from authors and calls `authors::set` instead (A1). Maintainers are dropped (A2).

| Reader | Site | Source | Split |
|---|---|---|---|
| gem | `gem.rs::parse_gemspec_full` (line 2194), `gemspec_to_entry` (line 819) | `s.authors = [...]` or `s.author = "..."` | `GemspecFields.authors` becomes `Vec<String>`; `extract_string_array` returns the elements instead of a joined string |
| npm | `npm/walk.rs` line 252 (the `node_modules` walk); `npm/enrich.rs::enrich_entries_with_installed_authors` (the lockfile overlay) | `author`: a string or `{name, email, url}` | one author; `maintainers` no longer read |
| pip | `pip/dist_info.rs` lines 319–325 (`Author`, `Author-email`) | core metadata | below |

- **gem `email`:** not read. RubyGems does not tie `s.email` entries to `s.authors` entries, so pairing them by position would be a guess.
- **npm `author.url`:** dropped. A component author in CycloneDX is an `organizationalContact` (`name`, `email`, `phone`); SPDX 2.3's `originator` and SPDX 3's `Person` element have no URL in waybill's emission either (spec Edge Cases).
- **pip:**
  - `Author` with an `Author-email` that is a bare address gives one author with both.
  - An `Author-email` whose entries carry names (`A <a@x>, B <b@x>`, core metadata 2.1+) is the list, one author each. A separate `Author` name, if any, is kept only when it names no author already in the list.
  - `Maintainer`/`Maintainer-email` are not read (A2).
- **The enrich overlay:** it skipped entries with `maintainer` set. It now skips entries that already carry the authors key, so an installed package's authors come from its installed `package.json` once (spec Edge Cases).
- **Supplier:** with `maintainer` unset, `scan_fs/mod.rs` line 1250 falls through to `supplier_from_purl`: the registry, or `@scope` for a scoped npm package. That is exactly the no-`node_modules/` control row (FR-004).

## R3. The project's own package: no registry supplier (US2)

- **Which components:** an entry whose `waybill:component-role` is `main-module` when it leaves its reader.
  - Root selection runs later, in `generate/root_selector.rs`, and may replace that role with `waybill:demoted-from-main-module` (`DEMOTED_FROM_MAIN_MODULE_KEY`, line 918). The supplier is already decided by then.
  - The 6 corpus own packages with a registry supplier are all demoted main modules (`plan-time.md`).
  - **Workspace members:** npm's are emitted as main modules (seen in `tests/fixtures/component_passes/npm_workspace.default.cdx.json`: two own packages with `main-module` and `npmjs.com`). For uv and cargo members this is checked in T013, not assumed.
  - **Workspace roots:** the synthetic `workspace-root` component (`package_db/workspace.rs::synthesize_workspace_root`, used by uv and bun) is `pkg:generic`, which no registry-table entry matches. So FR-005 needs no rule for it.
- **Decision:** at the one site where an entry's supplier is decided (`scan_fs/mod.rs` line 1250, `entry.maintainer.or_else(supplier_from_purl)`), a main module takes no entry from `supplier_from_purl`'s registry table (`SUPPLIER_TABLE`, line 2540). The namespace step before it still applies:
  - **maven:** a group ID;
  - **golang:** a module path's host and owner;
  - **npm:** an `@scope`.

  These name the project's own organisation, not a registry (spec Out of Scope). `supplier_from_purl` gains no parameter; the call site passes whether the entry is a main module to a small wrapper, `own_package_supplier`, which returns the namespace step only.
- **Why not in `supplier_from_purl`:** its other callers (the nix closure path, and its tests) never see main modules, and the table is right for every dependency.
- **cargo:** unchanged. `may_claim_registry` already refuses a crate that is not `from_crates_io` (spec 1971).
- **Alternatives:** clearing the supplier in root selection (too late for the formats' supplier elements, which are built from the component); a C1 for main modules (it would change every main module's properties).

## R4. The project's own package: its manifest authors (US2)

`waybill:source-files` does not name the manifest for every ecosystem: `.` for npm, pypi and gem, `Cargo.lock` for cargo (`plan-time.md`). So the authors are read where each main module is built, from the manifest that builder already parsed, through `authors::set`:

| Ecosystem | Builder(s) | Source |
|---|---|---|
| npm | `npm/walk.rs::build_npm_main_module_entry` (line 514), `npm/mod.rs` near line 817, `npm/bun_lock.rs` near line 607 | `package.json` `author` (R2's parse) |
| pypi | `pip/mod.rs::build_pip_main_module_entry` (line 1029) and its siblings near lines 1204 and 2574, `pip/uv_lock.rs` near line 857, `pip/dist_info.rs` near line 216 | `[project].authors` (tables `{name?, email?}`); `[tool.poetry].authors` (`Name <email>` strings). `[project].maintainers`, which core metadata writes as `Maintainer`/`Maintainer-email`, is not read (A2) |
| gem | `gem.rs::build_gem_main_module_entry` (line 1565) | `s.authors` / `s.author` (R2's parse) |
| nuget | `nuget/mod.rs::build_nuget_main_module_entry` (line 791) | the MSBuild property `Authors` from its property map (`parse_list`, splitting on `,` and `;`) |
| cargo | `cargo.rs` near lines 838 and 1056 | `[package].authors`; `authors.workspace = true` resolves as the reader already resolves other inherited `[package]` fields, or adds nothing if it does not (checked at implement time) |

- **Non-literal values** (`s.authors = AUTHORS`, an MSBuild expression left unresolved, `dynamic = ["authors"]`) add nothing.
- **Builders without a manifest** (a lockfile-only main module, the gem application main module `pkg:generic`) add nothing.
- **Alternatives:** one post-pass keyed on `source_path` (above: it cannot find the manifest).

## R5. Writers: emails in the author fields

- **CycloneDX:** unchanged. `authors[]` already writes `email` (spec 1988).
- **SPDX 2.3:** unchanged. `originator` already writes `Person: Name (email)`.
- **SPDX 3:** today `v3_agents.rs` writes a `Person` with `name` only; spec 1988 dropped the email (FR-002).
  - **Decision:** a `Person` with an email gains `externalIdentifier: [{"type": "ExternalIdentifier", "externalIdentifierType": "email", "identifier": <email>}]`, the shape `v3_document.rs` already writes for `packageUrl` (line 1081).
  - **Dedup:** `Person` elements stay keyed by name; the first email seen for a name is written. Two authors with one name and different emails in one document are rare, and one `Person` per name is what spec 1988's parity extractor reads.
  - `externalIdentifierType` `email` is in the vendored SPDX 3.0.1 schema (`tests/fixtures/schemas/spdx-3.0.1.json`).

## R6. Creators (US3)

- **Today:**
  - `binding/user_metadata/creator.rs::parse_creator_str` gives `Creator { kind, name }`, where `name` is everything after `Type:`.
  - `--metadata-file` `creators[]` uses the same parser; so do `--annotator` and the metadata file's `annotators[]`.
  - **The writers:**
    - `generate/cyclonedx/metadata.rs` line 1300: a `Person` goes to `metadata.authors[]`; the first `Organization` to `metadata.manufacturer`, and the rest to `bom.annotations[]` annotators (line 1981);
    - `generate/spdx/document.rs` line 855: `creators[]`;
    - `generate/spdx/v3_document.rs` line 141: the agent elements and their IRIs.
- **Decision:**
  - **The type keeps its shape:** `Creator.name` stays the string as written, so annotators (out of scope) and SPDX 3 creator IRIs (slug and hash over `name`, line 147) are byte-identical for every input.
  - **A new method, `Creator::contact() -> (name, email, url)`,** recognises:
    - `Name <x>` and `Name (x)`: `x` is an email when it holds `@` and no scheme; a URL when it starts with `http://` or `https://` and the kind is `Organization`;
    - anything else: the whole string is the name, as today. That includes a `Person` with a URL (A4 gives a URL to organisations only).
  - **The creator writers use `contact()`:**

    | Format | Person | Organization |
    |---|---|---|
    | CycloneDX 1.6 | `metadata.authors[]`: `{name, email}` | `metadata.manufacturer` (and the annotation annotators): `{name, url: [url], contact: [{email}]}`; `url` is an array of `iri-reference` in `organizationalEntity` (vendored schema) |
    | SPDX 2.3 | `Person: Name (email)` | `Organization: Name (email)`; a URL alone gives `Organization: Name`, since the creator form has no URL |
    | SPDX 3 | the agent element's `name`, plus `externalIdentifier` `email` | `name`, plus `externalIdentifier` `email` and/or `urlScheme` |
- **Validation:** CycloneDX's `organizationalContact` has `email`, and `organizationalEntity` has `url` and `contact` (vendored 1.6 schema). SPDX 2.3's `creators` items are free strings. SPDX 3.0.1's `ExternalIdentifierType` lists `email` and `urlScheme`. Every changed document is validated by the suite's schema validators (FR-008).
- **Alternatives:** splitting `name` at parse time (it changes annotator output and every SPDX 3 creator IRI); a separate parser for creators and annotators (two grammars for one flag family).

## R7. Mapping rows and parity

- **A5:** its text gains the new sources: installed gem, npm and pip metadata (spec 1989), and the own package's manifest. Its extractors (`parity/extractors/{cdx,spdx2,spdx3}.rs`, `*_first_author`) compare the first author's name today. They change to `name` plus `<email>` when present:
  - **CycloneDX:** `authors[0].email`;
  - **SPDX 2.3:** the `(email)` in `originator`;
  - **SPDX 3:** the first `originatedBy` `Person`'s `email` identifier.

  So the three formats must agree on the email too (FR-010).
- **A new row, G5, "operator-supplied creator":** the `Person` and `Organization` creators the operator gave, each as `kind:name` plus `<email>` when present. waybill's own entries (`waybill`, `waybill contributors`) are excluded.
  - **Sources:** CycloneDX `metadata.authors[]`, `metadata.manufacturer` and the `creator` annotation annotators; SPDX 2.3 `creationInfo.creators[]`; SPDX 3 `CreationInfo.createdBy` agents.
  - **The URL is not compared,** because SPDX 2.3 cannot carry it, which the row says.
  - **Why a new row:** row 080 is an audit row with no extractor. The spec's constraint allows a row "if the creator email needs one", and it does: no extractor reads creators today, so nothing would catch the formats disagreeing on an email.
- **Gate:** a mapping row requires an extractor in the lib target (`feedback_sbom_format_mapping_extractor_gate`).

## R8. What changes, and where (`measurements/plan-time.md`)

**Committed test documents (a search; the full suite is the census):**
- **No person suppliers:** no gem, npm, pypi or nuget component in 1,545 committed JSON files has a person as supplier.
- **Own packages:** 59 components in 44 CycloneDX files are own packages with a registry supplier (41 `npmjs.com`, 18 `PyPI`), plus their SPDX siblings. Predicted: each loses its supplier, and gains authors where its fixture's manifest declares them.

**Public corpus:** the 6 own packages in `npm-express`, `pants-example-javascript` and `python-flask` lose their registry supplier, in all three formats. What their manifests declare (read in this machine's cached clones at the corpus pins):

| Own package | Manifest | Authors gained |
|---|---|---|
| `express@5.1.0` | `package.json` `"author": "TJ Holowaychuk <tj@vision-media.ca>"` (and 7 `contributors`, not read) | one, with email |
| `demo@0.0.1` (`pants-example-javascript`) | `package.json`, no `author` | none |
| `flask@3.1.2`, `flaskr@1.0.0`, `js-example@1.1.0` | `pyproject.toml` with `maintainers = [{name = "Pallets", …}]` and no `authors` | none: maintainers are dropped (A2) |
| `flask-example-celery@1.0.0` | `pyproject.toml`, neither | none |

- **Installed metadata on CI:** the committed goldens show no installed package's author, so CI's clones hold no `node_modules/` or dist-info, and US1 changes no golden.
- **Installed metadata on this machine:** the cached `npm-express` clone holds an untracked `node_modules/` (305 entries), which CI's does not. So `scripts/corpus-diff-local.sh` will show express's installed dependencies changing (supplier back to `npmjs.com`, authors added) where CI will not. Both runs share the clone, so the diff is still base against head; the prediction for CI excludes it.

**Quality corpus:**
- **The npm, pnpm, yarn, pip, uv, pants+uv and gem targets** may move `sbomqs` (supplier and author coverage) and `sbom_bytes`. Predicted with the local harness, base against head, on every target. Any band that moves is re-authored in the PR.

**Bench:**
- **Predicted to change:** `pip-poetry-medium` (36 dist-info suppliers `waybill <noreply@kusari.dev>` become `PyPI` plus an author) and `npm-monorepo-medium` (3 own packages lose `npmjs.com`, plus authors where their `package.json` declares one).
- **Possibly changing:** `gem-bundler-small` and `nuget-solution-medium`, if their manifests declare authors; their bytes are predicted with the local harness.
- **The size of the change:** well inside the bench's 25% regression threshold, but the baseline changes, so the bench is dispatched before the PR.

## R9. Found, not in scope

- **The nuget own package's registry link:** it gets `website` `https://www.nuget.org/packages/<id>/<version>` (`plan-time.md`), a registry page for a project the registry may never have seen. This is the false claim #2065 makes about the supplier, in a link instead. Spec 1971 removed the crates.io page from workspace crates for the same reason. Filed as #2137.
- **A plugin's `maintainer`:** an imported cataloger document's `maintainer` still becomes the supplier. That is the plugin's statement, and cataloger documents may not set internal keys (`docs/reference/cataloger-documents.md` line 81). Unchanged.
- **Catalog dumps (`--dump-catalogers`):** gem, npm and pip entries lose their `maintainer` field, and their authors appear in `process_state` as `waybill:manifest-authors`, as cargo's have since spec 1988. The format is unstable (spec 1957); the CHANGELOG says so.

## R10. Tests

- **New suite:** `tests/authors_and_suppliers.rs`, over `tests/fixtures/authors_and_suppliers/`: the probe's trees, as committed fixtures with synthetic `waybill-fixture-*` names. Each scan gets a fresh `HOME`. It covers:
  - US1: gem, npm with and without `node_modules/`, and pip;
  - US2: an own package per ecosystem, including a scoped npm one and a cargo one;
  - US3: creators through `--creator` and through `--metadata-file`, plus the schema validators.
- **Unit tests:**
  - `Author::parse` (`(url)` stripped, bare email) and `parse_list` (quoted comma);
  - the gem array split;
  - pip's `Author`/`Author-email` combinations;
  - `own_package_supplier`;
  - `Creator::contact()` for each form, and `name` unchanged;
  - the SPDX 3 email identifier;
  - the A5 and G5 extractors.
