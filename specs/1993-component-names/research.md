# Research: component names (spec 1993)

Main `24eb73c`. Code locations were read at plan time (three read-only agents, spot-checked); measurements are in `measurements/`.

## Decisions taken at plan time

Two of the spec's defaults were overturned by plan-time evidence and decided by the user (2026-12-23):

- **A4 (pip package URLs): PEP 503 in the package URL.** The current type definition (`purl-spec` `types/pypi-definition.json`) says: "The name shall be lowercase." and "Replace runs of consecutive dash '-', underscore '_', or dot '.' characters with a single dash '-'". packageurl-python 0.17.6 (the newest that installs on Python 3.9) and the Rust `packageurl` crate 0.3.0 still keep dots (measured: `zope.interface` → `pkg:pypi/zope.interface`, `a..b__c` → `pkg:pypi/a..b--c`). waybill followed the reference implementation (SC-004 of the spec that wrote `normalize_pypi_name_for_purl`); it now follows the type definition (Principle V).
- **A3 (gem platform variants): one component per gem version, its platforms listed.** Spec 1970 left platform out of gem identities so that a platform `.gem` merges with its installed copy (`package_archive/gem.rs:6-8`; pinned by `tests/package_archives.rs:392`, `s1970_us1_a_platform_gem_is_the_same_package`). A qualifier on the lockfile alone would split one package into two identities. So `ffi (1.17.2)`, `ffi (1.17.2-arm64-darwin)` and `ffi (1.17.2-x86_64-linux)` are one component, `pkg:gem/ffi@1.17.2`, carrying the platforms. #1211's done-when ("the platform in a purl qualifier") is amended accordingly.

## R1. A templated image reference (#2109, FR-003)

**Today:** `helm.rs` `classify_image_ref` (846-860) replaces each `{{ … }}` with `__PLACEHOLDER_N__` (`ImageRefKind::TemplatePlaceholder`). `components_to_package_db_entries` (1055-1068) builds `pkg:generic/<slug>` (`:` and `/` mapped to `_`, 1087-1103), with C289 `waybill:image-ref-raw` and C290 `waybill:image-ref-unresolved`. Entries are emitted per occurrence, and same-shape references share a package URL, so the deduplicator merges them. Helm adds no edge: the root reaches them as graph tops (`root_edges.rs` 51-54, 89-121). Both the unrendered walk (`collect_image_refs_recursive`, 976) and the render path (`extract_image_refs_rendered`, 169) call `classify_image_ref`.

**Decision:** a templated reference is no component. It is a C341 record, `{file: <template path>, declaration: <raw reference>, reason: "helm-image-templated"}`, through a new `UnnamedReason::HelmImageTemplated` whose `unread_reader()` is `helm`. That reuses the whole C341 → C105 `declarations-unread: N helm` → C104 `partial` path (`identity_records.rs` 21-98; `graph_completeness/mod.rs` 615-635) and the CycloneDX compositions that read it (`compositions.rs` 191, 414; its reader-to-ecosystem map at ~366 gains `helm`, to confirm).

**Rationale:** C341 is the document's existing list of declarations that could not be named, and C105 already counts them per reader. Two same-shape references are two records, so neither is lost. C341 records are sorted and de-duplicated (`identity_records.rs` 119-146, 207-209, verified at analyze time), so the same text in the same template file is one record.

**Which compositions degrade (decided at analyze time, reversed at implement time):** the plan mapped the reader `helm` to the `helm`, `docker` and `oci` compositions in `compositions.rs`. Mutation H9 (T035) removed that mapping and no test failed, and a scan of all four helm trees with it removed gave byte-identical documents. The reason: only the helm reader builds `pkg:docker` or `pkg:oci` package URLs in a scan, all at the design tier, so those compositions are already `unknown`, and the mapping cannot change a document. It was removed rather than kept unobservable; `compositions.rs` is main's. T007 still asserts that neither the helm nor the docker composition says `complete`.

**Consequences:** C289 and C290 are no longer written (marked "not written since spec 1993" in the mapping, as C58 is). The hazard the agent found stays harmless: a name holding `{{` would be set aside by `pass:template-manifests` (`templates.rs` 62, 97), but no entry is built at all.

