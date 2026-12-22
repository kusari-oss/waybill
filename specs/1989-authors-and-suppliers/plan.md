# Implementation Plan: A package's authors are its authors, not its supplier; the scanned project's own package is not credited to a registry that did not supply it; and creators and authors carry their email in each format's own field

**Branch**: `1989-authors-and-suppliers` | **Date**: 2026-12-22 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1989-authors-and-suppliers/spec.md`

## Summary

One shared author type, three readers corrected, one supplier step skipped, one creator parse, one writer gap closed, two mapping rows (research R1–R7):

- **Authors (R1):**
  - spec 1988's `waybill:manifest-authors` key and `Author` type move out of the cargo module into `scan_fs/package_db/authors.rs`, shared by every reader and the three writers;
  - it gains a list parser and npm's `(url)` form.
- **Installed packages (R2):** gem, npm and pip put authors in the key instead of `maintainer`, one per author with the email kept apart. Maintainers are dropped. The supplier falls through to `supplier_from_purl`, so it no longer depends on whether `node_modules/` was present.
- **The project's own package (R3, R4):**
  - a main module skips the registry table in `supplier_from_purl`, keeping a namespace supplier;
  - each ecosystem's main-module builder reads its manifest's authors (npm, pypi, gem, nuget, cargo).
- **SPDX 3 author emails (R5):** an author `Person` gains an `email` external identifier. Spec 1988 dropped it.
- **Creators (R6):** `Creator::contact()` parses `Name <email>`, `Name (email)` and an organisation's URL. The creator writers use it, while `Creator.name` stays as written, so annotators and SPDX 3 IRIs are unchanged.
- **Mapping rows (R7):** A5's extractors compare the first author's email too; a new row, G5, covers operator creators.

## Technical Context

- **Language/Version:** Rust stable, the workspace pin (`rust-toolchain.toml`). No `+toolchain` on the gate.
- **Primary Dependencies:** existing only (`serde_json`, `toml`). **Zero new Cargo dependencies.**
- **Storage:** none.
- **Testing:** `cargo nextest`.
  - **New suite:** `tests/authors_and_suppliers.rs`, over `tests/fixtures/authors_and_suppliers/`. These are the probe's trees with synthetic `waybill-fixture-*` names, each scanned with a fresh `HOME` and checked with the schema validators.
  - **Unit tests:** R10.
- **Target Platform:** the scanner on Linux, macOS and Windows; no platform-specific code.
- **Project Type:** CLI (`waybill-cli`).
- **Performance Goals:** none measurable. Each main-module builder already parses its manifest; one field more is read.
- **Constraints:**
  - documents change only as predicted, base binary against head, by a masked whole-document diff with controls in all three formats;
  - corpus goldens only through `public-corpus.yml` `regen_goldens`, dispatched with `-f branch=1989-authors-and-suppliers`.
- **Scale/Scope:**
  - **Readers:** gem, npm (`walk.rs`, `enrich.rs`, main-module builders), pip (`dist_info.rs`, main-module builders), nuget and cargo (main-module builders).
  - **Shared:** `scan_fs/mod.rs`, the supplier site.
  - **Creators:** `binding/user_metadata/creator.rs`.
  - **Writers:** CycloneDX metadata and builder, SPDX 2.3 document, SPDX 3 document and agents.
  - **Parity:** A5's three extractors and G5's.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | the trace path shares the creator writers; no trace behaviour changes | N/A |
| IV. Type-driven, no production `.unwrap()` | authors are a parsed `{name, email?}` list; `contact()` returns typed parts | Pass |
| V. Specification compliance | people stop being emitted as `Organization`s; emails move to native slots (CycloneDX `email`, SPDX 2.3 `(email)`, SPDX 3 `externalIdentifier`); schema validators run on every changed document | Pass, strengthened |
| VI. Three-crate architecture | all changes in `waybill-cli`; the key is already registered in `waybill-common` | Pass |
| VII. Test isolation | new tests set `HOME` explicitly; nothing reads the host | Pass |
| VIII. Completeness | no component removed. Author data the readers already read is kept, now in the author fields. Maintainers are dropped deliberately (A2): no format has a slot, and calling them authors would be false | Pass |
| IX. Accuracy | authors are no longer suppliers; the project's own package is no longer credited to a registry; several people are no longer one agent | Pass, strengthened |
| X. Transparency | no new inference; every value is from a manifest in the scanned tree or from the operator | Pass |
| XII. External data sources | nothing fetched | N/A |

Post-design re-check: unchanged, all pass.
- **The SPDX 2.3 losses** (one `originator`, no creator URL) are the format's limits, and rows A5 and G5 state them.
- **Kept out of scope:** the nuget own package's registry `website` link (R9). It is the same kind of claim as the registry supplier, but is a link and not a supplier, so it goes to Mike rather than into this spec.

## Project Structure

### Documentation (this feature)

```text
specs/1989-authors-and-suppliers/
├── spec.md, plan.md, research.md (R1–R10), data-model.md, quickstart.md
├── contracts/authors-and-suppliers.md
├── measurements/authors-probe.sh, specify-time.md, plan-time.md
│                (to add: check.py, census, before/after, corpus-local, quality-bench, mutations)
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/authors.rs             # NEW (R1): Author, parse, parse_list, set, manifest_authors, the key
waybill-cli/src/scan_fs/package_db/cargo/host_cache.rs    # R1: the author items moved out
waybill-cli/src/scan_fs/package_db/gem.rs                 # R2: gemspec authors as a list; R4: the main module's
waybill-cli/src/scan_fs/package_db/npm/{walk,enrich,mod,bun_lock}.rs  # R2: installed authors; R4: main modules
waybill-cli/src/scan_fs/package_db/pip/{dist_info,mod,uv_lock}.rs     # R2: Author/Author-email; R4: pyproject authors
waybill-cli/src/scan_fs/package_db/nuget/mod.rs           # R4: Authors
waybill-cli/src/scan_fs/package_db/cargo.rs               # R4: [package].authors on the main module
waybill-cli/src/scan_fs/mod.rs                            # R3: own_package_supplier at the supplier site
waybill-cli/src/binding/user_metadata/creator.rs          # R6: Creator::contact()
waybill-cli/src/generate/cyclonedx/{metadata,builder}.rs  # R6: creator email/url; R1: the authors import
waybill-cli/src/generate/spdx/{document,packages}.rs      # R6: creators (email); R1: the authors import
waybill-cli/src/generate/spdx/{v3_document,v3_agents}.rs  # R6: creator identifiers; R5: author email identifier
waybill-cli/src/parity/extractors/{mod,cdx,spdx2,spdx3}.rs # R7: A5 with email; G5
waybill-cli/tests/authors_and_suppliers.rs                # NEW
waybill-cli/tests/fixtures/authors_and_suppliers/         # NEW
docs/reference/sbom-format-mapping.md (A5, G5, 080), docs/ecosystems.md (gem, npm, pip, nuget),
docs/reference/cataloger-documents.md (maintainer), CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision:**
- **The author key is reused, not replaced** (R1). The writers already turn it into native fields, and the nix closure path already copies it.
- **The own-package rule sits at the one supplier site,** not in `supplier_from_purl`, whose other callers never see a main module (R3).
- **The creator type keeps its shape,** so annotators are untouched (R6).

