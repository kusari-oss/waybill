# Ecosystems

Per-ecosystem coverage for all nine ecosystems Waybill supports. Use this
page to answer *"does Waybill see my packages the way I expect"* before
diving into the [architecture docs](architecture/overview.md).

## Coverage matrix

| Ecosystem | Detection source | Dep-graph source | Hash source | Enrichment (deps.dev / CD) | Status |
|---|---|---|---|---|---|
| [apk](#apk) | `/lib/apk/db/installed` | DB (direct `D:` only) | — | — / — | Implemented |
| [cargo](#cargo) | `Cargo.lock` v1-v4 | Lockfile (full tree) | Lockfile `checksum` / legacy `[metadata]` | ✓ / ✓ | Implemented |
| conan | `conanfile.txt` / `conanfile.py` + `conan.lock` (Conan 2, version `0.5`) | None (flat): the lock lists packages without edges | — (the recipe revision is the purl's `rrev` qualifier) | — / — | Implemented |
| [deno](#deno) | `deno.json` / `deno.jsonc`, `deno.lock` v2–v5, import map | Lockfile (jsr and npm `dependencies`) | Lockfile `integrity` (jsr sha256, npm SRI) | — / — | Implemented (spec 2015) |
| [deb](#deb) | `/var/lib/dpkg/status` + `.list` files | DB (`Depends:`) | Per-file SHA-256 (deep hash) or `.md5sums` fallback | — / Planned | Implemented |
| [gem](#gem) | `Gemfile.lock` + `specifications/*.gemspec` | Lockfile indent-6 | — | — / ✓ | Implemented |
| [golang](#golang) | `go.mod` / `go.sum` + module cache; `runtime/debug.BuildInfo` for binaries | Cache walker (source); **none** (binaries) | `go.sum` H1 (Merkle trie, not CDX) | ✓ / ✓ | Implemented |
| [haskell](#haskell) | `cabal.project.freeze`, `cabal.project`, `stack.yaml.lock`, `stack.yaml`, `package.yaml`, `*.cabal` | Lockfile pin set (freeze / stack lock); `build-depends:` unioned across all stanzas for the main module; hpack `package.yaml` parsed and preferred over a generated `*.cabal` | — | — / — | Implemented (milestones 143, 895, 1273) |
| [maven](#maven) | Project `pom.xml` + JAR `META-INF/maven` + local repositories in the tree (the host's `~/.m2` with `--maven-host-repository`) + deps.dev fallback + Gradle `gradle.lockfile` / `buildscript-gradle.lockfile` | Layered: local → JAR → `~/.m2` BFS → parent POM chain → deps.dev. Gradle lockfile = flat | JAR sidecar `.sha512` > `.sha256` > `.sha1` | ✓ / ✓ | Implemented |
| [nix](#nix) | `flake.lock` + `flake.nix`; runtime-closure and `nix eval` tiers behind `--nix-closure` | `flake.lock` node graph (flake inputs). Closure references drive component *roles*, not `dependsOn` edges; a closure member the pinned package set identifies also carries the **declared** Haskell dependencies as `dependsOn` (m1275) | nixpkgs `hackage-packages.nix` SHA-256 **and declared license** (Haskell members, including closure members since m1275) | — / — | Implemented (milestones 925, 926, 1034, 1035, 1050, 1066, 1273, 1275) |
| [npm](#npm) | `package-lock.json` v2/v3, `pnpm-lock.yaml`, `bun.lock`, `yarn.lock` (v1 + Berry), `node_modules/` | Lockfile (full tree) | Lockfile `integrity` (package-lock / pnpm-lock only) | ✓ / ✓ | Implemented |
| [nuget](#nuget) | `*.csproj` / `*.vbproj` / `*.fsproj` + `packages.lock.json` + `Directory.Packages.props` | Lockfile (full tree) when present; otherwise direct-deps only | — | ✓ / — | Implemented |
| [pip](#pip) | venv `dist-info/METADATA` + Poetry/Pipfile + `uv.lock` + `pylock.toml` + `requirements.txt` | Lockfile (Poetry / Pipfile / uv / PEP 751), flat (venv) | `--hash=alg:hex` flags | ✓ / ✓ | Implemented |
| [pants (Python)](#pants-python) | Pex lockfile at `3rdparty/python/*.lock` (default glob) or `pants.toml`-declared path; multi-resolve support | Lockfile (`requires_dists` PEP 508 → `dependsOn`) | Lockfile per-artifact `sha256` | — / ✓ (via `pkg:pypi/`) | Implemented (milestone 223) |
| [pants (JVM)](#pants-jvm) | Coursier lockfile at `3rdparty/jvm/*.lock` (default glob) or `pants.toml` `[jvm.resolves]`-declared path; multi-resolve support; Pants-header discriminator vs standalone coursier | Lockfile (`dependencies[]` coord strings → `dependsOn`) | Lockfile per-artifact `sha256` | — / ✓ (via `pkg:maven/`) | Implemented (milestone 224) |
| [pants (shell)](#pants-shell) | `BUILD` files declaring `shell_source` / `shell_sources` / `shunit2_test` / `shunit2_tests` targets under scan root; plus `pants.toml` `[shellcheck]` / `[shfmt]` / `[shunit2]` version pins | File-tier (per-`.sh` component with SHA-256) + design-tier (per-pinned-tool `pkg:generic` component) | Per-file SHA-256 (content-addressed) | — / — | Implemented (milestone 225) |
| [pants (Go)](#pants-go) | `BUILD` files declaring `go_binary` / `go_package` / `go_third_party_package` / `go_mod` targets under scan root; plus `pants.toml` `[golang] expected_version` toolchain pin | Enrichment only (attaches `waybill:pants-target` to `pkg:golang/*` components emitted by the existing Go reader) + design-tier `pkg:generic/go@<version>` from `expected_version` | Per-module `sha1` (Go reader's existing go.sum-derived hash — unchanged) | — / — | Implemented (milestone 226) |
| [kotlin](#kotlin) | `build.gradle.kts` (regex) + `gradle/libs.versions.toml` (catalog) + `settings.gradle.kts` (workspace topology) | Manifest (declarations only) | — | ✓ (via `pkg:maven/`) / ✓ | Implemented (milestone 122 US2; design-tier — gated by `--include-declared-deps`) |
| [rpm](#rpm) | `/var/lib/rpm/rpmdb.sqlite` (pure-Rust reader) | DB (`REQUIRES`) | — (rpmdb has none) | — / — | Implemented (BDB format detected, not parsed) |
| [swift](#swift) | `Package.resolved` (SwiftPM v1/v2/v3 schema) | Lockfile (full pin set) | — | — / — | Implemented (milestone 122 US1; `Package.swift` not parsed in v0.1) |
| vcpkg | `vcpkg.json` (+ `vcpkg-configuration.json` overlay ports) | None (flat) | — | — / — | Implemented |
| [yocto](#yocto) | opkg `/var/lib/opkg/status` + `build/tmp/deploy/images/*/*.manifest` + `meta-*/recipes-*/<name>/<name>_<version>.bb` | Flat (per-stanza / per-line / per-recipe) | — | — / — | Implemented |

"Enrichment" columns mark whether deps.dev version info and ClearlyDefined
concluded licenses apply to the ecosystem. Both honour the global
`--offline` flag; ClearlyDefined additionally runs only with
`--clearly-defined` (off by default since #930).

---

## Installed C/C++ libraries (pkg-config and CMake version files)

Spec 1531 (#1531). An installed C/C++ SDK states each library's version in
pkg-config files (`lib*/pkgconfig/*.pc`, `share/pkgconfig/*.pc`) and in CMake
package version files (`*ConfigVersion.cmake`, `*-config-version.cmake`) in
`find_package` search locations.

- **Identity.** Each such file gives `pkg:generic/<lowercased name>@<version>`
  at tier `deployed`.
- **Versions.** `.pc` variables expand as pkg-config expands them, and only a
  literal CMake `PACKAGE_VERSION` is read.
- **Where files are read.** This includes inside `.venv` / `venv`
  site-packages.
- **What is skipped.** Files an OS package database owns: dpkg, rpm, apk,
  alpm, opkg, or a Homebrew keg.
- **Edges.** `Requires` and `Requires.private` become edges by exact PURL,
  within the install prefix first. `waybill:pkg-config-private-requires`
  (C224) marks private-only targets.
- **Coverage.** `waybill:installed-library-coverage` (C225) records what was
  read and skipped, by reason.
- **Installed files** (spec 1532, #1563). A package's CMake exported-targets
  files name the exact files it installs: shared libraries, static
  archives, executables. Each one that ships is listed in the evidence of
  the package's versioned component, with its SHA-256. The hash is reused
  from the binary scan where it computed one.
- **Test payload** (spec 1533, #1564). Binary file components, file-tier
  components and installed-library components get the test scope
  (CycloneDX `scope: "excluded"`, SPDX 3 `software_primaryPurpose: "test"`,
  C42 `test`) when:
  - an installed `CTestTestfile.cmake` names the file in an `add_test`, or
    the exported targets of a test package (`<name>-tests`, `_tests`,
    `-test`, `_test`) name it. The test package's own component is scoped
    too;
  - in an installed tree, every path of the component lies under a
    directory named exactly `test`, `tests`, `unittests`, `test_plugins` or
    `.upstream-tests`.

  An installed tree is an image, or a directory holding an installed
  library no OS package owns or an OS package database. Such a directory
  scan reports the test binaries #1524 skips in source trees. C62 records
  the rule, and `waybill:test-scope-coverage` (C226) counts declarations,
  their locations by outcome, and what was scoped. Name patterns are not
  used, and tests discovered at run time through `include()`d scripts are
  counted as unresolved.
- **Embedded source paths** (spec 1534, #1532). A binary no package
  metadata names, whose read-only strings hold absolute paths to compiled
  sources (`.c`, `.cc`, `.cpp`, `.hip`, `.cu`, …), is listed in the evidence
  of the versioned package whose name is the outermost directory of those
  paths. Headers, toolchain paths (`/usr/`, `/builddir/`, `/opt/`) and names
  on a measured stoplist never attribute, and the version is always the
  component's. `waybill:embedded-path-binaries` (C227) lists those files on
  the package. Separately, on every binary scan, each bundled tree a binary
  names (`third_party/<name>`, `_deps/<name>-src`, …) becomes a versionless
  component nested under it, counted by `waybill:bundled-source-trees`
  (C228). Since spec 1687 (#1819), every vendored directory in a path
  counts, so a tree vendored inside another (gRPC's BoringSSL, under
  `third_party/grpc/…/third_party/boringssl-with-bazel/`) is a bundled
  tree too. A measured alias table, `BUNDLED_ALIASES`, names a tree whose
  directory is a packaging name (`boringssl-with-bazel` → `boringssl`),
  keeping the directory in `waybill:bundled-tree-directory` (C254).

## CMake declared datasets

Spec 1535 (#1565). A CMake file that downloads a list of datasets the way
rocSPARSE fetches its test matrices — a literal list of names, a literal list
of digests, an index loop with `list(GET …)`, `file(DOWNLOAD)` and a
`file(MD5|SHA…)` check — yields one data component per list element:

- **Identity.** The element: `Group/Name` gives
  `pkg:generic/<Group>/<Name>?checksum=<alg>:<hex>&download_url=<url>`. No
  version is invented. Fallback URLs and repeat declarations join the same
  component.
- **Kind.** CycloneDX `type: "data"`; SPDX 3 `dataset_DatasetPackage`
  (`software_primaryPurpose: "data"`, `dataset_datasetType: ["noAssertion"]`);
  SPDX 2.3 `primaryPackagePurpose: OTHER` with `waybill:component-kind:
  dataset` (C160).
- **Everything else is counted, not emitted.** Literal downloads (tool
  installers), loops without a paired digest list, and URLs using any
  variable the file does not define as a literal list are counted in
  `waybill:declared-downloads` (C229).
- **Discovery.** `file(DOWNLOAD)` is read from the root `CMakeLists.txt`,
  `cmake/`, `Modules/` and `third_party/`, so declarations deeper in a
  monorepo are found by scanning that project's own root. Fetch declarations
  are read from every CMake file (see "CMake fetch declarations", spec 1538).
- **Installed trees are unchanged.** A dataset needs a declaration; data files
  in an installed SDK get no component from their directory or shape.

## CMake fetch declarations

Spec 1538 (#1516, #1519). Every `FetchContent_Declare` and `ExternalProject_Add`
in every CMake file the scan's walker reaches is read: nested projects,
`third-party/`, monorepo siblings, whether or not anything `add_subdirectory()`s
them. The walker's skip set and `--exclude-path` apply. Package searches are
read from the same files since spec 1614 (see [CMake package searches](#cmake-package-searches)).
`file(DOWNLOAD)` is still read only from the root `CMakeLists.txt`, `cmake/`,
`Modules/` and `third_party/`.

- **Identity** is unchanged: `pkg:github/<owner>/<repo>@<tag>` for GitHub,
  otherwise `pkg:generic/<name>@<version>`, with the URL and declared hash.
  A literal GitHub `GIT_REPOSITORY` whose `GIT_TAG` is unresolved is the
  versionless `pkg:github/<owner>/<repo>`, with `waybill:unresolved-reason`
  (C151), never a guessed version; another literal repository keeps
  `pkg:generic/<name>` and records its URL, so a fallback can merge into the
  component that supplies that repository (spec 1638, #1595). A versionless
  and a versioned required fetch of one repository stay two components.
- **Conditional fetches are optional, with the reason.** A declaration that a
  build might not take is `LifecycleScope::Optional` — CycloneDX
  `scope: "excluded"`, SPDX 2.3 `OPTIONAL_DEPENDENCY_OF` — and
  `waybill:optional-derivation` (C122) names why, first match wins:

  | C122 value | when |
  |---|---|
  | `cmake-find-package-args` | `FIND_PACKAGE_ARGS` on the declaration, unless `FETCHCONTENT_TRY_FIND_PACKAGE_MODE NEVER` is in force |
  | `cmake-not-target` | an enclosing `if(NOT TARGET …)` |
  | `cmake-find-package-fallback` | an enclosing `if(NOT <X>_FOUND)` |
  | `cmake-try-find-package-always` | `FETCHCONTENT_TRY_FIND_PACKAGE_MODE ALWAYS` in the declaring directory or an ancestor (FetchContent only) |
  | `cmake-dependency-provider` | the tree defines a provider supporting `FETCHCONTENT_MAKEAVAILABLE_SERIAL` (FetchContent only) |
  | `cmake-function-body` | inside a `function()` or `macro()` body |
  | `cmake-conditional` | any other enclosing `if()` |

  The enclosing conditions are in `waybill:cmake-fetch-conditions` (C232).
  Since spec 1614 (#1605) they include the conditions of the `include()` and
  `add_subdirectory()` calls that reach the declaring file, as for package
  searches below: a fetch in a `*.cmake` file included only under
  `if(WIN_SDK)` is optional.
  These rules follow CMake's measured behaviour
  (`specs/1538-cmake-nested-fetches/measurements/cmake-semantics/`). Which
  fallbacks a build actually took is build-tree evidence (#1544); a source
  scan marks the possibility.
- **Test scope.** A declaration under a `test`, `tests` or `unittests`
  directory, or inside `if(BUILD_TESTING)` (not `OR`-combined), is test-scoped
  (C62 `source-test-directory` / `cmake-build-testing`). Project-specific test
  options are not matched by name; they are `cmake-conditional`.
- **One component per package.**
  - A `FetchContent_Declare` whose name an ancestor directory also declares
    never runs — CMake keeps the first declaration — so it is recorded on the
    ancestor's component (`waybill:superseded-declarations`, C233, with its
    file and version) instead of emitted. Sibling projects are never merged:
    their order is not knowable from source. `ExternalProject_Add` is never
    merged this way (a duplicate target is a configure error).
  - A conditional fetch of a repository an enclosing project already
    supplies — a git submodule, another reader's component, or an
    unconditional fetch — is recorded on that component the same way. The
    supplier is the one declared in the nearest ancestor-or-self directory (a
    submodule counts from its `.gitmodules`). A sibling project's component
    never supplies, and a tie between two at the nearest depth merges nothing.
    A required component with exactly the fetch's PURL takes it wherever it
    is declared, and stays required.
  - Declarations of one PURL are one component: optional only if every
    declaration is conditional.
- **Ownership.** A fetch is a dependency of the nearest enclosing project — a
  main module or a git submodule (spec 1537's rule) — or of the document root
  when there is none.
- **Libraries linked by directory** (spec 1543, #1602). A prebuilt package
  vendored in the tree, with a CMake version file or `.pc` file (an
  installed-library record, spec 1531), is often linked without
  `find_package`:
  `target_link_directories(t PRIVATE …/sdk/lib)` plus
  `target_link_libraries(t PRIVATE sdk)`. Such a link makes the record a
  dependency of the linking file's project, by the ownership rule above.
  - **Match.** The link directory lies inside the record's prefix, and the
    linked name is the record's name (ignoring case), or names a
    `lib<name>.a`, `lib<name>.so` or `lib<name>.so.*` in that directory —
    or a DVC pointer to one (`<file>.dvc`), since the library itself is often
    not in the checkout. `link_directories()` applies to every later link in
    the file; `target_link_directories()` to its own target's links. With
    nested prefixes, the innermost record wins. Targets (`a::b`), paths,
    generator expressions, variables and flags are not plain names.
  - **Scope.** A record linked only inside `if()`/`function()` blocks, and
    depended on by nothing else, is optional, with C122
    `cmake-conditional-link` and the conditions in
    `waybill:cmake-link-conditions` (C235). One unconditional link, or an
    existing edge into the record, leaves its scope as it was.
  - **`include()`.** A file pulled in by `include(<path>)` is read for links,
    whatever its name (TheRock links its vendored `wkmi` from
    `CMakeLists_wsl.txt`), and the blocks open at the `include()` site are its
    first conditions. Module names (`include(FetchContent)`), paths with
    unknown variables, cycles and chains deeper than 8 are skipped. Since spec
    1614, fetches and package searches are read through `include()` too.
- **Accounting.** `waybill:cmake-fetch-coverage` (C231) counts every
  declaration read: `read` = `emitted` + `merged.first-declaration-wins` +
  `merged.existing-component` + `unresolved.identity`. A name built from a
  variable the file does not set literally, unless a literal GitHub
  `GIT_REPOSITORY` names the component, or a declaration with neither
  `URL` nor `GIT_REPOSITORY` + `GIT_TAG`, is `unresolved.identity`.

`--cmake-third-party-recursive` still widens vendored-directory and
`file(DOWNLOAD)` discovery under `third_party/`; fetches and package searches
no longer need it.

## CMake package searches

Spec 1614 (#1591, #1605). Every `find_package`, `pkg_check_modules` and
`pkg_search_module` in every CMake file the scan's walker reaches is read, as
fetches are. A narrow-set file the walker skips (a `vendor/` under `cmake/`)
is still read for package searches, as before. Identity is unchanged: a
versionless design-tier `pkg:generic/<lowercased name>`, its version
requirement in `waybill:requirement-ranges` (#1520), and the declared casing
in C103 when it differs.

- **Conditions reach through `include()` and `add_subdirectory()`.** A file is
  reached under the conditions of every `include()` or `add_subdirectory()`
  chain that reaches it: their union, unless one path has none, in which case
  it is unconditional. A file nothing reaches, or reaches only through a
  cycle, is unconditional. Those conditions enclose everything in the file,
  before its own blocks. A file `include()` reaches under a name the walker
  does not match (TheRock's `CMakeLists_wsl.txt`) is read too. `include(<name>)`
  by module name is followed along `CMAKE_MODULE_PATH`, as set by literal
  `list(APPEND|PREPEND …)` and `set(…)` and inherited by subdirectories; a
  name not on that path (CMake's own modules) is not followed.
- **Scope.** Per package, across all its searches, by the fetch rule: a
  runtime requirement if any search is unconditional and outside a test
  context; Optional only if every search is conditional (C122
  `cmake-conditional`, conditions in `waybill:cmake-find-conditions`, C236);
  otherwise Test (C62 `source-test-directory` / `cmake-build-testing`). A
  search inside a `function()` body counts as conditional
  (`function: <name>`).
- **Tools are not dependencies.** `Threads`, `PkgConfig`, `Git`, `Doxygen`,
  `PythonInterp`, and `Python`/`Python3` asked for with `COMPONENTS
  Interpreter` but no `Development` component, yield no component. CMake find
  modules for libraries (`CUDAToolkit`, `Boost`, `CURL`, `OpenGL`) do.
- **One identity per package.** In order, a search for a name the scan
  already represents is not a second component; its file joins that
  component's evidence:
  1. a fetch declaring the name (the "try the system first" half of a
     fallback pair). Since spec 1999 (#1551) the search's version
     requirement joins the fetch's `waybill:requirement-ranges`;
  2. an installed-library record (spec 1531) of the name. The record is
     Optional only when every search for it and every link to it (C235) is
     conditional, and nothing else requires it. Searches never make
     non-runtime a record that ships a library file (spec 1617, #1623): in
     an installed tree, a config file's conditional `find_dependency` says
     when a consumer needs the library, not whether the tree ships it. C236
     still records the conditions. A record that ships no library file and
     is searched only from test contexts is Test;
  3. a git submodule whose directory is the name, whose C57
     `waybill:build-reference` becomes `declared-and-used`;
  4. an in-tree CMake project component (below): the search's file joins
     its evidence, the searching project gets an edge to it, and it is
     counted in C237 `paired.project`;
  5. a name the tree builds only as a `<name>Config.cmake.in` /
     `<name>-config.cmake.in`, or a `<name>Config.cmake` with no version
     file beside it, yields no component and no edge, and is listed in
     C237's `in-tree`.
- **Ownership.** A search is a dependency of the nearest enclosing project,
  or of the document root when there is none, as fetches are.
- **Accounting.** `waybill:cmake-find-coverage` (C237) counts every search
  read: `read` = `unresolved` + `tools` + `paired.fetch` + `paired.installed`
  + `paired.submodule` + `paired.project` + `in-tree-declarations` + the
  searches emitted components stand for. A search whose name holds `${…}` is
  `unresolved`. `paired.project` appears only when non-zero.

### Projects the tree builds

Spec 1618 (#1616). Each literal `project(<name> …)` at the top level of a
`CMakeLists.txt` the walker hands the reader is a component:

- **Identity.** `pkg:generic/<lowercased name>@<version>`, the same form as
  the installed-library record its build produces. The version is the
  `VERSION` argument, or a `${X}` the same file's single-valued literal
  `set(X …)` resolves. With no `VERSION`, the component is versionless with
  C197 `not-declared`; with an unresolved expression, versionless with the
  expression in C238. Declarations of one name and version are one
  component; a versionless declaration joins a versioned one of its name. A
  project whose name a fetch, an installed-library record or a git
  submodule claims is that component instead, and its file joins the
  evidence.
- **Role.** A main module (C55 `cmake-project`). It owns the CMake fetches,
  searches and links, and the pip requirements files, below it. In one
  directory another ecosystem's main module owns before it, and it owns
  before a git submodule.
- **Root.** A CMake project is a root candidate only when the scan has no
  main module of another ecosystem, and never when it is scoped below. A
  CMake-only repository's top-level project is therefore its subject; a
  polyglot repository keeps the root it had.
- **Edges.** A search for it gives the searching project an edge to it. A
  project nothing searches for is enclosed by its directory's other owner (a
  main module beside it, or the submodule whose root it is) or by the
  nearest owner above, or failing both by the document root.
- **Scope.** From its directory, never from searches: under `test`, `tests`
  or `unittests` it is Test (C62 `source-test-directory`); under an
  example, sample, benchmark or documentation directory it is Development
  (C62 `source-example-directory`). A conditional search records its
  conditions (C236) without making it Optional. A project with no
  directory scope found only by test-context searches is Test.
- **Reach.** A project the scan-root `CMakeLists.txt` does not reach through
  `add_subdirectory()` or `include()` carries C239 `not-reached`. Super-builds
  that add subprojects through their own functions leave most projects
  unreached by this measure (795 of 811 on ROCm TheRock).
- **Vendored.** C241 records which signals hold (`path-segment`,
  `submodule-boundary`, `licence-file`, `not-reached`). No verdict is
  derived from them: the best rule a labelled sample supported marked 7
  first-party `deps/` super-builds of 10 TheRock projects
  (`specs/1618-cmake-project-components/measurements/vendored-rule.md`).
- **Nesting is a dependency.** An enclosing project depends on the projects
  below it. A test project that also `find_package`s its encloser therefore
  forms a cycle, carrying the test project's scope.

### Fetches made through wrappers

Spec 1539 (#1518). Super-builds wrap the built-ins in their own functions to
add a mirror, logging or common options. A **wrapper** is a `function()` or
`macro()`, in any file the walker reaches, whose body makes exactly one call to
`FetchContent_Declare`, `ExternalProject_Add` or another wrapper, and passes the
caller's arguments to it by one of:

- `${ARGN}` or `${ARGV}`;
- a named parameter or `${ARGV<n>}`, in any position;
- `${<P>_UNPARSED_ARGUMENTS}`, or any other `${<P>_<KW>}`, after
  `cmake_parse_arguments(<P> …)` or `cmake_parse_arguments(PARSE_ARGV <n> <P> …)`.

A body whose built-in call already names a package on its own (a literal URL
and name, or a literal GitHub `GIT_REPOSITORY`) is not a wrapper: it is a
function-body fetch, as above.

Each call to a wrapper is bound as CMake binds it, measured with CMake 4.4.5
(`specs/1539-cmake-fetch-wrappers/measurements/cmake-semantics/`):

- named parameters take the first arguments, and `ARGN` is the rest;
- `cmake_parse_arguments`: an option is `TRUE` when present; a one-value
  keyword keeps its **last** value; a multi-value keyword takes every word up to
  the next keyword of the same call. A `URL` the wrapper does not parse, placed
  after a multi-value keyword, is swallowed by it, and CMake fetches nothing, so
  neither does the reader;
- a default the body sets under `if(NOT DEFINED <var>)` or `if(NOT <var>)` applies
  only when the call did not set it; a value set under any other condition is
  unknown;
- the bound arguments are read as a direct call's are. A repeated `URL` is a
  mirror list, and CMake fetches the **first**, which can be the body's own.

The bound call is then a declaration like any other: its conditions are the call
site's followed by those inside the wrapper body, and its test scope, ownership,
first-declaration-wins and merges all come from the **call site**.

- **Naming.** A wrapped URL fetch is named from its archive filename when that
  is `<name>-<version>` for the version the URL gives: TheRock's
  `therock_subproject_fetch(therock-zstd-sources URL …/zstd-1.5.7.tar.gz)` is
  `pkg:generic/zstd@1.5.7`. Otherwise, as for a commit-named archive, it keeps
  the name the call gives. Direct calls are never renamed. A mirror URL is kept
  as the download URL; recovering the upstream is out of the reader (#1539).
- **A wrapper defined more than once** is bound against every definition, because
  which one CMake runs depends on evaluation order. The call is emitted only
  when every definition gives the same PURL and hash; otherwise it is
  unresolved.
- **Evidence.** `waybill:cmake-fetch-wrapper` (C234) lists the wrapper chain,
  outermost first, on every component a wrapper call stands for.
- **Accounting.** The built-in call inside a wrapper's body is a template, not a
  declaration. C231 gains `wrappers` (`definitions`, `calls`, `ambiguous-calls`),
  outside `read`'s identity, when the tree defines a wrapper. Each call is one
  declaration in `read`; a call that names no `URL` or `GIT_REPOSITORY` (an
  in-tree build), recurses, or binds to disagreeing definitions is
  `unresolved.identity`.
- **Keyword lists held in variables.** `set(oneValueArgs …)` then
  `cmake_parse_arguments(P "" "${oneValueArgs}" …)` is expanded before parsing,
  as CMake does. A list the reader cannot resolve (set conditionally, or
  changed by another command) leaves the call unresolved.
- **DownloadProject.** Spec 1540 (#1594). `download_project()` generates its
  fetch at configure time, through a `configure_file()`d template, so its body
  has no fetch call. A `download_project` definition with the module's shape
  (`cmake_parse_arguments(DL_ARGS …)` parsing `PROJ`, and a `configure_file()`
  of `DownloadProject.CMakeLists.cmake.in`) is read as the template's
  `ExternalProject_Add`:
  - every argument the copy's own keyword lists do not consume is forwarded to
    the fetch. Vendored copies differ (some add `STATUS_MSG`, older ones lack
    `BUILD_PROJECT`), and a keyword a copy does not parse is forwarded, as
    CMake forwards it;
  - the component is named after `PROJ`;
  - C234's chain ends in `download_project`.

  A function named `download_project` without that shape is not
  DownloadProject. The template is not read.
- **Not covered.** A call whose definition is outside the scan, and other
  configure-time generators (a hand-written `file(WRITE)` project, for
  example).
- **Branch names as versions.** A `GIT_TAG` that names a branch (`develop`) is
  the component's version, as for a direct call; nothing yet marks it as a
  moving reference (#1598).

## SBOM tiers: source, design, binary

Every component waybill emits carries a **tier** — a per-component classification
indicating the strength of provenance backing the version claim. Understanding
tiers is critical for consumers deciding whether to trust the SBOM for their use
case (compliance, vulnerability scanning, license analysis, etc.).

The three tiers reflect three fundamentally different provenance stories:
**source-tier** components are backed by a lockfile or resolved manifest and
carry an exact version; **design-tier** components are declared in a manifest
but no authoritative resolution is available (usually because no lockfile is
committed); **binary-tier** components are extracted from an actual compiled
artifact (ELF / PE / Mach-O / `.deps.json` sidecar / RPM header). A single scan
can — and often does — produce a mix of all three tiers in one output SBOM.

### 1. Concept — what are source, design, binary tiers

| Tier | Waybill emits when… | PURL shape | `waybill:sbom-tier` value | Detection recipe |
|---|---|---|---|---|
| **source** | A lockfile pins the version, OR the manifest carries an unambiguous version (e.g., `Cargo.toml` `[package] version = "1.2.3"`). | `pkg:<type>/<name>@<version>` | `"source"` | [Recipe 1](#3-detection-recipes-jq-for-cyclonedx--spdx) |
| **design** | A manifest declares the dependency but resolution cannot produce a version (no lockfile, no CPM entry, unresolvable `$()` MSBuild ref, etc.). Waybill emits a **versionless PURL** so downstream vuln scanners don't false-match on an invalid `@unresolved` literal. | `pkg:<type>/<name>` (no `@`) | `"design"` | [Recipe 2](#3-detection-recipes-jq-for-cyclonedx--spdx) |
| **binary** | A compiled artifact is scanned directly — ELF / PE / Mach-O symbol extraction, PE CLR `.deps.json` parsing, `runtime/debug.BuildInfo` from a Go binary, RPM header from a `.rpm` file, etc. | `pkg:<type>/<name>@<version>` (version comes from binary metadata) | `"binary"` | Grep for `"waybill:sbom-tier": "binary"` |
| _file_ | A file is unattributed by any package/binary reader — surfaced under the [file-tier orphan fallback](reference/component-tiers.md). Not covered further in this section; see the [component-tiers reference](reference/component-tiers.md). | No PURL (identified by SHA-256 + path) | `"file"` | See [component-tiers.md](reference/component-tiers.md). |

**Multi-tier scans are the norm, not the exception.** A monorepo with a Cargo
workspace (source-tier — has `Cargo.lock`) AND a Python subproject with only
`pyproject.toml` (design-tier — no `uv.lock` / `poetry.lock`) produces both
tiers in the same output SBOM. The `waybill:sbom-tier` property on each
component tells consumers which is which. See §5 for guidance on when
design-tier is enough and when it isn't.

> **Why `waybill:sbom-tier` is a `waybill:*` property, not a native CDX/SPDX
> field**: neither CycloneDX 1.6, SPDX 2.3, nor SPDX 3.0.1 has a native field
> carrying the "was this version resolved authoritatively vs declared-only"
> semantic. Per constitution Principle V (standards-native fields take
> precedence over `waybill:*` properties), this annotation is a parity-bridge
> introduced only because no native construct exists. See
> [sbom-format-mapping.md](reference/sbom-format-mapping.md) for the catalog
> entry.

### 2. Per-ecosystem design-tier fallback matrix

This matrix covers the ecosystems documented in the coverage matrix above.
For every ecosystem, it answers: does waybill emit design-tier components
when the operator's project lacks a lockfile? What triggers the fallback?
What PURL shape results? Is the `waybill:unresolved-reason` annotation
attached?

| Ecosystem | Design-tier fallback? | Trigger condition | PURL shape | `waybill:unresolved-reason` emitted? |
|---|---|---|---|---|
| [apk](#apk) | No — always source | Installed-DB scan: version is always known. | `pkg:apk/<distro>/<name>@<version>` | N/A |
| [cargo](#cargo) | Yes — automatic | `Cargo.toml` declares a dep with no matching `Cargo.lock` entry, OR version field is empty. | `pkg:cargo/<name>` (versionless) or `pkg:cargo/<name>@<version>` | No (not yet — universal adoption is [follow-up](#follow-up)) |
| conan | Yes — automatic | A recipe requirement no `conan.lock` in its directory pins, or a lock in a format other than Conan 2's `0.5` (spec 1981, #2047). A pinned requirement is source tier, at the lock's version, with the recipe revision as `rrev` (and `user`/`channel`); the lock's other packages are emitted too, citing `conan.lock`. An unsupported lock is counted in C341 (`conan-lock-unsupported`) and C105 `declarations-unread`. Since spec 1984 (#2090), `[test_requires]` in `conanfile.txt` and `test_requires = [...]` in `conanfile.py` are read, with test scope, and a `conanfile.py` list element is read whole, so `"r/[>=1.0 <2]"` is a range. | `pkg:conan/<name>` (versionless; a range goes in `waybill:requirement-ranges`) or `pkg:conan/<name>@<version>` | Yes |
| [deno](#deno) | Yes — automatic | A `jsr:` or `npm:` import the lock does not resolve, or every import when there is no `deno.lock` or it could not be read. | `pkg:jsr/%40<scope>/<name>`, `pkg:npm/<name>` (versionless, range in C20) | Yes: `declared in deno.json; not in deno.lock`, `…; no deno.lock`, `…; deno.lock not read` |
| [deb](#deb) | No — always source | Installed-DB scan: version is always known. | `pkg:deb/<distro>/<name>@<version>` | N/A |
| [gem](#gem) | Yes — automatic | Gemfile declaration with no matching `Gemfile.lock` entry (design-tier), OR synthetic Ruby built-in gems (allowlist). | `pkg:gem/<name>` (versionless) | No |
| [golang](#golang) | Rare | `go.mod` present but no `go.sum` (absent, not empty): each `go.mod` requirement, after `replace`, is a design-tier component with no hash (spec 1974). Ordinarily go.sum is authoritative. | `pkg:golang/<module>@<version>`, the version `go.mod` states | No |
| [haskell](#haskell) | Yes — automatic | No `cabal.project.freeze` / `stack.yaml.lock` covering a `*.cabal` `build-depends:` entry; the declared constraint emits at design-tier with `waybill:requirement-range`. | `pkg:hackage/<name>` (versionless) or `pkg:hackage/<name>@<version>` | No |
| [maven](#maven) | Yes — automatic | `pom.xml` declares a dep with no `<version>` element (typically inherited-scope declarations that would resolve via `mvn` subprocess — waybill doesn't shell to mvn), OR version contains `${…}` property syntax and the property isn't in the parsed POM chain. A `${…}` in the group or artifact is expanded through the same chain (`${project.groupId}` from `<parent>` when the POM declares none); one still unexpanded gives no component, and is counted in C341 (`maven-placeholder-unresolved`) and C105 `declarations-unread` (spec 1981, #2070). | `pkg:maven/<group>/<name>` (versionless) or `@<literal-${…}>` legacy. Since spec 1984 a version range (`[1.0,2.0)`), `RELEASE` or `LATEST` is design tier and versionless too, and a dependency with no version is no longer `@unknown` | No |
| [nix](#nix) | No — always source | Flake inputs and closure members are store-resolved, so a component only exists once nix has it; `sbom_tier` is set to `source` at emission. | `pkg:generic/<name>@<version>`, plus `pkg:github/` / `pkg:gitlab/` for flake inputs. Since m1275 a closure member whose `(name, version)` is an exact pair in the pinned Haskell package set (under the default attribute or, since #1282, its versioned alias `<name>_<version>`) **and** whose derivation was built by a GHC carries `pkg:hackage/<name>@<version>` instead | No |
| [npm](#npm) | Yes — automatic | `package.json` declares a dep but no lockfile (`package-lock.json` / `pnpm-lock.yaml` / `yarn.lock` / `bun.lock`) covers it. | `pkg:npm/<name>@<declared-range>` or versionless | No |
| [nuget](#nuget) | Yes — automatic (post [#653](https://github.com/kusari-oss/waybill/pull/656)) | 4-step resolution ladder exhausted: no `packages.lock.json`, no CPM entry in `Directory.Packages.props`, no inline `Version=`, no matching `<PackageVersion>` in `Directory.Build.props`/`targets`. Since spec 1984, also a declared range or float (`[1.0,2.0)`, `1.*`), with the range in `waybill:requirement-ranges`. | `pkg:nuget/<name>` (versionless) | **Yes** — the only reader today emitting `waybill:unresolved-reason` |
| [pip](#pip) | Yes — automatic | `requirements.txt` declares a dep with no matching resolved lockfile (`uv.lock` / `pip-tools` / `poetry.lock`), OR extras cause an unresolved constraint. | `pkg:pypi/<name>` or `pkg:pypi/<name>@<constraint>` | No |
| [pants (Python)](#pants-python) | No — always source (Pex lockfile is the authoritative source) | Every `pkg:pypi/*` entry comes from a Pex lockfile that pins exact versions + sha256. | `pkg:pypi/<name>@<version>` | N/A |
| [pants (JVM)](#pants-jvm) | No — always source (Coursier lockfile is authoritative) | Every `pkg:maven/*` entry comes from a Coursier lockfile. | `pkg:maven/<group>/<name>@<version>` | N/A |
| [pants (shell)](#pants-shell) | Yes — synthetic design-tier | `pants.toml` `[shellcheck]` / `[shfmt]` / `[shunit2]` tool pins emit ONE synthetic design-tier `pkg:generic/<tool>@<version>` per pinned tool. | `pkg:generic/<tool>@<version>` (version present but design-classified) | No |
| [pants (Go)](#pants-go) | Yes — synthetic design-tier | `pants.toml` `[golang] expected_version` emits ONE synthetic design-tier `pkg:generic/go@<version>` (toolchain pin, not a package dep). | `pkg:generic/go@<version>` | No |
| [rpm](#rpm) | No — always source | Installed-DB scan: version + release always known. | `pkg:rpm/<distro>/<name>@<version>-<release>` | N/A |
| [swift](#swift) | No — always source | `Package.resolved` is authoritative. Note: `Package.swift` NOT parsed in v0.1, so projects with only `Package.swift` (no `Package.resolved`) emit no components at all — see [swift limitations](#known-limitations-swift-v01). | `pkg:swift/<host>/<name>@<version>` | N/A |
| [kotlin](#kotlin) | Yes — **opt-in only** | `--include-declared-deps` flag enables Kotlin DSL declaration emission at design-tier. Default: no emission. Rationale: Gradle KTS DSL cannot be fully resolved without a Gradle daemon. | `pkg:maven/<group>/<name>@<version>` for an exact version; versionless for a range or `1.+`, the requirement in `waybill:requirement-ranges` (spec 1984) | No |
| vcpkg | Yes — automatic | A dependency no `overrides` entry pins: its version is not known, since vcpkg resolves it from a baseline waybill does not fetch. A `version>=` is a floor, not the version built: it goes in `waybill:requirement-ranges` as `>=<floor>`, and the component stays versionless (spec 1981, #2079). An override's version is the version. | `pkg:vcpkg/<name>` (versionless) or `pkg:vcpkg/<name>@<override>` | Yes |
| [yocto](#yocto) | Yes — recipe scope always design-tier | `.bb` recipes have no "resolved" state — every recipe-derived component is inherently design-tier. Yocto installed-DB (opkg) is source-tier separately. | `pkg:generic/<recipe>@<pv>` | No |

**Declared version requirements (spec 1984, #2091).** With no lockfile that pins a dependency, only a declared requirement that names one version is the package URL's version. This covers composer, cocoapods, hex (`mix.exs`, `rebar.config`), Maven, Gradle (both DSLs), sbt, helm, NuGet and pub.
- **Exact:** a plain version (`1.4.0`, `1.2.3+build.5`, `r09`) or the ecosystem's explicitly exact form (`=1.4.0`, `==1.4.0`, `= 1.4.0`, `== 1.4.0`, `[1.4.0]`, Gradle's `1.4.0!!`, composer's `1.0.0@dev`), which gives the version without its operator. NuGet's and Maven's bare versions are exact.
- **Anything else:** a range, a dynamic version (`1.+`, `latest.release`, Maven's `RELEASE`/`LATEST`, `1.*`, `*`, `any`), a helm partial version (`1.2`), or a composer branch (`dev-main`, `1.x-dev`). It gives a versionless package URL, design tier, the requirement as written in `waybill:requirement-ranges`, and the reader's `waybill:unresolved-reason`. Maven and NuGet range components were source tier with no reason before.
- **No version declared:** an SDK, path or git dependency, or a bare one (pub, cocoapods, hex, an OTP application in an `.app.src`, a Maven dependency nothing manages) is versionless too. It was `@unspecified` or `@unknown`, and `waybill:requirement-ranges` records nothing for it.

A `+` inside a version is build metadata, not a dynamic version. With a lockfile, the locked version, as before.

**Cross-reader consistency gap** (see §4): only NuGet emits the
`waybill:unresolved-reason` annotation today. Other design-tier readers set
`waybill:sbom-tier: "design"` and use a versionless PURL, but don't attach a
human-readable reason. Consumers should treat annotation ABSENCE as "no
reason provided", not "component was resolved".

**Readers without per-ecosystem sections in this doc**: waybill supports
additional ecosystems whose readers exist in source but don't yet have
dedicated sections here — **cocoapods, composer, dart, elixir, erlang,
haskell, helm, scala, ipk**. Each of those readers emits design-tier
fallback per the same convention (versionless PURL + `sbom_tier: "design"`).
Documenting these ecosystems' per-section coverage is a separate follow-up.

**Erlang and Elixir (spec 1997):**
- An OTP application's directory is the parent of `src/` (`<project>/src/<name>.app.src` → `<project>`), in `waybill:workspaces-detected`, `waybill:workspace-member`, a `--split` manifest's `source_dir` and `--project-discovery` (#1873).
- With a `rebar.lock`, a dependency `rebar.config` declares under a profile and the lock lacks is still emitted (design tier, the profile's scope). rebar3 locks the default profile only (3.27.1, measured), so the config is its one source (#1299). The lock records each package's depth but not its parent, so lock entries have no edges.
- A `mix.lock` hex entry's dependency list gives edges to the listed packages the lock holds. A non-optional one the lock lacks is a C115 `waybill:unresolved-declared-dep` name; an optional one is legitimately absent and is not named. A lock entry `mix.exs` does not declare has no scope of its own, so scope propagation decides it: a dev-only dependency's transitives are `development` (#1298).

### 3. Detection recipes (jq for CycloneDX + SPDX)

The `waybill:sbom-tier` property is emitted on every component that carries
a tier classification. Consumers filter by grepping this property.
All recipes below use jq 1.6+ syntax and have been verified against real
waybill-emitted SBOMs.

**Recipe 1 — Filter to source-tier only (CycloneDX)**:

```bash
jq '[.components[] | select(any(.properties[]?; .name == "waybill:sbom-tier" and .value == "source"))]' <sbom.cdx.json>
```

Returns a JSON array of components whose `waybill:sbom-tier` property is
`"source"`. Verified 2026-08-05 against `orleans.postfix.cdx.json`
(1020 source-tier components returned; 20 design-tier excluded).

**Recipe 2 — Filter to design-tier only (CycloneDX)**:

```bash
jq '[.components[] | select(any(.properties[]?; .name == "waybill:sbom-tier" and .value == "design"))]' <sbom.cdx.json>
```

Returns design-tier components (versionless PURLs). Verified against
`orleans.postfix.cdx.json` (20 design-tier components returned).

**Recipe 3 — Filter to source-tier only (SPDX 2.3)**:

```bash
jq '[.packages[] | select(any(.annotations[]?; .comment | test("\"waybill:sbom-tier\"[^\"]*\"source\"")))]' <sbom.spdx.json>
```

The `waybill:sbom-tier` value is embedded inside a JSON envelope in the
`annotations[].comment` field (waybill's milestone-071 annotation envelope).
The regex matches the specific field:value pair inside that envelope.

**Recipe 4 — Filter to design-tier only (SPDX 2.3)**:

```bash
jq '[.packages[] | select(any(.annotations[]?; .comment | test("\"waybill:sbom-tier\"[^\"]*\"design\"")))]' <sbom.spdx.json>
```

Same pattern as Recipe 3 for the design-tier value.

**Recipe 5 — Extract `waybill:unresolved-reason` per design-tier component (CycloneDX)**:

```bash
jq '.components[] | select(any(.properties[]?; .name == "waybill:sbom-tier" and .value == "design")) | {purl, reason: (.properties[]? | select(.name == "waybill:unresolved-reason") | .value)}' <sbom.cdx.json>
```

Returns one object per design-tier component with its unresolved-reason.
**Note**: only NuGet-emitted design-tier components currently include
this annotation (see §4). Non-NuGet design-tier components return
`{"purl": "…", "reason": null}` from this recipe — treat null as "no
reason provided", not "component was resolved".

**Recipe 6 — Count components per tier**:

CycloneDX:

```bash
jq -r '.components[]? | .properties[]? | select(.name == "waybill:sbom-tier") | .value' <sbom.cdx.json> | sort | uniq -c
```

SPDX 2.3:

```bash
jq -r '.packages[]? | .annotations[]?.comment | capture("\"waybill:sbom-tier\"[^\"]*\"(?<v>[a-z]+)\"") | .v' <sbom.spdx.json> | sort | uniq -c
```

Both return a per-tier count line like:

```text
      20 design
    1020 source
```

The counts sum to the total component count of components that carry
a tier annotation. Components without a `waybill:sbom-tier` (rare — mostly
operator-supplemented components from `--supplement-cdx`) are excluded from
these totals.

### 4. The waybill:unresolved-reason annotation

When waybill emits a design-tier component because its version can't be
resolved, it MAY attach a human-readable string annotation explaining why.
This helps operators quickly identify the missing input (lockfile? CPM
entry? something else?) and remediate.

**Where the annotation appears**:

- **CycloneDX**: as a `properties[]` entry alongside `waybill:sbom-tier`:

  ```json
  {
    "purl": "pkg:nuget/Aspire.Hosting.AppHost",
    "properties": [
      {"name": "waybill:sbom-tier", "value": "design"},
      {"name": "waybill:unresolved-reason", "value": "no Version= on <PackageReference>, no CPM entry in Directory.Packages.props, no packages.lock.json entry"}
    ]
  }
  ```

- **SPDX 2.3**: embedded in an `annotations[].comment` field inside the
  milestone-071 annotation envelope (schema `mikebom-annotation/v1`, field
  `waybill:unresolved-reason`, value the reason string).

- **SPDX 3.0.1**: as an `Annotation` element attached to the component.

**Adoption status (as of 2026-08-05)**: **only the NuGet reader** emits this
annotation today. Discovered via `grep -rn '"waybill:unresolved-reason"'
waybill-cli/src/` — the annotation was introduced by [#653](https://github.com/kusari-oss/waybill/pull/656)
as part of the 2026-08-04 NuGet audit follow-up.

**Consumer interpretation guidance**:

- **Present** — the string tells the operator which lockfile or manifest field
  is missing. Downstream tools SHOULD surface the string verbatim to human
  reviewers as remediation guidance.
- **Absent** — treat as "no reason provided", NOT as "component was
  resolved". Consumers MUST rely on `waybill:sbom-tier: "design"` as the
  authoritative tier signal; the reason string is supplementary.

**Cross-reader consistency gap** — the other 17 design-tier-emitting readers
(cargo, gem, maven, npm, pip, kotlin_dsl, yocto, cocoapods, composer, dart,
elixir, erlang, haskell, helm, scala, pants_shell, pants_go) do NOT emit
this annotation. A follow-up issue tracks universalizing it across all
readers so consumers get consistent explanations regardless of ecosystem.

**Concrete value shape** — the one currently-emitted example, from NuGet:

> `no Version= on <PackageReference>, no CPM entry in Directory.Packages.props, no packages.lock.json entry`

The string names the specific waybill resolution ladder that ran out. Other
readers adopting this annotation SHOULD use similar
"named-inputs-that-failed" strings so operators can identify the specific
remediation.

### 5. When design-tier is enough vs when it isn't

The single most important consumer-facing question about design-tier SBOMs
is: **can I make decisions from this data?** The answer depends on the
decision.

**Design-tier is enough for**:

- **Compliance attribution** — CISA 2026 Minimum Elements requires component
  identity but doesn't mandate exact-version resolution for every entry.
  Design-tier components with versionless PURLs satisfy component-name
  disclosure obligations.
- **Contract audits** — "does the vendor use component X?" is answerable
  from a design-tier PURL that shows `pkg:cargo/tokio` even without an
  exact version.
- **Declared-inventory manifests** — legal / procurement reviews focused on
  what the developer authored (not what was actually pulled in transitively).
- **Third-party-code disclosure** — enumerating direct dependencies for
  license-attribution notices in shipped software.
- **First-pass architectural review** — understanding what a project _intends_
  to depend on, without needing the build to have run.

**Design-tier is NOT enough for**:

- **Exact-version CVE scanning** — this is the highest-impact caveat. A
  vulnerability scanner running an exact-version CVE match against a
  versionless PURL like `pkg:cargo/serde` produces **silent false negatives**:
  the query returns "no matching CVEs" not because the component is safe,
  but because there's no version to match against. This is not a loud error;
  it's a quiet miss. Consumers running vuln scans MUST filter to source-tier
  only (see [Recipe 1](#3-detection-recipes-jq-for-cyclonedx--spdx)) OR
  upgrade the SBOM to source-tier first (see §7).
- **Transitive-graph analysis** — design-tier reflects declared dependencies
  only, not the full resolved transitive closure. Analysis that depends on
  the full graph (e.g., "does anything I depend on transitively pull in
  log4j?") requires source-tier resolution via a lockfile.
- **Transitive license-conflict analysis** — determining GPL contamination
  through transitive deps requires the resolved graph, not the declared set.
- **Dependency-confusion detection** — this requires knowing exactly which
  package resolved from which registry, which is a source-tier artifact.
- **SLSA level-3+ provenance claims** — SLSA build-integrity requirements
  presume the full resolved dependency graph is captured.

**The interpretive frame** — think of design-tier as **"declared inventory"**
and source-tier as **"resolved inventory"**. Both are legitimate SBOM shapes
for different questions. A design-tier SBOM answers "what did the developer
write into their manifests?"; a source-tier SBOM answers "what did the build
actually pull in?". Consumers acting on the wrong tier for their question
get systematically-wrong answers.

Waybill emits both tiers side-by-side when the input source tree contains
both lockfile-covered and lockfile-less projects — see §1's multi-tier
statement. Downstream filtering to the right tier for the task is the
consumer's responsibility; §3 provides the `jq` recipes.

### 6. Design-tier and the graph-completeness annotation

Waybill emits a document-scope `waybill:graph-completeness` annotation
(milestone 158) that summarizes whether the emitted SBOM has full transitive
coverage. Design-tier components interact with this signal directly: because
design-tier means the resolver ran out of authoritative inputs, transitive
edges below those components are often missing, and the completeness value
degrades to `"partial"`.

**The annotation shape** (CycloneDX `metadata.properties[]`):

```json
{"name": "waybill:graph-completeness", "value": "partial"}
{"name": "waybill:graph-completeness-reason", "value": "orphaned-components-detected: 570 component(s) not reachable from root"}
```

**Two distinct "partial" causes to distinguish**:

1. **Design-tier fallback** — components with `sbom_tier: "design"` exist,
   and their transitive edges are unknown to waybill. This is a
   resolver-input limitation, not a scanner bug.
2. **Unreachable-from-root orphans** — components exist in the SBOM but no
   dependency edge points from a root component to them. This can happen
   when a package-DB reader (e.g., dpkg) discovers system-installed
   packages that no application manifest references.

Both classes surface as `waybill:graph-completeness: partial`, but they
have different reason codes in the `waybill:graph-completeness-reason`
string. Consumers wanting to distinguish them should parse the reason
string OR count design-tier components separately.

**Recipe — extract completeness signal + reason**:

```bash
jq '.metadata.properties[]? | select(.name | startswith("waybill:graph-completeness"))' <sbom.cdx.json>
```

Returns both the completeness classification (`full` / `partial`) and the
reason string. For a design-tier-heavy scan the reason often names
"orphaned-components-detected" (design-tier components are orphans from
the perspective of the transitive graph pass) OR a design-tier-specific
reason code depending on the scan shape.

**Cross-reference**: see [component-tiers.md](reference/component-tiers.md)
for the file-tier orphan-fallback contract (a related but distinct
completeness surface).

### 7. Upgrading design-tier to source-tier

For each ecosystem with a design-tier fallback, there's a specific action the
operator can take to promote the components to source-tier before the next
scan:

- **cargo** — `cargo generate-lockfile` (or `cargo update`) writes `Cargo.lock`.
  Every dep gets a resolved version + checksum on the next waybill scan.
- **gem** — `bundle install` (or `bundle lock --update`) writes `Gemfile.lock`.
- **maven** — There's no in-tree solution for maven without shelling out to
  `mvn dependency:tree` (waybill doesn't shell to mvn today). Operators wanting
  full transitive resolution should either (a) commit a Gradle dependency-lock
  file (`gradle.lockfile` / `buildscript-gradle.lockfile` — waybill parses
  these) or (b) supply externally-known versions via `--supplement-cdx`.
- **npm** — Any of `npm install` / `pnpm install` / `yarn install` / `bun
  install` writes the ecosystem's lockfile.
- **nuget** — Add `<RestorePackagesWithLockFile>true</RestorePackagesWithLockFile>`
  to the `.csproj`, then run `dotnet restore`. Writes `packages.lock.json`
  alongside the project.
- **pip** — `uv lock` (or `pip-compile` / `poetry lock`) writes a resolved
  lockfile waybill's pip reader can consume.
- **kotlin** — `--include-declared-deps` opts into design-tier emission
  (this is the "trigger", not an upgrade). Full source-tier is
  available via milestone-235 `--gradle-resolve` (invokes the Gradle
  wrapper — requires JDK on `$PATH`) OR by committing a
  `gradle.lockfile` (milestone-106 flat-list). External
  supplementation via `--supplement-cdx` remains available.
- **haskell** — `cabal freeze` writes `cabal.project.freeze`, or `stack` writes
  `stack.yaml.lock`. A project that builds through **Nix** needs neither:
  since milestone 926 (#947) waybill resolves versions through the nixpkgs
  revision `flake.lock` already pins, automatically and by default. See
  [nixpkgs-resolved Haskell versions](#nixpkgs-resolved-haskell-versions)
  below.
- **yocto** — Recipe scope is inherently design-tier; source-tier is provided
  separately by the yocto opkg installed-DB reader when a built image is
  available.
- **golang** — Rare in practice (go.sum is usually committed alongside go.mod).
  If missing, run `go mod tidy` locally to regenerate go.sum, then re-scan.
- **swift** — Commit `Package.resolved` (usually generated by `swift package
  resolve` or by Xcode on first build). `Package.swift`-only projects will
  emit nothing (see [swift limitations](#known-limitations-swift-v01)).

**Universal operator-supplied override** — the `--supplement-cdx <file>` flag
(milestone 119) lets the operator overlay externally-known versions onto
components waybill couldn't resolve. Format: a CycloneDX SBOM whose
components carry the missing versions. Waybill merges by PURL name; the
supplement file's versions win for any design-tier components with matching
names.

**Per-ecosystem opt-in resolver flags** — waybill also exposes some ecosystem-
specific network-fetching resolvers as opt-in flags. Notable one:
`--warm-go-cache` (milestone 173) — pre-warms the Go module cache so
transitive resolution succeeds even in an offline environment. Since spec 1990
it fills the scan's own cache unless `--go-host-cache` is given. Not a
design-tier fix, but a related "how do I get more resolved components?"
lever.

#### Who a `flake.lock` belongs to

A flake's root inputs are build dependencies of the project the flake belongs
to (spec 1973, #2026). Since spec 1973 that is decided as it is for a pip
requirements file:

- **The projects of the nearest directory.** Walk up from the flake's own
  directory to the scan root; the first directory holding a project gives the
  flake to every main module there, of any ecosystem (a cargo crate, a Go
  module, a Haskell package), or to the git submodule when that is all there
  is. A project above the flake owns it when nothing nearer does; a project
  below it never does.
- **A project's directory is its own.** A cargo crate is placed by its own
  `Cargo.toml`, not by the workspace's shared `Cargo.lock`; a cargo virtual
  workspace's root holds no project.
- **No project at all:** the flake's root inputs are dependencies of the
  document's subject, with build scope, as a requirements file with no project
  is (spec 1537).

Every edge between flake inputs names its target's package URL, so it reaches
the revision its own lock pins, even when the scan holds other locks pinning
other revisions, or one lock pins two repositories of one name (#2027).

#### nixpkgs-resolved Haskell versions

A Haskell project that builds through Nix declares ranges in `.cabal` and
often ships no `cabal.project.freeze`. The versions are not unknown: the
nixpkgs revision pinned in `flake.lock` determines them. Waybill reads that
revision's generated Haskell package set and attaches the exact version plus a
SHA-256 of the source tarball.

**No flag needed.** It runs when the repository both pins a nixpkgs-shaped
input *and* declares Haskell dependencies. A repository meeting neither
condition performs no retrieval and its output is unchanged.

```bash
waybill sbom scan --path . --output sbom.cdx.json      # on by default
waybill sbom scan --path . --no-nixpkgs-haskell        # this feature off only
waybill sbom scan --path . --offline                   # all network off
waybill sbom scan --path . --nixpkgs-timeout-secs 120  # slow internal mirror
```

**The source hash lands in the native field** — CycloneDX `hashes[]`, SPDX 2.3
`checksums[]` — not an annotation. nixpkgs records it in Nix base32, and it
decodes to exactly the SHA-256 of the package's Hackage source tarball.

**Some dependencies stay versionless, and say why.** Every unresolved
dependency carries `waybill:haskell-version-unresolved-reason`:

| reason | meaning | operator action |
|---|---|---|
| `compiler-supplied` | GHC ships it; nixpkgs has no version to give | none — this is correct, see below |
| `absent-from-package-set` | the revision was read; it has no such package | check the dependency name |
| `source-unreachable` | could not reach, refused, unauthorized, or timed out | check egress to the pinned host, or raise `--nixpkgs-timeout-secs` |
| `source-unsupported` | the lock pins a bare git URL or tarball | pin a forge-hosted nixpkgs, or supply versions via `--supplement-cdx` |
| `no-exact-revision` | the lock pins a branch or tag, not a revision | re-lock so the input pins a revision |
| `offline` | `--offline` was passed | none |
| `nixpkgs-version-violates-requirement` | the revision has a version, but no range the project declares for the dependency admits it | supply the version via a freeze file or `--supplement-cdx`; the rejected version is in `waybill:nixpkgs-version-disagreement` |

`compiler-supplied` is not a failure. GHC boot libraries — `base`, `text`,
`bytestring` and friends — ship with the compiler and have no version in the
package set. Most of them *are* present in the default package set with a
version, and waybill deliberately does not use it: that version is not what
the build uses, and emitting it would look authoritative while being wrong.
This is the same set `cabal v2-freeze` declines to pin.

**A compiler-supplied package never carries a non-runtime scope** (milestone
1276, #1340). It can be reachable in the dependency graph only through a
component that is itself development- or test-only — a `buildable: False`
stanza, say — and milestone 1269's transitive propagation would then mark it
`optional` or `excluded`. That is false of it: GHC links it into every build
whatever the flags say. CycloneDX 1.6 defines `optional` as "not capable of
being called due to them **not being installed**", and instructs that a
component which is installed but prohibited from being called "must be scoped
as `required`"; `excluded` as "not reachable within a call graph at runtime".
So the propagation treats these packages as immune, the way it already treats
anything a runtime path reaches. The exempt set is the nulled names of the
compiler series the flake names — never a list maintained in waybill — and it
is empty when that configuration cannot be read, which exempts nothing.

The count is recorded at document scope as C202 `waybill:scope-exemptions`,
with `exempt-class` saying whether a configuration was read at all: a scan
that exempted nothing because the rule found nothing and a scan that exempted
nothing because no rule applied are different facts.

Invariant **I9** asserts the property, and **I3** carries the matching
exemption so the two partition rather than contradict.

**Internal mirrors work.** The retrieval target comes from the lock entry's
own type, owner, repository and host — a fork or self-hosted mirror is
retrieved from itself, never from upstream. If the scanning environment cannot
reach it, or it requires credentials, the scan completes with the dependencies
versionless and `source-unreachable` recorded. Waybill never prompts for
credentials and never blocks on a refused source.

**A local lockfile still wins.** If the project has both a freeze file and a
pinned nixpkgs, the freeze file's version is what waybill emits. When the two
disagree the difference is recorded in `waybill:nixpkgs-version-disagreement`
rather than silently resolved — which is exactly the question someone
comparing a Nix build to a cabal build is asking.

**A version the project's own requirement rules out is not emitted** (#1457).
The package set is read from the pinned revision and does not see a flake's
overlays, so a project that pins another release through one — for example
`packagesFromDirectory { directory = ./nix/deps; }` — builds a version the
package set does not carry. When no requirement range the project declares
for a dependency admits the package set's version, the dependency stays
versionless with `nixpkgs-version-violates-requirement`, the rejected version
is recorded in `waybill:nixpkgs-version-disagreement` with `"emitted": null`,
and `waybill:nixpkgs-haskell-resolution` counts it under `disagreements`. An
overlay that pins a version the declared range still admits is not detected:
reading overlays needs evaluation (#1283).

#### The transitive runtime closure

Since milestone 985 (#962), waybill does not stop at the dependencies a
project *declares*. It walks each one's own runtime dependencies through the
same pinned package set, so the document describes what the build actually
contains rather than only what the author named.

**Measured on three real Nix-built Haskell projects**, the Haskell component
count grows by **1.5–3.8×**:

| project | declared | with the closure |
|---|---|---|
| a small library | 21 | 53 |
| a mid-sized client library | 44 | 190 |
| `haskell-language-server` | 165 | 459 |

Cross-checked against `nix eval` of the same revision: on one project the
resolved set matches nix's own closure **exactly** — 167 components, same
names, same versions, nothing missing.

**It is the RUNTIME closure.** Waybill walks `libraryHaskellDepends` and
`executableHaskellDepends`. Test and benchmark dependencies are deliberately
excluded: they are not in the built artifact, and including them would roughly
double the document again (measured 7.3× and 9.8×). Tracked as issue #985.

**Telling declared from transitive.** Every Haskell component carries
`waybill:nixpkgs-component-origin`, valued `declared` or `transitive`:

```bash
# only what the project itself declares
jq '[.components[] | select((.properties // [])[]
    | select(.name=="waybill:nixpkgs-component-origin") | .value=="declared")]
    | length' sbom.cdx.json
```

The marker is on **every** Haskell component, declared ones included — so its
absence means "waybill's nixpkgs resolver never examined this", not "declared".
Do not infer origin from a component's position in the dependency graph:
CycloneDX synthesizes a root edge to every unreferenced component when the
root declares none, under which every closure member would look declared.

**What the closure did** is recorded once, at document scope, in
`waybill:nixpkgs-haskell-closure`:

```json
{"declared": 165, "transitive": 294,
 "unresolved": {"compiler-supplied": 8}, "relations-walked": 2817}
```

`relations-walked` is there to separate "few components because the project is
small" from "few components because the walk stopped early" — two states with
identical component counts and different causes.

**Turning it off.** The closure is on by default. It can be suppressed without
giving up declared-dependency versions, which are separately valuable:

```bash
waybill sbom scan --path . --no-nixpkgs-haskell-closure   # closure off, versions kept
waybill sbom scan --path . --no-nixpkgs-haskell           # the whole pass off
```

**A transitively-reached package that cannot be resolved is still emitted**,
versionless and carrying the same
`waybill:haskell-version-unresolved-reason` a declared dependency would. It
was read from another package's dependency list, so it genuinely exists;
omitting it would leave a hole in the graph rather than an honest gap.

#### Ecosystem identity for closure components (`pkg:pypi`)

Since milestone 1366 (#1365), a closure component that is a **published PyPI
package** can carry `pkg:pypi/<name>@<version>` instead of `pkg:generic/…`.
The difference matters for exactly one reason: `pkg:generic` names no
ecosystem, so no vulnerability feed can match it. Measured on a pinned
closure, 781 of 942 components were generic and therefore unanswerable to a
"is this build affected by CVE-X" query.

A candidate is a derivation whose `name` carries a **versioned** interpreter
prefix (`python3.13-urllib3`) while its `pname` carries the bare project name.
The versioned part of that rule is load-bearing: a bare `python-` prefix
matches nixpkgs setup hooks, which are build machinery rather than packages.

**What the identifier claims, precisely.** waybill confirms through the same
deps.dev resolution path the enrichment pass uses that a published package
exists at that name and version, and emits the ecosystem identifier only if it
does. That establishes **existence**, not that this derivation *is* that
project. For a name that is both a published project and a plausible local
one, existence-confirmation accepts it. Every re-identified component
therefore discloses that its identity was derived and on what evidence —
natively in CycloneDX `evidence.identity[]`, and as the
`waybill:closure-ecosystem-identity` annotation in SPDX 2.3 and SPDX 3 — so a
consumer can weigh the claim rather than having to infer it from the
identifier's shape.

**Three populations are deliberately left generic**, and changing them would
be a regression:

| population | measured | why generic is right |
| --- | --- | --- |
| closure members — patch files, source tarballs, build fragments | 539 | they are not published packages in any ecosystem |
| C and system packages (`openssl`, `curl`, `zlib`) | ~150 | no PURL ecosystem exists for them; the right carrier is a CPE |
| build hooks, compilers, interpreters | 16 | build machinery |

**Confirmation needs the network, and declines to guess without it.** Under
`--no-deps-dev`, `--no-deps-dev-license` or `--offline`, nothing is confirmed
and every component keeps the identifier it has today. That is not a silent
fallback: the document-scope `waybill:closure-ecosystem-identity-outcome`
record names how many candidates were found, confirmed, declined and left
unchecked, and why — so a closure with no Python packages is distinguishable
from a confirmation step that never ran.

```bash
waybill sbom scan --path . --nix-closure                 # confirmation on
waybill sbom scan --path . --nix-closure --no-deps-dev   # candidates recorded, none confirmed
```

#### CPE candidates for closure components

Since milestone 1367 (#1371), a nix-closure component whose name matches
waybill's curated CPE mapping table and whose version is a **release
identifier** carries CPE 2.3 candidates alongside its PURL. Before that, a
`--nix-closure` scan emitted **zero** CPEs for every component: the synthesis
pass ran before the closure's components joined the set, so it never saw one.

Measured on a pinned closure, this gives CPEs to the C libraries an
NVD-backed scanner most wants to find — `openssl`, `curl`, `zlib`, `sqlite`,
`pcre2`, `llvm` — and, because the pass is not closure-specific, to every
other component that reaches it with no CPEs and a usable version.

**What a CPE here claims.** It is a *candidate*, not an assertion. No
authoritative CPE source exists, vendor slugs vary across NVD records (`curl`
lives under both `haxx:curl` and `curl:curl`), so waybill emits several per
component and a downstream matcher takes the union. A candidate derives from
a **name match** in a curated table; it is not proof that the closure's
`llvm 21.1.8` is the product NVD calls `llvm:llvm`.

**What never gets one:**

| population | why |
| --- | --- |
| closure members — patch files, source tarballs, build fragments | `zlib-1.3.2.tar.gz` is named after zlib and is not zlib; the component that *is* zlib is emitted separately |
| non-release versions — `0-unstable-2018-06-17`, `21.1.6+apple-sdk-26.4`, `26.05pre-git` | a CPE's version field is a release identifier, and a candidate built from these matches nothing |
| names with no mapping row | silent by design; adding a row is a one-line change |
| components that already carry CPEs | including everything supplied via `--supplement-cdx`, which always wins |

**Reading the coverage record.** Every document carries
`waybill:cpe-coverage` at document scope with two counts:

```json
{"schema":"waybill-cpe-coverage/v1","with_candidates":77,"eligible_unmapped":264}
```

The second count is usually the larger, and that is expected rather than a
problem — on a Haskell closure most eligible components are `pkg:hackage`, for
which the synthesizer has no mapping at all. The two counts exist so that
*"this scan had nothing to work with"* and *"the synthesis pass never ran"*
are different documents. They were the same one, zero CPEs either way, from
milestone 097 until milestone 1367 — which is how the defect survived.

### 8. Contributor guidance (implementing design-tier in a new reader)

Contributors implementing a new ecosystem reader should follow the
cross-reader design-tier convention when resolution can't produce a
version:

**The 4-field convention**:

1. **PURL shape**: emit a **versionless** PURL when the version is empty —
   `pkg:<type>/<name>` (no `@` segment). Consumer vulnerability scanners
   doing exact-version CVE lookups get "no match" instead of a false
   positive on an `@unresolved` literal.
2. **`sbom_tier: Some("design".to_string())`** on the `PackageDbEntry`.
   This is the authoritative tier classifier.
3. **`waybill:unresolved-reason` annotation** — a human-readable string
   explaining WHY the version couldn't be resolved (which lockfile is
   missing, which manifest field was empty, etc.). Currently only NuGet
   emits this; adopting it in your new reader helps close the [cross-
   reader consistency gap](#4-the-waybillunresolved-reason-annotation).
4. **Explicit trigger condition** documented in the reader's module doc-
   comment — spell out the specific "when X and Y and Z, fall through
   to design-tier" logic. Ambiguous fallbacks are hard for consumers
   to interpret and for future maintainers to reason about.

**Precedent readers to copy from** (verified 2026-08-05):

- `waybill-cli/src/scan_fs/package_db/gem.rs:385-402` — `build_gem_purl`
  handles the versionless-when-empty pattern cleanly. Look at how the
  `if version.is_empty()` branch produces `pkg:gem/<name>` vs the else
  branch producing `pkg:gem/<name>@<version>`.
- `waybill-cli/src/scan_fs/package_db/nuget/mod.rs:113` — `read_one_project`
  demonstrates the complete pattern post-[#653](https://github.com/kusari-oss/waybill/pull/656):
  4-step resolution ladder, versionless PURL fallback, `sbom_tier: "design"`
  emission, AND the `waybill:unresolved-reason` annotation.
- `waybill-cli/src/scan_fs/package_db/nuget/mod.rs:435` — `build_nuget_purl`
  is the constructor showing the branching `if version.is_empty()` /
  `format!("pkg:nuget/{}")` vs `format!("pkg:nuget/{}@{}")` shape.

**Anti-pattern to avoid — the `@unresolved` sentinel bug**: prior to
[#653](https://github.com/kusari-oss/waybill/pull/656), the NuGet reader
used a hardcoded `UNRESOLVED_VERSION_SENTINEL = "unresolved"` string,
emitting invalid PURLs like `pkg:nuget/Foo@unresolved`. Downstream SBOM
consumers (Trivy fs-scanning the emitted CDX, DependencyTrack)
**dropped these entries silently** — the string `unresolved` is not a
valid SemVer, so purl-spec-validating tools skip the components. **Do
not invent your own sentinel string.** The design-tier + versionless-PURL
convention above is the correct fallback shape.

**Testing your new reader's design-tier path** — add regression tests
following the pattern in
`waybill-cli/src/scan_fs/package_db/nuget/mod.rs::tests::unresolved_version_emits_design_tier_versionless_purl`
(post-#653): verify the PURL is versionless, verify `sbom_tier` is
`Some("design")`, and verify the annotation shape.

---

## Dependency claims (spec 1986)

A component's dependencies are claimed `complete` (CycloneDX `compositions[]`, SPDX 3 `completeness`) only when the scan read that component's own dependency list: a source records it and the reader turns it into edges. Otherwise the component claims `unknown` on its own, and `waybill:graph-completeness-reason` names its ecosystem under `transitive-edges-unresolvable`.

| Reader | Read | Not read |
|---|---|---|
| maven | an in-tree module; a POM in a repository inside the tree, with or without its JAR (spec 1987, #2122); a POM in the host's repository with `--maven-host-repository` (#2121); a JAR's embedded POM; in each case only when every dependency it lists reaches a component; deps.dev's graph online | a `pom.xml` dependency whose POM is not in the tree, or only in the host's repository without the flag; a JAR identified by `pom.properties` or a distribution sidecar |
| pip | `uv.lock`, `poetry.lock`, Pants locks, a `pylock.toml` table with a `dependencies` key, a requirements file with any `# via` line, an installed `dist-info` | a requirements file with no `# via` line, a `pyproject.toml` pin, `Pipfile.lock`, a `pylock.toml` table with no `dependencies` key |
| nuget | `packages.lock.json`; a `.deps.json` package its runtime target lists (spec 2013, #2123) | a `PackageReference` the lock does not list, a `.deps.json` package with no target entry or a dependency no `libraries` entry gives, a DLL |
| bazel | a `maven_install.json` artifact (spec 2013, #2124) | every `bazel_dep` and `WORKSPACE` archive; `MODULE.bazel.lock` records no resolved graph (its `lockFileVersion` 28 lists every version fetched, measured on #2124) |
| gradle | `--gradle-resolve`, a cached POM (with `--gradle-host-cache`) | `gradle.lockfile`, a cache coordinate whose POM is not cached |
| dart, conan, haskell, swift | the project's own manifest | `pubspec.lock`, `conan.lock`, `cabal.project.freeze`, `stack.yaml.lock`, `Package.resolved` |

A component merged from several sources counts as read if any of them read its list; a design-tier source abstains. A `Cargo.toml` or `Gemfile` (or gemspec) with no lockfile, or a `Package.swift` with no `Package.resolved`, lists its dependencies in `waybill:unnamed-declarations` instead (`cargo-lock-absent`, `gem-lock-absent`, `swift-resolved-absent`).

## Directory exclusion (--exclude-path)

Every ecosystem reader below honors operator-supplied directory exclusion via
`--exclude-path` (milestone 113, issue #108). The flag is cross-cutting —
literal paths or glob patterns suppress descent into matching directories
across every filesystem walker (Cargo, Maven, npm, pip, gem, Gradle, NuGet,
Yocto recipes, Go source modules, AND binary discovery).

Two entry forms:

- **Literal**: `--exclude-path tests/fixtures` — suppresses descent into
  any directory whose path matches the literal exactly OR starts with the
  literal followed by `/`. Path separators normalize to forward-slash at
  parse time, so backslash-separated literals (`tests\fixtures`) work
  identically.
- **Pattern**: `--exclude-path '**/testdata'` — `globset` semantics; `**`
  spans path separators. Patterns combine by union when the flag is
  repeated.

Set via the CLI flag (repeatable) OR the `WAYBILL_EXCLUDE_PATH` env-var
(platform path-list separator). When at least one entry is in effect,
emitted SBOMs carry a `waybill:exclude-path` transparency annotation
listing every entry, and a scan-end `tracing::info!` line surfaces
`excluded_entries=N excluded_literals=N excluded_patterns=N
suppressed_dirs=N` for operator inspection (milestone 118 / #343).

Built-in skip-list precedence: Waybill-internal skips (`.git`, `target`,
`node_modules`, `.cargo`, `__pycache__`, `.venv`) take precedence; an
operator cannot re-include them via `--exclude-path`. See
[`docs/user-guide/cli-reference.md` § `--exclude-path`](user-guide/cli-reference.md#--exclude-path-path_or_pattern)
for the full troubleshooting matrix + worked examples.

## Operator-supplied supplement (--supplement-cdx)

Across every ecosystem there's a class of dependencies the scanner
cannot observe: SaaS services with no on-disk footprint, vendored
libraries dropped into the source tree without a recognizable
manifest, and metadata gaps (license / supplier / copyright) on
otherwise-known components. `--supplement-cdx <PATH>` (milestone 119,
issue #326) lets the operator hand-author a small CDX 1.6 JSON file
declaring this ground truth; the merge runs once per scan, before
emission, so every output format sees the same combined view.

Three concrete use cases:

- **SaaS dependencies** (Stripe, Twilio, Auth0, …) appear under the
  emitted SBOM's `services[]` section — a CDX-native section the
  scanner never populates from on-disk evidence.
- **Vendored libraries with no manifest** appear as regular components
  tagged `waybill:source-tier = "declared"` so downstream consumers
  can distinguish declared from observed.
- **Metadata gaps** on scanner-discovered components are filled by
  the operator's declared values (licenses, supplier, copyright,
  description, externalReferences). Bytes-derived facts (hashes,
  cpe, version) the scanner read off disk continue to win.

Safety property: the operator **cannot** suppress scanner detection of
bytes-evident content. A supplement asserting "no openssl" against a
fingerprint-detected openssl still produces an SBOM containing the
openssl component; the assertion appears as an annotated conflict for
audit (`waybill:assertion-conflict`).

Provenance: when the flag is in effect, the emitted SBOM carries a
document-scope `waybill:supplement-cdx = "<path>@sha256:<hex>"`
annotation so consumers can verify which supplement file fed the
merge.

Parse / I/O / schema-validation failures fail closed before any
walker begins — no partial SBOM is ever emitted on supplement
failure. See
[`docs/user-guide/cli-reference.md` § `--supplement-cdx`](user-guide/cli-reference.md#--supplement-cdx-path)
for the full file format, hard/soft conflict-split rules, worked
example, and troubleshooting matrix.

---

## apk

**Module:** `waybill-cli/src/scan_fs/package_db/apk.rs`

**Detection:** stanza parser over `/lib/apk/db/installed`. Reads `P:`
(name), `V:` (version), `A:` (arch), `D:` (direct dependencies).

**PURL format:**
`pkg:apk/<namespace>/<name>@<version>?arch=<arch>&distro=<namespace>-<VERSION_ID>`.
The namespace is `/etc/os-release`'s `ID`, lowercased, falling back to
`alpine` when the file or the field is absent — so an Alpine rootfs reads
`pkg:apk/alpine/musl@1.2.4-r2?arch=x86_64&distro=alpine-3.19` and a Wolfi
one reads `pkg:apk/wolfi/glibc@2.38-r0?arch=x86_64&distro=wolfi-20230201`.
Same `<namespace>-<VERSION_ID>` shape, and same derivation, as deb and
rpm. This matters for lookups rather than cosmetics: OSV answers
`pkg:apk/wolfi/glibc@2.38-r0` with 44 advisories and the `alpine`
spelling of the same package with 0 (#1253).

**Evidence:** `PackageDatabase` / `manifest-analysis` at confidence 0.85.

**Dep graph:** direct dependencies only. apk's installed DB doesn't encode
transitive graph — it records only what each package declares.

**Hashes:** none. apk's installed DB doesn't carry per-package content
hashes Waybill can use.

**Enrichment:**
- deps.dev: skipped (not in deps.dev's supported ecosystems).
- ClearlyDefined: skipped (not curated).

**Known limitations:**
- apk's DB doesn't carry copyright pointers like dpkg does, so apk
  components ship with empty `licenses[]`.

---

> **Design-tier fallback**: No — always source (installed-DB scan; version is always known). See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## cargo

**Path exclusion**: see [Directory exclusion (--exclude-path)](#directory-exclusion---exclude-path).

**Module:** `waybill-cli/src/scan_fs/package_db/cargo.rs`

**Detection:** `Cargo.lock` v1-v4 parser, including versionless legacy
lockfiles. Legacy `[root]` entries, version-qualified dependencies, and
SHA-256 checksums from `[metadata]` are preserved alongside modern
per-package checksums. Scanning does not require regenerating old lockfiles.
Unknown format versions report the affected path and version.

**PURL format:** `pkg:cargo/<name>@<version>`. No namespace (crates.io is
flat). The crate's recorded `source` decides the rest (spec 1971, #2013):

| Source in `Cargo.lock` | Package URL |
|---|---|
| crates.io (`registry+https://github.com/rust-lang/crates.io-index`, or `sparse+https://index.crates.io/`) | `pkg:cargo/<name>@<version>` |
| another `registry+` or `sparse+` index, or an unknown scheme | `pkg:cargo/<name>@<version>?repository_url=<index>` |
| `git+<url>?rev=…#<commit>` (any query) | `pkg:cargo/<name>@<version>?vcs_url=git+<url>@<commit>`, plus a `vcs` reference with that value |
| path or workspace (no source) | `pkg:cargo/<name>@<version>`, `waybill:source-type` `path` or `workspace` |

A cargo-auditable binary's `crates.io` crate gets the bare URL (the
lockfile's identity, nested under the binary in CycloneDX); `registry` (an
alternate registry), `git` and `local` get `?source=<value>`.

**crates.io facts, for crates.io crates only:** the crates.io `distribution`
and `website` references, supplier `crates.io`, deps.dev and ClearlyDefined
lookups, and authors from the host's registry sources (below) go only to a crate whose
source is crates.io. A git, path, workspace or alternate-registry crate, or a
binary's crate not from `crates.io`, gets none of them, whatever its manifest's
`publish` says: a lookup by name would answer for another package (caliptra-sw's
git crate `crypto` got crates.io's unrelated `crypto`'s licence), and the page
would be a 404 (64 of caliptra-sw's 66 workspace crates). Such a crate carries
C191 `not-queried:source-not-indexed` when deps.dev ran online. Two crates of one
name and version from different sources are two components. A matcher that
ignores qualifiers still matches a git crate by its name (measured, OSV API and
osv-scanner 2.7.1).

**The host's cargo home, only with `--cargo-host-cache` (spec 1988, #2130,
#2023):** by default the cargo reader reads nothing from the scanning host's
cargo home, so one commit gives one document on every host. With the flag, a
directory scan reads `$CARGO_HOME` (else `~/.cargo`):

| Cache | Read for | Recorded |
|---|---|---|
| `registry/src/<index>/<crate>-<version>/Cargo.toml`, crates.io's index directories only | a crates.io crate's `authors`, emitted as its authors (CycloneDX `authors[]`, SPDX 2.3 `originator` for the first, SPDX 3 `originatedBy`); its supplier stays `crates.io` | C340 `{"cache": "cargo-registry-src", "fields": ["authors"]}` |
| `git/checkouts/<repo>-<hash>/<prefix>/`, the checkout whose `HEAD` is the pinned commit (spec 1977) | a git crate's licence, from its own manifest (workspace inheritance resolved in the checkout) | C340 `{"cache": "cargo-git-checkout", "fields": ["licenses"]}` |

An image scan never reads the host's cargo home, nor a cargo home inside the
image.

**`cargo metadata`, online, only with `--cargo-host-cache` (spec 1990, #2134):**
the reader's `cargo metadata --offline --locked` call (feature activation,
proc-macro crates and build-only edges; milestone 205, spec 1976) resolves
against the host's cargo home, so it runs only on an online directory scan
with the flag. Without it, the scan takes the offline path: the manifest's own
default-feature closure where that settles activation, otherwise C199
`absent-no-cargo-host-cache` on each declared-optional dependency, and a
stderr warning naming the flag when a cargo home exists. With it, each crate
whose scope in a document `cargo metadata` decided carries C345 `{"source":
"cargo-home", "from": "cargo metadata", "decided": ["scope"]}`: the scopes are
derived again without what it said, and the crates that differ get the
record. A stale `Cargo.lock` is detected by that call (`--locked`), so it is
reported as `absent-lockfile-stale` only with the flag.

**Evidence:** `PackageDatabase` for lockfile entries; `FilePathPattern`
for `.crate` files in `~/.cargo/registry/cache`.

**Cached crates (spec 1970):** any other `.crate` file the scan reaches
(a non-dot `CARGO_HOME` such as `/usr/local/cargo`, a copied cache) is read as
its package, from its own `<name>-<version>/Cargo.toml`: name, version and
declared licence, with the file's SHA-256 (equal to `Cargo.lock`'s
`checksum`) and SHA-512. It is not opened, so the crate's own `Cargo.lock`
(its development dependencies) adds nothing. A locked copy of the same crate
keeps its fields and gains the archive's path, SHA-512 and licence. A
`.crate` whose manifest cannot be read is opened as before. Cataloger
`crate_file`; evidence kind `crate-file`.

**Dep graph:** full tree. Cargo.lock's `[[package]].dependencies` array
encodes every edge.

**Hashes:** `Cargo.lock` `[[package]].checksum` (SHA-256), from any registry,
flows through to CycloneDX `components[].hashes[]`.

**Enrichment** (crates.io crates only):
- deps.dev: fetches declared licenses and VCS URLs. Without deps.dev,
  cargo license coverage drops to zero (crates.io doesn't publish licenses
  into `Cargo.lock`, only into `Cargo.toml`).
- ClearlyDefined: concluded licenses from CD's cratesio provider.

**Source-type markers:**
- `workspace` — workspace-local crates (no `source`).
- `git`, `path`, `url` — non-registry sources.
- `(none)` — normal registry crates.

---

> **Design-tier fallback**: Yes — automatic when a `Cargo.toml` declaration has no matching `Cargo.lock` entry. Versionless `pkg:cargo/<name>` emitted. See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix) and [§7 upgrade](#7-upgrading-design-tier-to-source-tier).

---

## deb

**Module:** `waybill-cli/src/scan_fs/package_db/dpkg.rs`, with DEP-5
copyright parsing in `scan_fs/package_db/copyright.rs` and per-file deep
hashing in `scan_fs/package_db/file_hashes.rs`.

**Detection:** stanza parser over `/var/lib/dpkg/status`, plus per-package
`/var/lib/dpkg/info/<pkg>.list` manifests for deep-hash occurrences.

**PURL format:** `pkg:deb/debian/<name>@<version>?arch=<arch>&distro=<namespace>-<ver>`
(e.g., `distro=debian-12`, `distro=ubuntu-24.04`, `distro=kali-rolling`).

Canonicalization (strict — reference-implementation-conformant):

- `+` in name and version → `%2B`.
- `:` in version (epoch separator) → literal, inside `@<version>`, not as
  a qualifier.
- `~` in version → literal.
- `distro=<namespace>-<VERSION_ID>` is the canonical form across deb, rpm,
  and apk — one shape so downstream consumers don't need per-ecosystem
  branching. Namespace is the debian/ubuntu/kali/etc. slug; `VERSION_ID`
  is the numeric or codename value from `/etc/os-release`.
- Auto-detected from `<rootfs>/etc/os-release` (`ID` + `VERSION_ID`);
  overridable via `--deb-codename <value>` which stamps the full
  qualifier value verbatim.

See [purls-and-cpes.md](architecture/purls-and-cpes.md) for the full
rationale.

**Evidence:** `PackageDatabase` / `manifest-analysis` at confidence 0.85.

**Dep graph:** full tree from dpkg `Depends:` fields. `Provides:` and
virtual packages are not currently modeled (dangling edges to virtual
packages are dropped by the resolve-stage guard rail).

**Hashes:**
- **Deep hash mode (default):** every file listed in the package's
  `.list` manifest is stream-hashed (SHA-256). Results emit as
  `evidence.occurrences[]` with per-file SHA-256 + dpkg MD5 cross-reference
  in `additionalContext`.
- **`--no-deep-hash`:** SHA-256 of the dpkg `.md5sums` file itself as a
  per-package fingerprint. Microseconds per package; component-level
  identity only; no per-file occurrences.
- Component `hashes[]` is populated in both modes (deep hash yields a
  per-component Merkle root over the listed files; fast mode yields the
  `.md5sums` hash).

**Licenses:** DEP-5 `/usr/share/doc/<pkg>/copyright` parsing, plus
standalone `License:` stanzas, modern `SPDX-License-Identifier:` tag, and a
multi-line recogniser for canonical FSF license-grant prose (catches
`debian-archive-keyring`, `libcrypt1`, `libsemanage2`, `libgcc-s1`, GCC
base libs that ship license grants verbatim).

**Enrichment:**
- deps.dev: skipped (not in deps.dev's supported ecosystems).
- ClearlyDefined: **Planned (next priority).** CD's `deb` type curates
  licenses from Debian's upstream copyright-file server and would fill the
  gap for images that strip `/usr/share/doc/<pkg>/copyright`. See
  [the sbomqs deferred list](architecture/licenses.md#deferred-sbomqs-score-lift).

---

> **Design-tier fallback**: No — always source (installed-DB scan; version is always known). See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## gem

**Path exclusion**: see [Directory exclusion (--exclude-path)](#directory-exclusion---exclude-path).

**Module:** `waybill-cli/src/scan_fs/package_db/gem.rs`

**Detection:** `Gemfile.lock` indent-structure parser + walker over
`specifications/*.gemspec` files. The gemspec walker catches Ruby stdlib
and default gems that are invisible to `Gemfile.lock`.

**PURL format:** `pkg:gem/<name>@<version>`.

**Platform variants (spec 1993, #1211):** `Gemfile.lock` lists a gem once per platform it resolved (`ffi (1.17.2)`, `ffi (1.17.2-arm64-darwin)`). A spec line splits at its first `-`, as Bundler's parser does: the version before it, the platform after. The lines of one name and version are one component, `pkg:gem/ffi@1.17.2` with no `platform` qualifier, as the `.gem` and installed readers name it (spec 1970), carrying `waybill:gem-platforms` (C346): the platforms in lock order, as the lockfile writes them, `ruby` for a line with none; written only when one is not `ruby`. A dependent's edge goes to that component, and its dependencies are the union of the variants'.

**Applications in archives (spec 1993, #1829):** a `Gemfile` application with no gemspec at an opened archive's root is named after the outermost archive's file name without its extensions (`pkg/waybill-fixture-app.gem` → `waybill-fixture-app`), not the numbered scratch directory it was extracted to. For a source tarball or zip, the stem splits at its last `-` followed by a digit into name and version (`waybill-fixture-a-1.0.0.tar.gz` → `waybill-fixture-a@1.0.0`) when nothing else gives a version. The other readers that name a module after its directory (CocoaPods, Elixir, Erlang, Kotlin DSL, Gradle, a nameless npm project, sbt) take the archive's name the same way.

**Authors and supplier (spec 1989, #2136, #2065):** an installed gemspec's `authors` (or singular `author`), one per element, are the gem's authors: CycloneDX `authors[]`, SPDX 2.3 `originator` (the first), SPDX 3 `originatedBy`. Its supplier is `RubyGems`. The project's own gem (a main module from a top-level `*.gemspec`) carries its gemspec's authors and no supplier: the scanned tree is not the registry's copy. A gemspec's `email` is not read, since RubyGems does not tie its entries to `authors`.

**Evidence:** `PackageDatabase` / `manifest-analysis` for lockfile entries;
gemspec-sourced entries also use `PackageDatabase`.

**Dep graph:** full tree. `Gemfile.lock`'s indent-6 lines encode per-gem
edges; gemspecs themselves carry no dep edges.

**Cached gems (spec 1970):** a `.gem` file (Ruby's gem cache, Bundler's
`vendor/cache` or `vendor/bundle`) is read as its package, from its
`metadata.gz`: name, version and declared licences, with the file's SHA-256
(rubygems.org's `sha`) and SHA-512. It is not opened as an archive. It
merges with the installed `specifications/` copy, which keeps its own fields;
the archive adds its path, its hashes, and its licences when the copy declares
none. A `.gem` whose metadata cannot be read is opened as an archive, as
before, and so is one under a dot-directory other than `.gem`, `.local`,
`.rbenv`, `.rvm`, `.asdf` or `.bundle`. Cataloger `gem_file`; evidence kind
`gem-file`.

**Hashes:** cached `.gem` files only (above). Bundler 2.5+ emits `CHECKSUMS` sections in
`Gemfile.lock`; the parser for them is tracked as deferred
work — see the sbomqs-score-lift items in
[the sbomqs deferred list](architecture/licenses.md#deferred-sbomqs-score-lift) (Deferred #17).

**Enrichment:**
- deps.dev: skipped (not in deps.dev's supported ecosystems).
- ClearlyDefined: fetches concluded licenses from CD's rubygems provider.

**Known limitations:**
- Bundler's full scope semantics (`:development`, `:production`,
  grouped) aren't modeled. Test-scoped gems carry the milestone-052
  native scope tag (CDX `scope: "excluded"`, SPDX 2.3
  `TEST_DEPENDENCY_OF`, SPDX 3 `LifecycleScopeType: test`); operators
  use `--exclude-scope test` to drop them.
- Interpolated gemspec versions (`"#{FOO_VERSION}"`) produce garbage
  strings — downstream PURL construction rejects them. Theoretical edge
  case; in practice gemspec versions are always literal strings.

---

> **Design-tier fallback**: Yes — automatic when a Gemfile declaration has no matching `Gemfile.lock` entry (via `build_gem_purl` at `gem.rs:385`). Also synthetic Ruby built-in gems (allowlist, milestone 162). Versionless `pkg:gem/<name>` emitted. See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## golang

**Path exclusion**: see [Directory exclusion (--exclude-path)](#directory-exclusion---exclude-path).

**Modules:** `waybill-cli/src/scan_fs/package_db/golang.rs` (source scans),
`waybill-cli/src/scan_fs/package_db/go_binary.rs` (binary scans).

### Source scans

**Detection:** `go.mod` + `go.sum` + walker over
`$GOMODCACHE/cache/download/<escaped-module-path>/@v/<version>.mod` files.
Module paths with capital letters escape as `!x` for the cache lookup
(e.g. `Microsoft/go-winio` → `!microsoft/go-winio`).

**PURL format:** `pkg:golang/<module-prefix>/<final-segment>@v<version>`.

**Dep graph:** full tree when the module cache is warm (the walker
traverses `@v/*.mod` files to discover transitive edges). When the cache
is cold, edges are populated for root → direct deps only.

**The host's module cache, only with `--go-host-cache` (spec 1990, #2129):**
by default a Go scan reads nothing from the scanning host's module cache, so
one commit gives one document on every host. That covers waybill's own walk
and the `go` toolchain it runs (`go mod why`, `go mod graph`, `go list`,
`--warm-go-cache`'s `go mod download`): each child gets the scan's own
`GOMODCACHE` and `GOPATH`, removed with the scan, plus `GOENV=off` (Go's
configuration file is not read either) and `-modcacherw`. Online, `go mod
graph` then fetches into the scan's cache through `GOPROXY`, and
`--warm-go-cache` fills that cache, not the host's. When the host has a
module cache that was not read, a directory scan says so on stderr, naming
the flag; the document does not.

**Go's build cache and `HOME` (spec 1991, #2141):** without the flag, every
`go` child also gets the scan's own build cache (`GOCACHE`), and each child
that cannot reach the network (`go version`, and on an `--offline` scan `go
list` and `go mod why`) gets the scan's own `HOME` (and `XDG_CONFIG_HOME`; on
Windows `APPDATA` and `LOCALAPPDATA`). Go writes its telemetry under the user's
configuration directory and ignores `GOTELEMETRY=off` in the environment
(measured with go 1.27.5), so this is what keeps an offline Go scan from
writing anything under the scanning user's home. The children that may fetch
modules (`go mod graph`, `go mod download`, and online `go list` and `go mod
why`) keep the user's `HOME`, for private-module credentials, so an online
scan may still write Go telemetry there. The build cache does not change the
document; a cold one costs about 0.3 s on `go-opentelemetry` against a user's
warm one. Without the flag no `go env` runs either: the warning finds the
host's cache from `$GOMODCACHE`, `$GOPATH` and `$HOME` alone.

With the flag, a directory scan finds the host's cache as `go` does: `go env
GOMODCACHE` when `go` is on PATH, else `$GOMODCACHE`, else the first
`$GOPATH` entry's `pkg/mod`, else `~/go/pkg/mod`. Each fact the host's cache
decided carries C345 (`source` `go-module-cache`):

| Fact | `from` | `decided` |
|---|---|---|
| a module's requires, read by waybill's walk | the `.mod` file relative to the cache, as Go names it (`cache/download/<case-escaped path>/@v/<version>.mod`) | `dependencies` |
| a module's requires, from `go mod graph` (online) | `go mod graph` | `dependencies` |
| a `go mod why` verdict: `not-needed`, or a needed or test-only verdict on a module the flat fallback found (which would otherwise be marked `unknown`) | `go mod why` | `build-inclusion` (and `scope` for a test-only verdict that set it) |

An image scan never reads the host's module cache, with or without the flag.
A module cache inside the scanned root (an image's `/root/go/pkg/mod`,
`/home/*/go/pkg/mod`) is the artifact's own, is always read, and is not
recorded.

**Which modules are read (spec 1974):** every `go.mod` under the scan
root, including those under `.`- and `_`-prefixed directories
(`.citools/`, `_tools/`, kubernetes' `_mock/`). The Go tool's `./...`
skips those directories when it builds one module's packages, but a
`go.mod` there is a module of its own, built on its own. Not read:
anything under `testdata/`, a Go module cache (a `go/pkg/mod` path or a
`<name>@v<semver>` directory), VCS metadata (`.git`, `.hg`, `.svn`,
`.bzr`), tool homes and caches (`.cache`, `.cargo`, `.rustup`, `.npm`,
`.pnpm-store`, `.yarn`, `.m2`, `.gradle`, `.ivy2`, `.sbt`, `.venv`,
`.tox`, `.nox`, `.pyenv`, `.rbenv`, `.nvm`, `.local`, `.terraform`,
`.direnv`, `.stack`, `.cabal`, `.ghcup`) and editor state (`.idea`,
`.vscode`), compared case-insensitively. A module's own imports still
follow the Go tool's rule, so its `_examples/` are not production code.

A Go component declared only under `.` or `_` directories (a hidden
module itself, and what only it requires) is `Development`, with
`waybill:lifecycle-scope-derivation: hidden-directory` (C62); under a
listed CI directory (`.github/`, `.ci/`, ...) the value is
`ci-directory`. One also required by a module elsewhere stays runtime.

**A module with no `go.sum` (spec 1974):** when the module's directory
has no `go.sum` file, each `go.mod` requirement (direct and `// indirect`,
after `replace` and `exclude`) is a component at the version `go.mod`
states, at tier `design`, with no hash: declared, not verified. A
requirement that an enclosing `go.work` `use`s, or that is replaced by a
local path, is the scan's own module and is not one. Edges are the ones a
`go.sum` gives: the main module depends on its direct requirements. As
`design`-tier entries are not a whole inventory, the Go composition is
`incomplete` and `waybill:graph-completeness` is not `complete`. An empty
`go.sum` is read as one.

**`+incompatible` beside `/vN` (#256, spec 1974):** `go mod tidy` can
leave an `+incompatible` version's hash in `go.sum` after a project moves
to the `/vN` module path. Such a version is dropped when its `/vN`
sibling is present and `go.mod` does not require it. A version `go.mod`
requires is kept, even beside its `/vN` sibling.

**Hashes:** `go.sum` H1 hashes are Merkle-trie roots, not file SHA-256s,
so they don't fit CDX's hash-algorithm enum. Component-level `hashes[]` is
empty today; see
[the sbomqs deferred list](architecture/licenses.md#deferred-sbomqs-score-lift)
for the plan.

**Build-inclusion clarity (milestone 112):** `go.sum` routinely retains
entries for modules outside the final build list (test-only transitives,
pruned graph leftovers). Modules that Waybill could only attach via the
lower-fidelity fallback paths (the milestone-091 `go.sum` flat fallback,
recognizable by `waybill:resolver-step: go-sum-fallback`) get two layers
of treatment:

1. **Always-on marker:** every fallback-attached module carries
   `waybill:build-inclusion: unknown` — an explicit "Waybill cannot
   prove this module participates in the build" signal, instead of
   silently looking like a confirmed dependency. No native scope field
   is set (CDX `scope` absent ≠ `excluded`).
2. **Default-on classification:** when a `go` toolchain is found on
   PATH, Waybill runs `go mod why -m -vendor` against each main module
   (modules batched in chunks of 20, 60-second total budget shared
   across the scan) and upgrades the marker per verdict:
   - outside the build graph → `waybill:build-inclusion: not-needed` +
     CDX `scope: "excluded"` + `waybill:build-inclusion-derivation:
     go-mod-why`;
   - reachable only through `.test` packages → test lifecycle scope +
     `waybill:lifecycle-scope-derivation: go-mod-why`;
   - needed by ANY main module in the scanned tree → no marker (a
     module needed by one of several main modules is never excluded).

   Disable with `--no-go-mod-why` or `WAYBILL_NO_GO_MOD_WHY=1`; see the
   [CLI reference](user-guide/cli-reference.md#--no-go-mod-why).

**Degrade matrix:** classification never fails a scan — every failure
class falls back to the conservative `unknown` marker and logs a
warning, plus a one-line summary
(`go-mod-why classification: analyzed=… skipped=… elapsed_ms=…`):

| Failure | Skip class | Effect |
|---|---|---|
| no `go` on PATH | `no-toolchain` | markers only, no classification |
| flag / env var set | `disabled` | markers only (operator intent) |
| `go list all` preflight fails | `unresolvable-packages` | ALL verdicts for that main module rejected (guards against `go mod why` silently reporting false not-needed) |
| `go mod why` non-zero exit / spawn failure | `subprocess-error` | that chunk's modules stay `unknown` |
| 60 s budget exhausted | `budget-exhausted` | remaining modules stay `unknown`; verdicts already obtained are kept |

With `--offline`, the `go` children run with `GOPROXY=off`,
`GOFLAGS=-mod=mod`, `GOTOOLCHAIN=local` pinned so they can neither hit
the network nor self-upgrade. Catalog rows C60–C62 in the
[SBOM format mapping](reference/sbom-format-mapping.md) define how the
three annotations carry across CDX / SPDX 2.3 / SPDX 3.

### Binary scans

**Detection:** `runtime/debug.BuildInfo` inline-format decoder. Works for
Go 1.18+ binaries. Pre-1.18 binaries are flagged with
`waybill:buildinfo-status = unsupported` and emit a file-level component
only.

**PURL format:** same as source scans.

**Dep graph:** **none.** `runtime/debug.BuildInfo` encodes the module
list but not module-to-module relationships.

**Hashes:** the binary itself gets hashed (`ResolutionTechnique::FilePathPattern`
at 0.70 confidence with file-level evidence); individual modules don't.

**VCS metadata (milestone 025):** when the binary was built with
`-buildvcs=true` (the Go default since 1.18), three additional
annotations attach to the main-module entry: `waybill:go-vcs-revision`
(commit SHA from `vcs.revision`), `waybill:go-vcs-time` (RFC 3339
build timestamp from `vcs.time`), and `waybill:go-vcs-modified`
(dirty-tree boolean from `vcs.modified`, preserved as the literal
`"true"` / `"false"` string per Go's wire format). Surfaced via the
milestone 023 `extra_annotations` bag — same data `go version -m
<binary>` shows. Dep entries don't carry VCS metadata; that's a
main-module concern. Binaries built with `-buildvcs=false` or outside
a VCS worktree emit no `waybill:go-vcs-*` annotations.

**Known limitations:**
- Stripped binaries where BuildInfo extraction fails get
  `waybill:buildinfo-status = missing` and emit only as a file-level
  component with hash-only PURL.
- Scratch / distroless images with a single Go binary produce a flat
  component list. That's the accurate answer — the binary doesn't know the
  graph.
- Private module proxies and `vendor/` directory extraction are out of
  scope today.

**Enrichment:**
- deps.dev: fetches licenses and VCS URLs using the full module path
  (`github.com/sirupsen/logrus`), not the short name.
- ClearlyDefined: concluded licenses via CD's `golang` / `github`
  provider.

### Build the binary for richer per-component classification

A source-only scan (`waybill sbom scan --path .` on a Go project
before `go build`) emits the full `go.sum` closure — every module
the resolver ever fetched, including build-tag alternatives the
linker DCE'd and test scaffolding never linked. With the binary
present, Waybill keeps the same components but annotates each one
the linker didn't embed with `waybill:not-linked = true`, so
consumers get both the broad lockfile view AND a precise
"what shipped" filter on a single SBOM. On `apigatewayv2/config`
(typical service): 65 modules with binary, 24 of them carrying
`waybill:not-linked`; consumers wanting the binary-tight view
filter on the property and see ~41:

```bash
go build .                                    # produces ./apigatewayv2-config
waybill sbom scan --path . --output app.cdx.json
# → 65 components, 24 carrying waybill:not-linked = true
jq '[.components[] | select(.properties[]? | select(.name=="waybill:not-linked") | not)]' app.cdx.json
# → strict "what shipped" view (~41 components, no annotation noise)
```

When no binary is found, Waybill emits a one-line `tracing::info`
hint pointing you at this workflow — no `waybill:not-linked` data
is computed in that case.

---

> **Design-tier fallback**: Rare — go.mod present but no go.sum; see "A module with no `go.sum`" above. Ordinarily go.sum is committed alongside go.mod. See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## maven

**Path exclusion**: see [Directory exclusion (--exclude-path)](#directory-exclusion---exclude-path).

**Module:** `waybill-cli/src/scan_fs/package_db/maven.rs`

Maven is the most complex ecosystem. Transitive versions can live in
parent POMs' `<dependencyManagement>` or be supplied by BOM imports. See
"Dep-graph resolution strategy (Maven)" below
for the full six-layer strategy.

**Detection (layered):**
1. Scanned project's `pom.xml` (direct deps).
2. JAR-embedded `META-INF/maven/<g>/<a>/{pom.xml, pom.properties}`
   (identity + edges for deployed containers; fat/shaded JARs yield one
   `EmbeddedMavenMeta` per vendored artifact).
3. Local repository walker (BFS over cached `.pom` files): a repository
   inside the scanned tree (`root/.m2/repository`, `home/*/.m2/repository`,
   `usr/share/maven-repo`). The host's own (`$M2_REPO`,
   `$MAVEN_HOME/repository`, `$HOME/.m2/repository`) is read only with
   `--maven-host-repository` (spec 1985, #2100): without it a scan reads
   nothing outside its tree, so one commit gives one document on every host.
   A declared dependency takes its edges from any POM the walk read: in the
   tree whether or not its JAR is there (spec 1987, #2122), or on the host
   with the flag (#2121). Which coordinates become components is unchanged,
   except that with the flag, in manifest scope, a coordinate a host POM
   names is emitted, recorded in `waybill:management-source` with
   `decided: ["dependencies"]`.
4. Parent-POM chain (`build_effective_pom`) with
   `<properties>` + `<dependencyManagement>` inheritance + BOM-import
   flattening. An in-tree parent is found by its effective coordinates,
   so a module that inherits its `<groupId>` from its own parent is a
   parent too (spec 1982, #2087). Online (not `--offline` or
   `--no-deps-dev`), a parent or imported BOM absent from the tree, and from
   the host's repository when it is read, is resolved through deps.dev's
   `:requirements`, which answers with its effective `dependencyManagement`
   in one request (spec 1985, #1776). Where the chain still stops, a
   versionless dependency's `waybill:unresolved-reason` names the parent and
   says why: not in the scan root (nor the host's repository, when read), and
   deps.dev not asked, not knowing it, or failing. After one failed lookup no
   other parent is asked in that scan. A version given as a `${…}` property
   defined further up the chain than deps.dev's answer covers stays
   versionless.
5. deps.dev `:dependencies` endpoint (online fallback for shaded-transitive
   and cold-cache gaps).
6. Empty edges (graceful degradation).

**PURL format:** `pkg:maven/<groupId>/<artifactId>@<version>`. Reverse-DNS
groupId is part of the identity.

**Dep graph:** deps.dev is **authoritative for edge topology** but never
for versions — local `.m2` always wins on the version dimension. See the
[deps.dev policy](architecture/enrichment.md).

**Hashes:** JAR sidecar `.sha512` > `.sha256` > `.sha1` (Maven Central
mostly ships SHA-1; sbomqs penalizes for `comp_with_strong_checksums`).
Direct-JAR SHA-256 computation when the cache has the JAR but no sidecar
is deferred.

**Enrichment:**
- deps.dev: license + VCS + `:dependencies` graph. Package name is
  `groupId:artifactId` (raw artifactId alone isn't unique).
- ClearlyDefined: concluded licenses via CD's `mavencentral` provider.

**Scope (spec 1982, #2095):** a dependency's scope is its own `<scope>`,
or else the scope its `<dependencyManagement>` entry gives it, from the
effective POM (parents and imported BOMs), as Maven's model builder
applies it. A coordinate several modules declare takes the merged scope
(runtime, then optional, then build, development, test), whatever order
the files are read in, and cites every declaring pom. `<optional>` ranks
just below runtime: it restricts transitivity, not scope.

**Resolution rules (spec 1985):**
- **A dependency's dependencies:** the walk follows only those at
  `compile` or `runtime` scope (or none) that are not `<optional>`, as
  Maven's scope table does. A dependency's `test`, `provided` and `system`
  dependencies are not in its consumer's graph. The project's own
  dependencies keep their scopes.
- **Managed values reach transitive dependencies:** a version or scope the
  project's `<dependencyManagement>` (with its parents and imported BOMs)
  sets applies to its transitive dependencies too (#2099).
- **Edges by coordinate:** every Maven edge names a package URL, version
  included, so it reaches the version declared or managed. A reactor module
  is reached only at its own version (#1235), and two projects with one
  coordinate keep both their edges after they merge (#2028). An edge to a
  coordinate nothing emitted falls back to `group:artifact`, as before.
- **Where a managed value came from:** a component whose managed version or
  scope came from outside the tree carries `waybill:management-source`
  (C345): `host-repository` with the POM's path relative to the repository
  root, or `deps.dev` with the parent's or BOM's coordinate, and which of
  the two values it decided. CycloneDX also names the version's source in
  `evidence.identity[]`.
- **One component per JAR:** the reader claims every JAR it identifies, so
  the binary tier does not also list it as a `pkg:generic` file. A component
  found through a repository inside the tree cites its JAR there.
- **`--project-discovery=root-only`** keeps every module the scan root's
  `pom.xml` reaches through `<modules>`, modules of modules included
  (#1777).

**Which `<dependency>` elements count (spec 1982, #2088):**
- `<dependencies>`, and a profile with
  `<activation><activeByDefault>true</activeByDefault></activation>`: the
  project's own. Such a profile's `<dependencyManagement>` and
  `<properties>` apply too, and its properties win over the project's.
- Any other profile's `<dependencies>`: emitted with optional scope
  (`waybill:lifecycle-scope` `optional`, CycloneDX `excluded`) and
  `waybill:optional-derivation` (C122) `maven-profile`. Its
  `<dependencyManagement>` and `<properties>` do not apply. Activation by
  property, OS, JDK or file is not evaluated.
- A plugin's `<dependencies>` (`<build><plugins>`,
  `<build><pluginManagement>`, in the project or a profile): not
  emitted. They are the build's classpath, not the product's.

**Source-type markers:**
- `workspace` — scanned project's pom.xml.
- `analyzed` — JAR walker's `META-INF/maven` pom.properties.
- `transitive` — BFS-discovered via local cache / JAR walk.
- `declared-not-cached` — deps.dev says it's a declared dep but not
  present locally at any version.

**A JAR as the scan's subject (spec 1972):**
In a directory scan, a JAR is the document's subject (its coordinate
becomes `metadata.component`, SPDX 2.3's `documentDescribes` and SPDX 3's
root, named by its package URL) only when its primary coordinate's
artifactId equals the scan's target name, or when it is the root's own
build output, `<root>/target/<artifactId>-<version>.jar`. Only the first
such JAR is the subject; every other JAR, fat or executable, is a
component with its own coordinate. An image scan's subject is the image,
so there no JAR is the subject and every JAR is a component. Before spec
1972, a fat JAR or a `Main-Class` manifest made a JAR the subject, and
every matching JAR was dropped from the components (#2022).

**Shade-plugin fat-jars (feature 009):**
When a JAR contains `META-INF/DEPENDENCIES` (the Apache
`maven-dependency-plugin`'s declared-transitive manifest), Waybill
parses it into ancestor coords and emits one nested component per
ancestor under the enclosing JAR's primary coord, tagged
`waybill:shade-relocation = true`. Emission is gated on
**bytecode-presence verification**: an ancestor is retained only when a
`.class` entry in the JAR matches either its original group path
(UNSHADED) or a shade-relocated path containing the ancestor's
distinctive artifact-id leaf (SHADED, generic leaves like `io`, `api`,
`util`, `core` excluded). The UNSHADED check is suppressed when
ancestor and primary share a reactor group namespace, since sibling
reactor artifacts cannot be distinguished from the primary's own
classes under the shared namespace. Full rules in
[`specs/009-maven-shade-deps/spec.md`](../specs/009-maven-shade-deps/spec.md)
FR-002b.

**Known limitations:**
- `<exclusions>` not parsed. If a project excludes a transitive via
  `<exclusions>`, Waybill still emits the excluded coord.
- Version ranges (`[1.0,2.0)`) not resolved.
- Profile activation other than `activeByDefault` is not evaluated
  (above). Before spec 1982 every profile's and plugin's dependencies were
  emitted as runtime dependencies of the project (#2088), though this
  page said they were ignored.
- A managed scope is not applied to transitive dependencies read from the
  local repository.
- POM-less JARs (older Gradle outputs, OSGi bundles) can't be inspected
  via `META-INF/maven/` — coord + deps invisible.

### Gradle dependency-locking (milestone 106)

**Module:** `waybill-cli/src/scan_fs/package_db/gradle/`

**Detection:** either `gradle.lockfile` (runtime classpath) or
`buildscript-gradle.lockfile` (build-script / plugin classpath) found
anywhere in the scan tree (max_depth=6 walker). Both files share a
line-format parser.

**Format:** `<group>:<name>:<version>=<configuration1>,<configuration2>,...`.
Header lines (`#`-prefixed) and the `empty=<configs>` marker are
skipped. Malformed entries warn-and-continue (FR-015).

**PURL format:** `pkg:maven/<group>/<name>@<version>` — same scheme as
Maven, so downstream deps.dev enrichment applies without changes.

**Lifecycle scope:** filename-driven. `buildscript-gradle.lockfile`
emits `LifecycleScope::Build` (→ CDX `scope: "excluded"`, SPDX 2.3
`BUILD_DEPENDENCY_OF`, SPDX 3 `lifecycleScope: "build"`).
`gradle.lockfile` carries no scope (runtime default).

**Annotations:** `waybill:gradle-configurations` carries the raw
comma-joined configuration list (informational; downstream filterable
by `compileClasspath` / `testRuntimeClasspath` / etc.).

**Dep graph:** flat. Gradle lockfiles don't encode parent → child
edges; each row is an already-resolved coord. The transitive-edge
gap is closed by milestone 235's subprocess resolver (below).

### Gradle transitive resolution (milestone 235; US1 subprocess live)

**Module:** `waybill-cli/src/scan_fs/package_db/gradle/` (siblings to
the milestone-106 `lockfile.rs`: `subprocess.rs`, `ladder.rs`,
`tier.rs`, plus stubs for the follow-on US2/US3 tiers).

**Opt-in:** `--gradle-resolve` — see the [CLI reference](user-guide/cli-reference.md#--gradle-resolve).
Absent the flag, Gradle projects fall through to milestone-106
lockfile reading (byte-identical pre-m235 behavior; FR-009
non-regression).

**Ladder** (spec: `specs/235-gradle-transitive-ladder/`):

| Tier | Mechanism | State |
|---|---|---|
| US1 subprocess | `./gradlew :<sub>:dependencies --no-daemon` → ASCII-tree parse | ✅ Live on `main` |
| US2 cache | Walks the host's `~/.gradle/caches/modules-2/` cached POMs from the static tier's declarations, adding edges and coordinates to its graph. Only with `--gradle-host-cache` (spec 1987, #2120); recorded in `waybill:management-source` (`gradle-cache`) | ✅ Live, opt-in |
| US3 static | Regex-scoped extract from `build.gradle(.kts)` | 🟡 Partial (direct-dep helper only) |
| US4 annotations | `waybill:gradle-resolution-tier` transparency | 🟡 Follow-on |

**Detection:** any directory containing `build.gradle`,
`build.gradle.kts`, `settings.gradle`, or `settings.gradle.kts`.

**Subprocess flow (US1):**

1. Discover `./gradlew` in the project dir (or `gradlew.bat` on
   Windows). Fall back to `gradle` on `$PATH`.
2. Enumerate subprojects: `./gradlew projects --no-daemon --quiet`
   — parses `+--- Project ':<name>'` / `\--- Project ':<name>'`
   lines. Empty list → single-project build.
3. Per subproject × configuration (default set:
   `runtimeClasspath` + `testRuntimeClasspath` per clarify Q1):
   `./gradlew :<sub>:dependencies --configuration <config>
   --no-daemon --quiet`
4. Parse ASCII tree (`+--- g:a:v`, `\--- g:a:v (*)`, `g:a:v -> resolved`).
   Depth-based parent-child edge reconstruction. `(*)` dedup-marker
   entries record the coord but don't descend; `(c)` constraint
   markers are skipped entirely.
5. Assemble `Vec<PackageDbEntry>` + edges. Configurations map to
   `LifecycleScope`: `runtime*` → `Runtime`, `test*` → `Test`.

**Timeout:** 5 minutes per subprocess call by default; configurable
via `--gradle-timeout-secs`. On timeout: SIGTERM → 2s grace → SIGKILL,
then fall through to the next tier (m106 lockfile if present,
otherwise no components for that project).

**PURL format:** `pkg:maven/<group>/<name>@<version>` — same as m106
and the Maven ecosystem, so downstream deps.dev enrichment applies
unchanged.

**Configurations resolved:** default `runtimeClasspath` +
`testRuntimeClasspath`. Extend via `--gradle-extra-configurations
<name>` (repeatable). Buildscript classpath (Gradle plugins) reached
via `--gradle-resolve-buildscript`.

**Daemon:** default `--no-daemon` — waybill doesn't want to leave a
JVM in the operator's process list after a scan (see clarify Q2).
`--gradle-daemon` opts out for iterative local scanning.

**Constitution:** Principle I preserved. JDK is a runtime prerequisite
of the invoked wrapper, not a compile-time waybill dep — same posture
as m173's `go` shell-out and m053's `git describe` ladder.

**Static read (without `--gradle-resolve`):** every argument after a
configuration name in a Groovy `build.gradle` is read or recorded. A
quoted coordinate, map notation (`group: 'g', name: 'a', version: 'v'`)
and an entry of an `ext` map literal (`implementation boot.starterWeb`,
with `boot = [starterWeb: "g:a:$v"]` in the project's or root's `ext`)
are read, their `$variables` resolved as spec 1978 resolves them. A
`g:a` coordinate without a version (a platform or plugin manages it) is
versionless, design tier.
`project(…)`, `files(…)` and `platform(…)` name no external coordinate,
nor does `testFixtures(project(…))` (spec 1983).
Anything else, such as a concatenation, gives no component and is
counted: C341 `gradle-notation-unread`, C105 `declarations-unread`,
a `warn` naming its file and line, and one line naming
`--gradle-resolve` (spec 1981, #2072).

**Projects (spec 1983, #2089):** each project and subproject the static
read reads (a directory with a `build.gradle`) is a component:
`pkg:maven/<group>/<name>@<version>` when its build files give a `group`
and `version` (its own `build.gradle`, the root's `allprojects` or
`subprojects` block, or `gradle.properties`), otherwise a versionless
`pkg:generic/<name>`. The root's name is `rootProject.name`, a
subproject's its directory's. It cites its directory (`.` for the root)
and its `build.gradle`, is source tier, and carries no
`waybill:component-role`: it is never the document's subject, which
stays what it was (the directory's placeholder, the repository, or
another build system's project). A project depends on:
- each declaration in its `build.gradle`, with the declaration's scope;
- each `project(':x')` it declares;
- each subproject `settings.gradle` includes below it. `include 'a:b'`
  includes `a` too, so `a:b` hangs off `a`; a project with no
  `build.gradle` has no component, and its subprojects hang off the
  nearest project above it that has one.

Under another build system's subject, nothing connects the Gradle root
project to it, and it carries the orphan reason `foreign-build-system`
(C45). `gradle.lockfile` pins and Kotlin DSL subprojects get no project
edge; the subject reaches them as before.

**Scope:** `compileOnly` is optional, with C122 `gradle-compile-only`, as
the lockfile reader classifies a compile-only entry. `testCompileOnly`
is test.

**Paths (#1843):** a declaration from any tier (static, cache,
`--gradle-resolve`) cites the build file that declares it
(`build.gradle`, `svc/build.gradle`), and its occurrence is that file,
hashed. It cited the project directory, which for the root project was
the scan root's absolute path.

---

> **Design-tier fallback**: Yes — automatic when a `pom.xml` declaration has no `<version>` element (typically inherited-scope declarations that would resolve via `mvn` subprocess — waybill doesn't shell to mvn), or when the version contains unresolved `${…}` property syntax. Versionless `pkg:maven/<group>/<name>` emitted. See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## npm

**Path exclusion**: see [Directory exclusion (--exclude-path)](#directory-exclusion---exclude-path).

**Module:** `waybill-cli/src/scan_fs/package_db/npm.rs`

**Detection:** `package-lock.json` v2/v3, `pnpm-lock.yaml`, or flat walk
of `node_modules/` as tertiary fallback. `package-lock.json` v1 is
**not read** — its format doesn't give enough info for reproducible
dependency graphs. Its project is read as one with no
`package-lock.json` (another lockfile beside it, the installed tree or
the `package.json` declarations then apply), every other npm project in
the scan is read as usual, and the document names each such lockfile in
`waybill:cataloger-failures` and does not state npm complete (spec 1698,
#1848). Until then one v1 lockfile anywhere in a tree left the document
with no npm package at all.

One lockfile is read per project directory: the first of
`package-lock.json`, `pnpm-lock.yaml`, `bun.lock`, `yarn.lock`. Each other
one present is named in `waybill:cataloger-failures` as
`lockfile-not-read`, and the document does not state npm complete (spec
1998, #2031). An exact alias (`"x": "npm:y@1.0.0"`) is versioned as an
exact declaration is (`pkg:npm/y@1.0.0`, #2147); a standalone project's
unlocked dependency's `waybill:unresolved-reason` says
`standalone project; …`, a workspace member's `workspace member; …` (#2151).

A `pnpm-lock.yaml` written as a multi-document YAML stream (pnpm 12,
observed at 12.18.0) is read too (#1582). pnpm's own package-manager
document, whose importers hold only `configDependencies` and
`packageManagerDependencies`, is set aside, and the project's document is
read. pnpm itself is not emitted. A lockfile that does not parse, or holds
no project document, logs a warning rather than falling back silently.

**PURL format:**
- Unscoped: `pkg:npm/<name>@<version>`.
- Scoped: `pkg:npm/<@scope>/<name>@<version>` (e.g. `pkg:npm/@angular/core@17.0.0`).

**Authors and supplier (spec 1989, #2136, #2065):** an installed `node_modules/<name>/package.json`'s `author` (a string, `Name <email> (url)`, or an object) is the package's author, with its email and without its URL. `maintainers`, the registry accounts allowed to publish, are not read. The supplier is `npmjs.com`, or the `@scope` of a scoped package, with or without `node_modules/`. The project's own package (a main module from `package.json`) carries its `author` and no registry supplier; a scoped one keeps its `@scope`.

**Evidence:** `PackageDatabase` / `manifest-analysis` at 0.85.

**Dep graph:** full tree from any of the four supported lockfile
formats — `package-lock.json` (`packages`-map entries), `pnpm-lock.yaml`
(m106 + m157 v9 graph fix + m164 multi-version-edges + m180 optional
tagging), `yarn.lock` (v1 + Berry per m106; m159 alias mapping;
m181 optional tagging), and `bun.lock` (m106 workspace shape + m667
`packages`-map metadata + m180 optional tagging). See the per-lockfile
subsections below for reader-specific detail on scope-atomic key-path
resolution, m147 issue #262 `<name> <version>` disambiguation, and
optional-derivation annotations.

**A project without a lockfile (spec 1992, #1874, #1875):**
- It resolves through another project's lockfile only as a declared workspace member of that project. The member is declared by the lockfile's own record (a `package-lock.json` `packages` key, a `pnpm-lock.yaml` importer, a yarn Berry `@workspace:` entry) or by the root's `package.json` `workspaces` patterns, the only record yarn v1 has.
- Any other lockfile-less project contributes its declarations as design-tier components, whatever order the scan reads projects in. Until spec 1992, such a project resolved against any lockfile read before it, even an unrelated sibling's, and dropped what that lockfile did not hold while npm was stated complete.
- A member's declaration of a sibling member, or of its root, is an edge to that project's main module (FR-011). A declaration nothing resolves is named in C115 on the member and counted by C105 `declared-dependencies-unresolved: <n> npm`, and npm is not stated complete.
- A project's `package.json` is its main module and is not reported again as a file-tier component.

**An exact version without a lockfile (spec 1992, #2111):** a declared `1.4.0`, `=1.4.0` or `v1.4.0` (a full version, with any prerelease and build metadata) is the design-tier component's version, as spec 1984's readers do. npm reads `1.4` and `1` as ranges, so those, like `^1.4.0`, `latest` and `4.x`, stay versionless.

**A name locked at two versions (spec 1992, #1773):**
- A `yarn.lock` entry's dependency (v1 and Berry) points at the version the lock gives that dependency's range.
- A pnpm importer's dependency points at the version that importer records.
- A workspace member's points at the version its root's lock installs for it.

A lock entry's dependency is written as the `<name> <version>` key only for a name the lock holds at two or more versions, so those single-version edges are unchanged. A project's own dependencies, root or member, are pinned whenever the lock installs a version one of its entries holds, as a `package-lock.json` root's always were. Otherwise a bare name can resolve to another project's design-tier declaration of the same name. A `package-lock.json` already resolved nested installs (#262). A pnpm snapshot dependency on a workspace project (`vue: link:packages/vue`) is an edge to that project's main module.

**Hashes:** `package-lock.json` `integrity` field (SRI format). Supports
sha256, sha384, sha512; flows through to CycloneDX `components[].hashes[]`.

**Enrichment:**
- deps.dev: licenses + VCS. Package name is `@org/name` for scoped.
- ClearlyDefined: concluded licenses. Namespace for scoped packages
  strips the leading `@` (`@angular` → `angular`).

**npm internals filtering (scope-by-mode, always on):**
- In `--image` scans, components discovered inside npm's own bundled tree
  (`**/node_modules/npm/node_modules/**`) are marked
  `waybill:npm-role = internal` and retained — the image contains
  npm's own install, so those bytes are legitimately present.
- In `--path` scans, internals are filtered out before resolution on
  the assumption that a path-mode scan targets the application's
  `node_modules/`, not a tool cache.
- This is not user-gated — there is no flag to toggle it. See
  feature 005 (`specs/005-purl-and-scope-alignment/`) for rationale.

### Bun lockfile (milestone 106)

**Module:** `waybill-cli/src/scan_fs/package_db/npm/bun_lock.rs`

**Detection:** `bun.lock` (Bun's JSONC lockfile format) at any
project root in the scan tree. Bun-only projects (no
`package-lock.json` / `pnpm-lock.yaml`) are picked up via the
`has_npm_signal` marker.

**Format:** JSONC (JSON with comments) — the `// bun: lockfileVersion: 1`
header comment is stripped before `serde_json::from_str` via the shared
`npm/jsonc.rs` helper. Parses `lockfileVersion`, `workspaces`,
`packages`, and `overrides` keys; unknown keys are silently ignored.

**Workspace support:** when `workspaces` declares members, Waybill
emits a synthetic workspace-root component (PURL: `pkg:generic/<name>`,
`waybill:component-role: "workspace-root"`) plus a `main-module`
component per member. Intra-workspace edges are harvested when a
member's `dependencies` declares `workspace:*` source-specs.

**Overrides:** when `overrides` is present, the overridden version
wins at registry-emission time; the un-overridden version is NOT
emitted as a separate component.

**PURL format:** `pkg:npm/<name>@<version>` — scoped names
URL-encode the `@` (`@scope/name` → `pkg:npm/%40scope/name@version`).

**Dep graph:** full tree from `packages`-map metadata (position-2
tuple element). Each entry's `dependencies` / `peerDependencies` /
`optionalDependencies` / `optionalPeers` sub-maps are walked with a
scope-atomic key-path resolver that walks bun's isolated-linker
install-chain keys from most-specific to root-hoisted at each level,
mirroring bun runtime's own resolution ladder. Targets reached
exclusively via `optionalDependencies` / `optionalPeers` get
`LifecycleScope::Optional` + a `waybill:optional-derivation`
annotation (values `bun-optional-dependencies` / `bun-optional-peers`).
Same pattern as pnpm-lock and yarn Berry.

> **History**: pre-milestone-667, only workspace-member edges
> (`workspace:*` source-specs) were emitted; the `packages`-map
> metadata was unread, so all registry-side transitive edges dropped
> silently. See [issue #723](https://github.com/kusari-oss/waybill/issues/723)
> for the observation and milestone 667 for the fix.

### Yarn lockfile (milestone 106)

**Module:** `waybill-cli/src/scan_fs/package_db/npm/yarn_lock.rs`

**Detection:** `yarn.lock` at any project root in the scan tree.
Yarn-only projects are picked up via the `has_npm_signal` marker.

**Format auto-detection:** both Yarn lockfile formats are supported,
sniffed from file content:

- **v1 (Yarn Classic)** — text-based, indent-2 / indent-4 structure.
  Top-level entries are `"<descriptor>":` lines like `"foo@^1.0.0"`
  (or comma-joined alias lists like
  `"foo@^1.0.0", "foo@^1.1.0":`). Each body declares
  `version "..."`, optional `resolved "..."`, optional
  `integrity ...`, and an optional `dependencies:` sub-block.
- **Berry (Yarn 2+)** — YAML-shaped, parsed via `serde_yaml`. Has a
  `__metadata:` block at the top (the format-detection sentinel).
  Descriptors carry an `npm:` protocol prefix
  (`"foo@npm:^1.0.0"`); per-entry block uses YAML mappings.

**PURL format:** `pkg:npm/<name>@<version>` — same scheme as
package-lock / pnpm-lock / bun.lock, including scoped-name
URL-encoding.

**Dep graph:** each entry's `dependencies:` map populates
`PackageDbEntry.depends`. The scan orchestrator drops edges whose
target isn't present in the same scan (same pattern as
package-lock).

**Hashes:** not currently surfaced into `components[].hashes[]`.
v1's `integrity ...` line and Berry's `checksum:` field are
present in the source but not threaded through to `PackageDbEntry.hashes`
yet — tracked as a follow-up.

**Out of scope (milestone 106):**
- Yarn 2+ workspaces protocol entries (workspace synthesis
  mirroring the bun_lock shape).
- `resolutions:` overrides (rare in practice; future milestone if
  there's demand).

---

> **Design-tier fallback**: Yes — automatic when a `package.json` declaration has no matching lockfile entry (`package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, or `bun.lock`). See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## pip

**Path exclusion**: see [Directory exclusion (--exclude-path)](#directory-exclusion---exclude-path).

**Module:** `waybill-cli/src/scan_fs/package_db/pip.rs`

**Detection:** three parallel paths:
1. Installed venvs: walk `<venv>/lib/python*/site-packages/*.dist-info/METADATA`.
2. Lockfiles: Poetry `pyproject.toml` + `poetry.lock`, Pipfile +
   `Pipfile.lock` (each `Pipfile.lock` package is a direct dependency of the
   project in its directory, or of the root when there is none; spec 2012),
   `uv.lock`, and PEP 751's `pylock.toml` and
   `pylock.<name>.toml` (spec 2011, #2039). A `pylock.toml` is read as
   `uv.lock` is:
   - one component per `[[packages]]` table, C157 `pylock`;
   - its hashes, its artifact URL, a non-PyPI `index`, and its
     `dependencies` as edges;
   - a `vcs` git source is `pkg:pypi` with a `vcs_url`, and `directory` and
     `archive` sources are `pkg:generic`;
   - an entry with no `version` has none in its PURL.

   Markers and dependency groups are not evaluated. A `lock-version` whose
   major version is not 1 is C255 `unsupported-lockfile-version`.
3. Flat declarations: `requirements.txt`. Captures `--hash=alg:hex` flags
   per requirement.
4. Manifests (spec 2012, #2076, #2125), none of them run:
   - **`setup.py`** that imports setuptools or distutils. The first
     `setup(...)` call's `name`, `version`, `install_requires` and
     `extras_require` are read when each is a string literal (adjacent
     literals joined), a list or tuple of them, a dict of them, or a
     module-level name bound once to one. Any other form (a call, `+`, a
     comprehension, a name bound twice, `**kwargs`) is C341 `form-not-read`
     naming the keyword.
   - **`setup.cfg`** with `[metadata]` or `[options]`: `name`, `version`,
     `install_requires` and `[options.extras_require]`. An `attr:` or
     `file:` value is C341 `form-not-read`.
   - setup.py's keywords override setup.cfg's. Together they are the
     project's PEP 621 `[project]` table when `pyproject.toml` has none.
     When it has one, they fill only the fields `[project].dynamic` lists
     and `[tool.setuptools.dynamic]` does not give. A version not read is
     `0.0.0-unknown`.
   - **`Pipfile`**, read by section: `[packages]` is runtime,
     `[dev-packages]` is development, and another category is optional,
     with C122 `pipfile-category:<name>`. `"==X"` pins X; other ranges are
     design tier. Beside a `Pipfile.lock`, a name the lock locks is covered
     by it, and one it does not lock says `declared in Pipfile; not in
     Pipfile.lock`.

**PURL format:** `pkg:pypi/<name>@<version>`. Name is PEP 503–normalized
(lowercase, each run of `-`, `_` and `.` collapsed to one `-`), as the
package-URL `pypi` type definition requires. Until spec 1993 (#1781) dots were
kept, so `zope.interface` in a `requirements.txt` and `zope-interface` in a
`uv.lock` were two components; a declaration now matches its lock entry by
that name, and a `pyproject.toml` declaration a lockfile beside it does not lock
says `declared in pyproject.toml; not in <lockfile>`.

**Authors and supplier (spec 1989, #2136, #2065):** an installed distribution's `Author` and `Author-email` (`METADATA`) are its authors: a comma-separated `Author-email` gives one author per entry, and a single bare address belongs to `Author`. `Maintainer`/`Maintainer-email` are not read. The supplier is `PyPI`. The project's own package (a main module from `pyproject.toml`) carries `[project].authors` or `[tool.poetry].authors` (`[project].maintainers` is not read) and no supplier.

**Evidence:** `PackageDatabase` / `manifest-analysis` at 0.85 for venv
`METADATA` and lockfiles; `FilePathPattern` at 0.70 for loose `.whl` files.

**Dep graph:**
- Poetry / Pipfile: full tree.
- Venv: flat (venv `Requires-Dist:` lines are captured but not
  transitively expanded; venv installs are "deployed" tier evidence).
- requirements.txt: each package a `requirements*.txt` declares is a direct
  dependency of the project that declares it (spec 1537, #1566):
  - **The nearest enclosing project owns the file,** walking up from its
    directory to the scan root inclusive. A project is a main module of any
    ecosystem or a git submodule. In one directory, a Python main module
    wins, then any other main module (lowest PURL), then a CMake project
    (spec 1618), then a submodule. Conan and vcpkg emit no project
    component, so a directory with only their manifests owns nothing and
    the walk continues upward. The same rule makes a `vcpkg.json` port, and
    a `conanfile.txt` or `conanfile.py` requirement, a direct dependency of
    the project in its directory (spec 1995, #1584), as it does a CMake
    fetch: beside a `pyproject.toml` they were orphaned
    (`foreign-build-system` for vcpkg, no reason for Conan).
  - **No project anywhere up to the scan root:** the package is a direct
    dependency of the document's subject, whatever other edges the root has,
    such as git submodules.
  - **A compiled file keeps its depth (#1234).** pip-compile and `uv pip
    compile` record under each pin the pins that pull it in (`# via kombu`).
    Those become edges between the pins, by exact PURL. The project depends
    only on the pins no other pin of the file reaches. A hand-written file
    has no `# via`, so every pin is direct.
  - **A package pinned in several files** gets an edge from each declaring
    project, and `waybill:source-files` lists every file.
  - **Scope is kept:** `-dev`, `-test`, `-docs` and `-ci` files stay
    optional.
  - **Includes (spec 2011, #1583):** a `-r`/`--requirement` line is
    followed, relative to its file.
    - A target already read under its own name is read once, with its own
      scope.
    - Any other target is read once, with the scope of the files that include
      it: runtime if any is runtime, else `unknown` if any is, else the first
      one's. Its packages list the files that include it, so their project
      depends on them. A target whose own scope is `unknown` is treated the
      same way.
    - A target outside the scan root, or a link out of it, is not read
      (C341 `path-outside-scan-root`); a URL is C341 `form-not-read`; a
      missing file is C255 `unreadable-entry`; a target under an
      `--exclude-path` directory is not read.
  - **`-c` constraint lines** add no packages (#2188 tracks using their
    pins).

**Which requirements files are read** (spec 1613, #1610; spec 2011, #2041):
- `requirements*.txt`.
- `<word>-requirements*.txt`, for any word the name rule below knows (for
  example `dev-requirements.txt`, `doc-requirements.txt`).
- Any `*requirements*.txt` inside a CI or docs dot-directory (below).
- Since spec 2011, any other `*requirements*.txt` (`tox-requirements.txt`),
  and any `.txt` directly in a directory named `requirements`. Among these,
  a constraints file is not read: a name containing `constraint`, or a file
  that a `-c` line names and no `-r` line does.

**Scope of a requirements file** (C155 `waybill:python-req-file-scope`; the
packages are `Optional`). The first of these that applies:
1. The file's own directory: `docs`, `test`/`tests`, or `ci`/`.ci`.
2. The file's name: `requirements-<word>…` or `<word>-requirements…`, as a
   whole word (`requirements-docker.txt` is not `doc`). The words, by scope
   (spec 1615, #1614):
   - `dev`: `dev`, `development`;
   - `test`: `test`, `tests`, `testing`;
   - `docs`: `doc`, `docs`, `documentation`;
   - `ci`: `ci`.
3. The nearest directory above the file, below the scan root, that is a CI or
   docs dot-directory (`ci`, or `docs` for `.sphinx`), or is named `docs`,
   `doc` or `documentation` (`docs`) or `test` or `tests` (`test`). So
   `proj/docs/sphinx/requirements.txt` is `docs`, and everything under a
   `tests/` directory, a vendored project included, is `test` (spec 1615).
   Other directory names, such as `examples`, `benchmarks`, `tools` or
   `test_data`, give no scope: what is in them runs, or is data.

4. A `requirements/<stem>.txt` takes a word of the list above that is the
   first token of its stem, split on `-`, `_` and `.`
   (`requirements/dev.txt` and `requirements/test-unit.txt`), as rule 2 takes
   the word after `requirements-`. This rule comes before rule 3.
5. A file read only under spec 2011's names that no rule scopes carries C155
   `unknown`, and its packages have no lifecycle scope (CycloneDX `scope`
   unset). `unknown` is not a runtime claim.

A package also declared in an unscoped file keeps the runtime scope and
carries no C155. One also declared in a scoped file keeps `unknown`.

## CI and docs dot-directories

waybill skips every directory whose name starts with `.` (VCS metadata,
virtualenvs, tool caches, editor state, upstream test suites). Seven
directories are the exception: `.github`, `.ci`, `.gitlab`, `.circleci`,
`.buildkite`, `.devcontainer` and `.sphinx`, matched by name in any case and
at any depth (spec 1613, #1610).

- **Who descends into them:** the pip, npm and CMake readers. The file tier
  does not, so a workflow or CI script never becomes a file-tier component.
- **Below a listed directory,** the usual skips still apply. `.ci/.venv/` is
  not read, and no project is found inside `node_modules/`.
- **A project inside one keeps its usual reading.** A JavaScript action under
  `.github/actions/<name>/` that commits its `node_modules/` is read like any
  npm project, its installed tree included.
- **Labels.**
  - A pip requirements file is labelled through C155 (above).
  - Any other component whose every source file lies under a listed directory
    is `Development`, with C62 `waybill:lifecycle-scope-derivation` =
    `ci-directory`, or `docs-directory` for `.sphinx`.
  - So CI tooling is non-runtime either way. To select it by label, check
    C155 for pip packages and C62 otherwise.
- **Not read yet:** GitHub Actions workflows (#435, #821) and Dockerfiles
  (#1537). Their files are now reachable, but no reader exists.

**Hashes:** `requirements.txt --hash=alg:hex` flags become
`PackageDbEntry.hashes` → `components[].hashes[]`. Multiple hashes per
requirement are supported. Other sources (venv METADATA, Poetry, Pipfile)
don't carry per-component hashes yet.

**Enrichment:**
- deps.dev: licenses + VCS.
- ClearlyDefined: concluded licenses via CD's `pypi` provider.

**Native binaries a package ships (spec 1536, #1567).** A file a
`.dist-info/RECORD` lists names its owner; it does not stop binary
analysis, as an OS package claim does.
- **Nesting:** each ELF, Mach-O or PE file the `RECORD` lists, and no OS
  package database (dpkg, rpm, apk, alpm, opkg) or `.ipk` archive claims, is
  one component nested under the `pkg:pypi` component. What binary analysis
  identifies in it (embedded version strings, symbol fingerprints, ELF
  package notes, bundled source trees, cargo-auditable crates, Go build
  info) nests under the binary.
- **Edges:** package → binary → {its linked libraries, its identifications,
  the package's other binaries it links}. A library vendored in the same
  package is matched by file name, since auditwheel and delocate reach it
  through an rpath.
- **Layouts:** an unpacked wheel and a `site-packages` install give the same
  tree; in an unpacked wheel the package is the document root, so its
  binaries head `components[]`. auditwheel's `<pkg>.libs/` libraries lose
  the `-<8 hex>` hash from their names; delocate's `<pkg>/.dylibs/` needs no
  renaming. One library two packages vendor is one copy under each in
  CycloneDX and one element both `CONTAINS` in SPDX.
- **Counts:** `waybill:python-owned-binaries` (C230),
  `{"analysed":N,"identified":M}`, present when any was analysed.
- **Limit:** `site-packages` is found only where the pip reader looks
  (`.venv`, `venv`, `usr/lib`, `usr/local/lib`, `opt/app/.venv`, or a
  `.dist-info` at the scan root). A bare `lib/python3.X/site-packages/` at
  the scan root is not read.

### uv lockfile (milestone 106)

**Module:** `waybill-cli/src/scan_fs/package_db/pip/uv_lock.rs`

**Detection:** `uv.lock` (TOML) at any project root in the scan tree.
Sibling to the existing Poetry / Pipfile readers; uv-only projects
are picked up via the `has_python_project_marker` walker.

**Format:** TOML `[[package]]` array. Each entry carries `name`,
`version`, and an optional `[[package.dependencies]]` sub-array
giving the resolved dep graph. Workspace projects additionally
declare members under `[tool.uv.workspace]` in the root
`pyproject.toml`.

**Workspace support:** Waybill emits a synthetic workspace-root
component (PURL: `pkg:generic/<name>`,
`waybill:component-role: "workspace-root"`) plus a `main-module`
per member. Intra-workspace dep edges are surfaced automatically
when a member's `[[package.dependencies]]` names a sibling member.

**PURL format:** `pkg:pypi/<name>@<version>` — PEP 503-normalized
name (lowercase, runs of non-alphanum collapsed to `-`).

**Dep graph:** full tree from `[[package.dependencies]]`.

---

**Requirements not named** (C341 `waybill:unnamed-declarations`): a local path that is no Python project (`path-not-a-project`), a path outside the scan root (`path-outside-scan-root`, never read) and a URL that is no wheel or sdist (`url-not-a-distribution`). An editable line (`-e`, `--editable`) whose target is a local path is read as that path line (spec 1999, #2110). An editable VCS or URL line is not read. An unnamed VCS requirement (`git+https://…/repo.git[@ref]`) is its repository's PURL at the ref, design tier, with C151 `distribution name not in the requirement` (#2103). Since spec 1984 (#2093) each one counts in C105 `declarations-unread: <n> pip`, so C104 is `partial` and CycloneDX `compositions` does not claim pypi complete. Before, a document said `complete` while listing them.

> **Design-tier fallback**: Yes — automatic when a `requirements.txt` declaration has no matching resolved lockfile (`uv.lock` / `pip-tools` / `poetry.lock`), or when extras cause an unresolved constraint. See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## pants (Python)

**Path exclusion**: see [Directory exclusion (--exclude-path)](#directory-exclusion---exclude-path).

**Module:** `waybill-cli/src/scan_fs/package_db/pants/`

**Trigger:** any `3rdparty/python/*.lock` file, OR a `pants.toml` at the
scan root declaring `[python].lockfile = "..."`. Missing / malformed
`pants.toml` falls back gracefully to the default glob per FR-004
(milestone 223 US3).

**Reader:** parses [Pex lockfile format](https://pex.readthedocs.io/en/latest/lockfiles.html)
(JSON, Pex 2.x). One `PackageDbEntry` per locked distribution.

**PURL construction:**
- PyPI-hosted artifacts (`artifacts[].url` starts with
  `https://files.pythonhosted.org/`): `pkg:pypi/<name>@<version>` with
  PyPI-normalized name (lowercase + `_` → `-` via shared
  `pip::normalize_pypi_name_for_purl` helper).
- Git URLs (`git+*`), direct download URLs, or `file://` /
  absolute-path artifacts: `pkg:generic/<name>@<version>` plus
  `waybill:source-type` (C1) + `waybill:source-url` (C144) annotations
  identifying the non-PyPI source. Rationale: preserves vuln-scanner
  PURL semantics (they won't pivot to a fake PyPI CVE lookup on a
  git-sourced package).

**Dep graph:** full — `LockedRequirement.requires_dists[]` PEP 508
strings are parsed for project names (strip version specifiers,
extras, markers) and emitted as `dependsOn` edges.

**Multi-resolve support** (milestone 223 US1 / Q1 B): every discovered
lockfile is scanned. Every emitted component carries a
`waybill:pants-resolve` annotation (C143) naming the source resolve
(lockfile filename stem). Resolves whose name matches a dev-tool
allowlist (`mypy`, `pytest`, `black`, `ruff`, `isort`, `flake8`,
`bandit`, `coverage`, `sphinx`, `lint`, `test`, `dev`, `ci`, `check`,
`tools`, and their case-insensitive variants) tag components with
`LifecycleScope::Development`. Unknown resolve names default to
`Runtime` (safe default — matches operator intent for custom resolves
named after production concerns).

**Hashes:** every `Artifact.hash` field with `algorithm == "sha256"`
becomes one `ContentHash` on the component.

**Fail-open:** per-lockfile corruption (invalid JSON, unsupported
`pex_version`, missing `locked_resolves`) logs a WARN naming the
file + reason and skips it — the whole scan never aborts. Absent
`pants.toml`, missing `[python].lockfile` key, or malformed TOML all
fall back to the default glob without failing.

**FR-010 discovery log:** at scan-end, a single INFO log line with
four structured fields:

```text
INFO waybill::scan_fs::package_db::pants: pants-pex reader complete
  lockfiles_discovered=<N>
  lockfiles_parsed_ok=<N>
  lockfiles_skipped_corrupt=<N>
  components_emitted=<N>
```

Emitted only when at least one lockfile was discovered (silent on
non-Pants repos per FR-007 byte-identity guarantee).

**Coexistence with pip reader:** if a Pants repo carries a
`requirements.txt` alongside its Pex lockfile, both readers emit
entries. The m191 reconciler deduplicates at PURL level — the
lockfile-tier entry (with hashes) wins over the manifest-tier entry
(no hashes); `waybill:source-files` records both source paths for
audit. See US2 in the spec for detail.

**GitHub Actions users**: `sigstore/gh-action-sigstore-python` and
similar helper actions are for **signing** (feature 222), not
scanning — the pants reader has nothing to do with OIDC.

**Follow-up ecosystems** (out of scope for milestone 223): coursier
lockfiles at `3rdparty/jvm/*.lockfile` for Pants JVM targets; `BUILD`
file walker for design-tier signals; eBPF trace of `pex` / `pants`
subprocess invocations at build time.

---

> **Design-tier fallback**: No — always source. Pex lockfile pins exact versions + sha256 for every entry. See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## nuget

**Path exclusion**: see [Directory exclusion (--exclude-path)](#directory-exclusion---exclude-path).

**Module:** `waybill-cli/src/scan_fs/package_db/nuget/`

**Detection:** walks the scan tree for `.csproj` / `.vbproj` /
`.fsproj` files (max_depth=8). For each project file, applies a
four-step version-resolution ladder.

**Version-resolution ladder (FR-007 + FR-008):**
1. `packages.lock.json` adjacent to the project (`dependencies.<framework>.<name>.resolved`
   across all frameworks). Pinned version wins over a `.csproj` range
   like `[1.2.3, )`.
2. Inline `Version=` attribute on the `<PackageReference>`.
3. CPM (`<PackageVersion Include="..." Version="..."/>` in the
   closest ancestor `Directory.Packages.props`, walking up bounded
   by `scan_root`).
4. `unresolved` sentinel + `tracing::warn!` if nothing resolves.

**PURL format:** `pkg:nuget/<name>@<version>` — names case-preserved
from the source (NuGet is case-insensitive on the registry but
Waybill records what the source says; dedup handles cross-source
collation).

**Authors and supplier (spec 1989, #2065):** the project's own package (a main module from a `.csproj`) carries the MSBuild property `Authors`, split on `,` and `;`, as its authors, and no registry supplier. `<Company>` is not read.

**Lifecycle scope:** driven by `PrivateAssets`, `IncludeAssets`,
`ExcludeAssets` attributes. `PrivateAssets="All"`, a positive
`IncludeAssets` list lacking `runtime`, and `ExcludeAssets=runtime`
all map to `LifecycleScope::Build` → CDX `scope: "excluded"`,
SPDX 2.3 `BUILD_DEPENDENCY_OF`, SPDX 3 `lifecycleScope: "build"`.
Matching is case-insensitive; both `,` and `;` separators are
recognized per MSBuild conventions.

**Transitive emission:** packages.lock.json entries tagged
`"type": "Transitive"` that don't appear in any `.csproj` are
emitted with `waybill:source-type: "transitive"`.

**Dependency edges:** each lockfile entry's `dependencies` map
populates `PackageDbEntry.depends`. The standard scan orchestrator
drops edges whose target isn't present in the same scan.

**Source-files merging:** when multiple files contribute to the
same canonical PURL (e.g. `.csproj` + `Directory.Packages.props`
for CPM, or `.csproj` + `packages.lock.json` for direct deps), the
file paths merge into a single comma-joined `waybill:source-files`
annotation. `BTreeSet<PathBuf>` keeps ordering deterministic.

**Enrichment:**
- deps.dev: licenses + VCS via deps.dev's nuget system.
- ClearlyDefined: not yet wired.

**Out of scope (milestone 106):**
- Project references (`"type": "Project"` in
  `packages.lock.json`) — intra-solution links. Future milestone
  can promote these to workspace-member style.
- `Directory.Build.props` `<PackageVersion>` entries (some repos
  use this file for the same purpose).

---

> **Design-tier fallback**: Yes — automatic when the 4-step resolution ladder is exhausted (no `packages.lock.json`, no CPM entry, no inline `Version=`, no matching `<PackageVersion>` in `Directory.Build.props`/`targets`). Versionless `pkg:nuget/<name>` emitted. **NuGet is the only reader today that also emits `waybill:unresolved-reason`** — see [§4](#4-the-waybillunresolved-reason-annotation). Post-[#653](https://github.com/kusari-oss/waybill/pull/656). See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## pants (JVM)

**Modules:** `waybill-cli/src/scan_fs/package_db/pants_jvm/`
(`mod.rs`, `lockfile.rs`, `config.rs`, `coordinate.rs`,
`resolve_classifier.rs`).

**Detection:** discovers Pants-generated coursier lockfiles at
`<scan_root>/3rdparty/jvm/*.lock` (default glob) plus every
`[jvm.resolves]` path declared in `<scan_root>/pants.toml`.
Standalone coursier lockfiles (i.e., lockfiles produced by
`coursier resolve` directly, without Pants) are skipped via the
FR-011 discriminator: lockfiles that lack the
`# --- BEGIN PANTS LOCKFILE METADATA` header substring get an
INFO log and are excluded from ingestion. This prevents the
JVM reader from double-counting Maven components already picked
up by the standalone Maven reader.

**PURL construction:** `pkg:maven/<group>/<artifact>@<version>`
with optional `?classifier=<c>&type=<packaging>` qualifiers when
the coursier entry sets `classifier` or a non-default `packaging`
(anything other than `jar` — Maven's default). Segment encoding
matches the standalone Maven reader.

**Dependency edges:** parsed from each entry's `dependencies[]`
coord-strings via `coordinate::parse_coord_string`, which handles
the `"group:artifact:version[,url=X,jar=Y]"` shape by splitting
on the first `,` then `splitn(3, ':')` the triple. Metadata k/v
pairs after the triple are ignored (waybill needs only the
group/artifact for edge resolution). Edges emit as
`"group:artifact"` strings to align with the standalone Maven
reader's dep-edge convention.

**Multi-resolve support:** every `.lock` file discovered gets its
own `waybill:pants-resolve=<name>` annotation. The resolve name
comes from the lockfile filename stem OR (when config wins) the
`[jvm.resolves]` map key. Resolve names matching the JVM
dev-tool allowlist (scalatest, junit, testng, mockito, assertj,
hamcrest, scalafmt, scalastyle, scalafix, checkstyle, spotbugs,
pmd, errorprone, jacoco, dokka, ktlint, detekt, plus generics
lint / test / dev / ci / check / tools / docs) get
`lifecycle_scope = Development`; everything else gets `Runtime`.

**Dedup with the Maven reader:** the m191 PURL-level reconciler
handles it. Coursier lockfile entries carry both
`sbom_tier="source"` AND per-artifact sha256 hashes; standalone
`pom.xml` entries carry `"source"` tier but no hashes.
Hash-bearing entries win by rule (2) of the reconciler — the
lockfile-tier component survives, the pom-tier component is
absorbed into the winner's `waybill:source-files` annotation.

**FR-010 log:** one INFO line at scan end reports
`lockfiles_discovered=N`, `lockfiles_parsed_ok=N`,
`lockfiles_skipped_corrupt=N`,
`lockfiles_skipped_non_pants=N` (NEW vs m223 — tracks the
FR-011 discriminator), `components_emitted=N`. The reader
returns early WITHOUT logging when zero lockfiles are found
(SC-003 byte-identity guarantee).

**Coexistence with the standalone Maven reader (`pom.xml`,
Gradle, `~/.m2/`, embedded `META-INF/maven/`):** both readers run
in every scan. Their outputs merge through the m191 reconciler.
No behavior changes for repos without any coursier lockfiles.

**Follow-ups deferred:**
- Standalone coursier lockfile support (no Pants header) —
  usage segment is small; revisit when operator demand emerges.
- Coursier v2 schema — handled reactively via the `version`
  guard.
- `BUILD`-file walker for `jvm_artifact(...)`, `scala_source(...)`
  — design-tier signal that duplicates the lockfile.

See [`specs/224-pants-coursier-jvm/quickstart.md`](../specs/224-pants-coursier-jvm/quickstart.md)
for a walkthrough.

---

> **Design-tier fallback**: No — always source. Coursier lockfile pins exact versions + sha256 for every entry. See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## pants (shell)

**Modules:** `waybill-cli/src/scan_fs/package_db/pants_shell/`
(`mod.rs`, `build_dsl.rs`, `target_resolver.rs`, `config.rs`,
`component_emit.rs`).

**Detection:** discovers every `BUILD` file under the scan root
via `safe_walk` (respects `--exclude-path` + symlink-cycle guard),
extracts `shell_source` / `shell_sources` / `shunit2_test` /
`shunit2_tests` target declarations via a regex-scoped Pants-DSL
parser (Constitution Principle I — no embedded Python
interpreter), resolves each target's `source=` / `sources=[...]`
expression against the BUILD file's own directory, and emits ONE
`pkg:generic/<basename>@<sha256[:12]>` file-tier component per
resolved `.sh` file. Also parses `pants.toml` at the scan root
for `[shellcheck]` / `[shfmt]` / `[shunit2]` `version = "..."`
pins and emits each as a design-tier `pkg:generic/<tool>@<version>`
component.

**Recognized target types:**

- `shell_source(name="X", source="a.sh")` — single file, runtime
- `shell_sources(name="X", sources=["*.sh", ...])` — glob, runtime
- `shunit2_test(name="X", source="a_test.sh")` — single file, dev
- `shunit2_tests(name="X", sources=["*_test.sh"])` — glob, dev

Plugin-registered custom target types are silently ignored.
`shell_command` targets (Pants's arbitrary-command wrapper) are
NOT ingested per FR-012 — they describe actions, not artifacts.

**PURL construction:**
- Scripts: `pkg:generic/<url-encoded-basename>@<sha256[:12]>` —
  content-addressed, readable in a component listing. The full
  sha256 lives in the standard `hashes[]` slot.
- Tool pins: `pkg:generic/<tool>@<version>` — version preserved
  verbatim (leading `v` prefix kept when present).

**Annotations:**
- `waybill:pants-target` (NEW catalog row C145 with this milestone)
  — the Pants target address(es) that own the component. Multiple
  owners (same file resolved by two targets) merge into ONE
  annotation, lex-sorted comma-separated.
- `waybill:source-files` (m080 row) — scan-root-relative file path.
- Tool components: `waybill:source-file = pants.toml` (m080 row) +
  `waybill:sbom-tier = design`.

**Lifecycle-scope classification:** `shunit2_test` /
`shunit2_tests`-owned components tag `Development` (dev-tool
allowlist convention matches m179's `LifecycleScope::Development`
emission for `waybill:lifecycle-scope=development` property).
`shell_source` / `shell_sources`-owned components leave the
scope absent (Runtime = default, elided per m179 convention).
When a file is owned by BOTH a runtime and a dev target, the
merged component tags as Development (dev scope wins — the safer
default for compliance triage).

**FR-010 log:** one INFO line at scan end reports
`build_files_discovered=N`, `build_files_parsed_ok=N`,
`build_files_skipped_corrupt=N`, `shell_targets_found=N`,
`script_components_emitted=N`, `tool_components_emitted=N`. The
reader returns early WITHOUT logging when zero BUILD files are
discovered AND no `pants.toml` is present at the scan root
(SC-003 byte-identity guarantee).

**Coexistence with existing readers:**
- The m133 file-tier walker (orphan-file discovery) sees
  pants-shell-emitted `source_path` values in its dedupe index,
  so no double-emission occurs for scripts already claimed by a
  BUILD file target.
- The `pants` (m223, Python) and `pants_jvm` (m224, JVM) readers
  are independent modules. All three may activate on the same
  scan (repos with Python + JVM + shell all use `pants.toml` for
  different subsystem sections).

**Follow-ups deferred:**
- `shell_command` targets — architectural addition (model
  actions as SBOM subjects).
- Plugin-registered custom shell target types — currently ignored.
- Nested `pants.toml` files under scan root — only root-level
  consulted.
- Pants's embedded shunit2 bundle — only operator-pinned
  `[shunit2] version = "..."` triggers emission.

See [`specs/225-pants-shell-reader/quickstart.md`](../specs/225-pants-shell-reader/quickstart.md)
for a walkthrough.

---

> **Design-tier fallback**: Yes — synthetic. `pants.toml` `[shellcheck]` / `[shfmt]` / `[shunit2]` tool pins emit ONE synthetic `pkg:generic/<tool>@<version>` per pinned tool at design-tier. See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## pants (Go)

**Modules:** `waybill-cli/src/scan_fs/package_db/pants_go/`
(`mod.rs`, `build_dsl.rs`, `ownership_index.rs`, `config.rs`,
`enrichment.rs`).

**Detection:** discovers every `BUILD` file under the scan root
via `safe_walk` (respects `--exclude-path` + symlink-cycle
guard), extracts `go_binary` / `go_package` /
`go_third_party_package` / `go_mod` target declarations via a
regex-scoped Pants-DSL parser (reuses the m225 pants_shell
extractor pattern — no embedded Python interpreter per
Constitution Principle I). Also parses `pants.toml`
`[golang] expected_version` when present.

**Enrichment-only architecture** (FR-012 / Principle IX — zero
fabrication): this reader does NOT emit any `pkg:golang/*`
components of its own. It runs a **post-`read_all` enrichment
pass** (at `scan_fs/mod.rs:1001`, after m191 reconciler + before
m148 canonicalization) that iterates every `pkg:golang/*`
component the existing Go reader emitted from `go.sum` entries
and injects a `waybill:pants-target` annotation naming the
Pants target(s) that own the component.

**Recognized target types:**

- `go_mod(name="mod")` — implicit owner of every go.sum entry
  in the BUILD file's directory (deepest-prefix wins for
  multi-`go_mod` Go workspaces)
- `go_third_party_package(name="X", import_path="example.com/foo")`
  — explicit owner of one third-party module
- `go_binary(name="X", main="./cmd/foo")` — owns the
  main-module component when `source_path.parent()` matches
  `<build_dir>/<normalized_main>`
- `go_package(name="X")` — owns the main-module component when
  its `source_path.parent()` starts_with the BUILD file's
  directory

Plugin-registered custom target types are silently ignored.
`go_source` / `go_test` file-level targets are deferred.

**Toolchain-pin emission:** when `pants.toml` `[golang]
expected_version` is set, waybill emits ONE design-tier
`pkg:generic/go@<version>` component with
`waybill:source-file=pants.toml`. Version is preserved
verbatim (waybill does not normalize patch-vs-major.minor).

**Annotations:**
- `waybill:pants-target` (broadened C145 with this milestone —
  same catalog row as m225's shell case, doc-only description
  update; no new row) — comma-sep, lex-sorted list of owning
  Pants target addresses. Multi-owner merge when the same
  component is owned by multiple targets.

**Zero-fabrication invariant:** a `go_third_party_package(import_path=X)`
declaration whose `X` has no matching go.sum entry produces
NO synthetic component. Waybill emits only an INFO
diagnostic naming the orphan import path.

**FR-010 log:** one INFO line at scan end reports
`build_files_discovered=N`, `build_files_parsed_ok=N`,
`build_files_skipped_corrupt=N`, `go_targets_found=N`,
`components_annotated=N`, `toolchain_component_emitted=<0|1>`.
Silent (no log) when no BUILD files AND no `pants.toml` at
scan root (byte-identity guarantee).

**Coexistence with existing readers:**
- The existing Go reader (m053 + m055 + m160 + m161) is
  unchanged. Every `pkg:golang/*` component it emits from
  `go.sum` still emits; pants_go only ADDS annotations to
  existing components.
- m191 reconciler is unaffected — enrichment runs AFTER it on
  the reconciled component set.
- m148 canonicalization is unaffected — it operates on
  `evidence.source_file_paths`, not `extra_annotations`.
- The `pants` (m223 Python), `pants_jvm` (m224 JVM), and
  `pants_shell` (m225 shell) readers are unchanged. All four
  Pants-family readers may activate independently.

**Follow-ups deferred:**
- `go_source` / `go_test` file-level targets
- `min_dot_version` from `pants.toml` `[golang]`
- Plugin-registered custom Go target types
- Nested `pants.toml` files under scan root

See [`specs/226-pants-go-reader/quickstart.md`](../specs/226-pants-go-reader/quickstart.md)
for a walkthrough.

---

> **Design-tier fallback**: Yes — synthetic. `pants.toml` `[golang] expected_version` emits ONE synthetic `pkg:generic/go@<version>` toolchain-pin component at design-tier. See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## rpm

**Modules:** `waybill-cli/src/scan_fs/package_db/rpm.rs`,
`waybill-cli/src/scan_fs/package_db/rpmdb_sqlite/`

**Detection:** pure-Rust SQLite reader over
`/var/lib/rpm/rpmdb.sqlite`. No C dependency on librpm (per the project
constitution: no C deps in production).

**PURL format:** `pkg:rpm/<vendor>/<name>@<version>-<release>?arch=<arch>&distro=<vendor>-<ver>`.

Canonicalization:

- Vendor is the distro slug (`redhat`, `rocky`, `fedora`, `suse`,
  `opensuse`, `amzn`).
- `epoch=0` omitted (RPM treats absent and 0 equivalently; `rpm -qa`
  default display omits). See the
  [PURL canonicalization](architecture/purls-and-cpes.md).

**Evidence:** `PackageDatabase` / `manifest-analysis` at 0.85, with
`waybill:evidence-kind = rpmdb-sqlite`.

**Dep graph:** full tree from rpmdb `REQUIRES` tags.

**Hashes:** **none.** rpmdb doesn't record per-package content hashes
Waybill can use. This is why rpm scans score 6.1/10 on sbomqs (Integrity
0/10) — the ecosystem itself doesn't provide the data.

**Enrichment:**
- deps.dev: skipped (not in deps.dev's supported ecosystems).
- ClearlyDefined: skipped (CD's rpm coverage is thin).

**Known limitations:**
- **Berkeley DB rpmdb** (`/var/lib/rpm/Packages`, pre-RHEL 8) is
  **detected but not read.** A warning is logged, no rpm component is
  emitted, and the database is recorded in the document as a known gap (`waybill:cataloger-failures`, reason `unsupported-database-format`),
  with graph completeness lowered. No reader for the format exists, and
  `--include-legacy-rpmdb` was removed (spec 1994, #1863): giving it is an
  error naming the removal, and a set `WAYBILL_INCLUDE_LEGACY_RPMDB` logs one
  warning that it is ignored.
- **A part of the database the read did not reach** is recorded (spec 1994,
  #1864) while the packages read are kept: a read that stops at its time budget
  or an error (`iteration-incomplete`, naming `rpmdb.sqlite`), and an
  `rpmdb.sqlite-wal` that is not empty, which the reader does not apply
  (`wal-unread`). Either is a C255 record and makes C104 `partial`; an empty
  `-wal` records nothing.
- **rpmdb.sqlite size cap** is 200 MB (defense-in-depth; real rpmdbs are
  ~5 MB).
- **Pure-Rust SQLite reader** handles leaf-table + interior-table pages
  only. Overflow pages are refused. RHEL rpmdbs don't use overflow pages
  in practice.

---

> **Design-tier fallback**: No — always source. Installed-DB scan; version + release always known. See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## yocto

**Path exclusion**: see [Directory exclusion (--exclude-path)](#directory-exclusion---exclude-path).

**Module:** `waybill-cli/src/scan_fs/package_db/opkg.rs`
+ `waybill-cli/src/scan_fs/package_db/yocto/{context,manifest,recipe}.rs`

Yocto / OpenEmbedded coverage (milestone 107). Three complementary
readers cover the embedded-Linux scan shapes that Waybill previously
emitted empty SBOMs for: device rootfs scans, build-directory scans,
SDK sysroot scans, and layer-tree scans. Together they close the
largest C/C++ source coverage gap that was deferred from milestone 105
(US7).

### Reader 1: opkg installed-DB (`opkg.rs`)

**Detection:** stanza parser over `/var/lib/opkg/status` (byte-identical
RFC-822 control-file syntax to dpkg; shares the
`package_db/control_file.rs` helper). Plus per-package
`/usr/lib/opkg/info/<pkg>.list` files for binary-walker claim
collection (prevents duplicate `pkg:generic/<basename>` emissions for
files already owned by an opkg package).

**Triggers on:** Yocto-built device rootfs, OpenSTLinux SDK sysroots,
Poky reference images, Wolfi-/Chainguard-derived images, every
OE-based distribution that doesn't explicitly opt into rpm or dpkg.

**PURL:** `pkg:opkg/<name>@<version>?arch=<arch>` — segments
percent-encoded per the package-url spec. Architecture passes through
verbatim from the stanza (`cortexa7t2hf-neon-vfpv4` survives intact).

**Lifecycle scope (FR-005a two-signal sysroot detection):** the reader
calls `yocto::context::detect_scan_context(rootfs)` once per scan and
tags every emitted entry accordingly:

- **Primary signal**: an `environment-setup-*` file anywhere from the
  scan target up to 2 ancestors above (Yocto's SDK installer always
  writes one alongside the sysroot).
- **Secondary signal**: `/usr/include/` present AND `/etc/init.d/`
  absent within the scan target.
- Sysroot context (either signal fires) → every entry tagged
  `LifecycleScope::Build` → emits CDX `scope: "excluded"` / SPDX
  `BUILD_DEPENDENCY_OF`. Ambiguity (primary fires AND `/etc/init.d/`
  is actively present) records a `waybill:scan-ambiguity` annotation
  on the SBOM metadata but still applies build-scope (primary wins).

**Per-stanza FR-006 override:** `nativesdk-` prefixed packages OR
packages whose `Architecture:` field matches a known host-arch
literal (`x86_64` / `i686` / `aarch64` / `arm64`) are ALWAYS tagged
build, regardless of the context-level result. Catches nativesdk
packages that ship inside an otherwise-runtime rootfs.

### Reader 2: Yocto image manifest (`yocto/manifest.rs`)

**Detection:** walks `build/tmp/deploy/images/<machine>/*.manifest`
(one level under `images/`, non-recursive). Each line: `<name> <arch>
<version>` whitespace-separated. Format is stable since Yocto 2.0
(2015) and produced by every BitBake image build.

**PURL:** `pkg:opkg/<name>@<version>?arch=<arch>` — same ecosystem
as the installed-DB reader. The general deduplicator collapses
identical coords: when both readers fire on the same scan, the
installed-DB component survives and the manifest's mechanism is
recorded in `waybill:also-detected-via` (C56, spec 1639).

**Lifecycle scope:** runtime by default. Per-line FR-006 override
applies the same nativesdk/host-arch checks as the opkg reader.

**Annotation:** `waybill:image-name = <manifest-filename-stem>` so
downstream consumers can group components by image variant when
multiple manifests exist alongside each other.

### Reader 3: BitBake recipe walker (`yocto/recipe.rs`)

**Detection:** walks the scan tree (max_depth=8) for `.bb` files.
`.bbappend` and `.bbclass` files are silently ignored. Filename-only
parse via the regex
`^(?P<name>[a-zA-Z0-9_\-\+\.]+)_(?P<version>[a-zA-Z0-9_\-\+\.\~]+)\.bb$`.
Recipe BODY is NOT parsed in this milestone (FR-007 explicit scope
boundary — BitBake variable expansion is out of scope).

**Triggers on:** Yocto layer repositories (`meta-<vendor>/` directory
trees) checked out in isolation, BEFORE any build runs. Useful for
supply-chain pre-screening of vendor layers before adoption.

**PURL:** `pkg:bitbake/<name>@<version>?layer=<layer-name>` — distinct
ecosystem from `pkg:opkg/` because recipes are declarations, not
installed packages. Cross-tier emissions (installed-DB + recipe-tier
naming the same logical package) keep BOTH components because the
PURL ecosystem differs; consumers can filter by ecosystem.

**Layer-root detection:** walks UP from each recipe's directory
looking for the enclosing `meta-<name>/` directory. Fallback when no
`meta-*/` ancestor exists: returns the path component immediately
above the first `recipes-*/` directory.

**Skip-with-warn cases:**

- Filenames containing unexpanded `${` (e.g., `${PN}_${PV}.bb`) →
  silently skipped (FR-008). Downstream consumers who care about
  which recipes were skipped can grep the scan logs.
- `.bb` files with no `_<version>` segment → emitted with
  `version: "unknown"` + `waybill:version-status: "missing"`
  annotation.

### Out of scope (this milestone)

- BitBake variable expansion in `.bb` recipe bodies. Recipe-tier
  emission is filename-only.
- `bitbake -e` introspection / `bitbake-layers` subprocess calls.
  Filesystem-only per FR-011.
- Dependency edges between recipes (`DEPENDS`, `RDEPENDS_${PN}`).
  Recipe-tier emission is identity-only.
- `Directory.Build.props`-style overlay handling.
- Yocto-specific license-name translation. License fields flow
  verbatim through the existing SPDX-expression pipeline.

### Enrichment

- deps.dev: skipped (not in deps.dev's supported ecosystems).
- ClearlyDefined: skipped (not curated).

Licenses on opkg-installed components come from the `License:`
stanza field directly when present. The Yocto image-manifest
format doesn't carry licenses, so those entries ship with empty
`licenses[]`.

---

> **Design-tier fallback**: Yes — recipe scope is inherently design-tier (`.bb` recipes have no "resolved" state). Yocto's opkg installed-DB reader emits source-tier separately when a built image is available. See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## kotlin

**Path exclusion**: see [Directory exclusion (--exclude-path)](#directory-exclusion---exclude-path).

Waybill's Kotlin DSL Gradle reader (milestone 122 US2) regex-extracts
dependency declarations from `build.gradle.kts` files (the Android
Studio / IntelliJ default since 2023) and resolves `libs.<alias>`
references against the workspace's `gradle/libs.versions.toml` version
catalog. PURLs emit as `pkg:maven/<group>/<name>@<version>` per the
existing milestone-106 `pkg:maven/` lane so downstream deps.dev / OSV
enrichment applies without changes.

This reader complements (not replaces) the existing milestone-106
`gradle.lockfile` reader: `gradle.lockfile`-locked components emit at
source-tier (`waybill:sbom-tier = "source"`); `build.gradle.kts`-only-
discovered components emit at design-tier (`waybill:sbom-tier =
"design"`) and are gated by the existing `--include-declared-deps`
flag (auto-on for `--path` scans; opt-in for `--image` scans). When
both readers find the same canonical PURL the milestone-105 dedup
pipeline collapses them with the lockfile-discovered tier winning.

### What gets parsed

Three regex shapes cover the dominant `build.gradle.kts` dep
declaration syntax:

1. **String-literal GAV**: `implementation("com.squareup.okhttp3:okhttp:4.12.0")`
   → `pkg:maven/com.squareup.okhttp3/okhttp@4.12.0`.
2. **Catalog alias**: `implementation(libs.okhttp)` →
   resolved against `gradle/libs.versions.toml` →
   `pkg:maven/com.squareup.okhttp3/okhttp@<version-from-catalog>`.
3. **Named-args GAV**: `implementation(group = "g", name = "n", version = "v")` →
   `pkg:maven/g/n@v`.

**Not read, and recorded (spec 1983, #2092):** a configuration call
whose argument none of the three shapes matches, such as a
concatenation (`"g:a:" + v`), a call (`kotlin("stdlib")`), a reference,
or a call spread over several lines, gives no component. With
`--include-declared-deps` it is a C341 `gradle-notation-unread` record,
counted in C105 `declarations-unread`, with a `warn` naming the file and
one line naming `--gradle-resolve`, as the Groovy reader records one.
`project(…)`, `files(…)`, `platform(…)` and `testFixtures(project(…))`
name no external coordinate and are not recorded.

What's NOT matched (documented "common surface syntax only" contract):
deps declared via meta-programming (`deps.forEach { implementation(it) }`),
deps declared via custom DSL extensions (`coreDeps()` shorthands),
deps declared via Kotlin reflection. Operators using exotic
declarations get a `tracing::debug!` and a degraded SBOM — adopting a
full Kotlin parser would require either a tree-sitter Kotlin grammar
(C code, Principle I violation) or shelling out to `kotlinc` (JVM
dependency at scan time, Strict Boundary 3 violation), neither of
which Waybill takes on.

### Dep-configuration → lifecycle-scope mapping

| Configuration | `waybill:lifecycle-scope` (CDX `scope`) |
|---|---|
| `implementation`, `api`, `runtimeOnly` | (omitted — runtime default) |
| `compileOnly` | `optional` (`excluded`), with C122 `gradle-compile-only` (spec 1983) |
| `testImplementation`, `androidTestImplementation`, `testRuntimeOnly`, `testCompileOnly` | `test` (`excluded`) |
| `debugImplementation`, `releaseImplementation` | `development` (`excluded`) |
| `kapt`, `annotationProcessor`, `ksp` | `build` (`excluded`) |

Non-listed configurations capture as runtime (no annotation) with a
`tracing::debug!` line announcing the unrecognized config.

### Multi-module workspaces

When Waybill finds a `settings.gradle.kts` declaring
`rootProject.name = "..."` + `include(":mod1", ":mod2")`, it
synthesizes a workspace-root component:

- PURL: `pkg:generic/<rootProject.name>@0.0.0` (falling back to the
  workspace directory name when `rootProject.name` is absent).
- `waybill:component-role = "workspace-root"`.
- `waybill:source-files = "<path>/settings.gradle.kts"`.
- `waybill:sbom-tier = "source"`.

Only the OUTERMOST `settings.gradle.kts` per scan tree synthesizes a
workspace-root — nested `settings.gradle.kts` files are walked for
sibling `build.gradle.kts` discovery only and DO NOT emit additional
workspace-root components (per the "Two-deep nested Gradle workspaces"
edge case from spec).

### Kotlin Multiplatform (KMP) source-set provenance

When a `build.gradle.kts` declares deps inside a
`kotlin { sourceSets { <name> { dependencies { ... } } } }` block,
Waybill stamps `waybill:kmp-source-set` on the emitted component as a
JSON-encoded array of every source-set name that declared the dep
(lex-sorted, deduped). Multiple source-sets declaring the same
canonical PURL accumulate into one merged array — consumers reading
the SBOM call `JSON.parse(prop.value).includes("commonMain")` etc. to
filter to a specific KMP target.

Per the FR-006 timing contract, the kotlin_dsl reader may emit one
`PackageDbEntry` per `(dep × source-set)` tuple pre-dedup; each
duplicate carries the SAME merged source-set array; the milestone-105
dedup pipeline collapses them into ONE canonical component
post-emission while preserving the merged annotation.

### Known limitations (Kotlin DSL v0.1)

- Meta-programmed deps (`deps.forEach { ... }`, custom DSL extensions,
  reflection-driven declarations) are NOT extracted. Operators using
  these patterns get a degraded SBOM.
- `apply(from = "common.gradle.kts")` indirection is NOT followed in
  v0.1 — only the immediate `build.gradle.kts` is parsed. Convention-
  plugin chains (rare) are deferred to a future phase.
- The catalog reader looks at `gradle/libs.versions.toml` only — other
  catalog paths (multi-catalog setups via `dependencyResolutionManagement`)
  are deferred.
- Cargo workspace + Gradle workspace co-located in one scan tree (rare
  cross-ecosystem polyglot) emit one workspace-root per ecosystem; the
  milestone-105 dedup pipeline handles cross-reader collapse via
  canonical PURL match.

### Per-component annotations (Kotlin)

| Annotation | When emitted |
|---|---|
| `waybill:source-files` | always — path to the `build.gradle.kts` |
| `waybill:sbom-tier = "design"` | every kotlin_dsl-discovered dep |
| `waybill:lifecycle-scope` | per dep-config family (see table above); absent for runtime |
| `waybill:kmp-source-set` | KMP source-set deps only; JSON-encoded array |

Workspace-root entries additionally carry `waybill:component-role =
"workspace-root"`.

---

> **Design-tier fallback**: Yes — **opt-in only**. `--include-declared-deps` flag enables Kotlin DSL declaration emission at design-tier. Default: no emission. Rationale: Gradle KTS DSL cannot be fully resolved without a Gradle daemon. See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## swift

**Path exclusion**: see [Directory exclusion (--exclude-path)](#directory-exclusion---exclude-path).

Waybill's Swift Package Manager (SwiftPM) reader (milestone 122 US1)
parses `Package.resolved` lockfiles at any directory in the scan tree
and emits one component per `pins[]` entry. Schema versions 1, 2, and 3
are dispatched on the lockfile's top-level `version` integer. The
sibling `Package.swift` manifest is detected — it signals that a
directory is a SwiftPM project root — but its content is NEVER parsed
in v0.1 (per spec FR-002 + clarification Q3 of milestone 122).
`Package.swift` is executable Swift code; safe parsing requires either
a Swift parser dependency (Constitution Principle I violation) or
shelling out to the host `swift` toolchain (Strict Boundary 3 +
scan-time-dependency violation). Local-path declarations
(`.package(path: ...)`), target declarations, conditional-platform
deps, and workspace-member emission from `Package.swift` content are
all deferred to a future phase.

PURLs emit as `pkg:swift/<host>/<namespace>/<name>@<version>` per the
[purl-spec swift type](https://github.com/package-url/purl-spec/blob/main/PURL-TYPES.rst#swift):

- HTTPS-form locations with the `.git` suffix have it stripped:
  `https://github.com/apple/swift-log.git` → `pkg:swift/github.com/apple/swift-log@<ver>`.
- SSH-form locations have the user segment dropped and the `.git`
  suffix stripped: `git@gitlab.acme.com:internal/lib.git` →
  `pkg:swift/gitlab.acme.com/internal/lib@<ver>`.
- Deep-namespace URLs (GitLab subgroups: more than one path segment
  between host and the package name) are NOT supported in v0.1 — the
  purl-spec swift type currently allows single-segment namespaces
  only. Affected entries emit a `tracing::warn!` and drop. Operators
  using subgroups should declare their packages via SwiftPM workspace
  layouts instead until the spec extension lands.

Commit-pinned mode (the SwiftPM "branch-tracking" lockfile shape — a
`state.revision` without a `state.version`) emits the component with
the FULL 40-char revision SHA as the PURL version segment AND a
`waybill:source-type = "git"` property AND a redundant
`waybill:source-revision` property for grep convenience. This matches
the existing Go reader's `pkg:golang/...@<sha>` convention and lets
deps.dev / OSV consumers exact-match the commit.

Per-component:

- `waybill:source-files = "<path>/Package.resolved"` — the path of the
  lockfile that emitted this component.
- `waybill:source-type = "git"` — set only on commit-pinned entries
  (no `state.version`).
- `waybill:source-revision = "<40-char sha>"` — set only on
  commit-pinned entries.
- `waybill:sbom-tier = "source"` — every Swift lockfile-discovered
  component.

Parse failures (malformed JSON, missing `pins[]`, unknown schema
version) emit a `tracing::warn!` naming the file path + the specific
failure; Waybill continues the walk on sibling files (per spec
FR-009). Per-entry failures (invalid revision, unparseable URL,
deep-namespace) emit a `tracing::warn!` naming the affected pin's
identity; other entries in the same file still emit.

### Known limitations (Swift v0.1)

- `Package.swift` content is not parsed (see above).
- Deep-namespace URLs (GitLab subgroups) emit a warn-and-drop.
- CocoaPods (`Podfile.lock`) + Carthage (`Cartfile.resolved`) are not
  supported. SwiftPM is the modern Apple-blessed dependency manager;
  CocoaPods adoption is declining. Adding either is a future
  milestone if operator demand surfaces.

---

> **Design-tier fallback**: No — always source. `Package.resolved` is authoritative. **Caveat**: `Package.swift`-only projects (no `Package.resolved`) emit NO components at all — see [Known limitations (Swift v0.1)](#known-limitations-swift-v01). See [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## haskell

Waybill's Haskell reader (milestone 143, extended by milestones 895 and
1273) parses six file shapes, matched by exact basename and then by the
`.cabal` extension:

| File | Role |
|---|---|
| `cabal.project.freeze` | Authoritative pin set — `constraints:` lines give exact versions |
| `stack.yaml.lock` | Authoritative pin set — Stack's resolved snapshot |
| `cabal.project` | Project topology: which directories hold packages |
| `stack.yaml` | Project topology, plus the resolver; Hpack projects are detected here |
| `package.yaml` | Hpack source — **parsed**, and the source of truth where both it and a generated `.cabal` are present (milestone 1273) |
| `*.cabal` | Per-package metadata and `build-depends:` declarations |

Components carry `pkg:hackage/<name>@<version>` PURLs. The main
module's `depends` set is the **union of every stanza's**
`build-depends:` — library, executable, test-suite, benchmark and
foreign-library — because a Haskell package's dependency surface is
genuinely the union, not the library stanza alone.

Neither deps.dev nor ClearlyDefined indexes Hackage, so both
enrichment columns are `—`: the lookups are skipped rather than
attempted and failed. No content hash is emitted — the freeze and lock
formats do not carry one.

### hpack `package.yaml` (milestone 1273)

Milestone 143 chose to **detect** `package.yaml` and warn rather than parse
it, to avoid a second source of truth. That produced **zero** components for
an hpack-only project — the common shape, since a project that `.gitignore`s
its generated `*.cabal` is following hpack's own documented workflow — while
the document asserted graph completeness over the nothing. Milestone 1273
reverses the decision and resolves the two-sources question in one direction
instead.

**`package.yaml` wins.** hpack's own model makes the manifest the source and
the `*.cabal` generated output, so the manifest is the more current statement
of intent. Where both are present and the `*.cabal` carries hpack's
generation header, the generated file is **suppressed** rather than merged;
a hand-written `*.cabal` beside a manifest is not hpack output and is read
normally. Each component records which file described it
(`waybill:evidence-kind` = `hpack-manifest` or `cabal-pkg-descriptor`).

**What is modelled**, measured against hpack 0.38.3 rather than read from its
documentation:

- top-level `dependencies`, inherited by **every** stanza kind — library,
  executables, tests and benchmarks;
- per-component `dependencies`, which **add** to the inherited list;
- `when:` blocks, which hpack does not evaluate: it prunes a literal `false`
  and lowers everything else, including `flag(x)` against a default declared
  in the same file, to a Cabal `if`. Waybill therefore lowers a `when:` block
  into the same representation its `.cabal` reader already evaluates against
  flag defaults, so one project cannot get two answers depending on which
  file declared its dependencies;
- `source-dirs`, for evidence only — measured to be incapable of changing
  the dependency set;
- `!include` and YAML merge keys (`<<`), since spec 1649 (#1673, #1674):
  - **An include is resolved from disk, relative to the file that names it,**
    and read as if written in place. So an anchor defined in an included
    file is visible to the manifest, an anchor the manifest defined earlier
    is visible to the included file, and a later definition wins. Includes
    are followed only to files under the scanned root, never twice on one
    chain, and no deeper than 8.
  - **Merge keys apply with hpack's precedence:** an explicit key beats a
    merged one wherever it appears, the first of several merges wins, and a
    merge of something other than a mapping contributes nothing. Repeated
    `<<` keys in one mapping, hpack's common pattern, are read.

For a repeated name the **last declaration wins and replaces** the earlier
constraint; there is no intersection. `text >= 1.0` followed by `text < 3`
yields `< 3`, which is what hpack renders. The range is recorded as the
manifest declares it, not as hpack normalises it (`>= 4 && < 5` stays, rather
than becoming `==4.*`).

A name keeps its declared spelling, and "repeated" means the same exact
spelling: `QuickCheck` and `quickcheck` are two dependencies, as hpack renders
them. A `package:qualifier` entry, either a sub-library such as
`ouroboros-network:api` or a build tool such as
`hspec-discover:hspec-discover`, names the package before the colon, as the
`.cabal` reader does. A `when:` may be one mapping or a list.

On the seven hpack corpus targets, every package's dependency set equals the
`build-depends` hpack 0.38.3 generates for it: 46 of 46
(`specs/1649-hpack-include-merge/measurements/`).

**What is not modelled is announced, not passed over.** An `!include` that
cannot be resolved, and `defaults:`, both appear in
`waybill:hpack-read-outcome`, naming the construct and the file, so a manifest
using one yields a partial answer that says it is partial. Every include met
is listed there under `includes-resolved` or `includes-unresolved`. An
unresolved one carries its reason: `missing`, `outside-root`, `cycle`,
`too-deep`, `unreadable`, or `unsupported-position` for an include in flow
syntax. `defaults:` is never fetched: hpack resolves it by retrieving YAML
from a remote repository, which a manifest reader is not the place to
introduce and which `--offline` could not honour anyway. A manifest that
cannot be parsed is likewise named, with a reason, and does **not** leave the
scan claiming completeness.

---

> **Design-tier fallback**: Yes — automatic. A `build-depends:` entry
> with no covering freeze or lock entry emits at design-tier with
> `waybill:requirement-range` carrying the declared constraint. See
> [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## nix

Waybill reads Nix at three increasingly expensive tiers. Only the
first runs by default.

1. **Flake lockfile** (milestone 925, always on) — parses `flake.lock`
   and emits one component per node, with `depends` edges following the
   lockfile's own node graph. Flake inputs resolve to `pkg:github/` or
   `pkg:gitlab/` PURLs where their source is a forge, and
   `pkg:generic/` otherwise.
2. **Evaluation** (milestone 1034, `--nix-closure`) — invokes the host
   `nix` to evaluate an attribute. Note that evaluating a flake can run
   repository code via import-from-derivation, which is why this tier is
   opt-in and is the one sanctioned exception to the corpus harness's
   offline rule.
3. **Runtime closure** (milestones 1035, 1066, `--nix-closure`) —
   queries the built closure and emits its derivations. Closure
   references drive each component's **role** (artifact-input,
   build-tooling, both, unreferenced) rather than `dependsOn` edges,
   because a store reference is not a declared dependency.

### What `unreferenced` means, and what admitted it

A component's role comes first from the derivation's **declared dependency
attributes** — `buildInputs` and its relatives for an artifact input,
`nativeBuildInputs` and its relatives for build tooling. When neither names a
derivation, waybill consults nix's own build graph, the `inputs.drvs` map that
records what each build actually consumed, and calls the derivation
`build-tooling` if anything in the closure named it.

So `unreferenced` now means **nothing in the closure consumed this, by either
measure** — not merely "no declared attribute mentions it". Before milestone
1372 (#1366) it meant the weaker thing, and on the project waybill measures it
was wrong on 741 components: nix recorded a consumer for every one of them.
Only the closure root is left, which is the control — it is the one derivation
nothing consumes, and if it ever stops being `unreferenced` the signal is
admitting components on no evidence.

The practical consequence is that `gzip`, `gawk`, `gnused`, `less`, `patch` and
`coreutils` are now in the document. They were absent, not merely unidentified.

**A declared attribute always wins.** The build graph is consulted only where
the attributes are silent, so it can add a role but never override one. The
distinction is visible rather than implied: `waybill:closure-admission` with
the value `build-graph` is emitted on exactly those components the graph
admitted and no attribute named, and on no others.

What a `build-graph` admission does **not** say is which kind of input it was.
The attributes distinguish an artifact input from build tooling; `inputs.drvs`
is undifferentiated, so everything it admits is called `build-tooling`. That
is right for most of the population and not for all of it — `allowedRequisites`
is nixpkgs' assertion about the *runtime* closure, and a derivation named only
there is being called tooling when it is a runtime requisite. Resolving that
needs a differentiated signal the closure JSON does not currently carry.

Document scope, `waybill:closure-graph-admission`, carries the two counts —
`admitted`, derivations that begin emitting, and `relabelled`, derivations
already emitting whose role was corrected. **Both count derivations, not
components**, because the classifier works in derivations; build variants share
a `(name, version)` and merge, so the component figure is smaller and a reader
comparing the two will find they disagree.

### What is compiled into a member

A Go or Rust program's dependencies are not derivations. nixpkgs fetches them
as one bundle (`<name>-go-modules`, `<name>-vendor`) and compiles them into
the binary, so the closure lists the bundle and none of what is in it.
Measured, a closure scan of `gh` listed 0 Go modules where the binary holds
163, and of `ripgrep` 0 crates where the binary records 42.

Since milestone 1378 (#1396) `--nix-closure` reads the **outputs of closure
members that are already present in the store** with the same Go BuildInfo
and cargo-auditable readers a binary scan uses, and emits what they declare
as ordinary top-level components the member depends on.

It **never builds or fetches**. Realising an output runs a build; reading a
file that is already there does not. The consequence is that what this step
recovers depends on the machine:

| where | what is present |
| --- | --- |
| a machine that built or installed the package | its output, and whatever else was fetched |
| a developer machine, typically | about one output path in ten |
| a fresh CI runner | nothing |

So the document says what was read. `waybill:closure-contents` on every
member is one of `read`, `partial`, `absent`, `failed`, `no-outputs`, and
`waybill:nix-closure-contents` at document scope carries the counts and the
closure root's own state. **`read: 0` and `root: "absent"` mean the outputs
were not there — not that the program has no dependencies.** When any member
is unread, the CycloneDX root-completeness claim is withheld.

To make an unread root an error rather than a recorded gap:

```sh
nix build .#default --no-link         # put the output in the store
waybill sbom scan --path . --nix-closure --nix-closure-require-root-contents
```

With the flag, a root whose output is absent or unreadable fails the scan and
no document is written. A root that was read and embeds nothing passes.

Three things to know when reading the result:

- **Its contents attach to the scan's subject.** Since milestone 1377
  (#1398) the package a closure scan evaluated is a component and the
  document's subject, so the modules compiled into it are its dependencies.
- **The program appears once.** A binary's description of itself — the Go
  main module, the cargo root crate — is reconciled into the member, never
  emitted beside it. Where the ecosystem registry confirms the binary's name
  at the closure's version, that becomes the member's identifier
  (`gh 2.93.0` → `pkg:golang/github.com/cli/cli/v2@v2.93.0`); otherwise the
  candidate is recorded in `waybill:closure-binary-identity` and the
  identifier is left alone. With `--no-deps-dev` nothing is confirmed.
- **Build tools embed modules too.** `cargo` carries 321 crates and
  `cargo-auditable` 97. When those outputs are present their contents are
  emitted with `scope: excluded`, like the tool itself. On a Rust closure
  with its toolchain present, build-only crates outnumber shipped ones about
  nine to one.

Members that declare no output path (`no-outputs`) cannot be read this way at
all; measured, that is 204 of 493 members on one closure, mostly fetched
sources. Dependency edges *between* recovered crates are not emitted.

Outputs are looked for in `NIX_STORE_DIR` when it is set, else `/nix/store`.

### When the closure tier degrades, it says why

`waybill:nix-closure-degraded` carries a JSON object — `{"reason": ...}`
plus a `"detail"` when the reason has one — and is present only when
`--nix-closure` was requested and no closure was recorded. The scan still
succeeds and still emits the manifest-derived set; a degradation is a gap
named in the document, never a failure (Constitution XII.3).

Since milestone 1274 (#1283) a **refused import-from-derivation is named as
such**: `import-from-derivation-required`, rather than the generic
`evaluation-failed`. It is the common case for Haskell flakes —
`callCabal2nix` must build cabal2nix during evaluation to produce the
derivation, which is import-from-derivation — and the tier refuses that on
purpose. Before 1274 a `callCabal2nix` flake and a genuinely broken one
produced documents an operator could not tell apart, so a deliberate policy
decision read as a bug in waybill. The new reason tells the operator what
they would have to accept.

Since milestone 1283 they can accept it: `--nix-allow-ifd` lets every Nix
evaluation build derivations, verified like the refusal, and the WARN names
the flag. **Use it only for a flake you trust**; where nix's sandbox is off
(the macOS default) those builds run unsandboxed. Two reasons go with it:
`ifd-allowance-unverified` (nix did not confirm the allowance, so nothing
was evaluated) and `import-from-derivation-build-failed` (the build during
evaluation failed). Every scan that runs a Nix tier records the policy in
`waybill:nix-evaluation-policy`. See
[Import-from-derivation](reference/nix-evaluation.md#import-from-derivation---nix-allow-ifd).

Do not confuse it with `ifd-refusal-unverified`, which is close to its
opposite: there the installed `nix` did not confirm
`allow-import-from-derivation = false` is in effect, so nothing was evaluated
at all and the remedy is to upgrade `nix` (#1114).

The `detail` is the line of nix's stderr that explains the failure, not the
first line of it. Nix prints the stack trace first and the cause **last** —
measured on a real refusal, the cause sat 855 characters past the end of the
old window, and what an operator actually read was `warning: Git tree ... has
uncommitted changes`. One selection rule now serves both the evaluation and
the closure paths, so the same failure reads the same way whichever tier hit
it.

Haskell members of a nixpkgs closure additionally get versions and
SHA-256 hashes from the pinned revision's `hackage-packages.nix`
(milestone 926), cached per revision under
`~/.cache/waybill/nixpkgs/<rev>/`. Milestone 1050 adds a per-member
security-declaration pass over the same revision.

Since milestone 1273 they also carry the **license** that revision declares.
`hackage-packages.nix` declares one for every package in it — 19,437
declarations at the revision this was measured against — and the resolution
already downloads, parses and caches the file, so this costs no extra I/O.
Three declaration shapes are read: `lib.licenses.<attr>` (mapped through a
15-entry table covering the whole attribute vocabulary at that revision),
`lib.meta.getLicenseFromSpdxId "<id>"` (passed through), and a bare string
(canonicalised where it parses).

A declaration that will not canonicalise is **preserved** as
`LicenseRef-<sanitized>` rather than dropped — the standard mechanism for a
license that is not on the SPDX list, so the prefix itself records that the
value is not a canonical identifier. A declaration of `"unknown"` yields an
**absent** license field rather than the string `unknown`, because a consumer
filtering for components with no license information would not find the
latter. No license is attached to a component the resolution did not
resolve.

`pkg:generic/` is indexed by neither deps.dev nor ClearlyDefined, so
both enrichment columns are `—`.

---

> **Design-tier fallback**: No — always source. A flake input or closure
> member only exists as a component once nix has resolved it, so
> `sbom_tier` is set to `source` at emission. See
> [SBOM tiers → §2 matrix](#2-per-ecosystem-design-tier-fallback-matrix).

---

## deno

**Module:** `waybill-cli/src/scan_fs/package_db/deno.rs` (spec 2015, #2075). A directory with `deno.json` or `deno.jsonc` is a Deno project, anywhere in the tree outside the directories every reader skips. `deno.jsonc` and `deno.json` may hold comments and trailing commas.

- **The lock:** `deno.lock` beside the config, the file its `lock` field names inside the scan root, or none for `"lock": false`. A lock with no config is its directory's.
- **Lock versions:** read by shape. Versions 3 and 4 may nest everything under `packages`; versions 4 and 5 use the top level; version 2 has only `remote`. Another version is C255 `unsupported-lockfile-version`, and a lock that doesn't parse is C255 `unreadable-entry`.
- **JSR packages** are `pkg:jsr/%40<scope>/<name>@<version>`. That's the type package-url/purl-spec#457 proposes, not yet registered, used by the maintainer's decision as `pkg:helm` is. The lock's `integrity` is the hash, and its `dependencies` are edges through `specifiers`.
- **npm packages** are `pkg:npm`, as the npm reader names them, without a key's peer suffix. A bare dependency name the lock holds at several versions leaves the package's list claimed `unknown`.
- **Remote modules:** `https://deno.land/x/<name>@<v>/…` and `https://deno.land/std@<v>/…` are one `pkg:generic/<name>@<v>?download_url=…` per module version, with their own dependencies `unknown`. Another host's URLs are C341 `form-not-read`, one per host and first path segment. The per-file hashes aren't emitted yet.
- **The project:** a config with `name` and `version` is the JSR main module. One without them is a synthesized `pkg:generic/<directory>` workspace root, as uv's and bun's are, so its packages reach the subject beside other projects. The lock's `workspace.dependencies` is what it depends on, and `workspace.members` gives each member's own list.
- **Declarations:** an import the lock doesn't resolve is a design-tier declaration with its range. An `importMap` inside the root is read; one outside it is C341 `form-not-read`.

## helm

**Module:** `waybill-cli/src/scan_fs/package_db/helm.rs`. Every chart in the scanned tree (`Chart.yaml`, `Chart.lock`, packaged subcharts), and the images its templates name, all design tier.

**Spec 2013 (#2108):** a chart below the scan root is read as one at the root is, outside the directories every reader skips; a chart's own `charts/` directory is its subcharts. Each chart depends on its declared charts, its subcharts and its images, and the charts no other chart depends on are what the subject depends on (root anchors, as top-level git submodules are), never the subject. A chart below the root that cannot be read is C255 `unreadable-entry` at its `Chart.yaml`, and C123 is `full` only when every chart was rendered. Until then a repository of charts gave no Helm component and could say `complete`, and a chart's dependencies and images were siblings under the subject.

**Spec 1993 (#2107, #2109):**
- A `Chart.yaml` dependency is read one entry at a time. One without `version` is a versionless `pkg:helm/<repo>/<name>` (Helm 4.3.2 accepts it, measured); one that cannot be read (no `name`) is a C341 `helm-dependency-unreadable` record. Neither costs the rest of the chart, which on main lost every component and read C104 `unknown`.
- A template image reference holding `{{ … }}` names no image until rendered, so it is a C341 `helm-image-templated` record with its template's path, counted by C105 `declarations-unread: N helm`, not a `pkg:generic/__PLACEHOLDER_N__` component. Two references of one shape are two records; on main they were one component.
- A dependency's `waybill:source-files` names its `Chart.yaml` (or `Chart.lock`), and each kind of entry (dependency, chart, template image, rendered image) has its own C151 reason.

**Spec 1996 (#2154, #1870, #1869, #1871):** a subchart is read as the chart it is. A packaged subchart (`charts/<name>-<version>.tgz` beside the chart's `Chart.yaml`) is never also an npm package or an unowned file, and its files are named from the scan root, `charts/<file>.tgz!/<dir>/<member>`, so two scans of one chart give one document and no temporary path is recorded. A subchart present as a directory, `charts/<name>/Chart.yaml`, is read too, its dependencies tagged `helm-chart-yaml`. Each subchart's own template images are read in the unrendered mode (`--helm-render` renders subcharts itself). A template that cannot be read is a C255 `unreadable-entry` record (#2156).

**Spec 1994 (#1864):** a part of the chart that could not be read is recorded beside what was read: an unreadable `Chart.lock` or packaged subchart is a C255 `unreadable-entry` record naming it (`charts/<name>.tgz`, or `charts/<name>.tgz!/<dir>/Chart.lock` inside one), and a requested `--helm-render` that fails, for whatever reason, is `render-failed` naming `Chart.yaml`, with the unrendered images kept. Either makes C104 `partial` (C105 `cataloger-input-partial: helm`); until then they were warnings only.

## Further reading

- [Scanning architecture](architecture/scanning.md) — how the scan layer
  dispatches to each of these modules.
- [PURLs and CPEs](architecture/purls-and-cpes.md) — the canonicalization
  rules and CPE candidate strategy.
- [Enrichment](architecture/enrichment.md) — deps.dev + ClearlyDefined
  wiring.
- [architecture/overview.md](architecture/overview.md) — dated changelog, sharp edges, the
  deferred backlog including per-ecosystem ClearlyDefined expansions and
  sbomqs score-lift items.

## Binary analysis — symbol sets (spec 1965)

Waybill's binary scanner identifies C libraries a file contains, including
statically linked and privately renamed copies, from the symbols the file
defines: ELF `.dynsym` definitions and `.symtab` global and weak
definitions, Mach-O defined externals, and PE exports. Symbols a file only
imports do not count (spec 1688, #1814), so a program that calls a library
is not reported as containing it; the program keeps its dynamic-linkage
edge to the library.

The symbol sets are data in the identity corpus
([`kusari-sandbox/waybill-fingerprints`](https://github.com/kusari-sandbox/waybill-fingerprints),
`symbols/`): 24 libraries at the pinned commit, among them OpenSSL,
LibreSSL and BoringSSL told apart by each fork's own symbols. Each release
embeds a pinned snapshot; `waybill corpus update` takes a newer commit, and
`--corpus-source <DIR>` adds sets of your own. Every document names the
corpus commit it used (`waybill:identity-corpus`). See
[`reference/binary-identity.md`](reference/binary-identity.md#symbol-sets)
and [`reference/identity-corpus.md`](reference/identity-corpus.md).

Until spec 1965 these were tables in waybill's code and an opt-in external
corpus. The old interface is deprecated for one release and changes no
document:

| Old | Now |
|---|---|
| `--fingerprints-rev <SHA>` | an alias of `--corpus-rev` |
| `--fingerprints-corpus`, `--fingerprints-source`, `--fingerprints-source-no-default` | no effect, one warning each |
| `waybill fingerprints fetch` | `waybill corpus update` |
| `waybill fingerprints list`, `cache-clear` | one warning; `waybill corpus status` reports the corpus in use |

Milestone 109's CMake attribution, which rewrote a fingerprint match in a
CMake build directory to the `FetchContent_Declare` package URL under
`--fingerprints-corpus`, is retired with them.

## Dep-graph resolution strategy (Maven)

Maven is the most complex — transitive versions can live in parent
POMs' `<dependencyManagement>` or be supplied by BOM imports. The
scanner layers sources in this order:

1. **Scanned project `pom.xml`** — direct deps, declared versions.
2. **JAR-embedded `META-INF/maven/<g>/<a>/pom.xml`** — identity from
   pom.properties; edges from the embedded pom.xml. Works for
   deployed containers. Fat/shaded JARs yield one
   `EmbeddedMavenMeta` per vendored artifact.
3. **Local repository walker** (BFS) — for each observed coord, fetch
   its cached `.pom`, extract its `<dependencies>` at `compile` or
   `runtime` scope that are not optional, recurse (spec 1985). The
   repositories are the tree's own; the host's `~/.m2` only with
   `--maven-host-repository`.
4. **Parent-POM chain** (`build_effective_pom` in `maven.rs`) —
   merges `<properties>` and `<dependencyManagement>` up the
   `<parent>` chain. Required for guava (parent POM declares
   `jsr305`, `checker-qual`, etc. versions) and jackson-databind
   (`${jackson.version.core}` resolved in parent). BOM imports
   (`<type>pom</type><scope>import</scope>`) flattened into the
   effective `dependencyManagement`. Memoized, cycle-guarded.
5. **deps.dev `:dependencies` endpoint** (`deps_dev_graph.rs`) —
   online fallback. Fills shaded-transitive gaps + cold-cache gaps.
   Tagged `source_type = "declared-not-cached"` distinct from
   locally-observed coords.
6. **Empty edges** — final graceful degradation.

*Moved here from `docs/architecture/overview.md` when that document was retired (#827). It lives with the doc that referenced it, so the indirection is gone rather than relocated.*

### Maven
- **`<exclusions>`** not parsed. If a project excludes a transitive via `<exclusions>` in its pom, waybill still emits the excluded coord as a dep.
- **Version ranges** (`[1.0,2.0)`) not resolved. Maven picks a specific version at build time; waybill treats the range string as-is.
- **`<profiles>`** ignored. Profile-conditional deps never emit.
- **Plugin-section deps** (`<build><plugins>`) ignored — not runtime deps.
- **POM-less JARs** (older Gradle outputs, OSGi bundles) can't be inspected via `META-INF/maven/` — coord + deps invisible.
- **Same artifactId across groups** — `scan_fs/mod.rs::normalize_dep_name` keys edges on `(ecosystem, name)` only, so two unrelated artifacts both named `commons` in different groups would conflate. Pre-existing; not made worse by any recent work.
- **Compositions-level transparency** — currently the `maven` composition is marked `complete` whenever any source-tier Maven coord is seen. Should probably downgrade to `incomplete_first_party_only` when any BFS cache-miss or deps.dev failure occurred during the scan. Deferred.

*Moved here from `docs/architecture/overview.md` when that document was retired (#827). It lives with the doc that referenced it, so the indirection is gone rather than relocated.*
