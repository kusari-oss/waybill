# Research: Licences for installed trees, and the document root for a TheRock install

Code facts are at `main` `2fce5c36`. Measurements are in `measurements/base.md`.

## R1. Where licence files are found

**Measured.** CMake's `GNUInstallDirs` gives `DOCDIR` = `DATAROOTDIR/doc/PROJECT_NAME`. In the SDK, 54 licence-bearing `share/doc/<name>/` directories: 53 at the root and 1 under `lib/rocm_sysdeps`. No committed test fixture has a `share/doc` file on disk. The only corpus golden that mentions `share/doc` is `image-postgres16`, and there it is dpkg's `usr/share/doc/<pkg>/copyright`.

**Decision.** A new cataloger, `licence_files` (`ReaderId::LICENCE_FILES`, wire id `licence_files`), is registered for files matching `**/share/doc/*/*` and `**/share/doc/*`:
- Files under a `<name>` directory are kept when their base name starts, case-insensitively, with `LICENSE`, `LICENCE`, `COPYING` or `NOTICE`, or equals `copyright`.
- Files directly under `share/doc` (such as `NOTICES.txt`) are kept only so they can be reported (clarification 3).
- It declares `reads_claims()` and drops any path in `ctx.os_claims`, the OS-only union (spec 1696). A dpkg package's `copyright` therefore stays dpkg's (FR-010). It is listed after the claiming catalogers, as `inputs::admit` requires.
- It also compares the file's root-relative **resolved** path (`std::fs::canonicalize`, stripped of the root), so a file reached through a symlinked Debian doc directory (`usr/share/doc/<pkg>` → another package's directory) is still recognised as claimed.
- **Corrected at T026.** A symlinked directory never needs this. The shared walker builds every child path from the directory's canonical path (`walk_registry/walker.rs`, `child_path = canonical.join(&name)`), so such a file arrives under its real path. dpkg also records each listed path with its canonical form (`insert_claim_with_canonical_cached`). The resolution in `collect` matters only for a symlink *file* that no list names, pointing at a claimed file (test tree `doc_dpkg_unlisted_link_tree`).
- How often that happens on `image-postgres16` is measured in T003 before the corpus prediction is fixed.
- It returns an internal fact, `licence_files::FILES` (no `to_json`), holding each file's root-relative path, its `<P>` and `<name>`, and its bytes (capped, R6).
- It produces no entries, so it emits nothing itself.

**Rejected.** Reading `share/doc` from inside each reader (CMake records, TheRock): the rule is the install layout's, not any one producer's.

## R2. Attribution runs after installed-library resolution

**Measured.** 32 of the 34 matching components come from `cmake-package-version` records. Those become entries only in `scan_path`'s installed-library block, after `read_all` and its entry passes: `installed_lib::resolve::resolve`, then the identity reconciliations, then `therock::join::join` and `join_bundled` (`scan_fs/mod.rs:857–906`).

**Decision.** `licence_files::attach(&mut db_entries, files, root) -> Coverage` is called in that block after `binary::owned::attach`, before `db_entries.extend(archive_entries)`. It is a join like the others there, so the cataloger-reachability rule (scan code calls no reader by name) is not affected.

Per directory `<P>/share/doc/<name>`:
1. Candidates are entries whose `name` equals `<name>` ignoring ASCII case (FR-003), and that have a source path (`source_path` or `extra_source_paths`) under `<P>/`. When `<P>` is the root, every path qualifies.
2. Only package entries count: file-level binary components (a `?file-sha256=` PURL), file-tier components and the binary tier are excluded.
3. Candidates are grouped by PURL, because the same PURL can appear as several entries before dedup (`mpfr` twice). Exactly one PURL attaches the directory's licences to every entry with that PURL. None gives `no-component`; more than one gives `several-components`.
4. An entry whose `licenses` is already non-empty keeps them, and gets no licence file and no C263 (FR-008).

**Prediction method (FR-018).** Re-run `measurements/attribution_predict.py`, a copy of the base-measurement script with steps 1–4 written out, against the SDK base document, and record the per-directory result before the run. SC-001's 35 is the case-insensitive count; it allows for the `under <P>` condition rejecting none.

## R3. What a licence file gives

