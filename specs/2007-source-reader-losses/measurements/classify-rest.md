# Classification of the remaining reader sites (sites-rest.txt, 43 sites)

Read at `main` 0999cde16. Paths relative to `waybill-cli/src/scan_fs/package_db/`. Nothing was built or run:
every trigger below is from reading the code, and is **unverified** until a test runs it.

Conventions used in the "trigger" column:
- `BAD` = a file whose bytes are not valid UTF-8 (e.g. `b"waybill-fixture\n\xff\xfe\n"`). Every
  `std::fs::read_to_string` site below fails on it with `InvalidData`; the spec 2005 test helper `put()`
  takes `&str`, so such a file needs `std::fs::write(path, bytes)`.
- `%ff` in a PURL segment: `packageurl` 0.3.0 (`parser.rs`) percent-decodes name, namespace, version and
  qualifier values with `decode_utf8()?`, so `%ff` (byte 0xFF) makes `Purl::new` fail. An empty name fails
  with `MissingName`. These are the two reliable ways to reach a "PURL construction failed" site.
- ReaderId constants: `waybill-cli/src/scan_fs/walk_registry/mod.rs` (all ten exist; each reader is its own
  cataloger in `catalog/builtin.rs`, so `attach` finds its status and `covers`).

## Table

| # | Site | Class | What the document loses | File var to name (and declaration for N/U) | ReaderId | Minimal trigger tree |
|---|---|---|---|---|---|---|
| 1 | `bazel.rs:182` failed to read MODULE.bazel | F | every `bazel_dep` of the root `MODULE.bazel` | `path` (= `scan_root/MODULE.bazel`) | `BAZEL` | `MODULE.bazel` = BAD. (Base: `tests/fixtures/dependency_claims/bazel-dep/MODULE.bazel`.) Root only: `read()` reads `scan_root.join(..)`, never a nested file. |
| 2 | `bazel.rs:197` failed to compile MODULE.bazel regex | X | nothing: a constant regex; unreachable from input | — | — | unreachable |
| 3 | `bazel.rs:216` failed to read WORKSPACE.bazel | F | every `http_archive`/`http_file`/... of the root WORKSPACE file | `path` (WORKSPACE.bazel, or unsuffixed `WORKSPACE`: same function, the message says `.bazel` for both) | `BAZEL` | `WORKSPACE.bazel` = BAD (or `WORKSPACE` = BAD with no `WORKSPACE.bazel`) |
| 4 | `elixir.rs:298` failed to read mix.lock | F | the lock's pins and edges; Pass B then emits the sibling `mix.exs` design tier (dir not added to `lockfile_dirs`) — the "lockfile falls back to manifest" case | `lockfile_path` | `ELIXIR` | `mix.exs` from `tests/fixtures/declared_ranges/mix-lock/mix.exs`; `mix.lock` = BAD |
| 5 | `elixir.rs:384` failed to parse mix.exs | F | the project: main module and its design-tier deps; with a sibling `mix.lock` the lock is still emitted, but the main module loses its app name/version/declared-dep names (Pass A's own `parse_mix_exs(..).ok()` fails silently) | `mix_exs_path` | `ELIXIR` | `mix.exs` = BAD. `parse_mix_exs` errors only on read (regexes are infallible), so only an unreadable file reaches it. |
| 6 | `elixir.rs:1242` skipping malformed lockfile entry | N | one `mix.lock` package (it is PURL construction failing, despite the message) | `lockfile_path`; declaration `entry.name()` (the lock key as written) | `ELIXIR` | `mix.exs` as #4; `mix.lock`: `%{\n  "": {:hex, :waybill_fixture_lib, "1.4.2", "1111…(64)", [:mix], [], "hexpm", "1111…(64)"}\n}` (empty key → `pkg:hex/@1.4.2` → `MissingName`). `%ff` in the version also works. |
| 7 | `elixir.rs:1407` skipping design-tier entry with non-PURL-safe form | N | one `mix.exs` dependency | `mix_exs_path`; declaration `decl.name` (the atom; `purl_str` also in scope) | `ELIXIR` | `mix.exs` only (no `mix.lock`): `defp deps, do: [{:waybill_fixture_dep, git: "https://example.invalid/waybill-fixture-dep%ff.git"}]`. Names match `[a-zA-Z_][a-zA-Z0-9_]*`, so only the git/github URL (qualifier value; `minimal_qualifier_encode` does not touch `%`) can fail. |
| 8 | `erlang.rs:433` failed to parse rebar.lock; falling back | F | the lock's pins (lock-derived components, versions); design tier from `rebar.config` stands in | `path` | `ERLANG` | `rebar.config` from `tests/fixtures/scope_propagation/rebar/rebar.config`; `rebar.lock` = `this is not a rebar lock\n` (non-empty, no `{` → zero tokens → `bail!`), or BAD |
| 9 | `erlang.rs:452` failed to parse rebar.config | F | the config's declared deps (design tier, and spec 1997's profile-only deps beside a lock) | `path` | `ERLANG` | `rebar.config` = BAD. Only a read failure reaches it. |
| 10 | `erlang.rs:467` failed to parse *.app.src | F | the app's `applications`/`included_applications`/`optional_applications` (main-module depends, OTP placeholders, scope kinds) | `path` | `ERLANG` | `rebar.config` as #8 + `src/waybill_fixture_app.app.src` = BAD. Only a read failure reaches it. |
| 11 | `erlang.rs:515` skipping malformed lockfile entry | N | one `rebar.lock` package (PURL construction fails) | `lockfile` (String, `lock_dir.join("rebar.lock")`) — only the dir is the map key, the path is rebuilt; declaration `entry.name()` (lower-cased by `extract_first_name`, so not exactly as written) | `ERLANG` | `rebar.lock`: `{"1.2.0",\n[\n  {<<"waybill_fixture_dep">>,{pkg,<<"waybill_fixture_dep">>,<<"1.0.0%ff">>},0}\n]}.` (+ `rebar.config` as #8) |
| 12 | `erlang.rs:1871` skipping design-tier entry with non-PURL-safe form | N | one `rebar.config` dependency | `config_dir.join("rebar.config")` (`config_dir` in scope); declaration `decl.name` | `ERLANG` | `rebar.config` only: `{deps, [\n    {waybill_fixture_dep, {git, "https://example.invalid/waybill-fixture-dep%ff.git", {tag, "v1.0"}}}\n]}.` |
| 13 | `haskell.rs:1185` failed to parse cabal.project.freeze; falling back | F | the freeze's exact pins (versions); design tier from the sibling `*.cabal` | `path` | `HASKELL` | `tests/fixtures/dependency_claims/flat-cabal-freeze/waybill-fixture-app.cabal` + `cabal.project.freeze` = `index-state: hackage.haskell.org 2024-01-01T00:00:00Z\n` (no `constraints:` → `bail!`), or BAD |
| 14 | `haskell.rs:1227` failed to parse stack.yaml.lock; falling back | F | the lock's pins and snapshot; fallback to `stack.yaml` resolver / `*.cabal` design tier | `path` | `HASKELL` | `tests/fixtures/dependency_claims/flat-stack-lock/{stack.yaml,waybill-fixture-app.cabal}` + `stack.yaml.lock` = `packages: []\n` (no `snapshots` → shape gate `bail!`), or `packages: [ : :` (YAML error), or BAD |
| 15 | `haskell.rs:1255` multiple *.cabal in one directory; this one skipped | K | the second `.cabal` file's package (cabal itself rejects such a directory, so arguably nothing real is lost; the task names this site as K) | `path` (the skipped file) | `HASKELL` | two files in one dir: `waybill-fixture-a.cabal` (as the fixture) and `waybill-fixture-b.cabal` (`name: waybill-fixture-b`); `b` is skipped |
| 16 | `haskell.rs:1267` failed to parse *.cabal | F | the package: main module and build-depends | `path` | `HASKELL` | `waybill-fixture-app.cabal` = BAD. `parse_cabal_manifest` errors only on read. |
| 17 | `haskell.rs:1378` package.yaml found but could not be read | X | already recorded: `hpack_outcome.unreadable` → `waybill:hpack-read-outcome` (C200) `manifests-unread` names the file and reason, and `hpack_unread` withholds `complete` (milestone 1273 FR-005, `generate/cyclonedx/builder.rs` `m1273_unread` → `manifest_unread_code`) | — | — | (existing fixture `tests/fixtures/haskell_hpack/malformed/`) |
| 18 | `haskell.rs:2038` skipping git-source stack extra-dep (deferred) | U | one locked git extra-dep (its name is not even read; only `original.git` is modelled) | `path` (the `stack.yaml.lock`); declaration `orig.git` (the URL; no `commit` field is modelled). The URL can carry userinfo: spec 1640 would want `sanitize_declared_url` before it is written anywhere. | `HASKELL` | `flat-stack-lock` tree, with `stack.yaml.lock` `packages:` holding a second item `- completed: {name: waybill-fixture-gitdep}\n  original:\n    git: https://example.invalid/waybill-fixture-gitdep.git\n    commit: 0000000000000000000000000000000000000000` |
| 19 | `haskell.rs:2048` failed to parse hackage coord | E | one lock entry (its `name-version` has no `-`, or an empty side) | `path`; (coord `hackage_coord` in scope if wanted) | `HASKELL` | `flat-stack-lock` tree with `original:\n      hackage: waybillfixturedep` (no dash). No PURL is attempted, so E, not N (the spec 2005 gradle "fewer than 3 segments" precedent). |
| 20 | `helm.rs:663` failed to parse Chart.lock | X | already recorded: `parse_chart_lock` returns `Err(())`, the caller (`helm.rs:759-761`) pushes `HelmLoss::UnreadableEntry("{origin}Chart.lock")` → `with_partial_loss(UNREADABLE_ENTRY)` → C255 `unreadable-entry` (spec 1994, #1864) | — | — | (existing fixture `tests/fixtures/truthful_claims/helm-lock-bad/`) |
| 21 | `helm.rs:672` failed to read Chart.lock | X | same as #20 (same `Err(())` path) | — | — | — |
| 22 | `helm.rs:831` failed to read subchart directory | X | already recorded: `helm.rs:836` `HelmLoss::UnreadableEntry("{sub_origin}Chart.yaml")` | — | — | — |
| 23 | `helm.rs:845` failed to process subchart tarball | X | already recorded: `helm.rs:850` `HelmLoss::UnreadableEntry("{origin}charts/<tgz>")` | — | — | (existing fixture `tests/fixtures/truthful_claims/helm-subchart-bad/`) |
| 24 | `helm.rs:861` chart-recursion depth cap reached | L | the subcharts (directories and `.tgz`) of a chart at depth 12 (`MAX_CHART_RECURSION_DEPTH`), and everything below them | `chart_dir` (or `origin` + `Chart.yaml`, as the other helm records name files root-relatively); helm records through its own `HelmLoss` list, not the losses sink | `HELM` | root `Chart.yaml` (`tests/fixtures/component_names/helm-withver/Chart.yaml` shape) + 13 nested dirs `charts/c1/charts/c2/…/charts/c13/`, each with a `Chart.yaml` (`apiVersion: v2\nname: waybill-fixture-cN\nversion: 1.0.0`). c12 is read at depth 12 and warns; c13 is lost. **Caveat:** the warning fires for *every* chart at depth 12 even when it has no `charts/` directory (the check is `depth < 12`, before `charts_dir.is_dir()`), so a record placed beside the warn would report a loss that did not happen; only a depth-12 chart with a non-empty `charts/` loses anything. |
| 25 | `helm.rs:1100` helm template file unreadable | X | already recorded: `helm.rs:1106` `HelmLoss::UnreadableEntry(rel)` (spec 1996) | — | — | — |
| 26 | `kotlin_dsl/build_script.rs:378` dep declaration could not be resolved | U | one dependency: a two-part `group:name` with no catalog library matching, or a `libs.<alias>` with no catalog / no such alias. Not recorded elsewhere: `unread_declarations` skips both forms (a 2-part GAV parses; `CATALOG_RE` lines are skipped). | `source_path` (the build file); declaration: `entry.raw` rendered as written — `group:name` for `PartialGav`, `libs.<alias>` for `CatalogAlias` (today it is only `Debug`-printed) | `KOTLIN_DSL` | `build.gradle.kts`: `plugins { java }\ndependencies {\n    implementation("org.waybill.fixture:waybill-fixture-lib")\n    implementation(libs.waybill.fixture.other)\n}\n` with no `gradle/libs.versions.toml` (two hits). Base: `tests/fixtures/declared_ranges/gradle-kts/build.gradle.kts`. |
| 27 | `kotlin_dsl/mod.rs:370` build.gradle.kts unreadable | F | every dependency of that build file | `build_path` | `KOTLIN_DSL` | `build.gradle.kts` = BAD |
| 28 | `maven.rs:2366` shade-relocation license not parseable | X | a licence of a shade ancestor, not a component (licences are spec 1979's concern; the ancestor is still pushed) | — | — | — |
| 29 | `maven.rs:2835` nested-archive depth limit (in `walk_nested_archives_in_jar_file`) | L, **unreachable** | nothing in practice: the function's only caller (`maven.rs:2756`) passes `depth = 1`, so `depth > 8` is never true. The depth cap that can fire is #31. | (`archive_path`) | `MAVEN` | unreachable from a scan input |
| 30 | `maven.rs:2866` nested archive exceeds 1 GB (outer JAR's direct entries) | L | a `.jar`/`.war`/`.ear` entry of an on-disk JAR whose declared uncompressed size is > 1 GiB, and its Maven metadata | `archive_path` (the outer JAR on disk); `name` is the entry | `MAVEN` | see "Building the Maven inputs" below: outer JAR holding `BOOT-INF/lib/waybill-fixture-huge-1.0.0.jar` with declared size `(1<<30)+1` |
| 31 | `maven.rs:2909` nested-archive depth limit (in `walk_nested_archives_in_bytes`) | L | the `pom.properties`/`pom.xml` of an archive nested 8 levels inside an on-disk JAR, and anything inside it | the outer JAR: `outer_path_url` (String, `archive_path.to_string_lossy()`); `nested_stack` holds the entry chain | `MAVEN` | outer JAR + 8 levels of JAR-in-JAR (below). Depth arithmetic: level k (k = 1 directly inside the outer JAR) is processed at depth k+1, so level 8 (depth 9) is the first refused. Fires for any archive at level 8, whatever it holds; the loss is real only if it holds Maven metadata or further archives. |
| 32 | `maven.rs:2918` nested archive failed to parse as ZIP | E | the contents of one nested `.jar`/`.war`/`.ear` entry that is not a zip | `outer_path_url` (outer JAR on disk); `nested_stack` names the entry | `MAVEN` | outer JAR holding `BOOT-INF/lib/waybill-fixture-broken-1.0.0.jar` = `b"not a zip archive"` |
| 33 | `maven.rs:2967` nested archive exceeds 1 GB (inside a nested archive) | L | as #30, one level deeper (an over-cap archive inside an in-memory nested archive) | `outer_path_url`; `name` + `nested_stack` | `MAVEN` | outer JAR → `BOOT-INF/lib/waybill-fixture-mid-1.0.0.jar` → `lib/waybill-fixture-huge-1.0.0.jar` with declared size `(1<<30)+1` |
| 34 | `scala.rs:423` failed to parse *.sbt.lock | F (shape-gate branch: **unsure**) | the lock's modules; the dir then has no `lock_data`, so `build.sbt` design tier stands in | `path` | `SCALA` | `tests/fixtures/declared_ranges/sbt/build.sbt` + `build.sbt.lock` = `{ "lockVersion": 1, "modules": [ ` (JSON error) or BAD. Unsure: the third error, the Q3 content-shape gate (`{"unrelated":"json"}`), is treated by spec 1654 (comment at `scala.rs:432-438`, test `q3_content_shape_skips_non_sbt_files`) as "not Scala evidence", so recording it as a lost file may contradict that decision. |
| 35 | `scala.rs:456` failed to parse build.sbt | F | the subproject's main-module settings and its `libraryDependencies` | `path` | `SCALA` | `build.sbt` = BAD (only a read failure reaches it) |
| 36 | `scala.rs:1019` failed to read Dependencies.scala | F | every `val x = "g" %% "a" % "v"` of `project/Dependencies.scala` | `path` | `SCALA` | `build.sbt` as #34 + `project/Dependencies.scala` = BAD (discovered only when its parent dir is `project`) |
| 37 | `scala.rs:1245` malformed PURL from lockfile entry; falling back | N | one lock module's identity; worse than a drop: a bogus `pkg:maven/unknown/unknown@unknown` component is **emitted** in its place | **no path in scope**: `build_lockfile_component(entry)` gets only the `SbtLockEntry` (org, name, version, configurations, sha256). The caller iterates `lock_data`, keyed by **directory**, with entries from every `*.sbt.lock` in that dir merged, so the exact file is already gone there. Declaration: `org:name:version` (or `purl_str`). | `SCALA` | `build.sbt` as #34 + `build.sbt.lock` = `{"lockVersion":1,"modules":[{"org":"org.waybill.fixture","name":"waybill-fixture-lib_2.13","version":"1.0.0%ff","configurations":["compile"]}]}` |
| 38 | `scala.rs:1352` skipping main-module with non-PURL-safe form | N (or E: **unsure**) | the subproject's own component (main module) | `subproj.build_sbt_path` (Option; `project_dir` when none); declaration: the `name`/`organization`/`version` settings (`purl_str` in scope) | `SCALA` | `build.sbt`: `organization := "waybill%ff"\nname := "waybill-fixture-app"\nversion := "1.0.0"\n`. Judgment: by the task's definition (PURL construction fails) it is N; spec 2005 classed composer's malformed *project* name (`composer.rs:572`) as E, so the main-module case could follow that instead. |
| 39 | `scala.rs:1459` skipping design-tier entry with non-PURL-safe form | N | one declared dependency | `source_path_hint` — note it is the subproject's `build.sbt` (or its dir) **even for a dep that came from `project/Dependencies.scala`** (merged at `scala.rs:544-546`; `DeclaredSbtDep` carries no file), so for those the named file would be wrong; declaration `dep.group` / `dep.artifact` / `dep.version` | `SCALA` | `build.sbt`: `name := "waybill-fixture-app"\nlibraryDependencies += "waybill%ff" % "waybill-fixture-lib" % "1.0.0"\n` (no lock) |
| 40 | `swift/lockfile.rs:181` pin has invalid revision | E | one pin | `path` (the `Package.resolved`) | `SWIFT` | `Package.swift` + `Package.resolved` from `tests/fixtures/dependency_claims/flat-package-resolved/` with `"revision":"not-a-sha"` |
| 41 | `swift/lockfile.rs:196` pin location unparseable | N | one pin (its location cannot be a `pkg:swift` URL) | `path`; declaration `entry.location` (already userinfo-sanitized at that point) or `entry.identity` | `SWIFT` | same tree, `"location":"https://example.invalid/waybill-fixture-dep"` (no `/` in the path → `UnparseableLocation`), revision 40 zeros. Sub-cases of the same site: a local-path pin, and `DeepNamespaceUnsupported` (`https://example.invalid/a/b/waybill-fixture-dep.git`), which is a deliberately unsupported form (U-like), though its error text says the swift PURL type cannot express it, so N holds. |
| 42 | `swift/mod.rs:196` Package.resolved parse failed | F | every pin of the file; and since the dir counts as a lockfile dir, the sibling `Package.swift` declarations are **not** recorded as C341 `swift-resolved-absent` either | `lockfile_path` | `SWIFT` | `Package.swift` + `Package.resolved` = `{ "pins": [ ` (JSON error), or `{"version":2}` (no `pins`), or BAD. Sub-case: `{"version":4,"pins":[]}` gives `UnknownVersion` — arguably the existing known gap `unsupported-lockfile-version`, not `unreadable-entry`. |
| 43 | `vcpkg.rs:275` an overlay port's manifest does not parse | F | the overlay port's version, licence, port-version and its own dependencies (spec 1979 FR-011–FR-013); the project's dependency on it falls back to a plain versionless entry | `manifest_path` (the port's `vcpkg.json`) | `VCPKG` | `vcpkg.json` = `{"name":"waybill-fixture-app","version":"1.0.0","dependencies":["waybill-fixture-port"],"vcpkg-configuration":{"overlay-ports":["./overlays/waybill-fixture-port"]}}` + `overlays/waybill-fixture-port/vcpkg.json` = `{ "name": "waybill-fixture-port", ` |

## Counts

| Class | n | Sites |
|---|---|---|
| F | 16 | bazel 182, 216; elixir 298, 384; erlang 433, 452, 467; haskell 1185, 1227, 1267; kotlin_dsl/mod 370; scala 423, 456, 1019; swift/mod 196; vcpkg 275 |
| E | 3 | haskell 2048; maven 2918; swift/lockfile 181 |
| N | 8 | elixir 1242, 1407; erlang 515, 1871; scala 1245, 1352, 1459; swift/lockfile 196 |
| U | 2 | haskell 2038; kotlin_dsl/build_script 378 |
| K | 1 | haskell 1255 |
| L | 4 reachable (+1 unreachable) | helm 861; maven 2866, 2909, 2967 (maven 2835 unreachable) |
| X | 8 | bazel 197 (unreachable); haskell 1378 (m1273 records it); helm 663, 672, 831, 845, 1100 (spec 1994/1996 `HelmLoss::UnreadableEntry`, C255 `unreadable-entry`); maven 2366 (licence) |

None of the helm sites is recorded as C341 `helm-dependency-unreadable`: that reason is for `Chart.yaml`
dependency entries (`helm.rs:768-774`). The five helm X sites are recorded as C255 `unreadable-entry`
through the cataloger's `with_partial_loss`.

## Building the Maven inputs (JAR in JAR)

The `zip` crate (0.6, a normal dependency of `waybill-cli`, `features = ["deflate-miniz"]`) is already used by
integration tests to write JARs: `tests/scan_maven.rs` (`write_jar`, `pom_properties_bytes`),
`tests/scan_maven_executable_jar.rs`, `tests/scan_oversize_artifact_1528.rs` and others. The unit tests in
`maven.rs` build nested JARs in memory with `zip::ZipWriter::new(std::io::Cursor::new(Vec::new()))`
(`build_inner_jar_bytes`, `maven.rs:8643`; a 4-level `.ear`→`.war`→`.jar` test at `maven.rs:8720-8760`).
Any `*.jar` in the tree is read (e.g. `app/lib/…`, as `tests/scan_maven.rs` does).

- **#31 depth:** build bottom-up in memory, Stored compression: `l8` = a zip holding
  `META-INF/maven/org.waybill.fixture/waybill-fixture-deep/pom.properties`; `lk` = a zip holding
  `lib/l(k+1).jar` for k = 7..1; the on-disk `app/lib/waybill-fixture-outer-1.0.0.jar` holds its own
  `pom.properties` and `lib/l1.jar`. Levels 1–7 are read; `l8` is refused at depth 9. Each level's bytes
  differ (different names), so the SHA-keyed `visited` set does not drop any.
- **#32 not a zip:** outer JAR with an entry `BOOT-INF/lib/waybill-fixture-broken-1.0.0.jar` whose bytes are
  `not a zip archive`.
- **#30 / #33, 1 GiB cap:** the check reads `entry.size()` (the central directory's uncompressed size) and
  skips *without reading the entry*. Two ways:
  1. Honest: Deflate `(1<<30)+1` zero bytes into the entry (compresses to about 1 MB). Under 4 GiB, so no
     ZIP64. Slow: the workspace has no `[profile.*]` override, so `miniz_oxide` runs unoptimised in a test
     build (a guess: tens of seconds to minutes; not measured).
  2. Fast: write a small Stored entry with `ZipWriter`, then patch the 4-byte uncompressed-size field
     (offset 24 of the central-directory header, signature `PK\x01\x02`) to `(1<<30)+1`. **Unsure** whether
     `zip` 0.6's `ZipArchive::new` / `by_index` accept a Stored entry whose sizes disagree (I believe they
     do not check at open, but did not verify), and unsure whether another reader that opens the outer JAR
     (binary tier, file tier) then trips over the lying entry.
  For #33, patch the inner `mid` JAR's bytes before storing it in the outer JAR (the outer loop reads `mid`
  fully into memory; it is small).
- The same functions also run for `.m2` repository JARs with a `META-INF/DEPENDENCIES` (the shade pass,
  `maven.rs:4702`), so the sites can be reached from there too, naming a repository-cache JAR.
- I found no sign that the archive-member machinery (`scan_fs/archive/`) opens JARs as member scans, so I
  expect each site to fire once per outer JAR; not verified.

## Sites always hit together

- **vcpkg 275 + `vcpkg.rs:346`** ("failed to parse vcpkg.json (skipping; FR-015)", not in the list): a port
  whose manifest fails to parse is not added to `port_manifests`, so the walker's copy of the same
  `vcpkg.json` is then read as a *project* manifest and fails again. Both fire for the #43 tree. The
  exception: an overlay under a directory named `ports/` (`ports/<name>/vcpkg.json`) is a registry port and
  is skipped (info log) instead, so only 275 fires. A record at both would name the same file twice
  (`attach` dedups `unreadable` by `(reader, file)`, so one C255 entry).
- **helm 861** fires once per chart at depth 12, whether or not it has subcharts (see the table).
- **maven 2909** fires once per archive at nesting level 8; 2866 and 2967 are exclusive by level; 2835 never.
- **elixir 384** fires once per unreadable `mix.exs`, with or without a sibling `mix.lock` (Pass A's read of
  it is silent).
- **swift 181 / 196** are exclusive per pin (181 returns first).
- No pair among the listed sites is otherwise hit together.

## Unlisted sibling sites seen while reading (not classified; for the census)

Same shape as listed sites, not in `sites-rest.txt` (message text did not match, or multi-line):
- `elixir.rs:~306` "mix.lock parse yielded zero entries; falling back to sibling mix.exs" — the
  lockfile-falls-back case (F by the maintainer's rule).
- `haskell.rs:~1146` "cabal.project.freeze parsed but yielded no usable constraints; … falling back" — same.
- `kotlin_dsl/build_script.rs:393` "kotlin_dsl: PURL construction failed; dropping entry" — N.
- `kotlin_dsl/mod.rs:355` "libs.versions.toml parse failed; treating catalog as empty" — F (every alias
  then hits #26).
- `vcpkg.rs:335` "failed to read vcpkg.json", `vcpkg.rs:346` "failed to parse vcpkg.json (skipping; FR-015)"
  — F.
- Silent (debug or no log) drops: elixir/erlang "skipping unparseable lockfile entry" (debug); scala lock
  modules with an empty `org`/`name`/`version` (`continue`, no log); scala `%%%` deps (`return None`, no
  log, "out of scope"); swift `parse_pin_v2` dropping a pin with no identity/location/revision
  (`filter_map`); haskell stack lock packages with neither `git` nor `hackage`.
- `helm.rs:474` render failure: already recorded (`HelmLoss::RenderFailed`).
