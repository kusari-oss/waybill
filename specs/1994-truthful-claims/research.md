# Research: truthful claims and flags (spec 1994)

Main `ce8275e`. Code read at plan time (one read-only agent at specify time, spot-checked, and the plan's own reading); measurements in `measurements/`.

## R1. A partial loss (#1864; FR-001–FR-003; clarify Q1)

**Today:**
- `CatalogOutput` carries `known_gaps: Vec<(KnownGap, PathBuf)>` (`catalog/mod.rs` 305), set by `with_known_gap` (382-385). The doc comment there names #1864 as the missing case.
- `KnownGap` is a newtype over `Reason` (457-466) with one constant, `UNSUPPORTED_LOCKFILE_VERSION`.
- The dispatcher (`dispatch.rs` 385-387) turns each gap into a `CatalogFailure` and keeps the output.
- `failures::wire` sorts and de-duplicates C255's records (`failures.rs` 60-88). `Loss::of` (110-120) maps each `Reason` to `KnownGap`, `Failure`, `InputUnavailable`, `Chosen` or `InputChosen`.
- `apply_cataloger_failures` (`graph_completeness/mod.rs` 552-600) gives each loss its C105 code and C104 value. The CycloneDX compositions read those codes (`compositions.rs` 217, 431) and lower the root's claim (`root_loss`, 252-265).

**Decision:**
- **The new outcome.** A `PartialLoss` newtype over `Reason`, beside `KnownGap`, with four constants and four new `Reason` variants:

  | Constant | Wire value |
  |---|---|
  | `UNREADABLE_ENTRY` | `unreadable-entry` |
  | `ITERATION_INCOMPLETE` | `iteration-incomplete` |
  | `WAL_UNREAD` | `wal-unread` |
  | `RENDER_FAILED` | `render-failed` |
- **The channel.** `CatalogOutput::with_partial_loss(loss, file)` (repeatable) and a `partial_losses` list, which the dispatcher records as it records known gaps.
- **Its loss kind.** `Loss::of` maps the four new reasons to a new `Loss::Partial`.
- **C104 and C105.** `apply_cataloger_failures` pushes `ReasonCode::CatalogerInputPartial { catalogers, ecosystems }`, rendered `cataloger-input-partial: <catalogers>`, and lowers a `complete` C104 to `partial`.
- **Compositions.** They name the code explicitly, both in the inventory signal and in `degraded_ecosystems`; the `_` arm would drop it silently (#892). A partial loss lowers the root's claim to `incomplete`, as a known gap does.

**Where each reader returns its losses:**

| Reader | Loss | Reason | File recorded |
|---|---|---|---|
| rpm `iter_rpmdb` (`rpm.rs` 208-322) | the iteration budget (289-302) | `iteration-incomplete` | `rpmdb.sqlite` |
| rpm `iter_rpmdb` | an iteration error (303-310) | `iteration-incomplete` | `rpmdb.sqlite` |
| rpm `iter_rpmdb` | a **non-empty** `-wal` file (246-266) | `wal-unread` | the `-wal` file |
| Homebrew | a skipped formula or cask (`brew.rs` 427-544) | `unreadable-entry` | the receipt or cask file |
| Homebrew | an unreadable `Cellar/` (387-392) | `unreadable-entry` | the `Cellar/` directory |
| pacman | a skipped package (`alpm.rs` 436-461) | `unreadable-entry` | the `desc` file |
| helm | an unreadable `Chart.lock` (`helm.rs` 627-653) | `unreadable-entry` | `Chart.lock` |
| helm | an unreadable packaged subchart (779-799) | `unreadable-entry` | the `.tgz` |
| helm | a failed `--helm-render` (464-480) | `render-failed` | `Chart.yaml` |

- **How the losses travel.** Each reader's read function returns them with its entries (as `HelmRead` already returns its C341 records), and the cataloger's `finalize` turns them into `with_partial_loss`.
- **rpm's other consumers.** The database is opened by several (the probe's `rpm-wal` logs its WAL warning 14 times in one scan). Only the cataloger records, and C255's de-duplication makes one record per file.
- **A WAL file that is empty holds nothing unread**, so it records nothing (clarify, A2). `rpm-wal`'s tree gains a non-empty `-wal`. A second tree keeps the empty one, and records nothing.

**Testing:**
- **The rpm budget and iteration error.** No tree reaches them, so each is a unit test of `iter_rpmdb`'s result: the budget is injectable (a `Duration` parameter of the inner function, `ITERATION_BUDGET` for the cataloger), and the error comes from a corrupt page in a copy of the fixture database.
- **A failed render.** It uses the stub `helm` that `tests/helm_reader.rs` already writes (`write_stub_helm`, exit 1).

**Alternatives:**
- record in C255 only, leaving C104 as the graph decides (clarify Q1, not chosen);
- rpm only in this spec (not chosen).

## R2. A partly read manifest (#1339; FR-004; A1)

**Today:**
- The CycloneDX root claim (`compositions.rs` 498-503) is `complete` when `coverage.root_complete`: `root_lowered.is_none() && root_claim_complete(..) && !components.any(DependenciesUnread::Declarations)` (353-358).
- `DependenciesUnread` (`package_db/mod.rs` 335-346) is the internal mark of a component whose claim cannot be `complete`:
  - `List`: its own list was not read;
  - `Declarations`: a project whose declared dependencies the scan did not all emit.
- The hpack reader fills `HpackReadOutcome.partial` (`haskell/hpack.rs` 183; `haskell.rs` 1281-1297). That reaches C200 only. An *unreadable* manifest becomes `ReasonCode::ManifestUnread` (`graph_completeness/mod.rs` 736-748); a partial one marks nothing.

**Decision:**
- **The mark.** The project component (main module) whose `package.yaml` the reader read partly carries `DependenciesUnread::Declarations`. Its declared dependencies may not all be in the document, which is that variant's meaning. That lowers the root's claim (the `!any(Declarations)` term) and puts the project's ref in the group's `unread` list, so its own claim is `unknown`.
- **The C105 code.** A new `ReasonCode::ManifestPartial { counts: Vec<(ecosystem, n)> }`, rendered `manifest-partial: <n> haskell manifest(s) partly read`. Its count comes the way `hpack_unread`'s does (`cyclonedx/builder.rs` 769, `spdx/document.rs` 700, `spdx/v3_document.rs` 698), from a new `hpack_partial` count beside it.
- **C104.** The code lowers a `complete` C104 to `partial`, and the compositions name it explicitly (#892).

**Rationale:** both halves already exist for an unreadable manifest; a partly read one gets the same treatment, one step milder.

**Alternative rejected:** narrowing the claim's documented meaning to "every edge found is emitted" (the issue's option 3). A consumer reads the field, not the catalog.

## R3. The scan ambiguity (#1978; FR-008; A3)

**Today:**
- `opkg::SCAN_AMBIGUITY` (`opkg.rs` 403-461) is copied into `ScanDiagnostics::scan_ambiguities` (`package_db/mod.rs` 1940-1942, 646, 705-709), and nothing reads it afterwards.
- `docs/ecosystems.md:2884` says it is recorded.

**Decision:**
- A `DocumentFact` `SCAN_AMBIGUITY_DOC`, after helm's `EXTRACTION_MODE_DOC` (`helm.rs` 530-539):
  - key `waybill:scan-ambiguity`;
  - value the reason as the reader wrote it;
  - `Across::ParentOnly`, since it describes the scanned tree's layout.
- It is listed in `DECLARED_DOCUMENT_FACTS` (`catalog/facts.rs` 177+) and inserted in `read_all` beside helm's (`mod.rs` 2191).
- A catalog row, C347, with its parity extractors.
- The unused `ScanDiagnostics::scan_ambiguities` copy and `record_scan_ambiguity` go.

## R4. `--tier=source-and-binary` (#1982; FR-005; clarify Q3)

**Today:**
- `tier_matches` (`cli/scan_cmd.rs` 3465-3472) keeps `Source` only.
- `SbomTier` (`waybill-common` `vocab.rs` 241-251) has no `Binary`. `Analyzed` is set by the binary walker, Go binaries, Maven JAR/WAR, ipk, gem and crate archives, and therock.

**Decision:** `SourceAndBinary => tier == Some(Source) || tier == Some(Analyzed)`.

**Also changes:**
- the `TierMode` doc (115-119) and the `--tier` help (2259-2261);
- the pinned unit test `apply_tier_filter_source_and_binary_keeps_source_only` (`scan_cmd.rs` ~10009), which gets the new expectation;
- `tests/tier_filter_flag.rs:184`, whose comment names a renamed test, and which gains a binary in its tree;
- `tests/closure_tier_filter.rs:107`, unchanged: build-tier members are still dropped.

## R5. The `--split` fallback (#1876; FR-006, FR-010; A5)

**Today:**
- `split.rs` 1059-1073 (and the Pants branch, 1136-1145) returns `Ok(false)` for at most one root.
- `scan_cmd.rs` 5373-5414 then falls through to the normal emit (5484-5495), whose target is `plan.overrides.get(fmt).unwrap_or_else(|| artifact.relative_path)`: the default file name relative to the working directory. `--split` forbids `--output`, so there is no override.
- `docs/reference/split-modes.md:221` already says "single SBOM in `--output-dir`".

**Decision:** when `--split` was asked for and fell back, each format's target is `output_dir.join(default_filename)`, set before the emit and the plan collision check (3165-3173). No `split-manifest.json` is written.

**Tests:**
- `tests/scan_split_basic.rs:669` gains the assertion that the document is in the output directory and that nothing is in its working directory;
- `tests/split_modes.rs:216`'s `cdx_count <= 1` becomes `== 1`;
- `tests/project_discovery_scope.rs:321`, which documents the working-directory behaviour, is corrected.

After the change, a suite run leaves no `waybill.cdx.json` in the repository (FR-010). The stale ones at the repository root and in `waybill-cli/` are gitignored and are deleted locally.

## R6. `--include-legacy-rpmdb` (#1863; FR-007; clarify Q2)

**Today:**
- `main.rs` 283-293 declares `#[arg(long, global = true, env = "WAYBILL_INCLUDE_LEGACY_RPMDB")]`. The `env` binding makes the variable indistinguishable from the flag.
- `scan_cmd.rs` 3893-3901 warns once.
- The tests are `tests/last_four_readers.rs` 694-727; the docs are `cli-reference.md`, `configuration.md`, `quickstart.md`, `installation.md`, `ecosystems.md` and `architecture/scanning.md`.

**Decision:**
- **The flag.** It stays declared, `hide = true` and without `env`. Given on the command line, the command exits before scanning with `--include-legacy-rpmdb was removed: a Berkeley DB rpm database is not read; it is recorded in the document as a known gap (unsupported-database-format)`.
- **The variable.** It is read directly. When it is set, the scan warns `WAYBILL_INCLUDE_LEGACY_RPMDB is ignored: …` and proceeds.
- **The status.** The error exits 2, the CLI's usage-error status (to confirm against the exit statuses spec 1698 measured).
- **Tests and docs.** The three tests become: the flag errors, the variable warns and changes nothing, and the help no longer lists it. The docs drop it.

## R7. Predictions' population

- **Corpus goldens:** none affected (`measurements/specify-time.md`).
- **Quality targets (main `ce8275e`, harness invocation, 18 targets):** none holds a brew, alpm, opkg, helm or rpm component, a partly read hpack manifest or a C255 record, and none logs a partial-loss warning. The filter finds each in the probe's documents.
- **Bench (14 fixtures, spec 1993's head documents, the landed tree):** none.
- **Suite:** the tests named in R4–R6; the haskell tests over `defaults` (any golden carrying the root's `complete` claim beside a partial manifest); helm tests with an unreadable lock or subchart, or a failed render (`tests/helm_reader.rs` m203 fallbacks, `last_four_readers.rs` `a_partial_helm_loss_is_not_recorded`, whose name states today's behaviour); the brew, alpm and rpm reader tests that skip a bad entry; `scan_yocto_sysroot.rs` (absence on a clean tree, unchanged). T003 and T004 list them with file and line.