**Decision**, in order:
1. **SPDX header.** `SPDX-License-Identifier: <expr>` in the first 4 KiB (`LICENSE_READ_LIMIT`), read by the existing `golang::legacy::extract_spdx_header`, moved to a shared `licence_text` module with its caller unchanged, then `SpdxExpression::try_canonical`. A valid expression is the licence.
2. **Debian machine-readable copyright.** A file whose first line is the DEP-5 `Format:` URI goes through `copyright.rs`'s existing DEP-5 path: `extract_dep5` plus its Debian shorthand normalisation, exposed as `pub(crate) fn dep5_licenses(text) -> Option<Vec<SpdxExpression>>`. `None` means not DEP-5. A DEP-5 file with no usable `License:` value falls through to text. The non-DEP-5 heuristics in `copyright.rs` are **not** used here (FR-004).
3. **Otherwise, text.** The licence is `LicenseRef-<id>`, where `<id>` is the first 16 characters of base32 SHA-256 of the file's bytes. That is the same prefix scheme `generate::spdx::ids` uses for PURL-hashed IDs (R5). The text is carried with it.

A file over the size limit (R6), or one that can't be read, gives nothing and is reported.

Multiple licence files in one directory give multiple declared licences: CycloneDX lists each, and SPDX joins them with `AND`, as `conjoin_license_expressions` already does. `mpfr`'s `COPYING` and `COPYING.LESSER` become two entries. This is recorded, not corrected: deciding that LGPL's referenced GPL text is not a second licence would be classification.

## R4. Carrying the text to the emitters, and the source file (Principle V audit)

**Measured.**
- CycloneDX 1.6's `license` object has `id`, `name`, `acknowledgement`, `text` (an attachment), `url` ("The URL to the license file") and `properties`.
- SPDX 2.3 `hasExtractedLicensingInfos[]` takes `extractedText`, `name`, `comment` and `seeAlsos`. A package has `licenseComments`.
- SPDX 3 `expandedlicensing_CustomLicense` takes `simplelicensing_licenseText`.
- Today both SPDX sweeps write a placeholder text for every `LicenseRef-` (milestones 153 and 154; `PLACEHOLDER_EXTRACTED_TEXT`).

**Decision.**
- **Text.**
  - The entry carries `licenses: [LicenseRef-<id>]` plus an internal annotation, `waybill:licence-texts`, mapping `{"LicenseRef-<id>": {"text": …, "path": …}}`. It is filtered by `root_selector::is_internal_emission_key` and never emitted.
  - **CycloneDX** writes the licence as `{"license": {"name": "LicenseRef-<id>", "text": {"content": …, "contentType": "text/plain"}, "acknowledgement": "declared", "url": <path>}}`.
  - **SPDX 2.3:** milestone 153's sweep uses the carried text as `extractedText` for that ref, and the placeholder otherwise, as before.
  - **SPDX 3:** milestone 154's sweep sets `simplelicensing_licenseText` the same way.
  - A ref appearing on several components is emitted once, with one text, because the ref is a hash of the text.
- **Source file (FR-007).**
  - **CycloneDX:** native. `license.url` holds the root-relative path, percent-encoded as spec 1712's `iri_path` does, on every licence this feature adds, id or text.
  - **SPDX 2.3 and SPDX 3** have no structured per-licence source field. `licenseComments` and `comment` are free text and per expression, not per package and file.
  - Parity bridge: new row **C263 `waybill:licence-files`**, component scope, a sorted JSON array of root-relative paths. It is written in SPDX 2.3 and SPDX 3. Its CycloneDX extractor derives the same array from the component's licence `url`s, so no CycloneDX property is added. The mapping row names the missing native SPDX field (Principle V's parity-bridge clause).

**Rejected.**
- `licenseComments` / `comment` free text, which isn't machine-comparable across formats.
- Appending the licence file to C18 `waybill:source-files`. That row lists what *identified* the component, and a licence file identifies nothing.

## R5. The `LicenseRef` id

**Decision.** `LicenseRef-<16 base32 chars of SHA-256(file bytes)>`. It is deterministic, independent of path, and the same text gives one ref across packages and formats. It is valid under the SPDX `idstring` grammar `[a-zA-Z0-9.-]`, which milestone 153's regex already matches.

## R6. Size limit

**Measured.** The largest licence file in a `<name>` directory on the SDK is 15,014 bytes. `copyright.rs` caps Debian copyright files at 128 KiB (`MAX_COPYRIGHT_BYTES`).

