# Research: truthful identities II (spec 1981)

Main at `37f369e`, 2026-12-19, `--offline`. Code findings come from three read-only surveys of the readers (Maven/vcpkg/conan; Gradle and graph completeness; Python) plus my own reading. Every claim used for a decision below was re-read or measured.

## Measurements taken at plan time

| # | What | Result |
|---|---|---|
| M1 | `uv.lock` + `requirements.txt` naming one git package (`fx/uvgit`) | Doubled: `pkg:generic/waybill-fixture-gitpkg@0.4.0` (uv.lock) beside `pkg:pypi/waybill-fixture-gitpkg?vcs_url=…` (requirements.txt). The registry requirement already reconciles to one `@1.2.0`, but cites only `uv.lock`. |
| M2 | A sibling Maven module declaring `org.waybill.fixture:waybill-fixture-core` with no version (`fx/maven-unknown`, explicit group) | `waybill-fixture-core@unknown` stays a second component beside `@1.4.0-SNAPSHOT`. Group expansion does not merge it: a separate defect (managed-version resolution), recorded as a follow-up. |
| M3 | Two dependencies `org.waybill.fixture.alpha:waybill-fixture-common:2.0.0` and `org.waybill.fixture.beta:…:2.0.0` (`fx/maven-dedup`) | One component (alpha). Beta is dropped. Folded into this spec (plan session, FR-003a). |
| M4 | Corpus inputs (25 public-corpus trees, 7 quality-corpus trees; `rg` positive control: 16 `pom.xml` found) | No POM puts `${` in a dependency `<groupId>`. No `vcpkg.json`, `conanfile.*` or `conan.lock`. The 2 `uv.lock` files (flask) have no git source. 4 `build.gradle` (pytorch Android) use `'g:a:' + rootProject.x` concatenation and `project(':x')`. 4 trees declare `python_requirements`. |
| M5 | pytorch Android Gradle subtree scanned | Only `host/`'s literal declarations are read; the concatenated ones are not, silently. |
| M6 | example-django (`7da716ff`): requirements vs its resolve lock | 13 requirements, all 13 locked, 12 unpinned → 12 predicted merges. The committed golden shows exactly 12 names emitted unversioned and versioned. The pinned `mypy@1.18.1` already cites both files. |
| M7 | conan-project-medium (`891f6342`) | Lock format `0.5`, 35 `requires` + 3 `build_requires`; the recipe names 32 + 3. The perf baseline records `component_count: 38`; `xtask bench` reports it but never compares it, so no gate. |
| M8 | Goldens pinning `no uv.lock / poetry.lock fallback` | haskell-language-server (4 components), pants-example-django (12, removed by merging), `wildcard_pins_note_os` (5), `cataloger_documents/pip.json`, and `tests/unresolved_reason_universal.rs`. |

## R1. Maven: expand a dependency's group and artifact as its version

**Decision**:
- **`pom_dep_to_entry`:** pass `dep.group_id` and `dep.artifact_id` through `resolve_maven_property` (self, then `<parent>` for `project.groupId`), as `dep.version` already is.
- **The same resolution everywhere a dependency's coordinate is used:**
  - the M2 hash probe;
  - the main module's `depends` (`maven.rs:4417`);
  - JAR-embedded keys (3697);
  - the effective POM's managed map, keyed on resolved values (1326);
  - `resolve_with_properties` (`resolve_dep_group`), which gains the same parent fallback (1279).
- **A coordinate still holding `${`:**
  - It is not emitted. It becomes a C341 record (reason `maven-placeholder-unresolved`) and counts as one unread maven declaration (R6).
  - `pom.properties` (1509–1539) gets the same guard on group and artifact.
- **The enrichment key builder** (`enrich/request_key.rs:57`) refuses a name or namespace containing `${`, as defence in depth for every ecosystem.

**Why**: today three resolvers disagree. `resolve_maven_property` has the parent fallback, `resolve_with_properties` does not, and `pom_dep_to_entry` uses neither for the group. One rule for all three closes #2070 and the BFS seed miss together. The placeholder reached deps.dev because `request_key` refuses only placeholder *versions*.

**Alternatives considered**: expanding only in `pom_dep_to_entry`. Rejected: the BFS seed and managed lookup would still miss, and `depends` would name a placeholder edge target.

