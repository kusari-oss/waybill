# Research: dependency claims (spec 1986)

Line references come from three read-only code surveys at `21bf784` (2026-12-21) and from reading `compositions.rs`, `graph_completeness/` and `root_selector.rs` directly. Re-verify each at implement time before changing it. Paths are under `waybill-cli/src/` unless stated.

## R1. Where the "dependency list not read" mark lives

**Decision:** an internal component annotation, `waybill:dependencies-unread`, with value `"list"` (the component's own dependency list was not read) or `"declarations"` (the component is a project whose declared dependencies were not emitted, User Story 2). Readers set it on the `PackageDbEntry`. It travels unchanged to `ResolvedComponent.extra_annotations` (`scan_fs/mod.rs:1217-1290`), and `coverage()` and the completeness classifier read it.

- **Never emitted:** registered as `KeyKind::Internal` in `waybill-common/src/types/annotation_keys.rs`. Every emission site already filters on `is_internal_emission_key` (`generate/root_selector.rs:886`; CycloneDX `builder.rs:1413`, SPDX 2.3 `annotations.rs:415`, SPDX 3 `v3_annotations.rs:438`). Deserialization refuses internal keys (spec 1955).
- **Merging ("read if any source read it"):** the deduplicator copies a losing component's annotation when the winner lacks the key (`resolve/deduplicator.rs:544+`). That gives the wrong answer here, so the key gets its own rule: after a merge, the component keeps the key only if every merged member had it. Readers that merge internally keep the same rule: pip's `merge_without_override`, the Maven main-module merge at `maven.rs:4642`, and the NuGet accumulator.
- **deps.dev's graph (online):** `enrich/deps_dev_graph.rs::enrich_dep_graph` removes the key from every seed it got an answer for, and from every graph node it emits.
- **Rejected:**
  - **A new struct field:** neither `PackageDbEntry` (190 literals) nor `ResolvedComponent` (198) has `Default`, so a field would touch every construction site for one boolean.
  - **A document-level set of package URLs passed beside the entries**, as C341 is: pip names are normalized during deduplication (`deduplicator.rs:298-302`), so a URL-keyed set must repeat that canonicalization. It also needs separate updates from the deps.dev pass and from merges. The annotation goes wherever the component goes.
  - **Inferring the mark from tier, source file name and empty `depends`:** a hand-written `requirements.txt` and a compiled one have the same name, and a filename list goes out of date silently.

## R2. Which components each reader marks

The confirmed rule: a source is read when it records the component's own dependencies and the reader emits them as edges. A design-tier component is not marked; the existing cause already makes it `unknown`.

| Reader | Marked `"list"` (not read) | Read (left unmarked) |
|---|---|---|
| maven | a declared dependency whose POM the walk did not fetch from the tree (`pom_dep_to_entry`, 3074-3269). The walk must return a per-coordinate "POM read in the tree, edges emitted" signal; membership in `bfs_index` is not that signal (4223-4231). Also: a cache-miss walk leaf (3362-3393); a dependency whose POM came from the host's repository (`PomSource::Host`, 643-648), whose edges emission drops at 3478; a JAR with only `pom.properties` or a distribution sidecar (3975-3987); a shade-relocation ancestor (2484-2565); a JAR whose embedded POM names a followed dependency with no JAR on disk (4352-4366 drops it) | a main module (5063-5213); an in-tree repository walk entry (3478-3494, 3543-3588); a JAR whose embedded POM's followed dependencies all have edges |
| pip | a pin from a `requirements.txt` that has no `# via` line (`requirements_txt.rs:817`; compiled means `parse_via` was non-empty, `:264`); an exact `pyproject.toml` pin (`mod.rs:1470`); a `Pipfile.lock` package (`pipfile.rs:66`) | `uv.lock`, `poetry.lock`, Pants locks, `dist-info`, the main module, and every pin of a compiled file |
| nuget | a `PackageReference` that `packages.lock.json` does not list; a `.deps.json` package (`deps_json.rs:229`; `targets` is ignored); a DLL (`pe_clr.rs:1265`) | a `packages.lock.json` package (edges from `build_lock_edges`, `nuget/mod.rs:887-906`); the main module |
| bazel | every `bazel_dep` and `WORKSPACE` archive (`bazel.rs:371`). No lock is read and no edge is emitted | none |
| gradle | a `gradle.lockfile` package (`gradle/lockfile.rs:172`); a cache-tier coordinate whose POM is not cached (`cache_reader.rs:267-269`) | `--gradle-resolve` (`subprocess.rs:374-426`, edges via `assemble_graph`); a cache-tier coordinate with a cached POM (`cache_reader.rs:419-503`) |
| dart | a `pubspec.lock` package (`dart.rs:546`) | the main module |
| conan | a `conan.lock` package (`conan.rs:204-227`) | — (a recipe requirement not pinned in the lock is design tier) |
| haskell | a `cabal.project.freeze` or `stack.yaml.lock` package (`haskell.rs:2710-2856`) | the `*.cabal` main module |
| swift | a `Package.resolved` package (`swift/lockfile.rs:222`) | — |
| golang | not marked: `go.sum` fallback components already degrade `golang` (`go-transitive-coverage-degraded`) | — |

Marked `"declarations"` (User Story 2): the cargo main module of a lockless manifest (`cargo.rs:2603-2607`), and the gem main module (`gem.rs:1769-1866`, `pkg:generic/<dir>`) or gemspec main module (`gem.rs:1480-1584`) whose declarations no `Gemfile.lock` resolves.

**Gradle merges:** lockfile and `--gradle-resolve` components share package URLs and merge in the deduplicator, so R1's rule leaves a resolved component read.

## R3. The per-component claim in CycloneDX and SPDX 3

**Decision:** `EcosystemCoverage` gains `unread: Vec<String>`, the refs of its members that carry the mark. Its `dependencies_complete` (milestone 866's per-ecosystem decision) is unchanged.
- `build_compositions` (`compositions.rs:413-476`) leaves unread refs out of the ecosystem's `complete` dependencies record and adds them to the shared `{unknown, dependencies}` record. A `complete` record with no refs left is not emitted.
- `dependency_claims()` (130-141) puts unread refs in `unknown`, so SPDX 3 gives each one `dependsOn → NoAssertionElement` with `completeness: noAssertion` (`v3_relationships.rs`).
- `has_complete_record()` (125-128) is true only when a complete record survives. It is the E1 condition the SPDX bridges fire on.
- **The root (as built, T005):** `root_complete` is false when any component carries the `"declarations"` mark. `coverage()` is the one decision behind CycloneDX, the SPDX 2.3 and SPDX 3 E1 condition and SPDX 3's root claim, and it does not know which component is the subject, so it cannot ask "is the subject marked". Only the lockless cargo and gem projects carry that mark, and they are the subject in a one-project scan, where the marked project's ref also joins the shared `unknown` record. In a multi-project scan with a synthetic root, the root then claims nothing rather than `complete`: an under-claim, never a false claim. Threading the subject into `coverage()` through its four callers would be exact, at the cost of a second copy of the target-selection result.
- **Rejected:** a new `{incomplete, dependencies}` shared record for the `"declarations"` mark. It is a second record shape for one per-component claim, and A1 says `unknown`.

## R4. The C105 reason

**Decision:** `ReasonCode::TransitiveEdgesUnresolvable` (`graph_completeness/reason_codes.rs:88`) gains a sidecar field, `unread_only: Vec<String>`. It is not part of the reason string, as `inventory` already isn't. It lists the ecosystems named only through `"list"`-marked components.
- `classify_transitive_edges_unresolvable` (`graph_completeness/mod.rs:776-820`) adds the ecosystem of each `"list"`-marked component to `ecosystems`. Ecosystems that no design- or analyzed-tier cause also names go into `unread_only`.
- `degraded_ecosystems` (`compositions.rs:339-397`) extends only by `ecosystems` minus `unread_only`, so the whole-ecosystem effect stays with the tier cause (A1, A3).
- `inventory_signal` keeps reading `inventory` only, so `assemblies` is unaffected.
- The `"declarations"` mark does not name an ecosystem here, because `declarations-unread` already explains it in C105.
- `compositions_honesty.rs` (the corpus check) recomputes the design-tier cause from the document, so the new cause does not trip it.

## R5. Lockless cargo, gem and swift (User Story 2)

- **cargo:** a manifest no `Cargo.lock` governs (`discover_workspace_manifests`, `cargo.rs:1804-1835`) gets one C341 record per entry of `[dependencies]`, `[dev-dependencies]`, `[build-dependencies]` and their `target.<cfg>` forms. `parse_cargo_toml` (1505-1568) keeps names only (`collect_section_keys`, 1776-1793). It is extended to keep each entry as written, `name = <TOML value>` rendered on one line. `[workspace.dependencies]` alone is not a declaration of the manifest. `finalize` has `rootfs` (2196) for the scan-root-relative `file`.
- **gem:** a top-level `Gemfile` with no sibling `Gemfile.lock` is parsed by `parse_gemfile` (873-926), extended so `parse_gem_call` (951-966) keeps the call as written. A `*.gemspec` records its `add_dependency` and `add_runtime_dependency` calls (`parse_gemspec_groups`, 1013-1063) when no `Gemfile.lock` resolves it: none beside it, and no lock in the scan that lists the gem by name. *Found at T032:* the quality corpus's ruby-rails has 12 framework gemspecs whose gems the root `Gemfile.lock` lists under `PATH`, at `8.1.3`, while each gemspec's version is a constant (`0.0.0-unknown` to the reader). A sibling-only rule recorded 75 declarations, 73 of them false; matching by name records only `tools/rail_inspector`'s 2, a gemspec no lock lists. `add_development_dependency` is recorded only when the reader includes development dependencies. The gem cataloger output carries no facts today (`gem.rs:187`), so one is added.
- **swift:** `Package.swift` is never parsed (`swift/manifest.rs:17-19`). A new, minimal lexical scanner finds the `.package(` calls and takes the string literal after `url:`, `path:` or `id:` as the declaration; when that argument is not a literal (a variable), the call's text. Comment lines are skipped and nothing is evaluated. `SwiftCataloger::finalize` ignores its context (`swift/mod.rs:95-101`), so it is given the scan root for `file`. The existing WARN stays.
- **Vocabulary:** `UnnamedReason` (`identity_records.rs:20-42`) gets `CargoLockAbsent`, `GemLockAbsent` and `SwiftResolvedAbsent`. `as_str` and `unread_reader` are exhaustive, so they map to `cargo`, `gem` and `swift`, which `unread_reader_ecosystem` passes through.
- **Rejected:** `manifest-unread` (one count per manifest, no file named, and it already means a manifest that could not be read; clarify Q4).

## R6. The absent imported BOM (#2116)

**Decision:** `EffectivePom` gains `missing_boms: Vec<((String, String, String), LookupOutcome)>`.
- **Recording:** the BOM loop in `build_effective_pom` (`maven.rs:1797-1871`) pushes the BOM and its lookup outcome when neither the tree nor deps.dev supplies it. Today that branch is the `else` at 1862-1869, which only logs at debug level. The parent's missing BOMs (1755) and a BOM's own missing BOMs or parent (1830) are inherited too.
- **C151:** in `pom_dep_to_entry`'s design-tier branch (3191-3207), a versionless dependency with no absent parent but with missing BOMs gets `missing_bom_reason`, mirroring `missing_parent_reason` (1494-1506): `no <version> in pom.xml; managed versions from the imported BOM g:a:v are unknown (the BOM is not in the scan root[, nor in the host's local repository]; <deps.dev outcome>)`. Several BOMs are listed in declaration order, separated by `, `. An absent parent keeps its text, because the parent decides first.
- **Out of scope** (silent today, still silent): a BOM import with no version (1801), an unresolvable group or version (1804-1817), and a cycle (1819-1821).

## R7. The host's hashes (#2117) and C345 as an array

- **Provenance:** `MavenRepoCache::read_artifact_hash` (663-692) returns `ArtifactHashes { hashes, root: RootKind::{Tree, Host}, path }`, where `path` is the repository-relative JAR path (`base`, 673).
- **The mixing bug:** today a sidecar is pushed before the JAR is checked (677-679), so a tree sidecar can be combined with a host JAR. The sidecar and the JAR are now taken from the same root, the first root that has the JAR, as the record must name one repository.
- **C345 becomes an array (plan-time decision):** `management_record` (1472-1491) returns `Vec<Record>`, one per distinct `(source, from)`, sorted by `source`, then `from`, with `decided` merged per record. Version and scope from different sources both survive; today the scope is dropped. A host hash adds `{"source":"host-repository","from":<path>,"decided":["hashes"]}`. Callers: `pom_dep_to_entry` (3144, 3208-3218) and the walk (`managed_record`, 3348-3354; inserted at 3386-3388, 3490-3492).
- **Emission:** the generic annotation loops already serialize arrays (CycloneDX `builder.rs:1472-1475`, SPDX 2.3 `annotations.rs:413-440`, SPDX 3 `v3_annotations.rs:436-452`). `append_management_source` (`cyclonedx/evidence.rs:221-251`) reads the record whose `decided` holds `version`. The parity extractors (`parity/extractors/{cdx.rs:1235, spdx2.rs:877, spdx3.rs:953}`; row `mod.rs:975`, SymmetricEqual) compare values; the extractors' tests change to the array form.
- **Rejected:** CycloneDX `evidence.identity[]` with `field: "hash"`. Identity evidence says how a component was identified, not where its hash values came from.

## R8. Predictions and what they must cover

- **Committed baselines:** the base binary (`$S/m1985/waybill-main`, `21bf784`) and the head run over every byte-compared fixture. The census comes from the per-story full nextest runs. Each changed file is explained by a masked whole-document diff in all three formats, with controls.
- **Specify-time reach:** 44 of 406 CycloneDX fixtures had a Maven, pypi, NuGet or Bazel leaf in a `complete` record. Clarify added 8 JSON files that cite `gradle.lockfile` or `pubspec.lock`. The census, not these counts, is the prediction.
- **Public corpus:** only maven-guice (30 leaves) and go-opentelemetry (`codespell`) are predicted to change (`specify-time.md`). Stale-declaration check: no I7 or compositions declaration names them today; this is re-read from `invariant-declarations.toml` before the local corpus diff.
- **Quality corpus:** maven-guice's sbomqs rose 6.32 → 6.66 in spec 1985, when its Maven claims became `complete` along with two other changes. A fall back toward 6.32 is predicted, inside the 6.06–7.06 band. The other 17 targets are predicted with the local harness, base against head.
- **Bench:** `output_bytes` is compared against `docs/perf/baseline.json` with a percentage threshold (`xtask/src/bench/compare.rs`). Moving refs between records changes bytes slightly in `bazel-monorepo-medium`, `maven-multi-module-medium`, `nuget-solution-medium`, `gradle-multi-project-medium` and `conan-project-medium`. Each is measured base against head and compared with the threshold before dispatch.

## R9. Documentation

- `docs/reference/sbom-format-mapping.md`:
  - **C105:** `transitive-edges-unresolvable` gains its new cause, and `declarations-unread` gains the cargo, gem and swift readers.
  - **C341:** three new reasons.
  - **C345:** the array form, with `hashes` in `decided`.
  - **C151 (row 206):** the BOM text.
- `docs/reference/reading-a-mikebom-sbom.md`: the reachability-consumer section (726) and line 728 ("Gradle, Maven or conan").
- `docs/ecosystems.md`: for the affected readers, which sources count as read.
- `docs/development/spec-notes.md`, `CHANGELOG.md`.

## R10. Found while surveying, not in this spec (follow-up drafts; filing needs approval)

1. **Gradle cache host read:** the Gradle cache tier reads the host's `~/.gradle` (or `$GRADLE_USER_HOME`) with no opt-in (`cache_reader.rs:93-118`), so a Gradle document depends on the scanning host, as Maven did before #2100.
2. **Host-read Maven POM edges dropped:** under `--maven-host-repository`, edges from host-read POMs never reach the document (`maven.rs:3478`).
3. **In-tree POM with no JAR:** a POM read in the tree with no JAR on disk emits nothing, and its declarer gets no edges (3471-3478).
4. **NuGet `.deps.json`:** its `targets`, where each package's dependencies are, is ignored (`deps_json.rs:50-73`).
5. **Bazel locks:** `MODULE.bazel.lock` and `maven_install.json` are not read.
6. **pip:** `Pipfile` is not read. A `pyproject.toml` pin is compared with lock entries by raw name, so `Flask` and `flask` both pass that check (`pip/mod.rs:447-458`).
7. **Corpus check gap:** the corpus check `compositions_honesty.rs:84-93` maps `gradle` → `maven` but not `pip` → `pypi` when parsing `declarations-unread`.