**Decision.** `MAX_LICENCE_TEXT_BYTES` = 128 KiB, the same cap, 8.7× the measured largest. A larger file is reported (`over-size-limit`), not truncated: a truncated licence text would be a different text under the file's name. Text is decoded as UTF-8. A file that is not valid UTF-8 is reported as `not-utf8` rather than lossily decoded, because the text is carried verbatim.

## R7. The coverage record

**Decision.** New row **C264 `waybill:licence-coverage`**, document scope, present only when there is something to report.

Value, with sorted keys:
- `"attached"`: the number of directories attached;
- `"unattributed"`: a sorted array of `{path, reason}`. The reasons are `no-component`, `several-components`, `not-in-a-package-directory` (`NOTICES.txt`), `unreadable`, `over-size-limit`, `not-utf8` and `already-licensed` (added at T006: a file whose one matching package already has a licence is reported, not silently skipped);
- `"homebrew"`: present only when a formula source was read. It holds `{read, absent, unread: [{formula, reason}]}`, with the reasons `unsupported-form` and `invalid-expression`.

It reaches the emitters as C252 does: `ScanResult` → `ScanArtifacts.licence_coverage: Option<&str>` → the three document-annotation writers. It has a parity extractor in each format (`SymmetricEqual`).

## R8. Homebrew formula licences

**Measured.** 174 kegs. 169 declare `license` in `.brew/<formula>.rb`:
- 136 plain strings;
- 17 single-line `any_of`/`all_of` lists;
- 13 multi-line lists nesting `{ any_of: [...] }`, `{ all_of: [...] }` and bare `any_of: [...]`, with trailing `#` comments;
- 3 written `"<id>" => { with: "<exception>" }`.

The receipt the reader parses has no licence key.

**Decision.** In `brew.rs`, `receipt_to_entry`'s caller reads `<version_dir>/.brew/<formula>.rb` when present.
- **Finding the stanza.** A tokenizer finds the first `license` keyword at the start of a line and reads one value: a balanced expression of strings, `any_of:`/`all_of:` keys, `[ ] { } , =>`, and `with:`, skipping `#` comments to end of line.
- **Grammar:**
  - `value := string | list_form | string "=>" "{" "with:" string "}"`;
  - `list_form := ("any_of:"|"all_of:") "[" item ("," item)* ","? "]"`;
  - `item := value | "{" list_form "}" | list_form`.
- **Anything else is `unsupported-form`:** a symbol (`:public_domain`), interpolation (`#{`), a method call, an identifier.
- **Only class-body stanzas are read.** A `license` that follows an unclosed `do` (such as `on_macos do`) is also `unsupported-form`. To tell, the tokenizer counts `do`/`end` depth: a `license` line is read only at the depth of the formula class body.
- **Building the expression.** `any_of` gives `OR` and `all_of` gives `AND`. Composite operands are parenthesised. `with:` gives `WITH`. The result goes through `SpdxExpression::try_canonical`. If that fails, the reason is `invalid-expression` and there is no licence.
- **Never evaluated** (Principle I).

## R9. The root for a TheRock install

**Measured.**
- `therock::read_manifest` emits TheRock (`pkg:github/rocm/therock@<commit>`, C258) and its submodules.
- Root selection has no TheRock rule. Spec 1543's `WorkspaceRoot` and milestone 1377's `NixEvaluatedPackage` both work the same way: a reader synthesizes or tags one component, and a rung in `select_root` picks it when it is the only one.
- When the operator names a root, `apply_main_module_drop_or_demote` keeps every main module and demotes it to a library (`waybill:demoted-from-main-module`, milestone 860). Milestone 077's drop no longer applies.
- Spec 1705's tests put the manifest at `opt/sdk/…` and `opt/waybill-fixture/…`, below their scan root.

**Decision.**
- **The component.** When the manifest's root-relative path is exactly `share/therock/therock_manifest.json` and `rocm_package_version` is present, `read_manifest` also emits `pkg:generic/rocm@<rocm_package_version>`, named `rocm`, with:
  - C55 `therock-manifest`, and C40 `waybill:component-role` = `main-module`. With an operator-named root it is kept and demoted to a library under that root, as every main module is (FR-014). The fixture repository's SDK measurement passes `--root-name`, so it will show `rocm` as a demoted library;
  - the internal key `waybill:therock-release-root` (not emitted);
  - `therock::join::SOURCE_VCS_KEY` set to `["git+https://github.com/ROCm/TheRock@<commit>"]`. That internal key is a JSON array of strings, and `scan_fs/mod.rs` already turns each entry into a native `vcs` external reference;
  - a dependency on TheRock's PURL.