**Changed at implement time**:
- **JAR-embedded keys (3697) are unchanged.** They come from a JAR's `pom.properties`, which Maven writes with resolved values. The `pom.properties` guard (`parse_pom_properties` rejects `${` in group or artifact) covers the case where one does not.
- **`resolve_with_properties` keeps its signature.** Every call passes `effective_self_coord(doc)` instead, which gives the parent's group when the POM declares none, and the POM's own artifact for `${project.artifactId}`.
- **The BFS seed** also needed the artifact expanded (`resolve_dep_artifact`): `${project.artifactId}-api` still reached a purl through the seed's raw artifact.

**Follow-ups recorded, not fixed**:
- the `@unknown` sibling copy (M2);
- `<plugin>` and `<profile>` dependencies captured as ordinary dependencies (`parse_pom_xml` routes any `<dependency>` outside `dependencyManagement`);
- composer and dart ranges inside purls.

## R2. Dedup and reconciliation respect the purl namespace

**Decision**: add `component.purl.namespace()` to the deduplicator's key (`resolve/deduplicator.rs:241`) and to the design/source reconciler's `MatchKey` (`resolve/reconciler.rs:326`).

**Why**: both key on `name`, which is the artifactId for Maven, so two groups' artifacts merge (M3). Adding the namespace cannot split components that share a purl, since equal purls have equal namespaces. It can only split components that differ in namespace, which is the defect.

**Risk to measure**: a package one reader emits with a namespace and another without (e.g. `pkg:deb/debian/x` and `pkg:deb/x`) would stop merging. Before and after, `scripts/corpus-diff-local.sh` shows every such case. `image-postgres16` (deb) is the target to watch. Any split there is explained individually before the PR.

## R3. vcpkg: a floor is a range

**Decision**:
- **Floor only:** `version>=` with no override → version empty, `requirement_ranges = [">=<floor>"]`, tier `Design` (`vcpkg.rs:366–382`, `build_entry` 449–492).
- **Unchanged:** an `overrides` pin still wins, and the overlay-port path is unchanged.
- **The unit test** `detailed_dependency_with_version_ge_emits_version` becomes `…_is_versionless_with_floor_range`.

**Why design tier**: haskell's versionless declarations (`haskell.rs:2769–2793`) set the precedent, and it makes graph completeness `partial` through the existing classifier (R6, A2 revised). The classifier fires for a design-tier component with no source-tier copy (`graph_completeness/mod.rs:749–793`).

## R4. conan: read `conan.lock`

**Decision**:
- **Registration:** add `**/conan.lock` to the reader's globs (`conan.rs:94`). Group by directory: a recipe with or without a lock beside it, or a lock alone.
- **Lock (`"version": "0.5"`):**
  - Each entry of `requires`, `build_requires` and `python_requires` is `name/version[@user/channel]#rrev[%timestamp]`.
  - It becomes a source-tier component. Its purl comes from `Purl::from_parts("conan", name, Some(version), qualifiers)`, where the qualifiers are `rrev`, plus `user` and `channel` when present (purl-spec conan type). The timestamp is dropped.
  - Scope: `requires` → runtime; `build_requires` and `python_requires` → build.
- **Recipe and lock together:**
  - A recipe entry whose name the lock has → the lock's entry, with the recipe in `extra_source_paths` (the `pip::merge_without_override` pattern).
  - A recipe entry the lock lacks → kept as the recipe gives it (stale lock), and logged.
- **Recipe alone:**
  - Every entry is design tier, so completeness is `partial` (FR-007).
  - A range token (`[…]`) → versionless, with `requirement_ranges = [token]`.
- **Other lock formats:** not read. Logged, a C341 record (`conan-lock-unsupported`), one unread conan declaration, and the recipe is read alone.

**Why**:
- **No `lock_scope::first_in_lockfile` replacement:** composer and dart replace the manifest with the lock and cite only the lock (`composer.rs:329–387`), but FR-004 wants both cited.
- **No fatal error:** Cargo's unsupported lock version is a fatal cataloger error (C255), but FR-004a wants the recipe read.

**Follow-up**: `conanfile.py` list syntax drops a range containing a space (the token regex at `conan.rs:258` excludes whitespace). Recorded.

## R5. Gradle: map literals, the parenthesised form, and unread notations