**Alternatives:** a name from the literal parts (guesses an identity); substituting `values.yaml` defaults (that is rendering, `--helm-render`'s job).

## R2. A chart dependency without `version`, and per-entry tolerance (#2107, FR-001, FR-002)

**Measured:** Helm 4.3.2 accepts it. `helm show chart` and `helm dependency list` load the chart and list `waybill-fixture-nover` with an empty version, and `helm lint` reports nothing about it (`measurements/helm-accepts.md`). The spec's A2 inference is now a measurement.

**Today:** `ChartDep { name: String, version: String, … }` (238-254) is required, so `serde_yaml::from_str::<ChartMetadata>` (570) fails the whole chart; `finalize` (538-551) records `CatalogError::recoverable(UnreadableInput)`, and `dispatch.rs` (392-401) drops all helm output and records `cataloger-failed: helm` for helm, docker and oci. `ChartLock` reuses `ChartDep`, so a lock entry without `version` fails the lock (a WARN, falling back to Chart.yaml, 586-595).

**Decision:**
- `ChartMetadata.dependencies` is read as `Vec<serde_yaml::Value>` and each entry deserialized on its own into `ChartDep`, whose `version` becomes `Option<String>` (`#[serde(default)]`).
- An entry that still fails (no `name`, wrong types) is a C341 record with a new `UnnamedReason::HelmDependencyUnreadable` (`unread_reader` `helm`), and the rest of the chart is read.
- A dependency without `version` is `pkg:helm/<host>/<name>` with an empty version and **no** requirement range: `exact(Grammar::Helm, "")` returns `None` (`version_requirement.rs` 33-36), so the 1029-1035 branch must not store `[""]` as `requirement_ranges` (it is emitted as `waybill:requirement-ranges` `[""]` otherwise: `cyclonedx/builder.rs` 1235-1238).
- The chart-level `name` and `version` stay required: `helm-no-name-after` (`tests/last_four_readers.rs` 608-613) is unchanged.
- `Chart.lock` matching is by name and repository only (`resolve_chart_dep`, 612-621), so a versionless dependency still takes a lock entry's version when one exists.

## R3. Gem platform variants (#1211, FR-004, FR-005)

**Bundler's rule (measured):** `Bundler::LockfileParser`'s `NAME_VERSION` (bundler 1.17.2, `lockfile_parser.rb` 181-188) takes the version as `[^-]*` (everything before the first `-`) and the platform as the rest. Parsed over `gem-platform` and a lock with `x86_64-linux-musl`, `universal-darwin-23`, `java`, `1.0.0.pre.1` and `1.0.0.rc2-x64-mingw-ucrt`: every version is the part before the first `-`; a prerelease uses dots, never `-`. `Gem::Platform.new` then rewrites some platforms (this RubyGems reads `x86_64-linux-musl` as `x86_64-linux`, `x64-mingw-ucrt` as `x64-unknown`), so the platform is recorded as the lockfile writes it, not normalised (`measurements/bundler-split.md`).

**Today:** `parse_spec_line` (gem.rs 579-604) keeps the whole parenthesised text as the version. Each variant is its own spec, and the resolver's lock-scoped and flat indexes keep the last entry inserted for a name (`scan_fs/mod.rs` 851-920, `HashMap::insert`), so a dependent's bare-name edge lands on the last variant. `classify_orphans` (`orphan_reason.rs` 664-695) calls the others `dead-lockfile-entry` (a reachable sibling of the same versionless identity, from `Gemfile.lock`), and the unreachable `gem` components then trigger `multi-ecosystem-partial-root: gem` (`graph_completeness/mod.rs` 347-371). `PLATFORMS` is read nowhere.

**Decision:**
- `parse_spec_line` splits the parenthesised text at the first `-`: version before, platform after.
- Specs with the same name and version from one lockfile are one entry, the platforms collected in lock order (`ruby` for a line without one); its `depends` are the union of the variants' children.
- A new per-component property, `waybill:gem-platforms` (a JSON array of the lockfile's platform strings, written only when a gem has a non-`ruby` variant), records them: a new mapping row with its parity extractors.
- With one component per name and version, the bare-name edge resolves to it, and no variant is left to be called dead.

**Reach (measured, base binary):** ruby-rails has 32 variant components across 8 gems (`ffi`, `google-protobuf`, `nokogiri`, `pg`, `sass-embedded`, `sqlite3`, `tailwindcss-ruby`, `thruster`), matching the 32 such lines of its `Gemfile.lock`; 4 nokogiri components are `dead-lockfile-entry` (`measurements/baselines.md`).

## R4. pip names (#1781, FR-006, FR-007)

**Today:**
- Every pip-family reader keeps `e.name` as written (uv.lock `uv_lock.rs` 647/878, pyproject `pip/mod.rs` 1455/1508, requirements `requirements_txt.rs` 1052/718, poetry, Pipfile, dist-info, Pants); only the package URL is normalised, by `normalize_pypi_name_for_purl` (`pip/mod.rs` 104: lowercase, `_` → `-`, dots kept).
- A pyproject declaration is covered by a lock entry only when the raw names are equal (`covered_names`, `pip/mod.rs` 447-456; `covered_only_by_scoped_requirements`, 699), so `Waybill_Fixture_Mixed` and `waybill.fixture.dotted` become `@unresolved` entries.
- requirements.txt entries merge with lock entries by exact package URL (`merge_without_override`, 704-746), so `Waybill_Fixture_Mixed==2.1` merges (its URL is already `waybill-fixture-mixed`) and `waybill.fixture.dotted==5.0` does not. The scan-level deduplicator keys pypi the same way (`deduplicator.rs` 298-299, spec 1613 R10: "case and `_` fold, `.` does not").
- The generic resolver already matches pypi names by full PEP 503 (`scan_fs/mod.rs` `case_rule` 2473-2479 → `CaseRule::Pep503`, 2489-2510), which is why the app's edges reach the locked components even while the twins exist.
- The reason `declared in pyproject.toml; no uv.lock / poetry.lock / Pipfile.lock fallback` (`MANIFEST_UNRESOLVED_REASON`, 1351) is set whenever the declaration has no `==` pin (1480-1484); it never checks for a lockfile.
- SC-004 is spec 002's (`specs/002-python-npm-ecosystem/spec.md:220`): round-trip through the reference implementation byte for byte. `docs/ecosystems.md` (2203-2204, 2349-2350) and `docs/reference/purl-casing.md` (62-64) already describe the name as PEP 503, which the code was not.

**Decision (user, 2026-12-23):**
- `normalize_pypi_name_for_purl` becomes full PEP 503: lowercase, and each run of `-`, `_` and `.` one `-`. Every pypi package URL the static readers build goes through it, so the package-URL merge (`merge_without_override`) and the deduplicator then agree with the resolver. `component.name` keeps the declared spelling, as today.
- `covered_names` and `covered_only_by_scoped_requirements` compare PEP 503 names.
- The resolvers that mint pypi package URLs by other rules (`resolve/resolvers/cache_probe/pypi.rs` 25: dots to `-` without collapsing runs; `resolve/resolvers/pypi.rs` 111 and `resolve/url_resolver.rs` 118: `-` and `.` to `_`) call the same function, if they build package URLs and not file names (to confirm per site at implement time; a file-name use is left alone).
- The unresolved reason names what is true: with a lockfile beside the manifest that does not lock the name, `declared in pyproject.toml; not in <lockfile>`; with none, today's string. Both are added to `tests/unresolved_reason_universal.rs`'s locked strings.
- Spec 002's SC-004 is superseded for pypi names, recorded in the spec note and in `docs/reference/purl-casing.md`.

**T022 verdicts (implement time):**
- `resolve/resolvers/cache_probe/pypi.rs` 25: builds a package URL (lowercase, `_`/`.` to `-`, runs not collapsed) → `normalize_pypi_name_for_purl`.
- `resolve/resolvers/pypi.rs` 111 and `resolve/url_resolver.rs` 118: build package URLs, writing `_` for `-` and `.` (contrary to PEP 503's `-`) → `normalize_pypi_name_for_purl`. No test or fixture pinned an underscored pypi package URL.
- `nix/closure/ecosystem_identity.rs` 382: already calls `normalize_pypi_name_for_purl`; follows it.
- `enrich/deps_dev_graph.rs` 374 and `resolve/hash_resolver.rs` 156: build package URLs from the name deps.dev returns; whether deps.dev returns PEP 503 names was not measured, so both go through `normalize_pypi_name_for_purl` (an identity on a name already in that form).

**Tests that change:** the unit tests pinning dots (`pip/mod.rs` 2085-2105); `pants_pex_reader.rs:997` keeps passing (the resolver was already PEP 503). In the external fixtures, `transitive_parity/pip_poetry` matches by PEP 503 already (its 100 edges are unchanged; to confirm). No golden under `tests/` holds a dotted, underscored or upper-case pypi package URL (the agent's census of every `pkg:pypi/` string).

**Reach (measured, base binary):** pants-backend-ai has 3 PEP 503 twins and the dotted main module `backend.ai`; python-pytorch has `sphinxcontrib.katex`. No corpus golden is affected.

## R5. An archive's main module (#1829, FR-008)

**Today:** `archive/mod.rs::level` numbers each extraction directory (`state.next_dir += 1`, 213-214), scans it as its own root (`ScanRequest::for_member`, `scan_fs/mod.rs` 329-341, `scan_target_name: None`), then merges the result through `merge::Mount { root, rel, scratch }` (merge.rs), which rewrites paths (`!`-joined) but never package URLs. So `build_gem_application_main_module_entry` (gem.rs 1866-1890) only ever sees `<scratch>/<n>`. The edge `1 -> 2` between two archives' modules is spec 1972 FR-008's root-to-main-module edge (`graph_completeness/mod.rs` 880-908), once one is chosen as subject.

**Other readers that name a main module after its directory**, all of which run inside an archive scan: cocoapods (667-674), elixir (1072-1078), erlang (1402-1409), kotlin_dsl (435-442), gradle `project_coords` (static_parser.rs 511), npm's nameless `package.json` beside a lockfile (`npm/mod.rs` 754-880) and scala's sbt root (always the directory name, scala.rs 1217-1221).

**Decision:** the member scan carries the archive's name. `ScanRequest::for_member` gains the outermost archive's file name, stripped of its archive extensions (`.gem`, `.tar.gz`, `.tgz`, `.zip`, …), and a helper `project_dir_name(dir, scan_root, request)` returns it when `dir` is the member scan's root, else the directory's basename. Every reader above names its directory-named module through that helper. For a source tarball or zip (not a `.gem`), when the reader has no version, the stem is split at the last `-` that is followed by a digit: `waybill-fixture-a-1.0.0` → `waybill-fixture-a` 1.0.0; `waybill-fixture-0-0.1.0` → `waybill-fixture-0` 0.1.0; `x-1.0-rc1` → `x` 1.0-rc1; `waybill-fixture-app` → no version (spec FR-008). This is not Bundler's rule, which splits a lockfile line at the *first* `-` (R3); a tarball name has no such convention, and the last digit-led part keeps names with digits whole. A `.gem` name is not split: an opened `.gem` is one whose metadata could not be read, and its file name carries a platform after the version.

**Same-named archives (measured at analyze time, main):** two `Gemfile` applications at `x/app` and `y/app` give one `pkg:generic/app@0.0.0-unknown` with `source-files` `["x/app"]`: same-named projects merge and the second's evidence is lost. Archive modules named after same-named archives in different directories inherit that behaviour; the loss predates this spec and is drafted as a follow-up (T032).

**Rationale:** the name is set where the reader builds the module, so package URLs, bom-refs and relationships agree from the start; a post-merge rename would have to rewrite all three in `Mount::component`.

**Alternatives:** rename in `merge.rs` (rewrites relationships too); no module for a bare `Gemfile` inside a `.gem` (loses its declarations); no module inside any archive.

**Tests that hold:** `tests/archives.rs:530` asserts the source-files string, not the name; `tests/package_archives.rs` (spec 1970) asserts no `@0.0.0-unknown` gem module for a readable `.gem`, which is unchanged (a readable `.gem` is claimed and never opened, `binary/discover.rs` 192).

## R6. The two helm observations (FR-010)

- **`source-files` `[""]`:** the dependency arm passes `String::new()` as `source_path` (helm.rs 1050); `HelmComponent::ChartDep` has no source field (333-340). It gains one: `Chart.yaml`, or `Chart.lock` when the lock gave the version.
- **The reason string:** `build_helm_entry` (1135-1140) sets `unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable` on every helm entry, the chart and every image included, on both render paths. Each kind gets its own: a chart dependency keeps it; the chart itself and a literal template image get a reason naming what they are (`helm chart; no rendered manifest`, `template image reference; unrendered`), and a rendered image says it was rendered. `tests/unresolved_reason_universal.rs` (67-70) pins the current string and changes with it.

## R7. Predictions' population

- **Corpus goldens:** none holds any affected shape (`measurements/specify-time.md`). Predicted unchanged, except that a PEP 503 package URL changes any dotted or multi-separator pypi name: none in the goldens (the same census).
- **Quality targets (base binary, harness invocation, `measurements/baselines.md`):**
  - ruby-rails: 32 gem variant components fold into 8; 4 `dead-lockfile-entry` go; edges re-pointed.
  - pants-backend-ai: 3 PEP 503 twins (`backend.ai-krunner-alpine`, `backend.ai-krunner-static-gnu`, `ruamel.yaml` from `requirements.txt` beside their lock entries) merge; `pkg:pypi/backend.ai@0.0.0-unknown` becomes `backend-ai`.
  - python-pytorch: `sphinxcontrib.katex` becomes `sphinxcontrib-katex`.
  - cpp-mongo: its 10 `@unresolved` pypi components have no lock entry; they stay, and only their reason may change (FR-007).
  - No helm chart and no archive module in any target.
- **Suite:** the helm goldens in `tests/fixtures/last_four_readers/` (`helm-chart`, `-subcharts`, `-render`, `-in-tar` hold `__PLACEHOLDER_`; every helm golden holds the reason string), `declared_document_rows/archive-members/o.*`, `post_move_reader_fixes/failing-reader.*`, and the pip and gem tests listed per story in `measurements/predictions.md` (T005).