- **The rung.** A new rung in `select_root`, after `NixEvaluatedPackage` and before `WorkspaceRoot`: exactly one component tagged → `RootSelectionHeuristic::TheRockRelease`, name `therock-release`, confidence 0.95. Like the workspace-root rung, it is a "told" subject, so spec 1695's withdrawal never applies to it: a manifest at the scan root describes the whole tree.
- **No manifest at the scan root**, or no `rocm_package_version`: no `rocm` component, and nothing changes (FR-014). Spec 1705's tests are therefore predicted unchanged.

**Rejected.** Synthesizing the root inside `select_root`: the root has a dependency and a `vcs` reference, which only components carry.

## R10. The BSI mapping (US4)

**Measured.** TR-03183-2 v2.1.0:
- §3.2.8 defines original, distribution and effective licences.
- §8.1.13 says to map them onto the formats' declared and concluded fields without violating those fields' definitions.
- §8.2's tables map *distribution licences* (Table 3, required) to CycloneDX `acknowledgement: "concluded"` / SPDX 3 `hasConcludedLicense`, and *original licences* (Table 5) to `declared` / `hasDeclaredLicense`.

On waybill's side, `ResolvedComponent.concluded_licenses` is filled by ClearlyDefined enrichment or `--conclude-licenses` (an operator assertion, annotated `waybill:license-concluded-source`).

**Decision.** A "Licences and BSI TR-03183-2" subsection in `docs/reference/sbom-format-mapping.md`'s BSI section (spec 1712). It gives the mapping, says this feature's licences are declared (original), names `--conclude-licenses` as the way to distribution licences, and says the profile does not conclude (clarification 2). The CISA coverage row for licence gets the SDK share.

## R11. Predictions to make before running (FR-018)

| Target | Prediction to record |
|---|---|
| SDK | Per directory: attached (with PURL), or a reason (`measurements/attribution_predict.py`). Per attached file: header id, DEP-5 ids or text. C264 contents. Root `pkg:generic/rocm@7.14.0a20260612`. Sizes are measured, not predicted (SC-006). |
| Corpus | 0 goldens change. Only `image-postgres16` has `share/doc`, and every such file there is dpkg-claimed. No golden has a `.brew` source or a TheRock manifest at its root, and every target names its root. |
| Committed baselines | 0 change. No fixture has a `share/doc` file, a `.brew/*.rb` or a TheRock manifest at its scan root (grepped). Spec 1705's two TheRock tests have the manifest below the scan root. Homebrew tests build kegs without `.brew/`. |
| Homebrew host | Measured with this Mac's kegs: per-form counts equal `homebrew_census.txt`, and 0 `unsupported-form` among the 169 declarations. |

## R13. Shipped packages and transitive scope (found at T023)

**Measured** on the SDK after US3:
- With `rocm` as the document's root, spec 1269's transitive scope pass gained a root for the `generic` ecosystem, so it propagated there for the first time. It marked `amd_smi@26.5.0.99999` development. Its only path from `rocm` runs through `amd_smi_example`, an example project marked development: `rocm` → `pkg:pypi/amdsmi` → `amd_smi_example` → `amd_smi`.
- `amd_smi`'s own `.so` files depend on it (spec 1705), but those edges are not traversed by the pass.
- With `--root-name`, the `generic` ecosystem has no root seed and the pass skips it (FR-012 of spec 1269).
- **Base already mislabelled five shipped libraries.** Both base scans, with and without a named root, marked `rocdecode`, `rocjpeg`, `rocprofiler-register`, `rocprofiler-sdk-rocattach` and `rocprofiler-sdk-roctx` `test` (transitive), although their libraries ship.

**Decision (user, clarification).** A package that a runtime file component depends on is immune. `scope_propagation::shipped_packages` seeds Phase A with those targets, whatever the edge's provenance, and counts them as `immune_by_shipped_files`. A test-scoped file protects nothing.

**Result on the SDK:** the six packages are `required`, and no other component's scope differs from either base. The log reads `immune_by_shipped_files=6 … assigned=3`.

## R12. Agent context

`update-agent-context.sh` is not run. CLAUDE.md "Recent Changes" is written by hand at close-out.