**Decision**:
1. **`variables.rs`:** inside `ext { }`, read `name = [k: "v", k2: 'v2', …]` (single level; values may contain `$`) into definitions `name.k`. Lookups of `name.k` and `name['k']` go through the existing layers (own file, project `gradle.properties`, root `gradle.properties`, root build files).
2. **`static_parser.rs`:**
   - Accept `config("g:a:v")` as well as `config 'g:a:v'`.
   - Accept a comma-separated list of arguments after a configuration name, each a quoted coordinate or a map reference.
   - A map reference resolves to its string, which then goes through the existing split-and-expand path.
3. **Unread arguments:** any other argument after a configuration name (concatenation, method calls, bare variables) is not read. It becomes a C341 record (reason `gradle-notation-unread`, declaration text), and counts as one unread gradle declaration.
   - `project(…)`, `files(…)`, `fileTree(…)`, `platform(…)` and `enforcedPlatform(…)` are not dependencies on external coordinates, so they are not counted.
   - Records are kept only when the static tier produced the project's components; the cache and subprocess tiers return none today (`cache_reader.rs:500`, `subprocess.rs:687`), and they read the real graph.
4. **The log** names `--gradle-resolve` when any are unread.

**Changed at implement time** (T029's hand count on operatorfabric-core): a quoted `g:a` with no version had been skipped silently too, on main and in the first cut. It names a package whose version a platform or plugin manages (Spring Boot's plugin, there), so it is emitted versionless, design tier, with the static reader's existing reason, as the Maven reader emits a `<dependency>` without `<version>`. Map notation without `version:` takes the same path. An empty group or artifact, or a string with no `:`, is recorded as `gradle-notation-unread`.

**Why**:
- Today only a quoted string after whitespace matches (`static_parser.rs:179`). Every other form is invisible, so not even counted (the module doc promises a warn-and-skip that no code does).
- `implementation("g:a:v")` is a common Groovy form and was silently dropped too.
- The concatenation form (pytorch, M5) is counted rather than read: reading arbitrary Groovy expressions is out of scope.

**Not in scope**: the Kotlin DSL reader (`kotlin_dsl/`), which logs and drops its own unresolved declarations (`build_script.rs:301`). Recorded as a follow-up.

## R6. The unread count reaches graph completeness

**Decision**:
- **A new reason code** `ReasonCode::DeclarationsUnread { counts: Vec<(String, usize)> }`, rendered `declarations-unread: 3 gradle, 1 maven` (ecosystems sorted).
- **Channel:** a parameter `unread_declarations: &[(&str, usize)]` beside `unread_manifests` in `compute_graph_completeness` (`graph_completeness/mod.rs:216`). It is built at the three emitter call sites (`cyclonedx/builder.rs:761`, `spdx/document.rs:692`, `spdx/v3_document.rs:676`) by counting the C341 records whose reason this spec defines, plus Gradle's existing `gradle-variable-unresolved`, which is the same class.
- **Value:** with any count it is `partial`; with an empty component set it is `unknown`, as `manifest-unread` does.
- **`compositions.rs`:** the exhaustive `inventory_signal` match must classify it, and does, as incomplete inventory for those ecosystems. `degraded_ecosystems` lists it explicitly.
- **Invariant:** `compositions_honesty.rs` gets the matching branch.

**Why this channel**: `manifest-unread` is the working precedent, a count from a document fact into the same function. Go's `go_graph_completeness_reason` is written and never read, so it is not a channel.

**Which C341 records count**:
- Only this spec's three reasons, plus `gradle-variable-unresolved`.
- pip's existing reasons (`path-not-a-project`, `path-outside-scan-root`, `url-not-a-distribution`) do not count. Counting them would change pip documents beyond this spec's predictions; recorded as a follow-up question.

**Documents to update**:
- the C105 row in `docs/reference/sbom-format-mapping.md`;
- the C341 row (new reason values);
- `docs/reference/reading-a-mikebom-sbom.md`;
- the CHANGELOG entry (the `project-discovery-scope` precedent).

## R7. Python: one identity for a named git package, and reconciliation

**Decision**:
- **Purls:**
  - The Pants lock's git branch (`pants/lockfile.rs:543–554`) gives `pkg:pypi/<normalised>@<version>?vcs_url=<artifact url>`.
  - uv's git branch (`uv_lock.rs:340–351`) gives `pkg:pypi/<normalised>@<version>?vcs_url=git+<url>@<rev>`. It now applies `normalize_pypi_name_for_purl`, which uv's generic purl skipped.
  - The `waybill:source-type` and `waybill:source-url` annotations stay.