## Iteration and verification

- **Before any change:**
  - the probe on the base binary (done, `specify-time.md`);
  - the census, bench fixtures and corpus manifests (done, `plan-time.md`);
  - add to the probe a control tree with no authors and no own package (a lockfile-only npm dependency set and a dist-info with no `Author`), whose document must not change;
  - copy spec 1988's `check.py`, `census.sh` and `census-diff.py`, with `BASE = "09ebaea"`, taught this spec's change kinds:
    - supplier → registry or none;
    - added `authors[]`, `originator` and `originatedBy`;
    - the SPDX 3 `email` identifier;
    - creator emails and URLs.
- **Per step:**
  - red tests first, from the probe's trees, then the change;
  - a build-time subset (`--lib --bins --test authors_and_suppliers`, plus the touched suite) and `cargo clippy --workspace --all-targets`.
- **Per user story:** one full `cargo nextest run --workspace --no-fail-fast`, which is the census of byte-compared baselines. Each changed baseline is explained by a masked whole-document diff, base against head, in all three formats. The 44 CycloneDX files in `plan-time.md` are the expected set for US2; every other change is a finding.
- **Before the PR:**
  - **The probe and the quickstart,** base against head.
  - **`scripts/corpus-diff-local.sh 09ebaea`,** whole documents and both logs' `FAILED` lists. Predicted:
    - `npm-express`'s `express`, `pants-example-javascript`'s `demo` and `python-flask`'s 4 own packages lose their registry supplier;
    - `express` gains `TJ Holowaychuk` with his email;
    - nothing else, except express's installed dependencies on this machine only (`plan-time.md`: an untracked `node_modules/` in the local clone).
  - **Every quality-corpus target** with the local harness, base against head. Predicted: `sbomqs` and `sbom_bytes` may move on the npm, pnpm, yarn, pip, uv, pants+uv and gem targets; nothing else. Bands are re-authored only where a value leaves its band.
  - **The bench fixtures.** Predicted:
    - `pip-poetry-medium` and `npm-monorepo-medium` change bytes;
    - `gem-bundler-small` and `nuget-solution-medium` change only if their manifests declare authors;
    - the other 8 are identical.
  - **Then** `quality-corpus.yml` and `bench.yml`, dispatched on the branch.
- **At the end:** the gate, once.
- **The PR:**
  - opens with the `regen_goldens` dispatch (`-f branch=1989-authors-and-suppliers`). Predicted: `npm-express`, `pants-example-javascript` and `python-flask` goldens change in their own packages' supplier and, for `express`, authors only, in all three formats. No other golden changes; *corrected at T032 (`measurements/corpus-local.md`): `rust-ripgrep` changes too, its 10 workspace crates gaining their `Cargo.toml` authors;*
  - "Closes #2136", "Closes #2065", "Refs #1922";
  - then mutations, the close-out, and the final read-only corpus run. No commit after it.
- **After the land:** a #1922 comment listing what remains (A5), for Mike's approval.

**Mutations** (decision points only, after the PR opens):
- **each reader:** authors back to `maintainer` (gem, npm, pip, one at a time); the list split dropped (gem join, pip `Author-email`);
- **maintainers:** npm's `maintainers` fallback restored;
- **the own-package rule:** dropped; or applied to every component, which would strip registry suppliers;
- **own-package authors:** one builder's read dropped (npm, pypi, gem, nuget, cargo);
- **SPDX 3:** the author `email` identifier dropped;
- **creators:** `contact()` returning the whole name, once in each format's writer.

## Complexity Tracking

No constitution violations. The author items move modules; that is the only structural change.