- **Reconciliation** happens in the design/source reconciler (`resolve/reconciler.rs`), where cross-reader merges already happen. For `pypi`:
  - The key is the normalised name plus namespace (R2), not the raw name.
  - The same-directory requirement is replaced by either the same directory (uv, today's rule) or membership in exactly one Pants resolve's direct requirements. A resolve's anchor component lists them in `depends`, from the lock's `requirements` input list.
  - A name direct in more than one resolve is not reconciled. It is left as today and logged, so no requirement merges with the wrong resolve's entry.
  - The survivor gains the absorbed entry's source files, so it cites both (FR-010). This applies to `pypi` only; other ecosystems' absorption is unchanged.
- **FR-012:** the fixed reason becomes `no version specifier in requirements.txt, and no lockfile in the scan pins it`. That changes the strings in M8.

**Why**:
- The Pants reader never reads `python_requirements` BUILD targets, so nothing tied a `requirements.txt` to a resolve. The lock's own input list does.
- Reconciling inside one reader is impossible, because the pip and Pants catalogers are separate.

**To test**: merging an annotation-carried `waybill:source-type` (Pants) with a field-carried one (requirements, uv) could emit the property twice. The survey inferred this from the code; a test pins it.

**Found after #2084 landed** (the regenerated goldens, through the corpus harness's self-test `pants_targets_agree_across_formats`): a reconciled lock entry cites `requirements.txt`, so spec 1537's `direct_members` (`scan_fs/declared_attach.rs`) took the lock's edges between two of the file's requirements for the file's own `# via` lines, and dropped the reached one from the subject's direct dependencies. example-django's root lost `django`, `pytest` and `requests` (each also depended on by `django-debug-toolbar`, `pytest-django`, `translate`). Main had the same flaw, unseen, for `==` pins merged into a lock entry by dedup. `direct_members` now counts only edges whose `provenance.source` is the file itself, which is where the pip reader records `# via`. Test: `us4_a_lock_edge_between_requirements_keeps_both_direct` (fixture `pants-lock-edges`), failing without the fix; spec 1537's compiled-file test still passes.

## R8. Predicted document changes (from inputs, M4–M8)

| Document | Predicted change |
|---|---|
| public `pants-example-django` | 12 unversioned `pkg:pypi/*` removed; their 12 locked twins gain `requirements.txt` in source files; root and edges retarget. |
| public `haskell-language-server` | The reason text on 4 components (FR-012), if no lock pins them. |
| public `image-postgres16`, others | None predicted. The dedup key change (R2) is verified by `corpus-diff-local`. |
| public `maven-guice` | None predicted. Five guice modules inherit their group and use `${project.*}`: `bom/pom.xml`'s managed versions, and dependency versions that already resolve. R1's effective self coordinate now resolves the BOM's managed versions and the BFS seeds, but offline with an empty `~/.m2` a seed finds nothing to walk. Verified by `corpus-diff-local`. |
| quality `python-pytorch` | `declarations-unread: N gradle` added to C105 (concatenation notations). N is measured at implement time. |
| quality `pants-backend-ai` | Reconciliation merges. Counted at implement time from its six resolves' input lists. |
| test goldens | `declared_url_credentials/ctl-golden` (uv git → pypi); `wildcard_pins_note_os` (reason text); `cataloger_documents/pip.json` (reason text). |
| Pants git requirements' edges | The resolve anchor named a direct requirement `name @ git+…` as `name@` (its name stopped only at whitespace and version operators), so its edge pointed at nothing and the requirement could not merge. The name now stops at `@`. No public-corpus Pants target has a git requirement, so no corpus change is predicted; st2 has three (real tree, T029). |
| tests asserting old behaviour | `pants_pex_reader.rs` (non-PyPI generic), `pants_private_index_pypi.rs` (git stays generic), `scan_uv_lock_m674.rs` (git generic), vcpkg's unit test, `unresolved_reason_universal.rs`, the `scan_conan.rs` tier expectations. At implement time also: `cataloger_selection.rs` (spec 1703's measured tags, `tags.tsv`: conan and vcpkg gain `design`, conan `lockfile`) and `scan_vcpkg.rs` (the floor). |
