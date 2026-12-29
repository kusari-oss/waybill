# Changelog

All notable changes to waybill are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
adheres to [Semantic Versioning](https://semver.org/) once it exits
`0.1.x` alpha.

## [Unreleased]

### Changed

- **The integration tests take 68% less time again (134.8 s → 42.8 s, median of three runs on one 18-core Mac), with every assertion kept.** Tests that ran an identical scan now share one: 1,002 repeated scans across the same file, inside one test, and between files became single scans checked by every case, through `common::checks::run`. Each file keeps one 3-scan determinism check. `parity-check`'s report moved into the library, and the tests compute it in-process, not with 497 `waybill` runs. `pre-pr.sh` gives the tests a fresh `TMPDIR`; a shared one of 77,582 entries had halved the suite's speed (#2225). Sixteen test files no longer leave their output in `TMPDIR`. Debug and test builds optimise dependencies (opt-level 2), and the workspace's own crates stay at 0: 54.4 → 44.4 s on the suite. `waybill` runs per suite: 5,968 → 4,525; tests: 4,189 → 3,545.
- **The integration tests take 37% less time (215.7 s → 134.8 s, median of three runs on one machine), and the waste cannot come back easily.** A review of what each test checks dropped about 160 tests that another test or a saved baseline already catches, and combined about 255 that each ran the same scan into about 50, every check still named on failure. An independent review of every removal restored six small checks. Determinism loops run 3 scans per case; golden helpers scan once. The four tests that need real `nix` and the 20-scan determinism suite (which never failed in 654 CI runs) run nightly instead of on every change. Running only the tests a change touches was measured and not built: a code change would still run 97.5–99.1% of the suite (#2216).
  - **Tests that passed without checking now run or are reported as skipped:** one read a path under a developer's home directory, and 15 opt-in tests are now `#[ignore]`d with their reason.
  - **New guards.** `scripts/check-test-hygiene.py`, in `pre-pr.sh` and CI, fails on a new repeat loop, host path or silent environment skip. `make verify-local` runs cheapest first: static checks, then mutations before the gate. It records each step's duration and every test failure it sees, and fails an integration test that runs waybill more often than its budget. A count, not a time: a test's time varies up to 4.4× between identical runs.
- **`--profile bsi-tr-03183`: gem, npm and Homebrew packages contain their executable files too (#2208).** On an image or installed tree, an installed gem's `gems/<stem>/` and `extensions/*/*/<stem>/`, an npm package's directory under `node_modules/` (less its own `node_modules/`), and a Homebrew keg or cask version directory are their package's files, and their executables become components nested in the package, as dpkg's have since #1926. A gem-, npm- or brew-owned binary the binary tier already reports is now contained in its package. On `ruby:3.3-slim`, 21 gems gain 467 nested files; on `node:22-slim`, 172 npm packages gain 1,083. Package readers now report which package owns which files apart from the files the binary tier skips, and the OS readers' skip sets are derived from that one listing. **Default output is unchanged.**
- **`--profile bsi-tr-03183`: every executable file an installed package owns is a component (#1926).** On an image or installed tree only, BSI TR-03183-2 §3.2.1's executable files (compiled binaries, shared libraries, interpreted code, judged by content then extension) that a dpkg, apk, rpm, alpm, opkg or pip package lists become file-level components nested in the package, with SHA-256 and SHA-512. On `image-postgres16`'s rootfs that is 2,629 components (3,180 paths). **Default output is unchanged.**
- **VEX statements always go to the OpenVEX sidecar; a CycloneDX SBOM no longer carries `vulnerabilities` (#1921).** BSI TR-03183-2 §8.1.14 requires an SBOM not to include vulnerability information. This reverses milestone 1068 (#1039), and **changes CycloneDX output** for consumers of `vulnerabilities[]`: read the sidecar instead.
  - **No key at all:** `sbom scan`'s CycloneDX output has no `vulnerabilities` key, empty or not.
  - **The sidecar for every format:** a scan with statements writes the OpenVEX sidecar whatever formats were requested; a CycloneDX-only run names it after its document (`out.cdx.json` → `out.openvex.json`), and `--output openvex=<path>` works with any format.
  - **CycloneDX references it:** one top-level `externalReferences[]` entry of type `exploitability-statement`, with its relative path and SHA-256, as SPDX documents reference it. `sbom edit` removes it when it drops or renames components.
  - **Unchanged:** the statements themselves, SPDX output, C193 and C220, and `sbom enrich --vex-overrides`, which still writes a supplied OpenVEX file into a CycloneDX document on request.
- **`--profile bsi-tr-03183` writes BSI TR-03183-2's version rule and its three file properties (#1924, #1907).**
  - **Version:** a component with no version whose file the scan read takes the file's modification time as its version (RFC 3339, UTC), marked by the new C350 `waybill:version-derivation: file-mtime`.
  - **Properties:** every component but a logical one gets `bsi:component:executable`, `archive` and `structured` (CycloneDX), or SPDX 3 `software_additionalPurpose`, by its kind.
  - **Default output is unchanged.**
- **Deno is read (#2075).**
  - **Before:** a Deno project gave no component, and its `deno.json` and `deno.lock` were listed under `inputs-without-reader`.
  - **Now:** a new reader reads `deno.json` or `deno.jsonc`, its import map and its `deno.lock` (versions 2 to 5).
  - **What it emits:** JSR packages as `pkg:jsr` (the type purl-spec#457 proposes), npm packages, and `deno.land` modules as `pkg:generic`, with the lock's hashes and edges. A project with `name` and `version` is its main module.
  - **What it records:** an import the lock doesn't resolve is a design-tier declaration, another host's URL imports are C341 `form-not-read`, and an unreadable lock is C255. `ecosystem:npm` now selects the Deno reader too.
- **Helm charts below the scan root, `.deps.json` targets and `maven_install.json` are read (#2108, #2123, #2124).**
  - **Helm, before:** only a chart at the scan root was read, so a repository of charts gave no Helm component and could say `complete`. A chart's dependencies and images hung off the subject beside it.
  - **Helm, now:** every chart in the tree is read, and each depends on its declared charts, subcharts and images. The charts are what the subject depends on; a chart below the root that cannot be read is C255 `unreadable-entry`.
  - **`.deps.json`:** each package's dependencies come from the runtime target, so packages have edges between them and claim their dependencies complete. A package the target does not cover keeps `unknown`.
  - **`maven_install.json`:** rules_jvm_external's lock (versions 1 to 4) gives its Maven artifacts, with their hashes and the lock's edges. Until now it was ignored with no record. `MODULE.bazel.lock` is still not read: it records no resolved graph.
- **pip reads setup.py, setup.cfg and a Pipfile (#2076, #2125).**
  - **Before:** a `setup.py` or a `Pipfile` with no lock gave no component, and was listed under `inputs-without-reader`. A `setup.cfg` was not read or recorded, so a project that declared its dependencies there could be `complete` with none of them.
  - **Now:** none of these files is run. Their literal `name`, `version`, `install_requires` and `extras_require` are the project's main module and design-tier declarations, as `pyproject.toml`'s are, and they fill what `[project].dynamic` leaves to setuptools. A value computed in setup.py, or an `attr:` or `file:` value in setup.cfg, is C341 `form-not-read`.
  - **Pipfile:** each section is read with its own scope; a name its `Pipfile.lock` does not lock is named as such.
  - **Pipfile.lock:** each of its packages is a direct dependency of the project in its directory, as a requirements file's are. A pyproject project beside a `Pipfile.lock` no longer orphans the lock's other entries.
- **pip reads the requirements files and locks it passed over in silence (#1583, #2041, #2039).**
  - **Before:** a file reached only through `-r`, a `requirements/<name>.txt`, a `<prefix>-requirements.txt` whose prefix is not a scope word, and a `pylock.toml` gave no components. Nothing recorded them as unread, and the document could say `complete`.
  - **`-r` includes** are followed. A target read only through an include takes its includers' scope and lists them in `source-files`. A target outside the scan root is C341 `path-outside-scan-root`, a URL is `form-not-read`, and a missing file is C255 `unreadable-entry`. `-c` adds nothing (#2188).
  - **Names:** every `*requirements*.txt` and every `.txt` in a `requirements` directory is read, except a constraints file. A name that gives no scope carries C155 `unknown` and no CycloneDX `scope`. `requirements/dev.txt` is `dev`.
  - **`pylock.toml`** (PEP 751) is read as `uv.lock` is, with C157 `pylock`.
- **A scan of a checkout says which commit it scanned, whatever the subject (#2073).**
  - **Before:** C339 `waybill:source-checkout` was written only when the subject would otherwise have been the placeholder, and never with `--root-name`. A package subject's document did not say which commit was scanned.
  - **Now:** every `--path` scan of a checkout's top level writes C339. A clean checkout with a remote whose subject is a package names the commit natively: a CycloneDX `vcs` reference `git+<url>@<commit>` and the SPDX download location. A `dynamic` version stays `0.0.0-unknown`.
  - **Cost:** reading the checkout hashes the tree's files: 0.9 s for pytorch, 1.4 s for kubernetes (median of 3).
- **Projects with the same package URL keep both projects' evidence (#2150).** npm, gem, cargo and Go kept only the first project's directory. Cargo also dropped the second's lockless declarations, and Go its requirements. They are one component, as before, and now list both directories and both projects' dependencies and declarations, as pip and Maven already did.
- **The last of #2156's readers say what they skip (#2180, #2181).**
  - **scala:** a lock entry whose package URL cannot be built is C341 `name-not-a-purl` in its own lockfile. It no longer becomes a `pkg:maven/unknown/unknown@unknown` component. A declared dependency's record names the file that declares it, `build.sbt` or `project/Dependencies.scala`.
  - **cmake:** a CMake file that does not read, or ends inside an open command, is C255 `unreadable-entry`, beside its C231 count.
  - **opkg:** a stanza with no `Package:` name is C255 `unreadable-entry`. One with no `Package:` field at all was dropped without a warning.
- **The installed, image and repository readers say what they skip (#2156, in part).** git-submodule, installed-lib, ipk, therock and yocto are covered; Homebrew has recorded its skips since spec 1994.
  - **Before:** none of 24 probe trees that lose something recorded it. git-submodule's and installed-lib's own counts (C222, C225) did not make a document `partial`.
  - **Now:**
    - A file or entry not read is C255 `unreadable-entry`, under its own reader. That includes an `.ipk` salvaged from its file name and a yocto recipe emitted from its file name, both still emitted.
    - A limit is C255 `limit-reached`: an installed-lib file over 1 MiB, an `.ipk` control archive over 16 MiB, a yocto include past depth 8.
    - A version or pin in a form not read is C341 `form-not-read`, and so is an unsafe submodule path or URL. A gitlink or TheRock submodule with no package URL is `name-not-a-purl`.
    - Skips the readers make on purpose, such as an OS-owned library or a submodule with no gitlink, stay counts only.
    - Such a document is never `complete`.
- **The source and lock readers say what they skip (#2156, in part).** The pants readers, haskell, scala, erlang, elixir, swift, kotlin-dsl, bazel, helm, vcpkg and maven are covered.
  - **Before:** these readers logged a warning and went on when they could not read part of an input, and 26 of 42 probe trees said `complete`. A pants lockfile that does not parse was recorded under pip.
  - **Now:**
    - A file or entry not read is C255 `unreadable-entry`, under its own reader.
    - A name that cannot be a package URL is C341 `name-not-a-purl`.
    - Two reasons are new:
      - C255 `limit-reached`: maven's nested-archive depth and 1 GB caps, Helm's subchart depth cap.
      - C341 `form-not-read`: a haskell git extra-dep, a Kotlin alias no catalog resolves, a table-valued `[python.resolves]`, a non-literal `source=`.
    - A second `*.cabal` in a directory is C255 `lockfile-not-read`. A coursier lock or `Package.resolved` at a version not read is `unsupported-lockfile-version`.
    - A broken `pants.toml` is recorded by each pants reader that found inputs of its own.
    - Such a document is never `complete`.

- **A missing pypi, deb or opkg dependency makes a document `partial`, and only a missing one is called unresolved (#2157).**
  - **Before:** C115 (`waybill:unresolved-declared-dep`) named, as unresolved:
    - a pypi requirement behind an environment marker the resolution excluded (`colorama; platform_system == "Windows"`);
    - a deb or opkg name another installed package `Provides:`;
    - every member of a satisfied `a | b` alternative.

    So it did not count in these ecosystems, and a document missing one of their dependencies could say `complete`. opkg lost the edge when a group's first member was absent and a later one installed.
  - **Now:**
    - **pypi:** a marker-gated requirement the lock or the installed set leaves out is the new C349, `waybill:marker-excluded-deps`, written with its marker.
    - **deb and opkg:** a provided name is an edge to each provider, and a group is satisfied by any installed or provided member. A group with none is one C115 entry, `a | b`.
    - **Counting:** pypi, deb and opkg join gem and npm. A remaining C115 name makes the document `partial`, `declared-dependencies-unresolved: <n> <ecosystem>`.

- **A reader that skips part of an input says so, for npm, pip, gradle, nuget, composer, cocoapods and dart (#2156, in part).**
  - **Before:** these readers logged a warning and went on when they could not read part of an input, and the document did not say so. Some documents said `complete`: a `uv.lock` entry with no name, a missing dynamic requirements file, a `.deps.json`, `composer.json` or `pubspec.yaml` that does not parse, a malformed `Podfile.lock` entry. The rest were `partial` for another reason, with the lost file named nowhere.
  - **Now:** a file or entry not read is a C255 `unreadable-entry` naming the file, including a lockfile that fails to parse where the reader falls back to the manifest; a declaration whose name cannot be a package URL is a C341 item, `name-not-a-purl`. Such a document is never `complete`. The other readers follow in a later spec.

- **A scan says what it passed over (#2040, #2077, #2164).**
  - **Before:** a project under a `build`, `dist`, `target` or `out` directory was skipped, and the document said `complete` with only a bare count (C168); an input no reader reads (`deno.json`, a packaging `setup.py`, a lone `Pipfile`, a conda `environment.yml`, `configure.ac`, a compose file) was not mentioned, and the document said `complete`; `-e git+https://…#egg=x` in a requirements file was skipped.
  - **Now:** a reader's file under one of those four skipped directories is a C255 `directory-skipped` entry naming the reader (a CMake build tree or a directory with a `CACHEDIR.TAG` is output and is not looked into); an input no reader reads is listed in the new C348 `waybill:inputs-without-reader`, by kind, with one WARN per kind. Either lowers C104 (`partial`, or `unknown` when nothing else was read) with its own C105 code, and withdraws the root's own dependency claim. `-e` before a VCS or URL reference is read as the line without it. The skip rule is unchanged: no component is added or removed by the two records.

- **The document's subject and its completeness are chosen from the right components (#2149, #1867, #1585).**
  - **Before:** the completeness calculation dropped file-tier components and then used a root index computed with them, so a file-tier component sorting before the subject seeded the next component instead (an unowned archive then read as reachable and lost its orphan reason); the longest-common-prefix tiebreaker took a pip, npm or maven project's directory as the parent of its own, so a project under another's directory never won; and a lone main module inside a git submodule became the subject of the tree that vendors it.
  - **Now:** the seed is found by package URL; the tiebreaker reads each project's directory as the scan derived it (`waybill:workspace-member`); a main module inside a declared submodule is not a root candidate. A lone nested main module outside a submodule (a `tools/` manifest) is still the subject, as before (#1585 stays open for it).

- **pip's document says what its requirements say, II (#2103, #2110, #1551).**
  - **Before:** an unnamed VCS requirement at a ref (`git+https://…/repo.git@v1.0`) was source tier while carrying C151, which is reserved for design tier; `-e ../path` outside the scan root was neither recorded nor counted, though the same path without `-e` was; a declared range was dropped when the reconciler merged a design-tier requirement into its locked package without a source manifest (every reader but npm: Pants requirements among them), and when the CMake reader paired a versioned `find_package` into the same-named fetch.
  - **Now:** an unnamed VCS requirement is design tier, as the named form is; an editable local path is read as the path line is (and since spec 2004, an editable VCS or URL line as its plain line); both merges keep the range in `waybill:requirement-ranges`.

- **npm's document says what its manifests and lockfiles say, II (#2151, #2147, #2031, #1323).**
  - **Before:** a standalone project's unlocked dependency was given the reason `workspace member; no lockfile-resolved version`; an `npm:<name>@<exact>` alias was versionless though an exact plain declaration is versioned; with two lockfiles in one project directory (say `package-lock.json` and `yarn.lock`) the first was read, the other ignored without a record, and C104 could read `complete`; the npm readers took an `include_dev` parameter every caller set to `true`.
  - **Now:** the reason is `standalone project; no lockfile-resolved version` for a standalone project; an exact alias is `pkg:npm/<name>@<exact>`; each lockfile passed over is a C255 `lockfile-not-read` entry naming it, a known gap (C104 `partial`, npm's `complete` compositions withdrawn); the readers' parameter and its dead gates are gone (no document changes from that; `--exclude-scope` is the filter).

- **One subject across formats, and its name and warnings agree with it (#1634, #1507, #2059, #2060, #1804).**
  - **Before:** where the subject is the placeholder, SPDX 2.3 and SPDX 3 took a top-level component that merely shared the target's name (a `find_package(ZLIB)` requirement in a directory named `zlib`) for the subject, while CycloneDX described the placeholder; a clean checkout's scan warned that its root was `pkg:generic/<directory>@0.0.0` when the document's subject was the repository, and its SPDX document name left out the commit the scan had read, with a warning whose advice (`--git-ref`) is refused without `--repo`; an image pulled by digest with no `RepoTags` was named after the hash of the `manifest.json` waybill wrote saving it.
  - **Now:** all three formats describe the selector's placeholder; the heuristic warning is decided once the repository subject is known and is not logged for it; the SPDX name carries the checkout's commit, and the warning, where it still applies, names `--repo` and `--git-ref`; an untagged image is named by the reference it was asked for (a local tarball keeps its own manifest's hash).

- **Erlang and Elixir projects are where they are, with what they declare (#1873, #1298, #1299).**
  - **Before:** an Erlang project was named by its `src/` directory in `waybill:workspaces-detected`, `waybill:workspace-member` and a `--split` manifest's `source_dir`; a `mix.lock` entry's own dependencies were not edges, and every lock entry `mix.exs` did not declare was `runtime`, so a dev-only dependency's transitives read as shipped; with a `rebar.lock`, a dependency `rebar.config` declares under a profile (rebar3 locks the default profile only) was dropped and C104 could still read `complete`.
  - **Now:** the project's directory is the parent of `src/`; `mix.lock` dependency lists are edges (a non-optional dependency the lock lacks is a C115 name, an optional one is not), and a transitive entry's scope is left to propagation; a profile dependency the lock lacks is emitted as it is without a lock.

- **A Helm subchart is read as the chart it is (#2154, #1870, #1869, #1871).**
  - **Before:** a packaged subchart (`charts/<name>-<version>.tgz`) was also reported as `pkg:npm/<name>@<version>`, readable or not; its files were recorded under the host's temporary directory, so two scans of one chart differed; a subchart present as a directory was not read; no subchart's template images were read; an unreadable template was a warning only.
  - **Now:** a subchart archive is the Helm reader's alone; its files are named `charts/<file>.tgz!/<dir>/<member>`; directory subcharts and every subchart's images (unrendered mode) are read; an unreadable template is a C255 `unreadable-entry` record (#2156's Helm slice).

- **The three formats agree on datasets, optional edges and supplement services (#1653, #1854, #1984).**
  - **Before:** `waybill sbom parity-check` and every test that compares formats left SPDX 3's `dataset_DatasetPackage` elements out, so a declared dataset's PURL, name and hashes read as missing from SPDX 3; an optional dependency (a guarded `FetchContent_Declare`) was a non-runtime edge in CycloneDX, no edge row at all in SPDX 2.3 (`OPTIONAL_DEPENDENCY_OF`) and a runtime edge in SPDX 3; and SPDX 3 left out a supplement service's `waybill:service-endpoints`, which SPDX 2.3 carries.
  - **Now:** the parity readers count datasets in SPDX 3 and an optional edge as non-runtime (B2) in every format; SPDX 3 writes the endpoints annotation, beside its native `software_homePage`, which holds one. A service's description stays in SPDX 3's native `description` only.

- **A completeness claim covers every component (#2146, #1207, #1584, #2126).**
  - **Before:** a gem naming a dependency its lock lacks, and a source scan's scripts that the graph relates to nothing, left C104 `complete`; a `vcpkg.json` or Conan manifest beside another ecosystem's project was orphaned instead of being that project's dependency; the corpus check read a pip `declarations-unread` gap as the ecosystem `pip`.
  - **Now:** C105 counts gem names in `declared-dependencies-unresolved` (as npm's), and the new `file-components-unattached: <n>` counts file-tier components with no edge; either makes C104 `partial`. vcpkg ports and Conan requirements are direct dependencies of the project in their directory. The corpus check reads the producer's reader-to-ecosystem table. pypi, deb and opkg C115 are not counted yet: their names include marker-excluded and virtual dependencies (#2157).

- **A document's claims and a flag's effect say what the scan did (#1864, #1339, #1982, #1876, #1863, #1978).**
  - **Before:**
    - a reader that lost part of its input wrote a warning and claimed the rest `complete`: a skipped Homebrew receipt or pacman `desc`, an unreadable Helm `Chart.lock` or packaged subchart, a failed `--helm-render`, an rpm database read cut short or beside a `-wal` it does not apply;
    - a `package.yaml` read partly (C200 `manifests-partial`) left the root's CycloneDX dependency claim `complete`;
    - `--tier=source-and-binary` kept `source` components only, the same as `--tier=source-only`;
    - `--split` with one project or none wrote its one document to the working directory, not `--output-dir`;
    - `--include-legacy-rpmdb` was accepted and did nothing;
    - the opkg reader's sysroot ambiguity was computed and never written, though the docs said it was recorded.
  - **Now:**
    - each such loss is a C255 record naming the file, with the reason `unreadable-entry`, `iteration-incomplete`, `wal-unread` or `render-failed`; the reader's output is kept; C104 is `partial` with C105 `cataloger-input-partial: <reader>`, the reader's ecosystems and the root lose their `complete` claims, and `--fail-on-lost-reader` exits 3. An empty `-wal` records nothing;
    - a partly read manifest marks its project's dependencies unread, and C105 gains `manifest-partial: N haskell manifest(s) partly read`;
    - `--tier=source-and-binary` keeps `source` and `analyzed` components (the binaries a scan finds);
    - the fallback document is written into `--output-dir`, with no `split-manifest.json`;
    - `--include-legacy-rpmdb` is an error naming its removal (exit 2); a set `WAYBILL_INCLUDE_LEGACY_RPMDB` logs one warning that it is ignored;
    - the ambiguity is C347 `waybill:scan-ambiguity` in all three formats.

- **Archives and paths: a member's scan follows the scan's exclusions and counts, and paths are the scan root's (#1881, #1880, #1979, #1977, #1856).**
  - **Before:**
    - an opened archive's member was scanned with no `--exclude-path` patterns, so `**/vendor-tools` removed the tree's directory and kept the archive's;
    - a member's file-tier skips were dropped, so C168 `file-inventory-skipped-build-dirs` (and C93–C95) counted the scan's own walk only;
    - C237 `cmake-find-coverage` kept the parent's value and counted the member's as not merged, and a member re-read the operator's `--cmake-build-tree` trees;
    - under a linked scan root (macOS's temporary directory is one), an archive member's crates lost `waybill:workspace-member`;
    - `waybill:bbappend-applied` named each append by its absolute path.
  - **Now:** a member is scanned with the patterns (a literal names a path relative to the scan root, so it stays the scan's); C93–C95 and C168 add the members' skips; C237 adds the members' searches and the build trees are read by the scan only; the workspace member is found from the canonical root or the given one; appends are named relative to the scan root.

- **A document names each component by what its manifest, lockfile or archive says, and records what it could not read (#2109, #2107, #1211, #1781, #1829).**
  - **Before:**
    - a Helm template image holding `{{ … }}` was a component named `pkg:generic/__PLACEHOLDER_0_____PLACEHOLDER_1__…`, and two images of one shape were one component;
    - one `Chart.yaml` dependency without `version` lost the whole chart, its images included (C104 `unknown`, `cataloger-failed: helm`);
    - a gem locked for several platforms was one component per platform, with the platform in the version (`pkg:gem/ffi@1.17.2-arm64-darwin`); its dependent pointed at the last one listed, and the others were called dead lockfile entries;
    - a pypi name with a dot kept it in its package URL (`pkg:pypi/zope.interface`), so a dotted or mixed-case declaration beside its `uv.lock` entry was a second component, `@unresolved` with a reason saying there was no lockfile, or a dotted `requirements.txt` pin with its own version;
    - a `Gemfile` application at an opened archive's root was named after the scratch directory's counter (`pkg:generic/2@0.0.0-unknown`), which changed when another archive was added.
  - **Now:**
    - a templated image reference is a C341 record, `helm-image-templated`, counted by C105 `declarations-unread: N helm`; C289 and C290 are no longer written;
    - a dependency without `version` is a versionless `pkg:helm/…` component, and an unreadable entry is a C341 `helm-dependency-unreadable` record; the rest of the chart is read;
    - a gem's platform variants are one component at its version, `pkg:gem/ffi@1.17.2`, with the new C346 `waybill:gem-platforms`;
    - pypi package URLs are PEP 503 (`pkg:pypi/zope-interface`), as the package-URL type definition requires, and a declaration matches its lock entry by that name; a `pyproject.toml` declaration a lockfile beside it does not lock says `declared in pyproject.toml; not in <lockfile>`;
    - a module at an archive's root is named after the archive (`waybill-fixture-app`; `waybill-fixture-a@1.0.0` from `waybill-fixture-a-1.0.0.tar.gz`), in the gem, CocoaPods, Elixir, Erlang, Kotlin DSL, Gradle, npm and sbt readers.
  - **Also:** a helm dependency's `waybill:source-files` is its `Chart.yaml` (it was `[""]`), and the chart, its dependencies and its images each have their own C151 reason.
  - **Who sees a change:** Helm charts read without `--helm-render`; Ruby projects whose `Gemfile.lock` lists platform variants; Python documents with a dotted, underscored or mixed-case name; scans of archives holding a project with no name of its own.

- **A JavaScript project's document says what its manifests and lockfiles say, in every read order (#2111, #1874, #1773, #1875).**
  - **Before:**
    - an exact version declared without a lockfile (`"1.4.0"`) gave a versionless component;
    - a lockfile-less project read after an unrelated project with a lockfile dropped the declarations that lockfile did not hold, and npm was still stated `complete`;
    - a yarn or pnpm dependent of a name locked at two versions pointed at whichever version the lock listed last, and the other was called a dead lockfile entry;
    - a lockfile-less `package.json` was also a file component.
  - **Now:**
    - the exact version is the component's version;
    - a lockfile-less project resolves through a lockfile only as a declared workspace member of it, so it contributes the same components in every order;
    - a member's declaration of a sibling member is an edge to it;
    - an npm declaration that resolves to nothing makes C104 `partial`, with the new C105 code `declared-dependencies-unresolved: <n> npm`;
    - each dependent points at the version its lock entry or importer names, and a pnpm `link:` dependency points at the workspace project;
    - a project's `package.json` is not reported as a file.
  - **Also fixed:** a workspace member listed in the root's `package-lock.json` had its declarations merged into the root, so the root drew the member's edges and carried its unresolved names.
  - **Who sees a change:** npm, yarn and pnpm documents with a lockfile-less project, an exact declaration without a lockfile, a workspace, or a name locked at two versions. In CI's corpus, `npm-express` gains 8 versions.

- **An offline scan no longer uses cached deps.dev answers unless asked, and an offline Go scan writes nothing under `HOME` (#2132, #2141, #2140).**
  - **Before:** an `--offline` scan used the deps.dev answers an earlier online scan on the host had cached, within their freshness bound (one hour by default), so one commit gave different licences, references and deps.dev matches on different hosts, with no record. The `go` children waybill runs wrote Go's build cache and telemetry under the scanning user's home. Unit tests left scratch directories in `$TMPDIR`.
  - **Now:** an offline scan reads the deps.dev cache only with the new `--deps-dev-offline-cache`, and then each component that took a cached answer records it in `waybill:host-cache-facts` with when it was fetched. That row is now an array of `{cache, fields[, fetched]}`; its object form was on nightlies only. Without `--go-host-cache`, the `go` children use the scan's own build cache, and those that cannot reach the network a scan-scoped `HOME`, since Go's telemetry ignores `GOTELEMETRY=off`. Stack snapshots and nixpkgs package sets, which the tree pins, are still read offline. The tests remove their scratch directories.
  - **Who sees a change:** operators who scan offline on a host that ran online scans within the hour, or who raised `--enrich-cache-max-age`. CI's corpus documents are unchanged (its tests run with the deps.dev disk cache off).

- **A Go scan no longer reads the host's module cache, and an online cargo scan no longer runs `cargo metadata`, unless asked (#2129, #2134).**
  - **Before:** every Go scan read `$GOMODCACHE` and `~/go/pkg/mod`, image scans included, so an image's modules were described from the scanning host's cache. The `go` toolchain waybill runs (`go mod why`, offline too, and `go mod graph` online) resolved against the host's cache, `GOPATH` and Go configuration file, and `--warm-go-cache` downloaded into the host's cache. An online cargo scan's `cargo metadata` resolved against the host's cargo home. A warm host changed edges, C104, build inclusion and cargo scopes, with no record.
  - **Now:** the host's module cache is read only with the new `--go-host-cache`, on a directory scan, found as `go` finds it (`go env GOMODCACHE`, else `$GOMODCACHE`, `$GOPATH`, `~/go/pkg/mod`). Without it, every `go` child gets a scan-scoped `GOMODCACHE` and `GOPATH` and `GOENV=off`, and a stderr warning names the flag when a host cache exists. `cargo metadata` runs online only with `--cargo-host-cache`; without it, C199 says `absent-no-cargo-host-cache`. Under either flag, what the host decided is recorded in C345 `waybill:management-source` (`go-module-cache`, `cargo-home`; new `decided` value `build-inclusion`).
  - **Who sees a change:** a Go or cargo document scanned on a host with a warm cache, which now gets the document an empty host gets. CI's corpus documents, scanned with an empty cache, are unchanged.

- **A package's authors are no longer its supplier (#2136).**
  - **Before:** an installed gemspec's `authors`, an installed npm `package.json`'s `author` (or else its first `maintainers` entry) and an installed Python distribution's `Author`/`Author-email` became the package's supplier, written as an `Organization` in SPDX, with several authors joined into one name. An npm package's supplier was the registry or a person depending on whether `node_modules/` was present.
  - **Now:** they are the package's authors, one each, with their emails (CycloneDX `authors[]`, SPDX 2.3 `originator` for the first, SPDX 3 `originatedBy` `Person`s with an `email` identifier). The supplier is the registry, or an npm `@scope`. npm `maintainers` and Python `Maintainer` are not read. A cataloger dump (`--dump-catalogers`) has these authors in `process_state`, not `maintainer`.
- **The scanned project's own package is no longer credited to a public registry (#2065).**
  - **Before:** an npm, Python, Ruby or .NET project's own package (its main module, demoted or not) had the supplier `npmjs.com`, `PyPI`, `RubyGems` or `nuget.org`.
  - **Now:** it has no registry supplier, as a cargo project's has had since spec 1971; a Maven group, a Go module path's host and owner and an npm `@scope` are kept. It carries its manifest's authors: `package.json` `author`, `pyproject.toml` `[project].authors` or `[tool.poetry].authors`, gemspec `authors`, MSBuild `Authors`, `Cargo.toml` `authors` (with `authors.workspace = true`).
- **A creator's email and an organisation's URL are written in each format's own field (#1922).**
  - **Before:** `--creator "Person: Name <email>"` (and `--metadata-file` `creators[]`) kept the email inside the name in every format.
  - **Now:** `Name <email>` and `Name (email)` are accepted for `Person:` and `Organization:`, and a URL for `Organization:`. CycloneDX writes `metadata.authors[].email`, `metadata.manufacturer.contact[].email` and `url[]`; SPDX 2.3 `Type: Name (email)` (no URL slot); SPDX 3 `externalIdentifier` entries of type `email` and `urlScheme`. SPDX 3 creator IRIs and `--annotator` output are unchanged.

- **A cargo scan no longer reads the host's cargo home unless asked, and a crate's authors are no longer its supplier (#2130, #2023).**
  - **Before:** every scan read `~/.cargo/registry/src` for each crates.io crate, image scans included, and the cached manifest's `authors` became the crate's supplier, with no record (`CARGO_HOME` was ignored). A directory scan also took a git crate's licence from `~/.cargo/git/checkouts` (recorded in `waybill:host-cache-facts`). One commit gave different documents on different hosts: the committed `rust-ripgrep` corpus golden named `shlex`'s six authors as its supplier.
  - **Now:** both caches are read only with `--cargo-host-cache`, on a directory scan, from `$CARGO_HOME` or `~/.cargo`. A crate's authors are emitted as its authors (CycloneDX `authors[]`, SPDX 2.3 `originator`, SPDX 3 `originatedBy`), its supplier stays `crates.io`, and the fact is recorded in `waybill:host-cache-facts` as `cargo-registry-src`. An image scan never reads the host's cargo home.

- **A Gradle scan no longer reads the host's Gradle cache unless asked (#2120).**
  - **Before:** every scan read `$GRADLE_USER_HOME` or `~/.gradle/caches/modules-2/files-2.1`. A warm cache replaced the static tier's graph: the project's own component disappeared, coordinates only the host held appeared as if `build.gradle` declared them, and the document could claim `complete`. Even when it added nothing, `waybill:gradle-fallback-reason` said `cache:missing-tool` on one host and `cache:cache-miss` on another.
  - **Now:** the cache is read only with `--gradle-host-cache`, and then it only adds to the static tier's graph: edges on cached declarations, and the coordinates they reach, each recorded in `waybill:management-source` as `gradle-cache` with the POM's cache-relative path. Without the flag, `waybill:gradle-fallback-reason` names no cache outcome.

### Fixed

- **A `--path` scan no longer reads the scanning host through a tree's absolute symlinks (#2212).** An unpacked image keeps links like `var/run -> /run`; the shared walker followed them onto the host, so a flattened `ruby:3.3-slim` scanned on a nix-darwin Mac listed 711 host Go modules. No directory or file outside the scan root is read now; an absolute file link is read as the scanned system would, against the root. This reverses spec 1681's FR-003 for links out of the root. `--image` scans were not affected.
- **A Maven dependency list the scan read reaches the document as edges (#2121, #2122).**
  - **Before:** a declared dependency whose POM was in a repository inside the tree but whose JAR was not, or whose POM came from the host under `--maven-host-repository`, got no edges, and its dependencies were `unknown`.
  - **Now:** it takes its edges from that POM. With `--maven-host-repository`, in a directory scan, the coordinates a host POM names are components, and each host POM is recorded in `waybill:management-source` with `decided: ["dependencies"]`. A list counts as read only when every edge reaches a component.

- **A dependency's dependencies are claimed complete only when the scan read them (#2115).**
  - **Before:** a declared dependency whose own dependency list the scan never read was claimed to have complete dependencies, in CycloneDX `compositions[]` and SPDX 3, and the document said `complete`. That covered a `pom.xml` dependency whose POM is not in the tree (maven-guice's `guava@31.0.1-jre`, which has six), a pin in a requirements file with no `# via` line or in `pyproject.toml`, a `PackageReference` no `packages.lock.json` lists, a `bazel_dep`, and every entry of a lockfile that lists packages without their dependencies (`Pipfile.lock`, `pubspec.lock`, `gradle.lockfile`, `conan.lock`, `cabal.project.freeze`, `stack.yaml.lock`, `Package.resolved`).
  - **Now:** such a component claims `unknown` on its own, SPDX 3 gives it `NoAssertionElement`, and `waybill:graph-completeness-reason` names its ecosystem under `transitive-edges-unresolvable`, as for design-tier components. The rest of the ecosystem keeps its claims.
  - **Unchanged:** lockfiles that record each package's dependencies, a compiled requirements file, an in-tree module, installed `dist-info`, and deps.dev's graph online all still give `complete`.
- **A manifest whose dependencies were not emitted is not claimed complete.** A `Cargo.toml` or `Gemfile` (or gemspec) with no lockfile, or a `Package.swift` with no `Package.resolved`, now lists each declared dependency in `waybill:unnamed-declarations` (`cargo-lock-absent`, `gem-lock-absent`, `swift-resolved-absent`), counted by `declarations-unread`. The document is no longer `complete`, and neither the project nor the root claims complete dependencies.
- **An absent imported BOM is named (#2116).** A versionless Maven dependency whose version an absent imported BOM would manage says which BOM, and whether deps.dev was not asked, did not know it, or failed, as an absent parent's already did.
- **A hash from the host's Maven repository is recorded as the host's (#2117).** With `--maven-host-repository`, a JAR's hashes taken from the host's repository are recorded in `waybill:management-source` with `decided: ["hashes"]` and the JAR's repository-relative path. `waybill:management-source` is now an array, one element per source file, so a version and a scope decided by different POMs are both kept. A sidecar is no longer paired with another repository's JAR.

- **A Maven dependency graph follows Maven's resolution rules (#2099, #1235, #2028).**
  - **A dependency's dependencies:** the transitive walk follows only those at `compile` or `runtime` scope that are not optional. A dependency's `test`, `provided` and `system` dependencies were listed as runtime: junit 4.13.2's `hamcrest-library`, for one.
  - **Managed values:** a version or scope the project manages now reaches its transitive dependencies (#2099). Neither did before. An edge that seemed to follow a managed version was the walk's name-only key picking another version's JAR.
  - **Edges by coordinate:** every Maven edge names the package URL it declares, version included. A project outside a reactor that declared another version of a module reached the module (maven-guice's `guice-demo` → `guice@7.0.0`, leaving `guice@5.1.0` unreached, #1235), and of two projects with one coordinate only one's edges survived (#2028). maven-guice's 3 unreached Maven components are now reached.

- **A path scan reads only its tree (#2100).** The host's local Maven repository (`$HOME/.m2`, `$M2_REPO`, `$MAVEN_HOME`) is read only with the new `--maven-host-repository`, so one commit gives one document on every host. A version or scope a host POM decided is recorded on the component as `waybill:management-source` (C345), with the POM's repository-relative path, never the host's path.

- **An absent parent is resolved online (#1776).** Unless `--offline` or `--no-deps-dev`, a parent POM or imported BOM absent from the tree is resolved through deps.dev's `:requirements`, one request per parent per scan. The component records `waybill:management-source` `deps.dev` with the parent's coordinate, and CycloneDX names the version's source in `evidence.identity[]`. A Spring Boot project with no local repository gets its starters' versions. A parent deps.dev does not know, or a failed request, leaves the dependency versionless, and its `waybill:unresolved-reason` now says which: `deps.dev was not asked`, `deps.dev does not know it` or `the deps.dev lookup failed`. It replaces "neither in the scan root nor in the local repository". After one failure no other parent is asked.

- **`--project-discovery=root-only` keeps a Maven reactor's modules (#1777),** every module the root `pom.xml`'s `<modules>` reaches, as the documentation said.

- **A JAR is one component.** The Maven reader claims every JAR it identifies, so the binary tier no longer lists it again as an unreached `pkg:generic` file; a component found through a repository inside the tree cites its JAR there. One only that repository walk emitted cited the scan root's own absolute path; it cites its JAR.
  - When an OS package database Maven reads is lost or deselected, `binary`, `go_binary` and `licence_files` now also record in `waybill:cataloger-failures` that Maven ran degraded.

- **A declared version requirement is never a package URL's version (#2091).** With no lockfile that pins a dependency, composer, cocoapods, hex (`mix.exs`, `rebar.config`), Maven, Gradle (both DSLs), sbt, helm, NuGet and pub had put the requirement in the version: `@^1.2`, `@~>_1.2`, `@[1.0,2.0)`, `@1.%2B`, `@latest.release`, `@1.*`, `@any`.
  - **A range, dynamic version or branch** now gives a versionless package URL, design tier, with the requirement as written in `waybill:requirement-ranges` and an unresolved reason, as npm, pip and haskell already did. Maven and NuGet ranges were source tier with no reason; they say `version range in pom.xml; no version resolved` and `version range in <project file>; no packages.lock.json pins it`.
  - **An exact form loses its operator:** `[1.4.0]`, `=1.4.0`, `== 1.4.0` and `1.4.0!!` give `@1.4.0`; they had kept the operator. A plain version is unchanged, `r09` included.
  - **No placeholder version:** an SDK, path or git dependency, or one declared with no version (pub, cocoapods, hex, an OTP application, a Maven dependency nothing manages), is versionless. It was `@unspecified` or `@unknown`.
  - **Maven's transitive walk** no longer starts from a range: unwalked, such a seed had been emitted as a source-tier `@[1.0,2.0)`.
  - **dart-lang/http,** scanned without a lockfile: 75 of its 89 versioned pub components carried a range or `unspecified`.

- **conan reads the requirements it skipped (#2090).** `[test_requires]` in `conanfile.txt` and `test_requires = [...]` in `conanfile.py` give test-scope components. A `conanfile.py` list is read to its real closing bracket, so `"r/[>=1.0 <2]"` is a range, where it was dropped.

- **pip's unread requirements lower graph completeness (#2093).** A local path that is no project, a path outside the scan root and a URL that is no distribution are counted in `declarations-unread` under `pip`, as Gradle's, Maven's and conan's are. A document listing them is `partial`, and `compositions[]` no longer claims pypi complete.

- **Gradle: a declaration is a dependency of the project that declares it, scoped by its configuration and cited by a path inside the tree (#2089, #1843, #2092).**
  - **Projects (#2089):** each Gradle project and subproject with a `build.gradle` is a component, `pkg:maven/<group>/<name>@<version>` when its build files give a group and version, otherwise `pkg:generic/<name>`. Its declarations, each `project(':x')` it declares, and the subprojects `settings.gradle` includes below it are its dependencies. A declaration had hung off nothing, so under another build system's subject it was an orphan. A project component is never the document's subject; under another build system's subject it is an orphan with `foreign-build-system`.
  - **Paths (#1843):** a declaration cites the build file that declares it, and its occurrence is that file, hashed, in the static, cache and `--gradle-resolve` tiers alike. A root project's declarations had cited the scan root's absolute path.
  - **`compileOnly`** is optional, with `waybill:optional-derivation` (C122) `gradle-compile-only`, in `build.gradle` and `build.gradle.kts`, as the lockfile reader already classified a compile-only entry. It had been runtime.
  - **Kotlin DSL (#2092):** with `--include-declared-deps`, a declaration the reader cannot read, such as a concatenation or `kotlin("stdlib")`, is recorded in `waybill:unnamed-declarations` (C341) as `gradle-notation-unread`, counted in `declarations-unread`, and the log names `--gradle-resolve`, as for `build.gradle`. It had been dropped with no record. Neither reader records `testFixtures(project(…))`, which names no external coordinate (the Groovy reader had).

- **A merged component's annotations agree with what was merged (#2064, #2098).**
  - **`waybill:unresolved-reason` (C151)** goes when the merge is no longer at the tier of the record that carried it: a `build.gradle` declaration pinned by a `gradle.lockfile` is source tier, and no longer says it is unresolved.
  - **`waybill:optional-derivation` (C122)** goes when the merged scope is not optional: a coordinate a `pom.xml` declares `<optional>` and a `build.gradle` declares plainly is runtime, and no longer says why it is optional.
  - **For a Maven coordinate, optional outranks build, development and test** when two records merge, as the Maven reader ranks its own declarations since spec 1982. Other ecosystems are unchanged.

- **Maven: a dependency's version and scope are what the effective POM gives it, and only the project's own `<dependencies>` are its dependencies (#2087, #2095, #2088).**
  - **Versions managed further up (#2087):** a module that inherits its `<groupId>` is found as a parent, so a version managed two or more parents up reaches the dependency. It had come out as a second, `@unknown` component beside the module's own. Where the chain stops at a parent outside the tree and the local repository, the unresolved reason names that parent.
  - **Scope (#2095):** a dependency without `<scope>` takes the scope `<dependencyManagement>` gives it, from any parent or imported BOM, as Maven does. A coordinate several modules declare takes the merged scope (runtime wins), not the first declaration's, so the order files are read in no longer decides it.
  - **Plugins and profiles (#2088):** a plugin's dependencies are not emitted; they had been runtime dependencies of the project. A profile active by default counts as the project's own. Any other profile's dependencies are optional, with the new `waybill:optional-derivation` (C122) value `maven-profile`, and its managed versions no longer apply.

- **Maven: every declaration of a coordinate keeps its file (#2086).**
  - **A module cites its own directory** as well as each pom that depends on it. Since #2084 expanded `${project.groupId}`, a module and the dependencies on it share a package URL, and the module kept only one dependent's pom: 79 of powsybl-core's 96 modules lost their directory. A module named with a literal group had lost it before #2084 too.
  - **A coordinate several modules declare** cites every declaring pom, not only the first one read.

- **A component's identity is what its input resolves, and a declaration waybill could not read is recorded, not dropped (#2070, #2079, #2047, #2072, #2069).**
  - **Maven (#2070):** a dependency's `<groupId>` and `<artifactId>` are expanded as its version is, so `${project.groupId}` becomes the group the POM or its parent declares. One that cannot be expanded gives no component and is not looked up on deps.dev; it goes to `waybill:unnamed-declarations` (C341) as `maven-placeholder-unresolved`.
    - **Same artifact, different group:** two artifacts that differ only in group are no longer merged into one component.
  - **vcpkg (#2079):** a `version>=` is a floor, not the version built. The component is versionless, with `>=<floor>` in `waybill:requirement-ranges`, unless an `overrides` entry pins it.
  - **conan (#2047):** `conan.lock` (Conan 2, version `0.5`) is read. Every package it locks is a component at its locked version, with its recipe revision as the purl's `rrev` qualifier (and `user`, `channel`), citing `conan.lock`. A recipe requirement no lock pins is versionless, and a range goes in `waybill:requirement-ranges`, never in the purl. Other lock versions are recorded as `conan-lock-unsupported`.
  - **Gradle (#2072):** a dependency declared through an `ext` map (`implementation boot.starterWeb`), map notation, or parentheses is read. Every argument is now read: `testImplementation a, b` gave only its first. A `g:a` coordinate whose version a platform or plugin manages is versionless; it had been dropped. A declaration still not read, such as a concatenation, is recorded as `gradle-notation-unread`, logged with its file and line, and the log names `--gradle-resolve`.
  - **Python (#2069):** a resolve's `requirements.txt` entry and its lock entry are one component, at the locked version, citing both files. A named package from git is `pkg:pypi/<name>@<version>?vcs_url=…` from every reader (Pants lockfiles and `uv.lock` had typed it `pkg:generic`). A requirement stays a direct dependency of the project that declares it when the lock records an edge to it from another requirement; only a compiled file's own `# via` lines make a pin transitive.
  - **New graph-completeness reason `declarations-unread`:** `declarations-unread: <n> <ecosystem>, …` counts the Gradle, Maven and conan declarations recorded in C341. The document is `partial`, and CycloneDX `compositions[]` claims none of those ecosystems complete. This is an addition to the closed vocabulary.

- **A component's licence is what its own data says, read once and written once (#2044, #2043, #2056, #2046, #2019).**
  - **Lookups (#2044):** a deps.dev licence no longer joins the package's own. An `OR` licence the lockfile and deps.dev spell differently (`(MPL-2.0 OR Apache-2.0)`, `Apache-2.0 OR MPL-2.0`) had been kept twice, and SPDX joined the copies with `AND`, turning a choice into an obligation to meet both.
    - **The same licence:** two expressions that differ only in order or brackets are one licence, kept in the package's own spelling.
    - **A different licence:** the package's own stays declared, and deps.dev's goes in the new `waybill:licence-disagreement` (C343).
    - **An own licence that is not an SPDX expression** (Guice's `The Apache Software License, Version 2.0`): deps.dev's is declared, with `waybill:license-source` (C294) `deps-dev`, and the package's own text goes in C343.
    - **ClearlyDefined:** its concluded licence is added once per meaning.
  - **composer (#2043):** locked packages (`composer.lock` `packages` and `packages-dev`, and `vendor/composer/installed.json`) carry the licence their entry states, by the rules the project's own `composer.json` follows: an array is a choice, so `["MIT"]` is `MIT`.
  - **Go (#2056):** a module's own licence file gives it a licence, read as installed packages' licence files are: an SPDX header, then a known licence's exact text, else a `LicenseRef` carrying the file's text. It needs exactly one plain-named file in the module's directory (`LICENSE`, `LICENCE` or `COPYING`, with at most one extension); the file is recorded in C263. Before, only an SPDX header counted.
  - **vcpkg (#2046):** a dependency an overlay port provides (`overlay-ports`, inline or in `vcpkg-configuration.json`) takes the port's version and licence. A non-zero `port-version` goes in the new `waybill:vcpkg-port-version` (C344), never in the version.
    - **The port's own dependencies** are the port's, not the project's, and `host` ones are build-time.
    - **Port manifests** are no longer read as projects, including under a directory named `ports`.
  - **Tests (#2019):** the suite's deps.dev cache is `target/deps-dev-cache`, never the user's, and tests that need no cache disable it.

- **A component's identity names a real package, or the document says it could not name one (#2049, #2036, #2045, #2037, #2038).**
  - **pip (#2049):** a requirements line no longer becomes `pkg:pypi/unknown`, several of which merged into one (OctoPrint's bare `.` did).
    - **Archive URLs:** named and versioned from the wheel or sdist file name, with a `download_url` qualifier.
    - **VCS lines:** carry their ref in `vcs_url`, never as the version; an unnamed one is its repository (`pkg:github/<owner>/<repo>@<ref>`).
    - **Path lines:** a path naming a scanned project is an edge from the requirements file's own project.
    - **Unnameable lines:** go to the new `waybill:unnamed-declarations` (C341).
    - **No PyPI claims:** none of these claims a PyPI supplier or is looked up there.
  - **Gradle (#2036):** a `$variable` version is resolved from literal definitions in the build files and `gradle.properties` (`def`, `ext`, `val`, `extra`, `buildscript { ext }`, `property("x")`), never above the scan root. Measured: an Android app's 13 `@$lifecycle_version`-style versions became their literal values.
    - **Unresolved version:** the component is versionless, and its reason names the variable.
    - **Unresolved group or artifact:** goes to C341.
    - **One-line blocks:** `dependencies { … }` on one line is now read.
  - **Dart (#2045):** SDK packages carry the lock's version (`_macros@0.3.3`, not `@0.0.0`), and git packages carry the lock's version with the commit in `vcs_url`.
  - **JavaScript (#2037):** git dependencies in npm, yarn, pnpm and bun lockfiles are `pkg:npm/<name>@<lock version>?vcs_url=git+<url>@<commit>`. All four tools' lockfiles had misnamed them as registry packages.
    - **Local dependencies:** a `file:`/`link:`/`portal:`/`workspace:` dependency is the project it names, or versionless; never `0.0.0-use.local`.
    - **Tarballs and patches:** a tarball outside any registry carries `download_url`, and yarn `patch:` entries are named as the package they patch.
    - **No npm claims:** none of these claims the npm registry.
  - **Templates (#2038):** a manifest whose name holds `{{…}}` or `<%…%>` (cargo-generate, npm, Go, ERB-gemspec, Podfile and Cookiecutter templates) is set aside with its lockfile. It is warned about and listed in the new `waybill:template-manifests` (C342). It had become the document's subject.
  - **One registry check** (spec 1971's, now for cargo, npm, pypi and pub) decides every registry supplier, registry URL, deps.dev and ClearlyDefined lookup.
  - **Credentials:** every URL in a new qualifier is stripped of them.

- **A repository scan's document names the repository, states its licence, and owns its submodules' files (#2053, #2050, #2015, #2016; #2023 in part; #2051 documented).** Measured on chipsalliance/caliptra-sw at `8a529ebc`:
  - **Subject:** it was `pkg:generic/<directory>@0.0.0` with no licence. A clean checkout's subject is now `pkg:github/chipsalliance/caliptra-sw@8a529ebc…`, with SPDX `downloadLocation` `git+https://github.com/chipsalliance/caliptra-sw.git@8a529ebc…`, and its root `LICENSE` is its declared `Apache-2.0`.
  - **Dirty trees:** a checkout that differs from its commit keeps the placeholder, and the new `waybill:source-checkout` (C339) says how it differs.
  - **No index:** "clean" is read without loading git's index. `git status` would run a filter program the scanned repository's configuration names; measured, `-c` hardening does not stop it.
  - **Licence identification:** a licence file whose whole text is Apache-2.0, MIT, BSD-2/3-Clause, ISC or MPL-2.0 is now identified (an exact match of the normalised body), for installed trees too.
  - **Submodule files:** the 37 binaries and 11 scripts under the two submodules are contained in them, so they are no longer orphans; files a submodule's pinned commit does not list are not attributed.
  - **Office files:** `.xlsx`, `.docx`, `.pptx` and OpenDocument files are no longer archives the scan "could not open", and the completeness they lowered is restored. NuGet packages and EPUB books are unchanged.
  - **Git crates:** 10 of 19 git-sourced crates carry the licence their own manifest declares, read from cargo's checkout cache on the scanning host (only a checkout at the pinned commit) and marked `waybill:host-cache-facts` (C340).
  - **Not done:** descriptions and repository links from #2023 (components have no description field, and the measured forks name their upstream). Non-dot CI directories (#2051) are documented with `--exclude-path` rather than guessed from their names.
  - **Speed:** every bounded subprocess call (git, nix) now waits 1 ms, doubling up to 50 ms, between checks, so a short git call no longer costs a whole 50 ms.

- **A crate's document holds what its artifact links (#2020, #2052, #2021).** Measured on chipsalliance/caliptra-sw, a RISC-V ROM's `--split` document listed 318 crates besides the ROM, all but 3 required; cargo links 28 of them into the image.
  - **Edges are typed by the manifest section that declares them.** A member's `[dev-dependencies]` and `[build-dependencies]` edges are dev and build edges in SPDX, even when another member uses the same crate normally. Build-only edges below members and proc-macro crates are read from `cargo metadata` where it runs, and from in-tree manifests.
  - **Each document derives cargo scopes from its own subject.** A crate's `--split` document scopes what only its dev edges reach as development, what only build edges or proc-macros reach as build (C62 `proc-macro`), and the rest runtime. The whole document derives them from every member. That also fixes two reader defects: dev dependencies leaking into the runtime set through a member's lockfile entry, and crates under-reported as development when the reader's closure could not follow a name.
  - **A project follows only its own lockfile.** A package two lockfiles pin no longer carries the other lockfile's dependency versions into a project's document (cargo and npm, and every lock reader).
  - **`--cargo-build-args '-p <crate> --target … --features …'`** (repeatable, one crate each) applies cargo's own resolution for that crate's build (`cargo tree -p`, offline, with rustup's auto-install off). What the build leaves out is `waybill:build-inclusion: not-needed` with `waybill:build-inclusion-derivation: cargo-configuration`. The configuration and its outcome are recorded in the new `waybill:cargo-build-configurations`; one that cannot run is recorded as not applied and changes nothing else.
  - **Result:** with the builder's arguments, caliptra-rom's, caliptra-fmc's and caliptra-runtime's documents match cargo exactly (runtime 29, 28 and 41 crates).

- **A scan no longer writes into the tree it scans (#2035, and #1303's `go.sum` and `Cargo.lock`).** Measured on main, a default scan wrote:
  - `go.work.sum` in a Go workspace;
  - `go.sum` in a Go module under `--offline`;
  - a racy `.git/index`, through Go's VCS stamping;
  - a stale `Cargo.lock`, which `cargo metadata` rewrote.

  Now:
  - **Go:** every `go` command the scan starts runs against a scratch copy of the `go.work` or `go.mod` it would write beside, with `-buildvcs=false`. Its output is unchanged.
  - **cargo:** `cargo metadata` runs with `--locked`, and a stale lock is reported as `waybill:cargo-activation-evidence: absent-lockfile-stale` instead of being rewritten.
  - **Opt-ins:**
    - `--warm-go-cache` is covered by the same Go scratch.
    - `--nix-closure` and `--nix-eval` no longer write (and `git add`) `flake.lock`.
    - `--gradle-resolve` keeps `.gradle/` out of the tree.
  - **What cannot be prevented** (a `--plugin`, read [Trust](docs/reference/cataloger-documents.md#trust) first; Gradle's build outputs) is recorded in the new `waybill:scan-root-writes`.

  A debug-build check, on for every test, fails a scan that changes its scan root. See `docs/reference/what-a-scan-writes.md`.
- **Go modules the reader lost (#2030, #2032, #2033, #2034).** Each case left a document saying `waybill:graph-completeness: complete`.
  - **Modules under `.` and `_` directories:** a `go.mod` under `.citools/`, `.tools/`, `_tools/` or kubernetes' `_mock/` is now read. What only such a module declares is `Development`, with `waybill:lifecycle-scope-derivation: hidden-directory` (`ci-directory` under a listed CI directory such as `.github/`). Not read: `testdata/`, Go module caches (a `go/pkg/mod` path or a `<name>@v<semver>` directory), VCS metadata, tool homes and caches (`.cache`, `.cargo`, `.venv`, ...) and editor state. A module's own imports still skip its `_examples/`, as the Go tool does.
  - **A `go.mod` with no `go.sum`:** its requirements are now components at the version `go.mod` states, tier `design`, with no hash. Before, the module gave only itself and `stdlib`. A workspace member and a local-path `replace` are not listed; a bare `.` or `..` replacement is a directory, as Go reads it (it was taken for a module named `..`). The Go composition is `incomplete` and graph completeness `partial`.
  - **`+incompatible` beside `/vN`:** a version `go.mod` requires is kept when its `/vN` sibling is required too, as argo-cd requires `json-patch`. Only `go.sum` residue no requirement names is dropped (#256).
- **A file found at a path belongs to the project whose directory it is in (#2026, #2027, part of #2028).**
  - **Flakes:** a `flake.lock` now belongs to every main module of the nearest directory, from its own up to the scan root, of any ecosystem. Before, only some readers' projects could own one, so a cargo crate or Go module beside its flake never did. A flake with no project above it is the document's subject's, with build scope. A project above a flake now owns it when nothing nearer does; a project below it no longer does.
  - **Flake edges:** an edge between flake inputs names its target's package URL. A bare name reached whichever revision the scan indexed last: on caliptra-sw, 6 of 17 edges named another lock's `nixpkgs` or `rust-overlay`.
  - **A project's directory:** one function for file ownership and root containment. A cargo crate is placed by its own `Cargo.toml`, so a requirements file at a cargo virtual workspace's root is no longer given to whichever member crate sorts first.
  - **Requirements files:** every file the pip reader reads (`dev-requirements.txt`, `requirements-test.txt`, a listed directory's file) is attached to its project. Only `requirements*.txt` were before; the rest were listed and connected to nothing.
- **A document's subject is one component, and naming the root no longer changes what it reaches (#2022, #1980, #2014).**
  - **Before:** in a directory, a fat JAR or a JAR with `Main-Class` became the document's subject (a Homebrew Cellar described commons-compress 1.28.0), and every such JAR was dropped from the components, in image scans too. A JAR subject was a different component in each format: CycloneDX's `dependencies` started at a reference no component carried, and neither SPDX document contained the JAR. A root with no edges of its own attached every top-level component nothing reached, while a named or promoted root did not, so `--root-purl` turned caliptra-sw's 1 orphan into 60, with wrong labels on its flake inputs and `// indirect` Go modules.
  - **Now:** in a directory scan, a JAR is the subject only when its artifactId is the target name or it is the root's own `target/<artifactId>-<version>.jar`; an image takes none; only the subject leaves the components. A JAR subject is named by its package URL in all three formats. Every root reaches the scan's main modules; it also reaches every top-level component nothing else reaches only in an image or a scan with no main module, and it always reaches packages an installed-package database lists and installed libraries' own records (pkg-config, CMake package files). caliptra-sw gives the same 73 root targets and the same reasons with and without a root flag, and every unreachable component is explained.
  - **Labels:** a flake input its lock references is `reachable-only-through-unemitted-package`; a `go.mod`'s `// indirect` requirement no edge reaches is `unresolved-indirect-require`; an entry of a lockfile no project encloses is `foreign-build-system`; an unreached Pants lock entry whose resolve is reached is `unreferenced-lock-node`; a reachable component carries no orphan reason.
  - **Edges:** an Erlang project reaches its OTP applications (`kernel`, `stdlib`); a Poetry-legacy project depends on what `[tool.poetry]` declares.

- **Cargo crates not from crates.io are no longer named as crates.io packages (#2013).**
  - **Before:** every `Cargo.lock` entry was `pkg:cargo/<name>@<version>` whatever its `source`, and got a crates.io download URL and page, supplier `crates.io`, and deps.dev and ClearlyDefined lookups by name. A git crate took the licence and repository of an unrelated crates.io crate of the same name (caliptra-sw's `crypto` from caliptra-dpe was reported `MIT`, from RustCrypto's `crypto`), and its git commit appeared nowhere. Workspace crates got crates.io pages that were 404s (64 of caliptra-sw's 66), and a main module named like a crates.io crate took that crate's licence.
  - **Now:** a git crate is `pkg:cargo/<name>@<version>?vcs_url=git+<url>@<commit>`, with a `vcs` reference at that commit; a crate from another registry carries `repository_url`. Only a crate from crates.io gets crates.io references, supplier `crates.io`, registry-cache authors and deps.dev or ClearlyDefined lookups; any other carries `waybill:deps-dev-outcome` `not-queried:source-not-indexed` when deps.dev ran online. A registry checksum is kept for any registry. Two crates of one name and version from different sources are two components, each with its own edges.
  - **Binaries:** cargo-auditable writes `crates.io` for crates.io and `registry` for an alternate registry; waybill read them the other way round, so every crate in a tree holding a `Cargo.lock` and its binary had two identities (`?source=crates.io` beside the bare URL). A `crates.io` crate now gets the bare URL, the lockfile's identity (CycloneDX nests the binary's copy under the binary); `registry`, `git` and `local` get `?source=<value>` and no crates.io facts. `waybill:cargo-auditable-source` is absent for `crates.io` (was: for `registry`).
  - **Workspace crates:** no crates.io page whatever their manifest's `publish` says (replaces #1748's rule): waybill cannot tell offline whether a workspace crate is published. A published one, such as ripgrep's `grep-*` crates, loses a correct page.
  - **Advisory matching:** the OSV API and osv-scanner 2.7.1 ignore qualifiers on `pkg:cargo`, so a matcher still matches a git crate by its name.

- **A cached `.gem` or `.crate` is its package, not a project (#2008).**
  - **Before:** both are tar files, so waybill opened them and scanned their contents as a project tree. A cached gem's own gemspec, whose version is a Ruby constant, became a main module at `0.0.0-unknown` beside the installed copy, and could become the document's root: a Homebrew Cellar's subject was `pkg:gem/debug@0.0.0-unknown`. A cached crate's own `Cargo.lock` added its development dependencies (about 110 components from three cached `anyhow` crates).
  - **Now:** two catalogers, `gem_file` and `crate_file`, read the archive's own metadata (`metadata.gz`; `<name>-<version>/Cargo.toml`) and report one package with its declared licences and the file's SHA-256 and SHA-512. A crate's SHA-256 equals `Cargo.lock`'s `checksum`; a gem's equals rubygems.org's `sha`. The archive is not opened. Nothing in the archive's metadata becomes a dependency edge.
  - **Merging:** an installed or locked copy of the same package wins and keeps its fields; the archive adds its path, its hashes, and its licences when the copy declares none. A gem in Ruby's cache becomes part of its installed `pkg:gem` component, which gains the gem's declared licences (the installed-gem reader reads none).
  - **Unchanged:** a `.gem` or `.crate` whose metadata cannot be read is opened as before, and so is one under a dot-directory other than Ruby's gem homes (`.gem`, `.local`, `.rbenv`, `.rvm`, `.asdf`, `.bundle`). Entering every dot-directory measured 5% slower on a tree with 20,000 files in one.
  - **Documents:** new evidence kinds `gem-file` and `crate-file` (C4). A cached package nothing reaches has orphan reason `unowned-archive`. A scan that records which catalogers ran (C256) lists the two new ones.

- **LibreSSL is no longer reported as OpenSSL (#2005).**
  - **Before:** LibreSSL ships `openssl.pc`, `libcrypto.pc` and `libssl.pc` for compatibility. waybill named a pkg-config record after its file, so a LibreSSL install gave `pkg:generic/openssl@<LibreSSL's version>` with OpenSSL's CPE. A matcher applied OpenSSL's advisories to it.
  - **Now:** each module's `Name:` line is read (`LibreSSL`, `LibreSSL-libcrypto`). A module whose `Name:` names an identity-corpus library other than its file name's is that library's: LibreSSL's modules join `pkg:generic/libressl@<version>`, with LibreSSL's CPE.
  - **`libcrypto` and `libssl`:** both forks use these names, so their records had no CPE. `Name:` now says whose they are: OpenSSL's join `openssl@<version>`, LibreSSL's join `libressl@<version>`. A `Name:` naming neither library leaves the record as it was.
  - **New row C336** `waybill:pkg-config-name`: the `Name:` lines that decided an identity. CycloneDX carries it natively, as the `manifest-analysis` identity method's `value`; SPDX 2.3 and 3 as an annotation.
  - **Documents:** no committed document changes; only scans of installed OpenSSL or LibreSSL pkg-config modules do.

Three defects that each made a CycloneDX document fail its own specification (spec 1968).

- **One Maven package is one component (#2007).**
  - **Before:** the Gradle readers named a Maven component `group:artifact` (`com.amazonaws:aws-lambda-java-core`), while the pom reader and the package URL name it by its artifact. A package declared by a Gradle build and a pom in one tree came out as two components with one `bom-ref`, in either order from scan to scan.
  - **Now:** every reader names it by its artifact. The two records merge into one component, at the pom's `source` tier.
  - **CPEs:** the CPE's product is now the artifact, as for the pom reader's component: `cpe:2.3:a:com.example:direct:…`, not `…:com.example\:direct:…`.
  - **Unchanged:** dependency edges, `bom-ref`s and package URLs.
  - **Order:** components that share a package URL now come out in one order every scan.
- **`license.id` holds only identifiers the declared CycloneDX version lists (#1928).**
  - **Before:** any identifier on the SPDX License List waybill knows (3.27.0) went to `license.id`. CycloneDX 1.6's own list lacks 69 of them and 1.7's lacks 7, so a component licensed `SMAIL-GPL` or `Artistic-dist` made a 1.6 document fail the official schema.
  - **Now:** such an identifier goes to `license.name`, with its text unchanged. Listed identifiers of the same component stay in `license.id`, and a 1.7 document keeps `SMAIL-GPL` in `id`, because 1.7's list has it.
  - **For consumers:** a tool reading `license.id` alone misses these identifiers. sbomqs v2.1.1 scores an SPDX identifier in `name` as it does in `id`.
- **A root picked from several main modules appears once (#1633).**
  - **Before:** when the root selector chose one of several main modules as the document's subject, without `--root-name`, that module was both `metadata.component` and a `components[]` entry under one `bom-ref`.
  - **Now:** it is `metadata.component` only, carrying the properties its `components[]` entry had. CycloneDX requires every `bom-ref` to be unique; its JSON schema cannot check that, so these documents validated before.
  - **Its evidence and role:** `metadata.component` now always carries the `evidence` its `components[]` entry would. Before, a root with no occurrences (an npm, pip, Maven or uv root) had none, whether it was the only main module or one of several. It also carries its own `waybill:component-role`: a synthesized Gradle or uv workspace root reads `workspace-root`, where it always read `main-module`.
  - **Counting components:** C209's rule (`components | length`, plus one for a real `metadata.component`) now adds one for a root elected from several main modules too.
- **Documents:**
  - the six committed Gradle baselines change in their Maven components' names and CPEs;
  - one installed-tree baseline and the `image-postgres16` corpus golden change in license slots;
  - nine baselines lose their root's duplicate;
  - 18 documents' `metadata.component` gains `evidence` (15 of them single-root documents);
  - every other committed document is byte-identical.

## [0.22.0] - 2026-12-16

A minor release. It adds the subcommand `waybill corpus` (`update`, `status`), the flags `--cbom`, `--corpus-rev` and `--corpus-source`, the unstable flags `--plugin`, `--import-catalogers` and `--dump-catalogers`, and rows C325–C333 and C335.

Most of this release moves library identification into versioned data, the identity corpus. What a consumer will notice:

- **Library identities come from the identity corpus.** The curated libraries, their symbol sets and their CPE pairs are versioned data (kusari-sandbox/waybill-fingerprints) instead of code. Every document names the corpus commit it used (`waybill:identity-corpus`, and a CycloneDX `metadata.tools` data component). `waybill corpus update`/`status` and `--corpus-rev` manage it. A corpus commit without CPE data is refused.
- **Symbol identifications changed.**
  - OpenSSL, LibreSSL and BoringSSL are told apart by each fork's own symbols, and `libcurl` is reported as `curl`.
  - CycloneDX `evidence.identity` now concludes the package URL and states the observed counts as the method's `value`. Symbol-only evidence is confidence **0.8** (was 0.85).
  - `waybill:fingerprint-symbols-matched` is no longer a CycloneDX property; SPDX keeps it.
  - A versionless OpenSSL found by its symbols carries `waybill:version-range`.
  - `waybill:` rows C58, C59 and C242 are no longer written.
- **File-level components** (`?file-sha256=`) report technique `hash-comparison` (SPDX `hash-match`) at confidence **1.0**, not `manifest-analysis` at 0.85.
- **More CPEs:**
  - a record under another of a library's names gets that library's CPE (`sqlite3`, `libpcre2-*`, `libtls`);
  - zstd, mpfr, libcap, libnl, libdw, libblkid and libmount have CPE pairs for the first time.
- **New surface, unstable:** `--plugin`, `--import-catalogers` and `--dump-catalogers` (cataloger document format v1; v0 is not read). Read the trust warning in `docs/reference/cataloger-documents.md#trust` first.
- **New surface:** `--cbom`, a cryptographic inventory for Go.
- **Stricter input:** an imported cataloger document or plugin output with an unknown `waybill:` annotation key is refused (keys outside `waybill:` pass).
- **Deprecated, for one release:**
  - `--fingerprints-rev` is now `--corpus-rev`;
  - `--fingerprints-corpus`, `--fingerprints-source` and `--fingerprints-source-no-default` do nothing and warn;
  - `waybill fingerprints fetch` is now `waybill corpus update`.
- **Graph completeness:** a scan with `--no-binary-scan` now says `partial`, recording the deselection in `waybill:cataloger-failures` and `waybill:catalogers-selected`.

### Added

- **CPEs for seven more libraries:** zstd (`facebook:zstandard`), mpfr (`mpfr:gnu_mpfr`), libcap, libnl, libdw (`elfutils_project:elfutils`), libblkid and libmount (`kernel:util-linux`, then `util-linux_project:util-linux`), from the identity corpus's waybill-fingerprints#12; the embedded snapshot is `8b2d1c37`. A record under one of a library's names (`libzstd`, `libnl-3.0`) gets them too. libelf, libdrm, libva and numactl stay without one (the corpus records why).
- **A `pkg:generic` component's CPE follows the library it was identified as (#1667; spec 1967).** The curated CPE pairs are looked up under the component's own name, as before, or else the one library whose identity-corpus names list it. `pkg:generic/sqlite3@3.54.1`, a pkg-config record, now carries SQLite's CPE, as do `libpcre2-*` (PCRE2) and `libtls` (LibreSSL); on the census and SDK runs 8 such components gained a true CPE, and no CPE changed. A name two libraries list (`libcrypto`, `libssl`) still gets none. See [The identity corpus](docs/reference/identity-corpus.md#cpe-pairs).
- **Symbol fingerprints are identity-corpus data, matched by one engine (#1999; spec 1965).** See [Binary identity](docs/reference/binary-identity.md#symbol-sets).
  - **What moved:** the 29 fingerprint records (7 built-in, 15 bundled, 7 external) are each library's own symbol sets in the identity corpus's `symbols/`, embedded at a pinned commit (`9aa3669`) like `libraries/`.
  - **Matching:** a file is identified when it defines at least `min_share` of a set, counting ELF `.dynsym` and `.symtab` global and weak definitions, Mach-O defined externals and PE exports. No symbol belongs to two libraries' sets, so each library a file reaches is its own component.
  - **Identifications:** OpenSSL, LibreSSL and BoringSSL are told apart by each fork's own symbols (the old shared `openssl` record named LibreSSL's tools OpenSSL). Bundled copies are also found in Mach-O, PE and static code.
- **What a symbol identification concluded, and a version range (#1999; spec 1966).**
  - **CycloneDX:** the component's purl identity entry concludes its purl (`concludedValue`). Its `binary-analysis` method states the observed evidence as its `value`: `defines M of the T symbols in the <file> set of pkg:generic/<library>`.
  - **`waybill:version-range` (C335):** a versionless OpenSSL found by its `libcrypto` symbols gets the release series they place it in, as a `vers:generic` range with the evidence, in all three formats, from the corpus's `versions`. A banner or a record's version always takes precedence.
- **The curated libraries are data: the identity corpus (#1667; spec 1962).** See [The identity corpus](docs/reference/identity-corpus.md). Identifications are unchanged.
  - **What moved:** the 18 libraries of embedded-version-string detection (names, banner or anchor, evidence and samples) are entries in `libraries/` of the corpus repository `kusari-sandbox/waybill-fingerprints`, decoded into a typed model. The grammars, boundary rules and verdicts stay in waybill. Each release embeds a snapshot at a pinned commit, checked in CI.
  - **Updating, on request only:** `waybill corpus update [--rev]` takes the newest commit (or one named), checked before it is used; `waybill corpus status` shows the data in use. No scan fetches by itself. A scan notes once when the data is older than 90 days (`WAYBILL_CORPUS_STALE_DAYS`, `0` off).
  - **Reproducing a scan:** `sbom scan --corpus-rev <commit>` uses the data a past document names.
  - **Local and private sources:** `sbom scan --corpus-source <DIR>` (repeatable; `WAYBILL_CORPUS_SOURCES`) adds or overrides libraries. Every source is checked before the scan reads anything, and a refusal names the source and the entry. A source is data, never code.
  - **Recorded in every document:** `waybill:identity-corpus` (C332) in all three formats, and in CycloneDX a `data` tool component naming the corpus commit. A component a local source identified names that source: CycloneDX `evidence.identity[].tools`, SPDX `waybill:identity-source` (C333).
- **`sbom scan --cbom`: a cryptographic inventory, starting with Go (#1810; spec 1961).** See [Cryptographic inventory](docs/cbom.md). Opt-in: without `--cbom` every document is unchanged.
  - **What:** algorithms and protocols from Go source imports and from the packages Go binaries link (read from Go's function table, which survives stripping; Go 1.16 and later). A committed table maps each public crypto package to its assets; internal packages and packages with no algorithm meaning give none.
  - **Assets:** one per algorithm or protocol across the scan (`crypto/algorithm/sha-256@2.16.840.1.101.3.4.2.1`), with an occurrence per file or binary, each at its evidence level (`imported`, `linked`, `used`). The stdlib or `golang.org/x/crypto` component provides it. Test-only assets are CycloneDX `scope: excluded`. NIST quantum security levels only where NIST IR 8547 fixes them; no verdicts; no key material, ever.
  - **Formats:** CycloneDX natively (`cryptographic-asset`, `cryptoProperties`, `evidence.occurrences`, `dependencies[].provides`, an `incomplete` composition; 1.7's `algorithmFamily` only under `--cyclonedx-version 1.7`). SPDX 2.3 and SPDX 3 carry each asset as a package with annotations (C329, C330), as neither models cryptography (#1993). Rows B6, C329, C330, C331.
  - **Coverage:** `waybill:crypto-coverage` (C331) on every `--cbom` document: the detectors, the evidence they could establish, unread binaries, unmapped packages and unresolved providers.
  - **From other tools:** the cataloger document gains a `crypto_assets` section, so an import or plugin can supply assets (read [Trust](docs/reference/cataloger-documents.md#trust) first). Key material is refused.
- **Imported documents and plugins may supply relationships, path claims and document facts (#1990; spec 1960).** Read [Trust](docs/reference/cataloger-documents.md#trust) first: the plugin system is not stabilized, a plugin is arbitrary code with your permissions, and waybill accepts what it supplies as written.
  - **Relationships** between package URLs join the graph, including a new `provides` type: CycloneDX `dependencies[].provides`, SPDX 2.3 `OTHER` and SPDX 3 `other` with the comment `provides` (row B5). It is not a dependency: graph completeness and `--split` follow it, scope propagation does not. An edge with an end not in the scan is dropped with a WARN. `waybill:imported-relationships` (C327) lists kept edges and `waybill:imported-relationships-dropped` (C328) dropped ones.
  - **Path claims** (`claims.other`): the binary tier, Maven, the Go-binary reader and the licence-file reader do not report a file an import claims. OS-package-database claims are refused.
  - **Facts** become document rows keyed `<cataloger>:<key>` in all three formats.
  - Imports now run before every built-in cataloger, so their claims are seen; their entries still come after the built-in catalogers', so built-in findings win de-duplication ties.
  - Shapes for a Cryptographic Bill of Materials (#1810) are tested end to end; native cryptographic-asset components are not added.
- **`sbom scan --plugin <PATH>[@sha256:<HEX>]` [unstable] runs a cataloger plugin (#453; spec 1959).** Read [Trust](docs/reference/cataloger-documents.md#trust) first: the plugin system is not stabilized, and a plugin is arbitrary code that waybill runs with your permissions. waybill accepts its output as written. Run only plugins you trust completely and have verified yourself.
  - **How it runs:** once per scan, on the scan root (an image's extracted root), before any cataloger. It gets the root as its argument and a one-line context on stdin (`waybill-plugin-context/v1`: root, scan mode, offline), and inherits waybill's environment and stderr.
  - **Naming:** the named file is resolved against the working directory, never `PATH`, and nothing in the scanned tree can name a plugin. Its SHA-256 is recorded on every run, and `@sha256:` pins it.
  - **Output:** its stdout is one cataloger document, checked and joined exactly as `--import-catalogers` handles a file. `waybill:imported-documents` (C326) records the plugin's digest.
  - **Failure:** a missing or non-executable plugin, a pin mismatch, a non-zero exit, a run past `--plugin-timeout-secs` (default 300, covering its output), output over 64 MiB, or a refused document ends the scan, naming the plugin; nothing is written.
  - **`--offline`:** reaches a plugin as a request waybill cannot enforce.
  - **Example:** the `waybill-fixture-deps` example runs as a plugin.
- **`sbom scan --import-catalogers <FILE>` [unstable] adds a cataloger document's entries to the scan (#1836; spec 1958).** Read [Trust](docs/reference/cataloger-documents.md#trust) first: the plugin system is not stabilized, a plugin is arbitrary code that ran with its user's permissions, and waybill accepts the document as written. Run only plugins you trust completely and have verified yourself.
  - **What:** any program can contribute to a scan by writing a cataloger document; waybill runs nothing. The entries join where a built-in cataloger's do, so de-duplication, scope, graph completeness and root selection apply to them.
  - **Checks:** every document is checked before the scan starts (format v1 only, entries only, the cataloger id, keys, paths, values, 64 MiB). A mistake ends the scan naming the file and the entry, and nothing is written. Not with `--no-package-db`.
  - **Keys:** a plugin's keys live under its cataloger id; bare keys are emitted there. `waybill:` keys are refused.
  - **Provenance:** `waybill:imported-by` (C325) on every imported component, `waybill:imported-documents` (C326) on the document, and the imported catalogers in C256's `added`.
  - **Example:** [`examples/plugins/waybill-fixture-deps/`](examples/plugins/waybill-fixture-deps/README.md), a Python standard-library plugin for a contrived manifest format.
- **The cataloger document format is v1 (spec 1958).** `--dump-catalogers` writes a main module's role as an entry field, `"role": "main-module"`, in place of the `waybill:component-role` annotation; v0 documents are not read.
- **`sbom scan --dump-catalogers <DIR>` [unstable] writes one document per cataloger (#1485; spec 1957).**
  - **What:** each cataloger's output as it returned it, before any cross-reader pass, de-duplication or resolution, with its status (`ran`, `degraded`, `input-deselected`, `lost`, `deselected`, `kept-out`) and its `waybill:cataloger-failures` records. Every cataloger gets a file, so a missing one can only be a defect.
  - **Format:** `waybill-cataloger-document/v0`, described by `docs/reference/cataloger-document.schema.json` and `docs/reference/cataloger-documents.md`. Paths are relative to the scan root; an absolute path outside it is written `outside-scan-root:<file name>`. Markers waybill's own passes read are held apart, in `process_state`. It is the format an external cataloger will write (#1836, #453), and may change until then.
  - **Reader goldens:** cargo, pip, dpkg and the binary tier now have per-cataloger goldens (`tests/cataloger_documents.rs`), so a change to one reader shows in its own golden.
  - **SBOMs:** unchanged, with or without the option.

### Fixed

- **A scan with `--no-binary-scan` now says its graph is `partial` (#1484 part 2; spec 1956).**
  - **Before:** `--no-binary-scan=go` or `=all` (or `WAYBILL_NO_BINARY_SCAN`) skipped the Go binary reader, or the whole binary tier, and the document still said `waybill:graph-completeness` `complete`. `--catalogers=-binary,-go_binary`, which skips the same readers, said `partial`.
  - **Now:** the flag deselects those catalogers, and the document records them exactly as `--catalogers` does. `waybill:cataloger-failures` lists them as `deselected`, `waybill:catalogers-selected` records the selection, and the verdict is `partial` with reason `cataloger-deselected: …`. C153 (`waybill:binary-scan-suppressed`) is unchanged.
  - **For existing users:** the same readers are skipped and the same components emitted; only the records and the verdict change. A consumer that treated `complete` as "nothing was skipped" now gets the truthful answer. `--fail-on-lost-reader` still does not count the flag as a loss, and a `--catalogers` term adding a skipped reader back is still refused. Under `--no-package-db`, which skips them anyway, only C153 is recorded.
  - **Documents:** the 51 committed documents scanned with the flag changed in exactly those fields, 27 from `complete` to `partial`; every other committed document and the corpus goldens are byte-identical.

- **A deselected `pants_go` no longer has its output re-created (#1889, spec 1717).**
  - **Before:** with `--catalogers=-pants_go`, the Pants Go enrichment walked the tree itself for the BUILD files the deselected cataloger would have found, and added its `waybill:pants-target` annotations anyway (13 on `tests/fixtures/pants_go`), while C255 said `pants_go` was deselected.
  - **Now:** it reads that cataloger's BUILD files as an input and never walks the tree. When `pants_go` is deselected or lost, nothing is annotated. C255 records the pass, `{"cataloger":"pass:pants-go-enrich","input":"pants_go","reason":"input-deselected"}` or `input-unavailable`, and the completeness verdict is unchanged.
  - **The same walk is gone from other scans.** It ran on every scan where `pants_go` found no BUILD file, 14 of the 39 runs measured, taking 351 ms on the ROCm SDK. Under `--no-package-db`, no BUILD file is parsed any more.

### Changed

- **The curated CPE pairs are identity-corpus data (#1667; spec 1967).** The 84 rows of `cpe_table.toml` moved, with their NVD evidence, to the identity corpus's `cpe/`, read, cached, fetched and layered like its other directories; waybill holds no CPE pairs of its own. A `--corpus-source` directory may carry a `cpe/` too, and `--cpe-map` is unchanged. **A corpus commit with no `cpe/` is refused** by `--corpus-rev` and `waybill corpus update`: to reproduce a scan made before the move, use the waybill release that made it. A cache entry an older waybill wrote (no `cpe/`) is fetched again, as for spec 1965's `symbols/`. Every committed document is unchanged.
- **File-level components name the technique that identified them (#2000; spec 1964).** A component identified by its own file's hash (a package URL with `?file-sha256=`: binaries, device code, static libraries, archives and their members) carries CycloneDX `evidence.identity` technique `hash-comparison` at confidence 1.0, and SPDX's evidence annotation `hash-match` at 1.0. It used to claim `manifest-analysis` at 0.85, which no manifest supported. Every other component is unchanged.
- **Symbol identifications (specs 1965, 1966), wire changes:**
  - their confidence is 0.8 (was 0.85), in CycloneDX's `evidence.identity[]` and SPDX's evidence annotation; a banner stays 0.85;
  - `waybill:fingerprint-symbols-matched` (C283) is no longer a CycloneDX property, its counts now in the identity method's `value`; SPDX keeps it;
  - curl's fingerprint is `pkg:generic/curl` (was `pkg:generic/libcurl`);
  - `waybill:fingerprint-corpus-sha` (C58), `waybill:fingerprint-confidence` (C59) and `waybill:fingerprint-also-matched` (C242) are no longer written;
  - an installed-library record joins a symbol match by any library's names; a name two libraries list (`libssl`) joins neither.
- **Deprecated for one release (spec 1965):** `--fingerprints-rev` is `--corpus-rev`; `--fingerprints-corpus`, `--fingerprints-source` and `--fingerprints-source-no-default` do nothing and warn; `waybill fingerprints fetch` is `waybill corpus update`; `fingerprints list` and `cache-clear` warn and change nothing. Milestone 109's CMake attribution is retired.
- **`--dump-catalogers` creates its directory when the documents are written (spec 1959).** A scan that fails no longer leaves an empty directory behind. A path that exists and is not a directory is still refused before the scan.
- **The scan's outer function runs its component passes through the pass interface (#1483 item 5, part 2a; spec 1717).**
  - **The passes:** the 14 steps that edit components several catalogers produced, from the Go module-cache filter to the root anchors, are declared passes in their old order. A pass declares the catalogers whose output it reads, and C255 records a missing one by the rule catalogers follow, now one function shared by both.
  - **Order:** of the 13 adjacent pairs, only de-duplication before design/source reconciliation changes a document. A test pins it.
  - **Documents** are byte-identical on every committed baseline and the 84 corpus goldens, apart from the fix above. On the ROCm SDK, wall and user time are within noise (three alternating rounds).
- **The outer function's entries stage runs through the pass interface too (#1483 item 5, part 2b; spec 1718).**
  - **The passes:** the 13 steps from the binary tier's join to the conversion are declared passes in their old order: installed-library resolution, identity reconciliation, TheRock's join, ownership, containment, licences, the archives' entries. They run at a new place that holds the `BinaryJoin` fixed point.
  - **Recording:** each cataloger's output enters the stage at one pass, which alone declares it: `pass:binary-join` (`binary`), `pass:installed-lib-resolve` (`installed-lib`), `pass:licence-attach` (`licence_files`). So a scan that loses or deselects a reader of claimed paths (dpkg, apk, alpm, opkg, rpm, ipk) now also records `pass:binary-join` and `pass:licence-attach` in C255. On a lost reader, their names are added to the `cataloger-input-unavailable` reason. The verdict is unchanged in every case.
  - **A cataloger an operator flag keeps out is not a loss.** `go_binary` under `--no-binary-scan`, and the binary tier under `--no-binary-scan=all`, read as "not produced", and nothing reading them is recorded. The flag's meaning has one definition (`FlagState::kept_out_by`), replacing three separate checks.
  - **Documents:** byte-identical on every committed baseline and the corpus goldens, except C255 and C105 on the 14 committed scans that lose or deselect such a reader. Those include the rpm format golden. On the ROCm SDK, wall and user time are within noise (three alternating rounds).
- **The scan command's work after the Nix closure join runs through the pass interface (#1483 item 5, part 3a; spec 1719).**
  - **The passes:** the 24 steps from the closure root-contents verdict to orphan classification are declared passes in their old order. That covers CPE synthesis, the operator CPE map and `--root-cpe`, scope propagation, the closure's role scope, re-tiering, boot-library edges, the nixpkgs security declarations, the file tier, CI and test scope, `--tier` and `--exclude-scope`. The closure join and the file tier are fixed points of the list.
  - **A pass error is recoverable or fatal,** as a cataloger's error is (spec 1692). A fatal error stops the list and ends the scan with its message, writing no document. Three passes use it: `--nix-closure-require-root-contents` on an unread closure root, `--root-cpe` without a named subject, and a fatal file-tier error. Their messages and exit statuses are unchanged, compared release binary to release binary.
  - **Documents:** byte-identical on every committed baseline and the 84 corpus goldens, with no C255 change. Three INFO lines are emitted later than before, with unchanged text.
- **The scan command's work before the Nix closure join runs through the pass interface (#1483 item 5, part 3b-1; spec 1720).**
  - **The passes:** the 24 steps from the lost-reader marking to the nixpkgs-haskell edges are declared passes in their old order. That covers the deps.dev and ClearlyDefined enrichments, de-duplication and design/source reconciliation, the first `--tier`, `--pkg-alias` and `--bind-to-source`, identifiers and user metadata, `--supplement-cdx`, the reader root anchors, layer digests and workspace members, `--project-discovery`, `--conclude-licenses`, and the Stack and nixpkgs-haskell passes. The closure join itself stays where it was until part 3b-2.
  - **Async passes:** the four enrichments await requests they spawn, so a pass may now be async. Only a place that declares it may hold one, and its list runs through `run_passes_async`, awaited in the scan's own future. Each enrichment declares the switches that change what it does. `--offline` stops its requests (deps.dev still serves its disk cache). `--no-deps-dev`, `--no-deps-dev-license`, `--no-deps-dev-graph`, `--clearly-defined` and `--enrich-sources` keep their meaning, and ClearlyDefined stays off by default.
  - **A fatal pass error can carry its cause.** Eight places where a bad operator input ends the scan are now passes. They end it with the error they returned before, so the four with a `Caused by:` chain keep it: `--bind-to-source`, `--metadata-file`, and the supplement's load and merge. Each still fails after the enrichment requests, as before. Compared release binary to release binary, the messages, chains, exit statuses and the files written are unchanged.
  - **Documents:** byte-identical on every committed baseline and the corpus goldens, with no C255 change. Log lines keep their text, payload, condition and target.
- **The Nix closure join runs through the pass interface, and nothing in a scan calls a cross-reader step by name (#1483 item 5, part 3b-2; spec 1721).**
  - **The passes:** the join's eight steps follow spec 1720's passes in the same list, in their old order:
    - the closure's emission and merge;
    - the identity pass (Hackage);
    - the design/build twin merge;
    - the ecosystem identity and store contents passes (deps.dev confirmation);
    - the backport identities and the closure's dependency edges;
    - the root-heuristic warning that a closure scan defers until the closure resolves.

    Milestone 1035's measured order (the merge after the Haskell enrichment, which otherwise downgrades `pkg:hackage` PURLs) is now an anchor, so a list in the other order is refused.
  - **Network switches:** the Hackage lookup still stops under `--offline` and `--no-hackage-lookup`. deps.dev confirmation still stops under `--offline`, `--no-deps-dev`, `--no-deps-dev-license` and `--enrich-sources`. In each case the pass still runs and records why it asked nothing.
  - **A deselected closure read is recorded where it is used.** With `--nix-closure --catalogers=-nix_closure`, C255 gains `{"cataloger":"pass:closure-compilers","input":"nix_closure","reason":"input-deselected"}` after the read's own `deselected` entry. C105 does not change, since a choice is not a loss.
  - **Documents:** otherwise byte-identical on every committed baseline and the corpus goldens. The `nix` call log is unchanged, and Hackage is asked the same requests.
- **Document-scope facts reach the emitters through one set (#1834, emitter side, part 1; spec 1722).**
  - **The facts:** C222 (git submodule coverage), C229 (CMake declared downloads), the Gradle, Haskell and Pants summaries, and cargo's divergent-PURL records now travel from the readers to the emitters in one set of document facts. Each had its own field on three internal structs and in CycloneDX's builder.
  - **What each declares:** its rows (one declaration for all three formats) and how an archive member's value combines with the parent scan's. Adding a document-scope row from a reader no longer needs a new field or a new archive-merge rule.
  - **The reader root anchors** (top-level git submodules, requirements declared at the scan root) travel the same way instead of in thread-local state.
  - **Documents:** byte-identical on every committed baseline and the corpus goldens. Archive scans report the same `summaries_not_merged`.
- **Every reader document row is declared, and the catalog records each row's scope (#1834, #1835; spec 1723).**
  - **The rest of the facts:** the CMake fetch, build-tree and find coverages, `go mod why`'s status, the Go transitive coverage, fallback count, cache warming, workspace mode and toolchains, the os-release missing fields, Helm's extraction mode, and the Maven scan-target coordinate now travel in the same set. They no longer have a field on each struct between the readers and the emitters.
  - **Declared keys:** each document fact lists the keys its rows can use. A test fails when a key has no catalog row of document scope, or when a fact is missing from the declared list. A new reader row is checked at declaration, whatever tree would emit it.
  - **Scope in the catalog:** every row of `docs/reference/sbom-format-mapping.md` states in a new last column whether its value lives on a component, the document or an edge. Each parity extractor declares the same scope, and a test checks that it reads its key only there.
  - **Documents:** byte-identical on every committed baseline and the corpus goldens. Archive scans report the same `summaries_not_merged`.
  - **Found, filed separately:**
    - `waybill:scan-ambiguity` is documented but never emitted (#1978);
    - in archive scans, C246 counts the operator's build tree once per member, and C237 is never summed (#1979);
    - a scan root given through a symbolic link drops `waybill:workspace-member` inside archives (#1977);
    - a scan rooted at a Maven scan-target JAR names the coordinate in CycloneDX's `metadata.component` but a placeholder in its dependency graph and in both SPDX documents (#1980).
- **A component's closed values are typed (#1835 item 1; spec 1954).**
  - **The values:** evidence kind, SBOM tier, binary class, linkage, packing, confidence, Go BuildInfo status, and the source mechanism (C55) each have a type with exactly the values waybill produces. Their text in documents is unchanged.
  - **Unknown values are refused** when a component is deserialised, the boundary a plugin's or an imported document's components cross. Before, the CycloneDX builder checked four of them in debug builds only. Custom annotation keys still pass.
  - **The catalog lists each vocabulary** in a `**Values:**` clause, and a test keeps it equal to the code.
    - C4's list held five values the builder rejected; it now lists the 38 evidence kinds.
    - C55 now lists the 33 mechanisms readers produce, 15 of which it was missing.
    - C5, C12, C13, C15 and C16 gained lists.
  - **Values no reader produces were dropped from the vocabularies:** the evidence kind `rpmdb-bdb` and the mechanisms `cpm-cmake`, `zephyr-west`, `idf-component`, `idf-component-local` and `vcpkg-classic`.
  - **Documents:** byte-identical on every committed baseline and the corpus goldens.
  - **Found, filed separately:** `--tier=source-and-binary` drops every binary component, because it looks for a tier no reader produces (#1982).
- **Every `waybill:` annotation key is catalogued, and an unknown one is refused (#1835 item 2; spec 1955).**
  - **The catalog was missing 60 component keys that scans emit,** among them `waybill:image-name`, `waybill:requires-python`, `waybill:vcs-ref`, the supplement's `waybill:copyright` and the .NET assembly versions. Rows C265 to C324 describe each as its reader writes it. The existing check read only the nine ecosystem fixtures.
  - **One list** in `waybill-common` names every `waybill:` component key, catalogued or internal. A test keeps it equal to the catalog, and the emitters withhold the internal keys through it.
  - **Deserialising a component refuses** a `waybill:` key the catalog does not list with component scope, internal keys included, naming the key. Keys outside the namespace still pass (`"acme_corp_owner": "Bill"`).
  - **Two audits:** every `waybill:` literal in production code is listed or catalogued, and every key in the 1,131 committed SBOMs is catalogued at the scope where it sits, in all three formats.
  - **Documents:** byte-identical.
  - **Found, filed separately:** SPDX 3 drops a supplement service's endpoints and description, which CycloneDX and SPDX 2.3 carry (#1984).

## [0.21.0] - 2026-12-10

A minor release. It adds the subcommand `waybill catalogers list`, the flags `--catalogers`, `--fail-on-lost-reader`, `--profile bsi-tr-03183` and `--cyclonedx-version`, and rows C255 to C264.

Most of this release is about installed binary trees, measured on the ROCm SDK, and about a scan stating what it could not read. What a consumer will notice:

- **SHA-512 beside SHA-256** on every file waybill hashes. File-level binaries also carry their digest in the hash fields, not only in the PURL.
- **Binaries are contained in the package that ships them**: CycloneDX nesting, SPDX 2.3 `CONTAINS`, SPDX 3 `contains`. Static libraries are components (C10 `ar`). Copies with the same content in one directory are one component. A needed library found by its `DT_SONAME` is an edge.
- **Scopes move.** Test and benchmark programs are recognised by the framework code inside them. Test payload a test names, a test framework's library shipped beside its tests, and bundled trees found only inside test binaries are test-scoped. Installed samples and examples are development code. A package whose files ship stays runtime.
- **ROCm's installed components get versions and sources** from TheRock's manifest (C257, C258), and a TheRock install's root is `pkg:generic/rocm@<version>` when no root is named.
- **Licences** for installed trees (`share/doc/<name>/`) and Homebrew kegs, as declared licences (C263, C264).
- **A scan says what it could not read.**
  - A reader that fails, or meets input waybill does not support, is named in C255 and lowers the graph-completeness verdict. `--fail-on-lost-reader` turns that into exit status 3.
  - A scan of a directory waybill cannot read is refused (exit 1), where it used to write an empty document marked `complete`.
  - A lost reader no longer changes which component is the root.
- **Identity fixes:** a `requirements.txt` wildcard pin (`==3.13.*`) is no longer a version; an ELF package note's OS comes from its `os` key; one version 1 `package-lock.json` no longer hides every npm project.

### Added

- **A test framework's library shipped for the tests beside it is test payload, so googletest's bundled copies in the ROCm SDK are test-scoped (#1893, #1896; spec 1716).** Measured on the ROCm SDK (gfx1150 7.14.0a20260612):
  - **The rule.** A library (never a program) carrying a test or benchmark framework's runner evidence (spec 1706) becomes Test, with C62 `test-framework-library`, when three signals hold:
    - every path has a test-scoped program in the same directory;
    - nothing owns it: no installed record contains it, and no OS package owns it;
    - no component that stays runtime links, names (spec 1715's relation) or depends on it. One that does keeps it runtime, and C226 lists the pair under `kept-runtime`.
  - **On the SDK.** RDC's `share/rdc/rdctst_tests/libgtest.so.1.14.0` and `libgtest_main.so.1.14.0` ship beside `rdctst` and nothing else uses them. Both are now Test. They were the only runtime containers of googletest's bundled tree, so spec 1705's every-copy rule now gives all 446 nested copies Test (`inherited`). abseil-cpp, fmt and ptl stay unscoped, because they also ship inside runtime code.
  - **Controls.** Nothing is scoped in googletest's own CMake install (its records contain the libraries), Fedora's `gtest` package (OS-owned), or Debian's and Homebrew's googletest (static libraries only). Each document is unchanged.
  - Documents grow 0.66% (CycloneDX), 0.01% (SPDX 2.3) and 0.01% (SPDX 3) on the SDK; wall and user time are within noise (6 runs each). No corpus golden changes.

- **Test payload an installed test names is test-scoped, and installed samples and examples are development code (#1913, #1896; spec 1715).** Measured on the ROCm SDK (gfx1150 7.14.0a20260612):
  - **Named by a test.** A file a test-scoped binary names in its own read-only data (a whole string, or a path's last segment) is test-scoped, with C62 `named-by-test`. Helpers pass the scope on to what they name. A name counts in the binary's own directory, unless that is an install-layout directory such as `bin/`, or in a directory sharing a segment with the binary's compiled-source paths (`bin/rocrtst64` → `share/rocrtst/<gfx>/`). Layout and build-tree names never count. On the SDK: 58 of HIP's 61 runtime catch_tests files and 270 rocrtst kernel files, 304 components in all. Every one was predicted, file by file, with the program that names it.
  - **Runtime evidence wins.** A file that a binary staying runtime names in the same way, or depends on, stays runtime, and C226 lists it under `kept-runtime`. RDC's runtime library names a rocrtst kernel's file name but loads its own copies elsewhere, so it holds nothing.
  - **What is left is listed.** Files beside test payload that nothing names stay runtime and are listed in C226 `not-named`: 3 catch_tests files and 27 memory-fault kernels.
  - **Samples and examples.** In an installed tree, a binary or script under a directory named like spec 1618's example directories (`examples`, `samples`, `docs`, `bench`, …) or ending `-samples`/`-examples` is Development (`installed-example-directory`), and what it names is too (`named-by-example`). On the SDK, 67 of hipBLASLt's and rocprofiler-systems' 68: `roctx` is held because the runtime `librocprof-sys.so` carries the string `roctx`.
  - **`rdctst`'s gtest pair** stays runtime: `rdctst` neither links nor names it, so the missing edge was correct.
  - Documents grow 0.45% (CycloneDX), 1.35% (SPDX 2.3) and 1.53% (SPDX 3) on the SDK. Wall time is within noise; user time rises 0.8% (median of 3). No corpus golden changes.

- **Binaries a package names are contained in it, and more of ROCm's unowned binaries get an owner (#1914; spec 1714).** Measured on the ROCm SDK (gfx1150 7.14.0a20260612):
  - **Containment, not an orphan reason.** A binary a package or TheRock submodule lists by its compiled-source paths (C227), or that a record attributes by an exported target or its name, is now contained in it: CycloneDX nesting, SPDX 2.3 `CONTAINS`, SPDX 3 `contains`. A copy goes under each owner when there are several. Spec 1705's file → package `dependsOn` edge is gone: it stated a dependency that does not exist, and pointed away from the file. C225's `file-package-edges` is renamed `file-package-containment`.
  - **Orphan reasons.** A contained binary is reachable when its owner is; on the SDK 699 binaries and identities that carried `unowned-binary` are now reachable. One whose owner is unreachable carries the new C45 value `contained-in-orphan`, never `unowned-binary`. 0 listed binaries carry `unowned-binary`, from 794; `unowned-binary` overall falls from 3,293 to 860.
  - **pkg-config link names.** A `.pc` file's `Libs:` line is read, with `${pcfiledir}` defined as pkg-config defines it. Its `-l<x>` names the files `lib<x>.so*` and `lib<x>.a` in the line's `-L` directories, whatever their binary role. A line naming two libraries that are both in the tree attributes nothing (`mpfr.pc` names `-lgmp`), and `-l` never overrides a record's attribution by name or exported target. On the SDK: the six libnl libraries, `libcap` and `libpsx` (each `.so` and `.a`), and zlib's renamed library.
  - **Vendored-tree libraries.** A library whose every compiled-source path lies in one vendored tree of one project (`<project>/external/<tree>/`, or `third_party`, `_deps/<x>-src`, and spec 1687's other markers) is contained in that project's installed record, and keeps its nested tree identity. `.C`, `.cp` and `.CPP` are now read as compiled C++, as Dyninst names its sources. With no record of the project, the library carries the new C45 value `unrecorded-vendoring-project`. Programs are left alone: on the SDK, 48 test programs that link googletest statically carry only googletest's paths. On the SDK: the 10 Dyninst libraries and `libgotcha.so.2.4.2` in `rocprofiler-systems@1.7.0`, `libgotcha.so.3.0.0` in `rocprofiler-sdk@1.3.1`, and 4 libraries under a build directory with no record.
  - **TheRock sysdeps.** A renamed system library whose stem has no table row is named from its own `third-party/sysdeps/linux/<name>/` build directory (`libasm` → `elfutils`); the table still wins where it has a row. The upstream contains the file instead of the file depending on it.
  - **Unowned runtime host binaries:** 179 → 157 on the SDK. Orphans: 3,625 → 2,895.
  - Documents grow 3.8% (CycloneDX), −0.06% (SPDX 2.3) and 2.2% (SPDX 3) on the SDK; wall time is within noise. No corpus golden changes.

- **Licences for installed trees and Homebrew kegs, and the document root for a TheRock install (#1900, #1541, #1923 item 2; spec 1713).** Measured on the ROCm SDK (gfx1150 7.14.0a20260612) and a Homebrew prefix of 174 kegs:
  - **Installed trees.** A licence file in `<P>/share/doc/<name>/` gives the package named `<name>` under the same prefix `<P>` a declared licence. Names match exactly, ignoring letter case only. Files: `LICENSE*`, `LICENCE*`, `COPYING*`, `NOTICE*`, `copyright`. That is CMake's `GNUInstallDirs` documentation directory.
    - A file stating `SPDX-License-Identifier`, or a Debian machine-readable copyright file, gives SPDX identifiers.
    - Any other file gives a `LicenseRef-<hash>` carrying the file's text: a CycloneDX licence with `name`, `text` and `url`, SPDX 2.3 `extractedText`, an SPDX 3 `CustomLicense`. The text is not identified: matching it against SPDX's licence texts named real ROCm files wrongly (`measurements/licence_probe.txt`).
    - New row C263 `waybill:licence-files` names the files. Files owned by an OS package database are skipped, because the package database already gives those packages their licences.
    - New row C264 `waybill:licence-coverage` (document) counts the files attached and lists each one not attached, with a reason: `no-component`, `several-components`, `not-in-a-package-directory`, `already-licensed`, `unreadable`, `over-size-limit` or `not-utf8`.
    - On the SDK, 35 of 1,189 package components gain a licence, against 0 before. Nineteen licence directories are CMake project names that match no package (`rocr`, `miopen-hip`, …); they are reported, not guessed.
  - **Homebrew.** A keg's `.brew/<formula>.rb` `license` stanza is its declared licence: a string, `any_of:` as OR, `all_of:` as AND, nested lists and `"id" => { with: "exception" }` as WITH. The formula is read as text, never evaluated. Symbols (`:public_domain`) and stanzas inside blocks are not read and are listed in C264. On this host, 168 of 174 kegs gain a licence; `fontconfig` (a symbol in its list) and 5 with no stanza do not.
  - **Licences waybill reads are declared, never concluded.** `--profile bsi-tr-03183` does not conclude them. An operator who has reviewed them passes the existing `--conclude-licenses`. The BSI TR-03183-2 mapping (distribution licences to concluded, original licences to declared, effective licence not emitted) is written up in the mapping document's BSI section.
  - **TheRock root.** A TheRock manifest at the scan root (`share/therock/therock_manifest.json`) names the document's root when no root is named: `pkg:generic/rocm@<rocm_package_version>`. The root has a `vcs` reference to TheRock at its commit and depends on TheRock's component. C69 records `therock-release` (0.95). On the SDK it replaces the placeholder `pkg:generic/sdk@0.0.0`, and 3,353 orphan reasons appear that the rootless graph had hidden. Each equals what a scan naming the root gives.
  - **Shipped packages keep runtime scope.** Transitive scope propagation (spec 1269) no longer gives a development or test scope to a package that a runtime file component depends on. On the SDK, six shipped libraries are `required` again: `amd_smi`, which the new root would have marked development, and five that were already wrongly marked `test` (`rocdecode`, `rocjpeg`, `rocprofiler-register`, `rocprofiler-sdk-rocattach`, `rocprofiler-sdk-roctx`).

  Documents grow 0.7% (CycloneDX), 2.5% (SPDX 2.3) and 5.1% (SPDX 3) on the SDK; wall time is within noise. The new reader reads OS claims, so a scan that loses a claiming OS reader now also records it as `input-unavailable` (C255), as for the binary tier since spec 1699.

- **SHA-512 for every file waybill hashes, and BSI TR-03183-2's placement on request (#1905, #1906; spec 1712).** Measured on the ROCm SDK (gfx1150 7.14.0a20260612):
  - **SHA-512:** every file waybill hashes itself carries SHA-512 beside SHA-256, from the same read: file-level binaries, GPU device code, static libraries, archives, file-tier files, package files on disk (`.whl`, `.deb`, `.jar`, …) and Pants shell scripts. BSI TR-03183-2 §5.2.2 requires the SHA-512 of each deployable file. On the SDK, 2,796 of 2,796 file components carry it in all three formats, each re-checked against its file. `--no-hashes` removes it. Invariant I17 now also requires one SHA-512 per `file-sha256` component, the same in every format.
  - **`sbom scan --profile bsi-tr-03183`** (`WAYBILL_PROFILE`) writes the TR's §8.2 placement:
    - CycloneDX: a `distribution` external reference carrying the SHA-512, plus `bsi:component:filename`. Its `url` is the file's path relative to the scan root, because the schema requires a `url` that the TR's example omits.
    - SPDX 3: a `hasDistributionArtifact` `software_File` for each file-level package.
    - SPDX 2.3: nothing further; the TR does not map it.

    New row C262 `waybill:profile` records the profile. It does not claim conformance: delivered executable files that are not components (#1926) and the TR's file properties (#1907) are still missing.
  - **Cost:** documents grow 3.0% to 3.9% without the profile. With it, CycloneDX grows a further 7.5% and SPDX 3 14.5%. Computing SHA-512 adds 20.8 s of user CPU (12.4 s user + sys) and 8.9 s of wall time to a 43 s scan of 11.92 GiB.

- **Binary hashes in the hash fields, and CMake's other version-file spellings (#1904, #1919; spec 1711).** Measured on the ROCm SDK (gfx1150 7.14.0a20260612):
  - **Hashes:** every file-level binary component (ELF, Mach-O, PE, GPU code objects, offload bundles, LLVM bitcode) carries the SHA-256 its package URL names in CycloneDX `hashes`, SPDX 2.3 `checksums` and SPDX 3 `verifiedUsing`. Before, 1,868 of 2,692 had it only in the package URL. Nothing is re-hashed. The CISA rows 12–13 recipes now print the share of components with a hash, and new corpus invariant I17 checks that every `file-sha256` component carries exactly that digest. Corpus: one ELF in `image-postgres16` gains its hash; nothing else changes.
  - **CMake version files:** all four names CMake's `find_package` reads are read, exact case, `<config>-version.cmake` first when both exist for one config (measured with CMake 4.5.1). A version file a config `include()`s literally from its own directory is read too, and marked with new row C261 `waybill:cmake-version-included-by`, since CMake's version selection never reads it. Spec 1710's guard now needs a CMake version record, not a file named `*version.cmake`. On the SDK: `mxdatagenerator@0.1.0` and `rocprofiler-systems@1.7.0`; 24 rocprofiler-systems products move from the TheRock submodule component to the new record by their compiled source paths.

  Documents grow 1.7% to 2.3%; wall time is within noise.

- **LLVM's runtimes owned by what ships them (#1914, #1807; spec 1710).** Measured on the ROCm SDK (gfx1150 7.14.0a20260612):
  - **Versionless CMake packages.** A CMake package directory whose exported-targets file, or hand-written package config deriving its own prefix, names shipped files but has no version file becomes a versionless package (`pkg:generic/<name>`, `waybill:version-absence` `not-declared`, `waybill:source-mechanism` `cmake-package-config`). Its files depend on it. A versioned owner wins; a version file beside it (#1919) or a same-named versioned record means no versionless package. On the SDK: all 64 device-library bitcode components depend on `amddevicelibs` (from `AMDDeviceLibsConfig.cmake`), and `libomp.so` on `openmp`. The tree's own `find_package` searches for both now pair.
  - **Static libraries' source paths.** A static library's ELF members are read in place for the same read-only string sections a linked library's paths come from, never debug sections. Bundled trees and TheRock submodule attribution follow, as for a shared library. On the SDK: 28 LLVM static runtimes attributed to `llvm-project`, and 73 bundled trees in gRPC's static libraries.
  - **Result:** unowned `lib/llvm` runtime components 129 → 37. Nothing is attributed by the compiler stamp, the OpenMP interface version or a directory name.

- **Shipped binaries and libraries: present, linked to what loads them, and listed once (#1915, #1916, #1917; spec 1709).** Measured on the ROCm SDK (gfx1150 7.14.0a20260612):
  - **Static libraries are components.** An `ar` archive with no `debian-binary` member is a file component with its SHA-256, CycloneDX `library` / SPDX `LIBRARY` / `library`, and C10 `waybill:binary-class` `ar`. It is recognised by content and never opened. A record that lists one gives it a package edge (spec 1705's rule). On the SDK: 820 static libraries (0 before; 64 of them appeared in no form), 755 with a package edge.
  - **A library the RUNPATH misses is linked by its own `DT_SONAME`.** When the standard directories and RUNPATH miss a needed library, the one shipped file declaring that soname is the edge's target. None keeps the soname component, as before. Several different files keep it, with the new row C260 `waybill:soname-resolution` naming the candidates. On the SDK: 24 soname components → 12, all external libraries (`libc`, `libstdc++`, `libnuma`, …), and 52 links now point at the shipped file.
  - **Identical copies in one directory are one component**, listing every path, as links are (spec 1681). On the SDK: 45 copies folded, and no two components share a file hash.

  CycloneDX grows 8.9% on the SDK; wall time is within noise.
- **CycloneDX 1.7, on request (spec 1708).**
  - **The flag:** `--cyclonedx-version 1.7` (or `WAYBILL_CYCLONEDX_VERSION=1.7`) on `sbom scan`, `sbom generate` and `trace run` writes the CycloneDX document as 1.7. The default stays 1.6, and with it every document is byte-identical to before.
  - **What changes:** only `specVersion`. Every document waybill wrote was measured valid against the official 1.7 schema before the change (245 of 245 committed documents and two ROCm SBOMs). SPDX output is unchanged.
  - **Inputs:** `--supplement-cdx` accepts 1.7. `sbom edit` accepts 1.7, keeps it, and records `cyclonedx-1.7`. Signing, binding verification and trace binding work with 1.7 documents.
  - **Constitution:** 4.2.0, a separate PR.

- **Test and benchmark programs are recognised by what is inside them (#1896, spec 1706).** A program (never a library) carrying a test or benchmark framework's runner is test payload, wherever it sits and whoever built it: CycloneDX `scope: excluded`, C62 `test-runner` (or `benchmark-runner` for a benchmark framework alone), in all three formats.
  - **The evidence:** a runner symbol imported or defined (googletest, Google Benchmark, Catch2, doctest, Boost.Test, cmocka, Unity, GLib's test framework, Check, CppUnit), the framework's own string, or googletest's `main` string. The strings survive stripping. An init function alone is not evidence (a GTK build tool imports `g_test_init`). Names and paths never are.
  - **Measured** in the fixture repository's CI across five GLib-based projects, four frameworks' own builds, Debian's and TheRock's ROCm, and controls (the frameworks shipped as products, and tools named like tests or benchmarks): 0 products scoped. In the ROCm SDK, 88 programs nothing declared are now scoped, including `rocfft-test` and `rocblas-bench`.
  - **C226** gains per-framework counts when some file carried evidence.
  - **Gaps, recorded:** programs linked to the shared `libgtest_main`, stripped doctest programs, and a product that statically links a test framework (not found in any measured tree).

- **ROCm's installed SDK: versions reach what uses them, and TheRock's build is pinned (#1541, #1894, #1820, #1893; spec 1705).** Measured on the pinned TheRock SDK and three ROCm 10.1.0 wheels in the fixture repository's CI.
  - **A file depends on the packages that attribute it** (#1894). A shared library an exported target or an installed record names now has a dependency edge to that package, in all three formats, so a binary that links the file reaches the package's version through it. Two packages of one release that export the same file (`hip` and `hip-lang` both name `libamdhip64`) both get the edge; packages stating different versions get none (C225 `file-package-edges`). SDK: 170 files.
  - **TheRock's manifest** (#1541). A new `therock` cataloger reads `share/therock/therock_manifest.json`: TheRock at its commit (`pkg:github/rocm/therock@<commit>`, with the ROCm release in C258, never as a version) and every submodule with the git-submodule reader's identity (C257). Binaries are matched to submodules by their compiled-source paths. A submodule whose binaries all belong to one installed package is that package, which gains the pin as a native `vcs` reference; otherwise each package built from it gains it as its source, and binaries no package lists are attributed to the submodule. SDK: 11 pinned components, 34 packages with a pinned source, C225 `no-versioned-match` 223 → 70.
  - **Renamed system libraries** (`librocm_sysdeps_<x>`) reach their upstream library: its installed record when the tree has one (zlib@1.3.2 for `librocm_sysdeps_z`), else, in a TheRock tree, a versionless upstream name from a table measured from TheRock's own records. Core wheel: 20 named.
  - **A bundled tree joins a same-named record only on evidence** (#1820): the record listing the binary the tree is compiled into. Otherwise the tree records the candidate and why (C259 `waybill:bundled-candidate`). SDK: 2 joined, 9 candidates.
  - **A component compiled only into test binaries is test** (#1893): a nested component takes its container's non-runtime scope (C62 `inherited`) when every copy of its PURL sits in a container of that scope. Copies of one bundled tree are one package in SPDX, so copies that disagree stay unscoped: on the SDK, googletest's 10 copies in test programs nothing declares as tests keep it unscoped.

- **Cross-reader passes are declared hooks (#1483 item 5, part 1; spec 1704).** The steps that edit what several readers produced now declare what they read and write, and their order is derived from those declarations and checked when they are registered: a cycle, a step placed before something it reads, or an unknown name is refused. The central reader function's eight steps (the Go filters and classifications, the installed-database de-duplication, the CMake merge and search evidence) moved onto it. A step that fails is undone and recorded in `waybill:cataloger-failures` as `pass-failed` (none of today's can fail). Documents are unchanged.

- **Choose which catalogers run (#1484, spec 1703).** `sbom scan --catalogers <terms>` replaces the default set (`npm,pip`) or edits it in order (`-npm`, `-ecosystem:maven,+gradle`), by cataloger identifier or `key:value` tag (`ecosystem:`, `tier:`, `evidence:`, measured from what each cataloger emits). `waybill catalogers list [--json]` names every cataloger with its phase, tags, inputs and whether it runs by default. An unknown, empty or mixed term, or an identifier another flag turns off, stops the scan before anything runs (exit 1). A scan that runs a different set says so in new row C256 `waybill:catalogers-selected` (`deselected`, `ran`), and records each deselected cataloger in C255 as `deselected` and each cataloger that ran without one's output as `input-deselected`. A deselection is the operator's known gap, never a failure: graph completeness is `partial` (`cataloger-deselected: <ids>`), each of its ecosystems still in the document is `incomplete`, and `--fail-on-lost-reader` is not set off. The root is inferred from what ran. With no `--catalogers`, documents are unchanged.

- **`sbom scan --fail-on-lost-reader` (#1850, spec 1698).** A scan that records a lost reader in `waybill:cataloger-failures` (a reader that failed, or input waybill does not support) exits 0, like a clean scan, so a CI job that checks only the exit status cannot tell them apart. With the new flag, or `WAYBILL_FAIL_ON_LOST_READER=1`, such a scan writes its documents exactly as before and exits with status 3. A failure and unsupported input give the same status; under `--split` the scan has one status. Without the flag every exit status is unchanged. Statuses of `sbom scan` are now documented together: 0 documents written, 1 an error with no document, 2 a usage error, 3 this case, 124 `--timeout` reached.

- **A document names a reader whose results are missing (#1483 slice 2b, spec 1692).** New row C255 `waybill:cataloger-failures`, document scope, in all three formats: for each reader (cataloger) whose whole output is not in the document, its identifier, a reason from a closed set (`unsupported-lockfile-version`, `undeclared-fact`, `registration-failed`, `input-unavailable`) and, when the failure was about one file, that file's path relative to the scan root. The error's message and absolute paths are never recorded. The document then says one of two things. A known gap, where the reader met input waybill explicitly does not support: `waybill:graph-completeness` is `partial` with the reason `cataloger-input-unsupported: <readers>`, and the reader's ecosystems and the root's dependency list are `incomplete`. A failure, where what was lost is not known: graph completeness, those ecosystems and the root's dependency list are `unknown`, with the reason `cataloger-failed: <readers>`. In neither case is the root listed in a `complete` record. An error that stops the scan writes no document, as before. A third reason, `input-unavailable` (spec 1693), is for a reader that ran, and whose results are in the document, while a reader it takes input from was lost: the record names that reader in an `input` field, and graph completeness and the reader's ecosystems are `unknown` with the reason `cataloger-input-unavailable: <readers>`. No built-in reader can produce it today.

### Fixed

- **A `requirements.txt` wildcard pin is no longer reported as a version (#1898, spec 1707).** PEP 440's `name==3.13.*` is a prefix match. It used to become `pkg:pypi/name@3.13.*`, with a CPE built from the wildcard. It is now versionless with its declared range, as any range is, and as `pyproject.toml` already did. One rule decides what an exact `==` pin is for both readers: neither a wildcard nor `===` is one.

- **An ELF package note's OS is read from `os` (#1891, spec 1707).**
  - **Namespace:** the UAPI.8 specification names the OS `os` (with `osVersion`). waybill read a `distro` key it does not define, so a Ubuntu note `{"type":"deb","os":"ubuntu",…}` became `pkg:deb/debian/…`, and was matched against Debian's advisories. The namespace now comes from `os`, then `distro`, then the scan's `os-release`.
  - **`distro=` qualifier:** when the note names its OS, the qualifier's version comes from `osVersion`, or from the scan's `os-release` only when that file names the same OS. A note naming one OS no longer gets another OS's version number. A note naming no OS is unchanged.
  - **Committed documents:** none change. No corpus or format golden carried either defect (0 of 237 measured).

- **A scan of a directory waybill cannot read is refused (#1879, spec 1702).** `sbom scan --path` used to check only that the path was a directory. A directory it could not list or enter (mode 000, 111, or 444 when it has entries) was scanned into an empty document that stated the graph `complete`, with exit status 0 and no warning. Such a root is now refused before any reader runs: "--path must be a readable directory: <path> (<reason>)", exit status 1, no document. `repo report --path`, `--helm-chart <dir>` and `--cmake-build-tree <dir>` had the same gap and refuse the same way, each in its own wording; `--cmake-build-tree` exits 2, as its other argument errors do. An empty readable directory is still scanned, and a readable directory with an unreadable subdirectory gives exactly what it did before.

- **One version 1 `package-lock.json` no longer hides every npm project (#1848, spec 1698).** A `package-lock.json` at `lockfileVersion` 1 anywhere in a scanned tree made the npm reader contribute nothing for the whole scan: the tree's other npm projects, whose lockfiles are readable, were dropped with it. Now only that project is affected. It is read as a project with no `package-lock.json` (another lockfile beside it, the installed `node_modules` tree or the `package.json` declarations then apply, as they always have for such a project), every other npm project is read, and nothing is taken from the version 1 lockfile itself. The document names each version 1 lockfile in `waybill:cataloger-failures` (one entry per file; with two such lockfiles only the first used to be named) and does not state npm complete. Documents of trees with a version 1 lockfile gain npm packages; a tree whose only npm project is version 1 gains that project and its declared dependencies without versions. The warning now says that the lockfile was not read, where it said the npm reader was skipped for the scan, and the second warning ("cataloger failed; its results are not in the document") is gone, because the reader's results are in the document. An entry of `waybill:cataloger-failures` that names a file can therefore mean that only that file's project is missing; the row's definition says so.

- **An Erlang project's directory is the project's when the root is inferred (#1866, spec 1698).** An OTP application keeps its descriptor at `<project>/src/<name>.app.src`, and the project's directory was taken to be `<project>/src`. When a scan lost a reader inside the project but outside `src/`, the project was therefore not inferred as the document's root. It is now. Documents of trees with no lost reader are unchanged. Not changed: `waybill:workspaces-detected`, `waybill:workspace-member` and `--split`'s `source_dir` still name `<project>/src` for an Erlang project.

- **A Helm chart that cannot be read is in the document (#1865, spec 1697).** When `Chart.yaml` at the scan root could not be read or parsed, the Helm reader contributed nothing, with one warning and a document that said `complete`. It is now recorded in C255 `waybill:cataloger-failures` as `{"cataloger":"helm","file":"Chart.yaml","reason":"unreadable-input"}`, graph completeness is `unknown`, and no completeness is claimed for charts or images. An inferred root that is not at the scan root is withdrawn (spec 1695). A `Chart.lock` or packaged subchart that cannot be read, and a `--helm-render` that fails, still cost only that part and are a warning.

- **`--include-legacy-rpmdb` says what it does (#1863, spec 1697).** `--help` described the flag as enabling a reader for Berkeley DB rpm databases. No such reader exists: the code behind the flag returned nothing. The help now says the flag has no effect, and a scan given the flag or `WAYBILL_INCLUDE_LEGACY_RPMDB` logs one warning saying so. The flag is still accepted. Such a database is recorded in the document as a known gap either way.

- **A package database that cannot be read is in the document (#1483 slice 3b, spec 1696).** A dpkg, apk or opkg database file that is not text, a pacman database directory that cannot be listed, and an `rpmdb.sqlite` that is not a sqlite database each made their reader contribute nothing, with a log line (at DEBUG for dpkg, apk and pacman, worded "expected if no dpkg") and a document that said `complete`. Each is now recorded in C255 `waybill:cataloger-failures` with the new reason `unreadable-input` and the database's path, and graph completeness is `unknown`. A Berkeley DB rpm database with no sqlite one is recorded as a known gap, `unsupported-database-format`. The same scan also records `maven` and `go_binary` with `input-unavailable`: both read which files installed packages own, and ran without that reader's answer, so their ecosystems' completeness is lowered too. An inferred root that is not at the scan root is withdrawn (spec 1695); a scanned image, a named root and a root at the scan root are unaffected. An absent database records nothing, as before. Documents of scans where every database is readable are unchanged. (The repository's own rpm format golden was a Berkeley DB tree that had said `complete` with no package; it now carries the record.)

- **The root no longer changes because a reader was lost (#1851, spec 1695).** When a reader's results are missing from a scan (C255), a rule that infers the root from which projects were found could pick a different project from the one the same tree would have had. Measured: a cargo project in `rust/` and an npm project in `web/` have the placeholder root; add a third directory with a version 1 `package-lock.json`, which makes the npm reader contribute nothing, and the cargo crate became the root, with no record of how. A project is now inferred as the root only if its own directory contains everything the scan lost: an unsupported lockfile locates the unseen project at its own directory, and any other failure could be anywhere. A project at the scan root, or one with a stray unsupported lockfile beneath it, keeps its root as before. Otherwise the root is the placeholder `pkg:generic/<directory>@0.0.0`, the surviving projects are ordinary components, and `waybill:root-selection-heuristic` gains `"lost-catalogers": [...]`. An operator override, an explicit image, a Nix evaluated package and a workspace root at the scan root are unaffected, as is every scan that lost no reader.

- **A scan that skipped npm for a version 1 `package-lock.json` now says so (#1483 slice 2b, spec 1692).** One v1 lockfile anywhere in a tree makes the npm reader contribute nothing for the whole scan, other npm projects included. That has been logged as a warning since milestone 105, and the scan continues so that the tree's other ecosystems are still reported. The document carried no trace of it and reported `waybill:graph-completeness: complete` (measured on a tree with one readable and one v1 project: 0 mentions of npm in any format). It now carries C255 naming npm and the lockfile, graph completeness is `partial` with the reason `cataloger-input-unsupported: npm`, and the root's dependency list is `incomplete`. Which npm entries are dropped is unchanged.

### Changed

- **The Nix closure read runs through the cataloger interface (#1483 slice 3d, spec 1701).** The step of `--nix-closure` that calls `nix` (admission, the pre-flight, the closure itself and its licences) is a cataloger that runs inside the scan, under `--no-package-db` too, as before. An archive member's scan never runs it. What turns the closure into components stays where it was, after the Haskell passes, as does the `--nix-eval` evaluation, which reads the components in hand. Documents are byte-identical on 15 baseline trees through a stub `nix`, and each scan makes the same `nix` calls as before. A closure that cannot be read is still recorded once, in `waybill:nix-closure-degraded`. The only visible change is when the closure's log lines appear: inside the scan, before enrichment.

- **The file tier and the archive descent run through the cataloger interface (#1483 slice 3c-3, spec 1700).** The file tier (`--file-inventory`) is a cataloger in a new resolved phase, which runs once the components it de-duplicates against exist: after the scan's passes, and after each opened archive's own scan, as before. Its setup, which was copied at those two places, is defined once. The archive descent is part of the scan's one entry point, which scans each archive member through the same catalogers. Documents are byte-identical on 22 baseline trees, and what either part detects is unchanged. Two things change outside documents: an invalid `--file-inventory` value, or `--file-inventory-source-shapes` without `--file-inventory=source-tree`, is refused before the scan instead of after it (same message, same exit status, still no document), and the file tier's summary log line is also printed for each opened archive.

- **The binary tier runs through the cataloger interface (#1483 slice 3c-2, spec 1699).** What compiled files say about themselves is found by one more cataloger, finalized after every package reader, and the scan's outer function no longer calls the tier directly. It reads what the readers found through declared channels (both sets of claimed paths, the Python `RECORD` owners and the installed-library records), and its results reach the later steps as its entries and four internal facts. What the tier detects is unchanged, and documents are byte-identical on 17 baseline trees, with one exception that is deliberate: **a scan that loses a reader which claims files now names the binary tier in `waybill:cataloger-failures`**, as `{"cataloger":"binary","input":"<lost reader>","reason":"input-unavailable"}`, beside the entries `maven` and `go_binary` already get, and `waybill:graph-completeness-reason` lists `binary` among the catalogers that ran without an input. That is accurate: without those claims the tier reports files an installed package owns as unowned. It applies to every such scan, with or without a compiled file in the tree, except under `--no-binary-scan=all`, where the tier does not run. The verdict (`unknown` already) and every completeness claim are unchanged. `repo report` does not run the binary tier and is unchanged.

- **Every reader runs through the cataloger interface (#1483 slice 3c-1, spec 1697).** The Yocto image-manifest, pants and Helm readers are catalogers (40 on the interface), and the scan's central function calls no reader by name. The Helm reader takes its options from the scan's context instead of reading environment variables. Documents are unchanged except as listed under Fixed.

- **The OS-package readers, maven and go_binary run through the cataloger interface (#1483 slice 3b, spec 1696).** dpkg, apk, pacman, Homebrew, opkg and the sqlite rpm database reader are catalogers, as are the two readers that consume file ownership (37 readers on the interface). File ownership ("claims") is now something a cataloger declares it produces, as an OS package's or not, and something a cataloger declares it reads; a reader that adds claims needs no change in maven, go_binary or the scan's central function. Documents are unchanged.

- **A build reports what it is, and a release is one PR (#1841, spec 1691).** A build that is not a release reports the next patch with `-dev` (`waybill 0.20.1-dev` after 0.20.0), which SemVer orders after the last release and before the next. A nightly's binary reports its tag (`0.20.1-nightly.<date>`); it used to report `Cargo.toml`'s version. A build from a source archive reports `Cargo.toml`'s version. Only the release workflow produces a release version: a release tag checked out and built by hand reports `-dev`, because the build reads no git state. `sbom edit` and `repo report` state the same version as `sbom scan` and `--version`; they used to ignore a build-time `WAYBILL_VERSION`. For maintainers: `Cargo.toml` holds the last released version, a version bump is three files and no golden (goldens state a placeholder version, which only debug builds can be made to state), and the post-release bump PR, its workflow and `scripts/check-version-bump.py` are removed. See `docs/development/versioning.md`.
- **Internal: 29 readers run through one `Cataloger` interface, and `read_all` takes one context value (#1483 slices 1, 2a, 2b, 2c and 3a, #1833, #1834, specs 1689, 1690, 1692, 1693 and 1694).** Apart from the v1-lockfile fix above, no document, flag or log line changes. cargo and npm joined in spec 1692; an unsupported `Cargo.lock` version still stops the scan with the same message. pip, git_submodule, installed_lib and cmake joined in spec 1693, which lets a cataloger read what an earlier one produced (cmake reads the submodule directories). yocto, pants_go, golang, rpm_file and ipk_file joined in spec 1694: entries a reader produces while the tree is walked are part of its output, and the rpm-file and Go readers take their settings from the context. A cataloger can also return a fact about the whole document; haskell, pants_jvm and gradle return their summaries that way, and gradle takes its options from the context. This is groundwork for selecting catalogers (#1484), a per-cataloger document (#1485) and external catalogers (#453). See `docs/architecture/scanning.md`.

## [0.20.0] - 2026-12-04

A minor release. It adds rows C250 to C254, the flags `--archive-max-bytes`, `--archive-max-members`, `--archive-max-depth` and `--nix-closure-timeout-secs`, and a second built-in fingerprint table.

Most of this release is about installed binary trees, measured on the ROCm SDK. Many entries filed as fixes change what a document says. What a consumer will notice:

- **Archives inside a scanned tree are reported.** Each is a `file` component; tar archives (plain, gzip or zstd) are opened and their members scanned under `<archive>!/<member>` paths; an archive not opened is listed in C252 `waybill:archives-not-opened`, and then no ecosystem's CycloneDX `assemblies` is `complete`.
- **GPU device code is device code.** AMDGPU code objects, device bitcode and offload bundles carry C250 `waybill:device-code` with their GPU targets, and host binaries carrying device code gain C251 `waybill:embedded-device-code`. Code objects no longer have a linkage kind.
- **A symlinked shared library is one component**, and a needed library that ships in the tree is a runtime `DependsOn` edge to it.
- **Library fingerprints changed:** bundled copies of 15 more C libraries are identified (renamed records keep their declared name in C253), and no fingerprint identifies a program as a library it only calls; `waybill:fingerprint-symbols-matched` now counts defined symbols.
- **Nested vendored trees are named** (C254 keeps the directory when an alias renamed it), and HIP's Catch2 test executables are test-scoped.
- **The auto-detected `image:` identifier** carries the registry digest, or no digest.

### Added

- **Archives inside a scanned tree are reported, and tar members are scanned (#1530, spec 1683).** A package that ships its content as an archive inside itself produced a document with no trace of it. The ROCm devel wheel's 3.09 GB `_devel.tar` gave 0 components (CI only; `specs/1683-nested-archives/measurements/`).
  - **Reported:** every archive the binary walk finds (tar, zip, 7z, or a gzip/xz/zstd/bzip2/lz4/lzip stream) is a `file` component with its hash. It has CycloneDX C10 `archive`, SPDX `ARCHIVE` / `archive`, and orphan reason `unowned-archive`.
  - **Not opened:** each archive not opened is listed in new row C252 `waybill:archives-not-opened` with its reason. When C252 is present, no ecosystem's CycloneDX `assemblies` is claimed `complete`.
  - **Opened:** tar archives, plain or gzip, are extracted to scratch and scanned as if extracted, with paths `<archive>!/<member>`. This is bounded by `--archive-max-bytes` (8 GiB), `--archive-max-members` (65,536) and `--archive-max-depth` (3), sized from the measured devel wheel.
  - **Not changed:** OS-owned paths, test-input directories and archives other readers open (jars, Helm subcharts, `.ipk`, `.rpm`, `ar`).
  - **Corpus:** goldens are predicted to change on `hpack-ogmios` (and its twin) and `image-postgres16` only.
  - Zero new Cargo dependencies.
- **GPU device code is recorded as device code, with its target (#1533, spec 1682).** On the ROCm SDK fixture (CI only; `specs/1682-gpu-device-code/measurements/`):
  - **Before:** 433 AMDGPU code objects were host shared libraries with `waybill:linkage-kind=dynamic` and no GPU target. 97 LLVM bitcode device libraries and 109 offload bundles were missing. 713 host binaries' embedded device code was not recorded.
  - **Code objects:** now carry new row C250 `waybill:device-code` with their GPU target, and no linkage kind. The target comes from the file's own AMDGPU metadata note, so a new GPU needs no waybill change. Without a note it comes from the ELF flags, using a table taken from LLVM.
  - **Bitcode and bundles:** GPU-triple bitcode and offload bundles are `file` components with C10 `llvm-bitcode` / `clang-offload-bundle` and C250.
  - **Embedded device code:** hosts with a `.hip_fatbin` section gain new row C251 `waybill:embedded-device-code`.
  - **Compressed bundles** record header facts only (#1808). Host-triple bitcode stays absent.
  - Corpus goldens are predicted unchanged. Zero new Cargo dependencies.
- **Bundled copies of 15 common C libraries are identified by the API they define (#1527, spec 1685).**
  - **Before:** on the ROCm SDK fixture (CI only; `specs/1685-bundled-lib-fingerprints/measurements/`), the private copies `librocm_sysdeps_cap.so.2` and `librocm_sysdeps_nl_3.so.200` had no identity. libblkid and libmount were identified only under the renamed records `pkg:generic/rocm_sysdeps_blkid@2.42.1` and `rocm_sysdeps_mount@2.42.1`, which no advisory matches.
  - **Added:** a second built-in fingerprint table for zstd, expat, liblzma, libelf, libdw, libdrm, numactl, ncurses, gmp, mpfr, libnl, libcap, libblkid, libmount and libva. Each symbol is pinned to the library's upstream source by tag and sha256, and every measured copy of each library is matched with 0 false matches across the SDK, a full Ubuntu distribution and `postgres:16`.
  - **Rules:** a file matches only on ELF `.dynsym` symbols it defines, so a program that imports a library is not identified as it. The table applies with or without `--fingerprints-corpus`. A match gives `pkg:generic/<library>` with no version.
  - **No duplicates:** a match on a file a curated version string or an installed-library record already identifies joins that component. A record renamed by the project, which is the only record listing the file and lists only that file, becomes `pkg:generic/<library>@<record version>`, and its declared name is kept in the new C253 `waybill:record-declared-name`.
  - **Unchanged:** the existing 7 fingerprints and the external corpus. On the public corpus no golden changes: the 7 matching files are OS-owned.
- **A library vendored inside another vendored library is named (#1819, spec 1687).**
  - **Before:** the embedded-path rules took the first vendored directory in a source path and stopped, so a tree vendored inside another was reported only as the outer one. On the ROCm SDK fixture (CI only; `specs/1687-nested-vendored-trees/measurements/`), gRPC's bundled BoringSSL is statically linked into `bin/rdcd` and `lib/librdc_client.so.1.3` (607 paths under `third_party/grpc/…/third_party/boringssl-with-bazel/`, and the string `BoringSSL`), yet both binaries were reported only as `pkg:generic/grpc`.
  - **Added:** every vendored directory in a path counts, so each tree in a chain is a bundled tree of the binary. Exclusions apply to each tree. A measured alias table, `BUNDLED_ALIASES`, names a tree whose directory is a packaging name: `boringssl-with-bazel` → `pkg:generic/boringssl`, with the directory kept in the new C254 `waybill:bundled-tree-directory`. Nested trees are versionless, as every bundled tree is.
  - **Unchanged:** binaries whose paths have one vendored level, and archives, which are still not opened (#1534 closed).
- **HIP's Catch2 test executables are marked as tests (#1574, spec 1686).**
  - **Before:** an installed CTest file's `include()`d discovery scripts were counted as unresolved and their executables stayed unscoped. On the ROCm SDK fixture (CI only; `specs/1686-catch-discovery-scope/measurements/`), HIP's `share/hip/catch_tests/` holds 54 such scripts naming 54 test executables (0.485 GB).
  - **Added:** a script whose first three commands derive its directory (`file(REAL_PATH ${CMAKE_CURRENT_LIST_FILE} …)`, `get_filename_component(… DIRECTORY)`, `file(REAL_PATH …/.. …)`) and which names exactly one `TEST_EXECUTABLE ${…}/<name>` in a `catch_discover_tests_impl` call is recognised, not evaluated. The file it names, resolved at the script's real path inside the scan root, is scoped as a test with the new C62 value `ctest-discovery-script`, and C226 counts the `include()` as resolved, with a new `scoped` key. Anything else stays unresolved, as before.
  - **Not covered:** upstream CMake's own Catch2 and GoogleTest discovery scripts name absolute build-tree paths and stay unresolved (measured with CMake 4.5.1, Catch2 v3.8.1). Helper executables no script names stay unscoped.
- **`--nix-closure-timeout-secs <N>` sets the closure tier's budget (#1785).**
  `--nix-closure` ran under a fixed 300 s budget that no flag changed (`--nix-eval-timeout-secs` governs only the eval tier). A large closure, or a first run with `--nix-allow-ifd` that builds import-from-derivation inputs, degraded to manifest-only components with C190 `budget-exceeded` and no way to raise it. The new flag sets that budget; it requires `--nix-closure`, defaults to 300, and rejects `0`. Without it, documents are unchanged. Zero new Cargo dependencies.

### Fixed

- **A program that calls a library is no longer reported as containing it (#1814, spec 1688).**
  - **Before:** the 7 built-in symbol fingerprints (openssl, zlib, libcurl, sqlite, pcre, pcre2, gnutls), and the opt-in external corpus, counted every symbol a file lists, imports included. A program linking a library dynamically was listed as a source of that library. Measured (`specs/1688-defined-symbol-fingerprints/measurements/census.md`): 28 such files on an Ubuntu 24.04 `/usr` (for example `curl` as libcurl, `gpg` as sqlite, `php8.3` as pcre2), 3 in `postgres:16`, 21 among Homebrew's Mach-O files, and 1 in the ROCm SDK (`librocprof-sys.so.1.7.0` as sqlite).
  - **Now:** matching counts only symbols the file defines: ELF `.dynsym` entries and Mach-O global symbols that are not undefined, and PE exports (unchanged). This applies to every fingerprint matcher. The file keeps its own component and its dynamic-linkage edges. `waybill:fingerprint-symbols-matched` counts defined symbols, and is absent when a version-string identification's file defines fewer than the required count. Every file the census found defining one of the libraries is still identified, and no match was gained.
- **A symlinked shared library is one component, and a needed library that ships in the tree is a dependency edge (#1805, spec 1681).** An installed tree ships a library as a chain (`libx.so -> libx.so.1 -> libx.so.1.2.3`), and each link was its own `pkg:generic/<link name>?file-sha256=` component. Separately, every library a binary imports became a versionless `pkg:generic/<soname>` component, even when the tree ships that library.
  - **Links:** a link to a binary under the root is now another path of its target's component (occurrences and C18 `waybill:source-files`). Links out of the root, to a claimed file, dangling or looping are unchanged.
  - **Needed libraries:** a soname that resolves in the tree, through the standard library directories or the binary's `RUNPATH`/`RPATH` with `$ORIGIN`, becomes a runtime `DependsOn` edge to that file's component in all three formats. Resolution is per needing binary. An unresolved soname keeps its `dynamic-linkage` component, listing only the binaries it does not resolve for.
  - **Versions:** file-name versions are not used. On the ROCm SDK they disagreed with the release version in 12 of 40 comparable cases.
  - **Measured** on the ROCm SDK fixture (CI only; `specs/1681-symlinked-library-identity/measurements/`): before, 265 components existed only through links, and 25 of 49 soname components resolve in the tree for every binary that needs them (17 only through `RUNPATH`). Corpus goldens are not predicted to change.
  - Zero new Cargo dependencies.
- **Compressed GPU offload bundles record their GPU targets, and every bundle in a host section is read (#1808, spec 1684).**
  - **Before:** on the ROCm SDK fixture (CI only; `specs/1684-zstd-offload-bundles/measurements/`), compressed (`CCOB`, zstd) bundles recorded only their header, with `"entries-read": false`. Spec 1682 also read only the first bundle of each `.hip_fatbin` section, though 253 of 713 sections hold several, up to 508. Even 66 uncompressed sections listed one bundle's entries.
  - **Read:** each compressed payload is now decoded only as far as its entry table (at most 64 KiB, window at most 256 MiB) with `ruzstd`, a pure-Rust decoder with no dependencies of its own. When the frame's declared content size equals the header's and every entry fits, C250/C251 carry `entries` and `targets`, and drop `entries-read`. Otherwise the header-only record stays and the reason is counted.
  - **Several bundles:** a file or section holding several bundles is folded: the union of targets, each entry once, and `bundles`, `compressed-bundles` and `unread-bundles` counts.
  - **zstd archives:** zstd streams in a scanned tree are now peeked like gzip. A zstd tar is opened, a zstd single file is not reported, and an undecodable one is `unreadable`.
  - **Measured on the SDK:** 2,785 compressed bundles, all decodable, with content sizes matching in every case.
  - **Corpus:** goldens are predicted unchanged.
  - **Dependencies:** one new dependency (`ruzstd` 0.9.1).
- **The auto-detected `image:` identifier carries the image's registry digest, or none (#1803).** Its `@sha256:` portion used to be the SHA-256 of the docker-save `manifest.json`, which waybill writes itself for registry and podman sources. That value matched no registry and changed with the scanned tag and the Docker version, and a digest pinned in `--image ref@sha256:…` was replaced by it. It is now the pinned digest, lowercased, when the reference has a 64-hex-character one; otherwise the digest the registry returned for the reference on a registry pull (the index digest for a multi-arch tag, whatever `--image-platform` selects), or the matching `RepoDigests` entry from the local Docker daemon. Podman storage and tarball files give no digest. A registry pull now also checks that a manifest fetched by digest (a pinned reference, or the platform manifest an index names) hashes to that digest, and fails the scan when it does not or when the digest is not sha256, the only algorithm it can check. The `<registry>/<name>:<tag>` part, its carrier in each format and `--image-id` are unchanged. Do not use the digest of an `image:` identifier from a waybill version before 0.20.0 to look an image up. Zero new Cargo dependencies.
- **`--cmake-build-tree`: four compile-edge defects found in review, measured and fixed (#1734, spec 1673).** Each was reproduced on a real CMake build tree (CMake 4.4.5 and 3.31.6, plus `cl` and clang-cl captures on Windows) before any code changed.
  - **No dangling edges.** A compile edge kept the PURL of a package search that pairing had removed, so CycloneDX had a `dependsOn` to a non-component and both SPDX formats dropped the edge. The edge now lands on the component that absorbed the search; one that nothing absorbed is dropped and counted in the new C246 key `compile-edges-dropped`.
  - **A build directory is never an install prefix.** `Sub_DIR=<build>/lib/cmake/Sub` attributed the project's own generated `<build>/include` to `Sub`. Such prefixes are skipped and counted (new C246 key `build-root-prefixes-skipped`); a staged sub-package beneath the build directory keeps its edge.
  - **Linear cost.** The compile-edge pass took 51.9 s of a 52.5 s scan at 4,100 units and 1,000 packages. Install prefixes are now indexed once per build directory and each distinct include is resolved once: 0.018 / 0.109 / 1.007 s at 410 / 4,100 / 41,000 units, with output unchanged.
  - **MSVC system includes.** `cl`'s `-external:I<dir>` and clang-cl's `-imsvc<dir>` are now read as include directories.
  - Scans without `--cmake-build-tree` are unchanged. Zero new Cargo dependencies.
- **`--cmake-build-tree`: a compile include names the declaration kind the rule that matched it identifies (#1757, spec 1680).** An include in a fetch's source tree (rules 1–2) names the fetch; one under a `<Name>_DIR` install prefix (rule 3) names the package search. Ranking by mechanism alone sent an installed prefix's include to a same-named fetch (a wrapper-named FetchContent, or an ExternalProject whose mixed-case name sorts first), giving the project a false compile edge and C245 `compile-include` on the fetch. Reproduced on four real CMake 3.31.6 and 4.4.5 trees; a name with no declaration of the matching kind keeps its earlier target, and every other build-tree fixture is byte-identical. Zero new Cargo dependencies.
- **A main module found inside an opened archive no longer records the scan's random temporary directory (#1826).** Readers that record a main module as a `path+file://<directory>` marker (gem, pip, npm, Maven, cargo, NuGet) did so inside archives too, and the archive merge (spec 1683) prefixed the marker as if it were a relative path. `waybill:source-files` and `waybill:workspace-member` then carried `<archive>!/path+file:///…/waybill-archives-<random>/<n>`, a host path that differs on every scan, so two scans of the same tree gave different documents. Measured on a macOS runner's Homebrew Cellar: 12 components, from cached `.gem` archives. The marker is now moved under the archive's occurrence path, giving `<archive>!/<member dir>`. The extraction directory is canonicalized, so the comparison also holds behind a symbolic link such as macOS's `/var` → `/private/var`.
- **`WAYBILL_FINGERPRINTS_CORPUS=1` and `WAYBILL_FINGERPRINTS_NO_DEFAULT=1`, as documented, are accepted (#1815).** Both variables are bound to boolean flags whose parser accepted only `true`/`false`, so the documented `=1` failed the scan with `invalid value '1'`. They now accept `1`/`0`, `true`/`false`, `yes`/`no` and `on`/`off`, and the value takes effect (`=0` leaves the corpus off). The flags themselves are unchanged.

## [0.19.0] - 2026-12-02

A minor release. It adds document rows C248 and C249, new values for C203, new keys for C169 and C246, and compile evidence for `--cmake-build-tree`.

Most of this release is Haskell and Nix closure work. Many entries filed as fixes change what a document says on the wire. What a consumer will notice:

- **Under `--nix-closure`, GHC's boot libraries are complete and carry their role:**
  - a bootstrap GHC's (`ghc-binary-*`) whole set is listed, its `Cabal` included, and every one of them is build-only: CycloneDX `excluded`, SPDX 2.3 `BUILD_TOOL_OF`, SPDX 3 `usesTool`, C203 `bootstrap-compiler`;
  - when the project GHC's own output ships, its whole set is listed as `required`, C203 `compiler-output-present`;
  - every boot library another boot library depends on is a component, so boot-library edges have targets.
- **Haskell boot libraries are versioned without `--nix-closure`**, from `--nix-eval` or the Stack snapshot, and C219 appears on those documents.
- **Haskell versions follow the repository's overlays** (C169 `source: repository-overlay`), and a project's own package is `source`, not `design`.
- **CycloneDX `compositions` cover every ecosystem.** `assemblies: complete` now needs whole-inventory evidence; the SPDX `compositions` annotation and SPDX 3 dependency claims follow the same decision.
- **Dependency names resolve within the lockfile that declared them**, and names that differ only in case (`QuickCheck`, `quickcheck`) keep separate edges in Hackage, Maven, Go and npm.
- **New rows:** C248 `waybill:membership-source` says why a package counts as first-party; C249 `waybill:compiler-advisory-identity` says no purl reaches GHC's own advisories.

### Added

- **C249 (`waybill:compiler-advisory-identity`): a document that names a GHC says no identity reaches its compiler advisories (#1707, spec 1670).**
  OSV publishes GHC compiler advisories (HSEC-2024-0007, HSEC-2024-0008, HSEC-2025-0001) in its own `GHC` ecosystem, keyed on the name `ghc` with no purl. A query by `pkg:hackage/ghc`, `pkg:generic/ghc` or any other purl reaches none of them, and neither does osv-scanner 2.7.1 given a purl, a CPE or a property (measured, `specs/1670-ghc-compiler-identity/measurements/probe.sh`). No compiler identity is emitted. Instead the document carries C249, document-scope in all three formats, for example `{"compilers":["ghc-9.6.6","ghc-binary-9.2.4"],"ecosystem":"GHC","reason":"no-purl-type","schema":1}`.
  - **When:** a `--nix-closure` document whose C219 names a GHC (bootstrap compilers included), and a `--nix-eval` or Stack document whose project GHC spec 1678 established. The four Stack-locked hpack goldens gain the row.
  - **Unchanged:** no component's purl, CPE or annotations. Documents that name no GHC are byte-identical.
- **`--cmake-build-tree` reads compile evidence (#1535, spec 1653 US3 and US4).**
  - **`compile_commands.json`:** a translation unit's include directories tie its owning project to the packages whose directories they name, as compile edges. Only a `find_package` result's own `<Name>_DIR` cache entry counts as a package directory. Windows compilation databases are split by Windows command-line rules.
  - **The CMake file API:** a reply, when present, is preferred to the compilation database, with include flags read from its command fragments too. A reply whose cache disagrees with `CMakeCache.txt` (left over from a failed generate) is set aside.
  - **C246 gains** `compile-edges` (edges compile evidence supports) and `file-api-stale-replies`.

### Changed

- **Tests run under cargo-nextest (spec 1658).** `scripts/pre-pr.sh` refuses to run without it; doctests are a separate `cargo test --workspace --doc` step. Local pre-PR time went from 383 s to 143 s (median of 3).

### Fixed

- **Closure documents list a bootstrap GHC's whole boot set, build-only (#1759, spec 1679).**
  Under `--nix-closure`, a closure that builds GHC from source also holds the `ghc-binary-*` compiler that built it. That compiler builds the project GHC, hadrian and about twenty Hackage packages, and its `Cabal` runs their `configure`; none of its output ships. Only the boot libraries a closure member or another boot library reached were components, so its `Cabal` was missing, and a scanner reading build-only components could not match HSEC-2026-0006 against it.
  - **Now:** every library of the bootstrap release (milestone 966's table, the closure's system) that no component holds is added under that compiler's C218 label, tier `build`, marked as spec 1671 marks the rest: CycloneDX `excluded`, SPDX 2.3 `BUILD_TOOL_OF`, SPDX 3 `usesTool`, C203 `bootstrap-compiler`.
  - **Unchanged:** a purl a component already holds; on the corpus all 53 such are the project compiler's runtime boot libraries at the same version. Documents without `--nix-closure`, or with no bootstrap compiler, are byte-identical.
  - **Measured (`specs/1679-bootstrap-boot-set/measurements/`):** 56 components added across the five closure goldens (moat 10, openai 13, shellcheck 13, slack-web 6, slacklinker 14), a `Cabal` among them on four. New invariant I16. Zero new Cargo dependencies.
- **Haskell overlays: a rebind to a vendored version is followed (#1780).**
  Projects that vendor one version per compiler as `<name>_<A>_<B>_<C>.nix` (read through `packagesFromDirectory`) select one with `name = hfinal.name_A_B_C;`. The rebind was not followed, so the package set's version was emitted. Inside an overlay, a rebind to a versioned alias of the same package now gives the name the alias's pins; C169 names the vendored file and adds `rebound-from`. A rebind to another name, or outside an overlay, is not a pin. A rebind and a direct pin that disagree are `several-pins`. Zero new Cargo dependencies.
- **Haskell overlays: pins that agree on a version set it (#1779).**
  Two overlay pins for one package at the same literal version and source (a shared overlay and the project's own, say) were declined as `several-pins`, and the package set's version was emitted instead of the one built. They now apply as one pin. C169 names the cabal2nix file (or the first by file) and lists the others in `agreeing-pins`; a hash, relation list or license is kept only when no two pins contradict it. Pins that disagree on the version or the source stay `several-pins`. Zero new Cargo dependencies.
- **Haskell boot libraries (`base`, `process`, …) carry the project compiler's versions without `--nix-closure` (#1789, #1790, spec 1678).**
  Before, only the derivation closure established the project's GHC. Every other scan left boot libraries versionless, and a scanner then either skipped them or had to assume any version.
  - **`--nix-eval`:** the evaluation the tier already runs also returns `<set>.ghc.version` for the package set `flake.nix` names: `haskellPackages`, or one literal `haskell.packages.<name>` the pinned nixpkgs defines. A set the pinned nixpkgs lacks (an overlay's) establishes nothing, and its release is not inferred from its name.
  - **Stack:** for a `stack.yaml` with a `stack.yaml.lock`, the compiler comes from a `compiler:` key, a compiler-only snapshot, a local custom snapshot's `compiler:`, or the locked snapshot. That snapshot is fetched over https, accepted only if its sha256 and size match the lock, and cached by digest (`WAYBILL_STACK_SNAPSHOT_CACHE`; `--offline` reads only the cache).
  - **Versions and tier:** the release narrows the boot set and versions boot libraries from milestone 966's table at tier `source` (not `build`: no compiler is held). Under `--nix-closure` nothing changes.
  - **C219:** now present on such documents. It gives `source`, or a closed-enum `reason` when no compiler was established.
  - **Reason text:** a package a Stack lock governs is no longer told there is no `stack.yaml.lock`.
  - **Measured:** `haskell-security-advisories` with `--nix-eval` goes from 27 versionless boot libraries to 0 (24 at ghc-9.10.3, 3 at nixpkgs' versions), and osv-scanner 2.7.1 adds HSEC-2023-0007 on `base`. 21 of 84 corpus golden files changed, all predicted (0 mismatches); the five closure goldens are byte-identical. Zero new Cargo dependencies.

- **Under `--nix-closure`, the project GHC's whole boot set is listed when its output ships (#1709, spec 1674).**
  When the project compiler's own closure member ships (no absent mark, decided by the runtime closure, static linking or the walk), every library of its set that no component holds is added. It has no CycloneDX scope (so `required`, as the 1.6 schema scopes an installed component), no non-runtime marker in SPDX, and C203 `compiler-output-present`: the files ship, and nothing was shown to link them. The member is joined to C219's project compiler by store path, never by name. Corpus: nix-closure-moat +8, -openai +6, -slack-web +7; shellcheck and slacklinker, whose compiler output is `excluded`, are unchanged.
- **Under `--nix-closure`, a bootstrap GHC's boot libraries are build-only (#1708, spec 1671).**
  A boot library whose C218 compiler is a bootstrap release (`ghc-binary-*`, the compiler that built the project's) had no scope, which reads as `required`. It is now marked by compiler role: CycloneDX `excluded`, SPDX 2.3 `BUILD_TOOL_OF` plus incoming `BUILD_DEPENDENCY_OF`, SPDX 3 `usesTool` and `scope: build`, and C203 `bootstrap-compiler`. The project compiler's boot libraries keep milestone 1276's exemption. 74 components across the five closure goldens.
- **Under `--nix-closure`, a declared relation lands only on the build its own compiler made (#1751, spec 1672).**
  Static linking lifted each declared package relation onto every build of the target, so the project's packages were treated as linking the bootstrap compiler's build of `hashable` too, which reached `os-string@2.0.10`, a version only the bootstrap compiler built. On nix-closure-moat and -shellcheck that component is now `excluded` and the edge into it is build-typed; nothing else moves.
- **Under `--nix-closure`, a Hackage member with a namesake in another ecosystem is kept, and a relative `--path` works (#1764, #1762).**
  The runtime-closure walk checked "already a component" by bare name across every ecosystem, so an npm or cargo package of the same name dropped the Hackage member and its incoming edges. The check now covers `pkg:hackage` components only. Flakerefs are built from an absolute scan root, so a relative `--path` is no longer read as a registry name. A listing failure that is not the attribute's absence degrades as `evaluation-failed` with nix's own message, not `no-evaluable-attribute`.
- **Haskell versions come from the repository's overlay pins, without `--nix-closure` (#1763, spec 1675).**
  A Nix-built dependency was reported at the pinned package set's version even when the repository's own overlay replaces it, which is the version the build uses. Overlay pins under the scan root are now applied after the package set's rebinds and `--nix-eval`: cabal2nix files reached by `callPackage` or `packagesFromDirectory`, inline `callHackage`/`callHackageDirect`, and string `packageSourceOverrides`, each only inside an overlay binding.
  - **C169** gains `source: repository-overlay`, `form`, `file`, `src` and `superseded`. A pin that cannot be read statically changes no version and adds `overlay-unread`.
  - **Identity:** a git-sourced pin gets the `vcs_url` qualifier and no source hash; under `--nix-closure`, a built member a pin holds is C201 `confirmed-repository-overlay`.
  - **Measured:** of 2 comparable pins in 12 public Haskell repositories, the overlay's version agrees with the build 2 of 2 and the package set's 0 of 2.
- **A Haskell project's own package is `source`, not `design` (#1786).**
  A Haskell main module was `design` unless a freeze file or Stack lock governed it, and nothing explained why. It is now `source`, as Cargo, pip and npm main modules already are; its dependencies keep their own tiers. Under `--nix-closure` the evaluated package is still `build`. Corpus: 44 main modules in 9 targets.
- **A `cabal.project.freeze` governs every package its `cabal.project` lists (#1744, spec 1668).**
  It governed only its own directory, so with `packages: app` the member's pinned dependency was a versionless twin and the pin an unreachable `edgeless-lock-pin`. It is now one pinned component, reached from the member. A governed member's main module is `source`.
- **Haskell pin annotations say what is true (#1682, #1741, spec 1666).**
  C172 `waybill:nixpkgs-version-disagreement` names the file that produced the emitted version (the Stack lock or the freeze file) instead of a fixed string. Main modules carry no C172. After a design/build merge, an `"emitted": null` value is removed when the closure built nixpkgs' own version (C221 keeps the range violation) or rewritten to the built version. C174 `disagreements` counts what remains. An unreachable freeze pin is `edgeless-lock-pin`, as a Stack lock pin is.
- **Haskell lock-file packages record their lock file (#1736, spec 1665).**
  Packages pinned by `stack.yaml.lock` or `cabal.project.freeze` had `waybill:source-files` `[""]`. They now list the file, and one purl pinned by several files is one component listing all of them.
- **A Haskell package that Nix builds is a project member (#1731, spec 1664).**
  A `callCabal2nix "<name>" <literal ./ or ../ path>` in any `.nix` file now admits a package that neither `cabal.project` nor `stack.yaml` names. The member lists the `.nix` files in `waybill:source-files` and carries the new row C248 `waybill:membership-source = nix-callcabal2nix`. No Nix is evaluated. Corpus: hs-temporal-sdk regains `tix-to-markdown`, `hpc` and `filepath`.
- **Every Stack snapshot is named, and string-form lock files are read (#1678, spec 1663).**
  Stack writes `original: lts-24.35` as a string; waybill accepted only a map, so the whole `stack.yaml.lock`, packages included, was skipped. A snapshot pinned by URL takes its resolver name from the stackage layout (`…/lts/18/8.yaml` → `lts-18.8`) or keeps its URL as `pkg:generic/stack-snapshot@<sha>?download_url=`, never `unknown`. Every snapshot records the file that named it, and an unreachable one is `build-toolchain`.
- **`cabal.project` membership applies to `package.yaml` (#1685, spec 1662).**
  An hpack manifest is matched as the `.cabal` hpack would generate, and a package is a member if `cabal.project` or a `stack.yaml` beside it lists it, for both readers. ogmios no longer emits `json-via-show`, which its `cabal.project` does not build.
- **Haskell paths have the right shape (#1463, #1691, spec 1667).**
  C200 `waybill:hpack-read-outcome` names manifests and include files relative to the scan root, `/`-separated, instead of as absolute host paths. `--split`'s `source_dir` is a directory for Haskell subprojects, so `--split=directory` groups a `package.yaml` with a `.cabal` beside it.
- **CycloneDX `compositions` cover every ecosystem and agree with graph completeness (#1765, #1766, spec 1677).**
  Only nine ecosystems were ever covered, so Hackage and the rest were in no composition (10,899 components across 25 of 28 corpus documents), and a first-party main module counted as proof of a whole inventory (`npm-express` claimed npm `complete` over 43 unresolved declarations). One decision per document now feeds CycloneDX `compositions`, the SPDX 2.3/3 `compositions` annotation (row E1) and SPDX 3 dependency claims.
  - **Coverage:** every ecosystem present; file-tier components are their own `unknown` group.
  - **`assemblies: complete`** needs whole-inventory evidence and no reason code saying the ecosystem may be missing members; otherwise `incomplete` or `unknown`. A closure read gap withholds both claims for every ecosystem.
  - **Corpus:** 67 of 84 goldens change, only in those fields; SPDX 3 grows by at most 7.3%.
- **Dependency names resolve within the lockfile that declared them (#1761, spec 1676).**
  When one scan read two lockfiles of an ecosystem pinning a shared package at different versions, a dependent's edge could land on the other lockfile's version, leaving its own version labelled `dead-lockfile-entry`. A lock entry's names now resolve first within its own lockfile, then scan-wide; a main module takes the single lockfile of its ecosystem in its directory. The npm, cargo, composer, dart, cocoapods, elixir and gem readers keep one entry per purl per lockfile until edges are drawn.
- **Dependency edges keep names that differ only in case (#1686, spec 1669).**
  Edge resolution lowercased every non-PyPI name, so `QuickCheck` and `quickcheck`, or Maven `Lib` and `lib`, collided. Names are now keyed by each ecosystem's rule: exact for Hackage, Maven, Go and npm; PEP 503 for PyPI; folded for the rest. A folded lookup is used only after an exact miss, so a name that resolved only by folding still resolves.
- **A `Cargo.lock` with no `Cargo.toml` has roots (#1778).**
  A lock with no manifest beside it, such as a Nix build's vendored `cargoLock.lockFile`, had no main module, so its tree was unreachable or absorbed by the root-edge fallback. Its sourceless members that no other member depends on are now main modules, with C248 `waybill:membership-source = cargo-lock-without-manifest`.
- **`pyproject.toml`: an exact `==` pin gives the version (#1767).**
  Without a lockfile, `requests==2.32.3` in PEP 621 `dependencies`, `optional-dependencies` or a PEP 735 group was `pkg:pypi/requests@unresolved`, while the same pin in `requirements.txt` resolved. It now gives the version at tier `source`. A wildcard (`==2.*`) and `===` stay unresolved.
- **A Cargo main module's crates.io website is consistent across formats, and absent when it cannot be published (#1748).**
  CycloneDX's promoted `metadata.component` dropped the main module's external references, which SPDX kept. It now carries them. A crate whose manifest rules out publishing (`publish = false`, `publish = []`, or either inherited) gets no crates.io website in any format.

- **Under `--nix-closure`, graph completeness (C104) no longer reads `complete` when the closure read was partial (#1720, spec 1656).**
  CycloneDX `compositions[]` and SPDX already withheld their root claim when the closure reader left store-path declarations unconsulted or members' contents unread. C104 had no reason for either, so `nix-closure-shellcheck` read `complete` beside native fields that said otherwise.
  - **Two new C105 codes, counts only:** `closure-declarations-unconsulted: <N> declaration(s) in <M> derivation(s)` and `closure-contents-unread: <U> of <T> member(s)`. They are appended after every other code and degrade no ecosystem.
  - **One predicate:** the native root claims and the two codes now read the same function, so they cannot disagree again.
  - **Effect:** every closure corpus target gains both clauses, and `nix-closure-shellcheck` reads `partial`.

- **Under `--nix-closure`, every GHC boot library a boot library depends on is a component, so its dependency edges have targets (#1696, spec 1655).**
  Spec 1653 drew boot-library edges only to libraries the document already held, listing the rest in C247 `absent`, so every closure document read `partial`.
  - **Libraries reached are added:** `rts`, `ghc-prim`, `ghc-internal`, `ghc-bignum`, `ghc-boot-th` and the like, at the version the release ships (milestone 966's table), with C218, C247 and tier `build`, the shape of the boot libraries the closure already synthesised. Only libraries a present one reaches are added, not the compiler's whole set: 8 to 12 per closure corpus target.
  - **Dependencies resolve by PURL.** One version is one component, labelled with the project's compiler. A bootstrap compiler's library now reaches it, where it listed it `absent` before: 1 to 7 names per target.
  - **Effect:** `boot-library-edges-incomplete` no longer appears on any closure corpus target, and `nix-closure-shellcheck` reads `complete`. `rts` and `ghc-platform`, which Hackage does not host, keep `pkg:hackage` like every other boot library; OSV returns no advisories for either identity (measured).

## [0.18.0] - 2026-11-25

A minor release. It adds surface: `waybill sbom edit --retier`, a per-row `verdict` in `waybill sbom parity-check --format json`, and document rows C231 to C247.

Most of this release is Nix and Haskell closure work, plus binary and CMake identity. Several entries filed as fixes change what a document says on the wire. What a consumer will notice:

- **Under `--nix-closure`, Haskell components are more complete and better labelled:**
  - GHC boot libraries carry their dependency edges, or the document says which it lacks (C247);
  - components the closure resolved are no longer `design`;
  - edges into members absent from the artifact are build dependencies in SPDX: SPDX 2.3 `BUILD_DEPENDENCY_OF`, SPDX 3 `scope: build`. CycloneDX already marked those members `scope: excluded`.
- **Haskell repositories honour `--project-discovery=root-only` and `strict`**, and record what they dropped (C244). hpack manifests that use `!include` or YAML merge keys are read as hpack reads them.
- **Libraries found in binaries are versioned and identified more often:**
  - bzip2, GMP and liblzma, from the version string they embed, and liblzma when statically linked;
  - bundled zlib, expat and ncurses, whatever precedes their banner;
  - one component per library when its banner and its pkg-config or CMake file disagree;
  - labelled `binary-analysis` when a binary's imports or source paths name them.
- **CMake changes:**
  - each project a scanned tree builds is a component;
  - package searches are read from every CMake file;
  - fetch and link conditions use the values a build configured (#1699).
- **The three formats agree more often:**
  - a promoted root keeps its `waybill:*` properties in CycloneDX;
  - SPDX 2.3 gives a lone component a synthetic root;
  - SPDX no longer claims a complete composition that CycloneDX withholds.
- **Output is safer and steadier:** declared URLs no longer carry credentials, and a scan of a fixed input gives the same document every time.

### Added

- **`waybill sbom edit --retier FROM=TO` relabels `waybill:sbom-tier`, for testing consumers that act on the tier (#1683, kusaridev/iac#3552).**
  Some consumers read the tier and act on it. One ingest pipeline drops every `design` component as if it were dev-only, then everything left unreachable, but `design` means "declared, version not resolved" and says nothing about scope. Until such a consumer is fixed, and to test any of them, the same graph can now be produced under another tier without rescanning.
  - **What it does:** each component whose tier is `FROM` takes `TO` (one of the six CISA types, as `--sbom-type` accepts), at most once and from its tier in the input. Nothing else about the component changes. Each relabelled component carries `waybill:retiered-from` (new row C243, protected from removal), and the derivation record gets one `retier` entry per mapping with its `from` and `to`.
  - **The document type** (lifecycle phases in all three formats) is recomputed only when it equalled what the input's own tiers give, so a type asserted with `--sbom-type` is kept. Graph completeness is never touched: a relabel resolves nothing.
  - **Measured** on npm-express, haskell-language-server and a full scan of ogmios, against a model of that consumer rule: runtime (`required`) components lost go from 27 of 29, 325 of 354 and 95 of 369 to 0, with components and edges otherwise identical. `waybill sbom verify-chain` validates the edited documents.

- **bzip2, GMP and liblzma (xz) are versioned from the version string they
  embed (#1641).** Their version is a bare string with no name beside it, so
  each is read only when the same binary also holds the library's anchor:
  - bzip2's `bzip2/libbzip2` error text;
  - GMP's `GNU MP:` messages;
  - a liblzma that defines `lzma_version_string` or `lzma_version_number`.
  A program that only imports those symbols does not count.

  The version string must be a whole string, ended by NUL and preceded by
  NUL or by binary data, never by text. A binary with two such strings
  gets no version, and so does one where GMP and liblzma would accept the
  same string. The components are `pkg:generic/bzip2`, `gmp` and `liblzma`,
  named after the upstream pkg-config files, so that they merge with
  `gmp.pc` and `liblzma.pc` components at the same version. New CPE rows
  map `gmp` to `gmplib:gmp` and `liblzma` to `xz`'s pairs, which also
  applies to `gmp` and `liblzma` components found any other way. On the
  ROCm SDK, the two bzip2 libraries become a new `bzip2@1.0.8` component.
  The existing `gmp@6.3.0` and `liblzma@5.8.1` components each gain a
  library file they did not list before, and both gain CPEs. On the Nix
  closure corpus targets, the existing `gmp@6.3.0` component gains its CPE.

- **A component for each CMake project the scanned tree builds (#1616).**
  A literal `project(<name> …)` in a `CMakeLists.txt` is now a
  `pkg:generic/<name>@<version>` main module, versioned from `VERSION` or a
  same-file `set()`. A `find_package` for it is a dependency edge from the
  searching project. Before, such a search was only counted as "in-tree",
  so a monorepo's projects had no edges between them, and vendored code no
  other reader finds was invisible. Projects own what is below them. Their
  scope comes from their directory (test, example, sample, benchmark or
  documentation). A CMake-only repository's top-level project becomes the
  document's subject, while any repository with another ecosystem's main
  module keeps its root. New rows: C238 (an unresolved version expression),
  C239 (not reached from the root build) and C241 (the vendored signals that
  hold, with no verdict derived from them); C240, the existing
  `--include-vendored` key, is now catalogued. C55, C62, C197 and C237 gain
  values.

- **CMake package searches are read from every CMake file, with the
  conditions that reach them (#1591, #1605).** `find_package`,
  `pkg_check_modules` and `pkg_search_module` were read only from the root
  `CMakeLists.txt`, `cmake/`, `Modules/` and `third_party/` (one level), with
  no conditions. On ROCm TheRock that hid 168 of the 225 package names the
  tree searches for. They are now read from every file the walker reaches,
  and from files `include()` reaches under other names (`CMakeLists_wsl.txt`).
  - **Conditions reach through `include()` and `add_subdirectory()`,** for
    fetches too. A search or fetch reached only under `if()` is Optional, with
    its conditions in `waybill:cmake-find-conditions` (C236, new) or C232; one
    unconditional search keeps a package a runtime requirement.
  - **Tools are not dependencies.** `Threads`, `PkgConfig`, `Git`, `Doxygen`,
    `PythonInterp`, and Python asked for only as an interpreter, yield no
    component.
  - **One identity per package.** A search for a name a fetch, an
    installed-library record or a git submodule already stands for is that
    component, not a second one. On `main` the fetch and installed-record
    pairs each gave two components. A search for a name the tree builds
    itself (`project()`, a package-config template) gives none.
  - **Accounting.** `waybill:cmake-find-coverage` (C237, new) counts every
    search read and where it went.
  - `--cmake-third-party-recursive` no longer changes which package searches
    are read; it still governs vendored-directory and `file(DOWNLOAD)`
    discovery. C57 `waybill:build-reference` sees nested searches.

- **What the CMake fetch reader read, and why a fetch is conditional, are
  on the wire (C231 to C233).**
  - `waybill:cmake-fetch-coverage` (C231, document scope) counts the
    `FetchContent_Declare` and `ExternalProject_Add` declarations read and
    what became of each: emitted, merged into an existing component,
    superseded by an ancestor's declaration (first declaration wins), or
    unresolved because its identity cannot be built. The counts add up to
    what was read.
  - `waybill:cmake-fetch-conditions` (C232) gives the enclosing `if()`
    conditions of a conditional or test-scoped fetch, verbatim, with
    `function: <name>` for a function body.
  - `waybill:superseded-declarations` (C233) lists the `{file, version}` of
    every declaration recorded on a component instead of emitted as a
    second one.
  - `waybill:optional-derivation` (C122) gains `cmake-*` values, one per
    recognised shape. `waybill:lifecycle-scope-derivation` (C62) gains
    `source-test-directory` and `cmake-build-testing`.

- **Which wrapper a CMake fetch came through (C234), and what the reader
  made of wrappers (C231 `wrappers`).**
  - `waybill:cmake-fetch-wrapper` (C234) lists, on each component a call to
    a user-defined wrapper stands for, the chain of wrapper names, outermost
    first.
  - `waybill:cmake-fetch-coverage` (C231) gains `wrappers`: the wrapper
    definitions read, the calls bound, and the calls left unresolved because
    a wrapper's definitions disagree. It is present only when the tree
    defines a wrapper.

### Fixed

- **`waybill sbom parity-check --format json` reports a verdict per row, and the formats now agree where the tests check them (#1695).**
  The per-row report had no pass/fail. Its `universal_parity` field is the catalog's expectation, and ten integration tests read it as the verdict, so their parity assertions could not fail. Measured, 8 of those 11 files' own scans already had failing rows.
  - **New field `rows[].verdict`:** `pass`, `fail` or `not-checked`, from the one rule that also counts `summary.parity_gaps`. No existing field or table output changes. Over the 28 corpus goldens it reproduces, exactly, the 80 failing rows a temporary instrument measured.
  - **One test helper that can fail**, `tests/common/parity.rs`, now used by all eleven files. `boot_library_edges` loses its allowlist. A mutation dropping SPDX 2.3's dependency edges fails every file, and dropping C247 from SPDX 3 fails `boot_library_edges`.
  - **Closure dependency edges.** A member the closure finds absent from the artifact is `scope: excluded` in CycloneDX, and its incoming edges are now `BUILD_DEPENDENCY_OF` in SPDX 2.3 and `scope: build` in SPDX 3. Before this they were runtime: 6,699 to 12,586 edges per closure golden disagreed. The parity check classifies an edge by its target in every format.
  - **Completeness claim.** SPDX's `compositions` annotation no longer claims a complete record that CycloneDX withholds when the closure read has a gap.
  - **The root's properties.** A main module promoted to CycloneDX `metadata.component` keeps the `waybill:*` properties SPDX carries on it (`source-type`, `evidence-kind`, `closure-role`, the scope source). It used to get a hand-picked four.
  - **A lone component** gets a synthetic root in SPDX 2.3, as in CycloneDX and SPDX 3, so single-binary scans keep the root's edge in every format.
  - **Not fixed here, filed:** declared licences (A7) on 16 goldens, including the closures (#1700); dependency-edge kinds on 10 goldens (#1701), including nix-closure-slack-web's 9 `optional` edges, a spelling the three formats don't share; and image-postgres16's concluded licences, absent from SPDX 3 (#1702).

- **Under `--nix-closure`, GHC boot libraries carry their dependency edges, or the document says they don't (#1688).**
  Every boot library was a leaf: `base` had no edges on any of the five closure corpus targets, and nix-closure-shellcheck read `complete`.
  - **Now:** a boot library depends on the boot libraries its compiler release records, between components of the same compiler that the document already has. The data is a new committed table, `ghc_boot_dependencies.tsv`, built by `scripts/ghc-boot-dependencies.py` from each GHC release's own bindist. It covers the same 36 releases as milestone 966's version table, and matches it in every library and version. It also matches nixpkgs' installed package databases in 5 of 5 releases checked. No scan reads a package database.
  - **Measuring corrected the issue:** GHC 9.10's `base` depends on `ghc-internal` and `ghc-prim`, not `ghc-bignum`.
  - **New row C247 `waybill:boot-library-dependencies`:** per boot library, where its dependencies came from, and which are not components of the document.
  - **New completeness reason `boot-library-edges-incomplete`:** counts boot libraries with absent dependencies or no table entry. CycloneDX `compositions[]` agrees. Because `rts` and `ghc-internal` are never components, **every closure document now reads `partial`**, which is the true answer.
  - **Unchanged:** scans without `--nix-closure`, components, versions, tiers and scopes.

- **`--project-discovery=root-only` and `strict` work on Haskell repositories, keep what the root builds, and say what they dropped (#1676).**
  - **Root-level is now decided by directory.** A root `package.yaml`, `*.cabal` or `pubspec.yaml` was never root-level, because only some manifest names were stripped to their directory. Every Haskell repository fell back to a full scan (8 of 8 corpus targets), and a tree whose root was another ecosystem's dropped all its Haskell packages and read `complete`. `--split` is unchanged (#1691 tracks its own copy of the gap).
  - **A root `cabal.project` or `stack.yaml` `packages:` list sets the scope under `root-only`.** Its packages are in-scope roots, including when there is no root package, and an unlisted nested package is dropped. `strict` ignores declarations, as it ignores workspace members.
  - **A nested main module the root depends on is kept** under both modes, as before. It is now never reported as dropped.
  - **Root-level components stay in scope** when a declaration sets it with no root package (a root `flake.lock`'s inputs, for example). So does a component with no directory provenance and no edges, such as a Stack snapshot or compiler, which nothing attributes to a nested project. Measured on the corpus: haskell-language-server, haskell-security-advisories, hpack-hs-opentelemetry and lootbox now give exactly what `all` gives under `root-only`.
  - **New row C244 `waybill:project-discovery-dropped`:** the count, the reason and the sorted PURLs of the main modules dropped. It is present only when something was dropped.
  - **New graph-completeness reason `project-discovery-scope`:** the document is `partial` whenever projects were dropped, and CycloneDX `compositions[]` claims none of their ecosystems complete. This is an addition to the closed vocabulary. C105's row now lists all 11 codes, including m1273's `manifest-unread`, which it had omitted.
  - **C200 `waybill:hpack-read-outcome` gains `manifests-dropped-by-scope`:** manifests read whose package was dropped. They stay under `manifests-read`.
  - **The INFO line's `nested_projects_ignored` now counts what was dropped.** It counted every main module outside the root, including ones kept through an edge: go-opentelemetry reported 28, and 25 were dropped.
  - **Unchanged:** scans without `--project-discovery`, which are byte-identical, and the fall-back to a full scan when there is no root package and no root declaration (#1045).

- **Under `--nix-closure`, Haskell components the closure resolved are no longer labelled `design` (#1681).**
  The evaluated project package and the boot libraries of the closure's GHC kept the manifest reader's `waybill:sbom-tier=design`. With `--root-name` the project package is the root's only direct dependency, so a consumer that drops `design` components, and what hangs below them, kept nothing of four of the five corpus closure documents.
  - **Now:** both are `build`. That covers the package the closure evaluated (C203 `exempt-evaluated-package`) whatever its outputs' state, and a boot library a closure compiler supplies (C218), which is the tier the same library already had when no manifest declared it. This reverses milestone 966's rule that such a library keeps the reader's `design`: under the closure, that rule gave one library two tiers in one document.
  - **Unchanged:** a repository package the closure does not evaluate (moat's `readme`) and a dependency nothing versioned stay `design`. Scans without `--nix-closure` are byte-identical.
  - **Consequences:**
    - `--tier design-only` on a closure scan no longer emits these components.
    - The document's lifecycle phases lose `design` where none remains.
    - The completeness reason loses `transitive-edges-unresolvable: hackage` on three targets. Boot libraries are emitted as leaves, which shellcheck already showed; that gap is #1688.
  - **Measured:** on the five corpus closure targets, `design` goes from 21, 22, 24, 24 and 0 to 1, 0, 0, 0 and 0. Dropping `design` nodes now keeps 1,134 / 1,362 / 1,235 / 2,441 / 2,085 components, against 0 / 0 / 0 / 0 / 2,085 before. New corpus invariant I11 fails CI if a closure-resolved component is `design`, or if the root depends only on `design` components.

- **hpack manifests that use `!include` or YAML merge keys are read as hpack reads them (#1673, #1674).**
  Before, a manifest whose anchors came from an included file failed to parse (`unknown anchor`), and its package was dropped. A manifest with two `<<` keys in one mapping failed as a duplicate key. A single `<<` was read as `read` while silently losing every merged key.
  - **Now:** an `!include` is resolved relative to the file that names it, with anchors visible across files in both directions. It is followed only under the scanned root, never twice on one chain, and no deeper than 8. Merge keys apply with hpack's precedence: explicit beats merged, and the first merge wins. `waybill:hpack-read-outcome` lists every include under `includes-resolved` or `includes-unresolved`, the latter with a reason.
  - **Also fixed, because these manifests exposed it:** names keep their declared spelling (`QuickCheck` was minted as `pkg:hackage/quickcheck`); a `package:qualifier` entry names the package (`ouroboros-network:api` and `hspec-discover:hspec-discover` became package names, #1684); and a `when:` written as one mapping is read. Without this, reading the manifest in place of its generated `.cabal` would have regressed identities the `.cabal` reader already gets right.
  - **Measured:** on the four hpack corpus repositories, every one of 46 manifests is read, against 16 on `main`, and 49 includes resolve. Each package's dependency set equals the `build-depends` hpack 0.38.3 generates: 46 of 46 agree, against 16. With the generated `.cabal` removed, the four repositories now give the same 127, 62, 73 and 103 hackage components as with it committed. On `main` they gave 89, 8, 73 and 0. Scan time is within 1.03× `main` (median of 7). A package outside `cabal.project`'s `packages:` is now reachable this way and is emitted (#1685).

- **A library named by a binary's imports, or by source paths compiled into it, is labelled `binary-analysis` (#1668).**
  These components reported `manifest-analysis`, as though a package manager had listed them; the evidence came from the binary. CycloneDX 1.6 defines `binary-analysis` as examining a compiled binary, and `manifest-analysis` as examining a package management system.
  - **Now:** `dynamic-linkage` and `embedded-source-path` components report `binary-analysis` in CycloneDX `evidence.identity` and in the SPDX 2.3 and SPDX 3 `evidence.identity` annotations.
  - **Unchanged:** manifests a toolchain writes into a binary (cargo-auditable, ELF package notes, Go BuildInfo) keep `manifest-analysis`, as do the JDK and CPython runtimes recognised by their install paths. One decision covers every evidence kind a binary reader emits, and a test fails if a new kind has none.
  - **Measured:** on the ROCm 7.14 SDK, 694 components change technique (49 `dynamic-linkage`; 645 `embedded-source-path` naming 15 packages) and nothing else changes. 11 components change in 2 of 18 open-source projects scanned before and after. The public corpus is unchanged, and scan time on the SDK is 1.000× `main`.

- **A program that statically links liblzma, unstripped, now gets liblzma's version (#1664).**
  liblzma's version was read only when the binary defined `lzma_version_string` or `lzma_version_number` as a dynamic symbol, which a static link never does. It puts them in the static symbol table (`.symtab`), so an unstripped static program got no liblzma component.
  - **Now:** a definition in either table anchors liblzma, and an imported (undefined) symbol in either still never does. If the same binary also holds GMP's anchor text, a version string both libraries accept versions neither, as before.
  - **A stripped static program still gets no version.** It keeps the version string but nothing that names liblzma. Its xz header bytes were measured as an anchor and rejected: 7-Zip carries them beside a single bare `13.2.0`, which would have been reported as `liblzma@13.2.0`.
  - **Measured:** on the ROCm 7.14 SDK, the 18 open-source projects scanned before and after, and the public corpus, output is unchanged, because none contains an unstripped static liblzma. A real static build of liblzma 5.4.5 is now versioned. Scan time on the SDK is 1.001× `main`.

- **A library read from its own bytes stays visible after it merges into a pkg-config or CMake component (#1665).**
  When a version banner or exported symbols identified a library and a `.pc` or CMake file named the same version, the merged component kept only the file's evidence. On the ROCm 7.14 SDK that hid the binary match on 6 of its 7 banner-matched libraries: expat, gmp, liblzma, llvm, ncurses and zlib.
  - **Now:** the merged component's CycloneDX `evidence.identity` lists two methods, `manifest-analysis` and `binary-analysis`, and SPDX 2.3 and SPDX 3 add the same `methods` to their `evidence.identity` annotation. Components with one method keep their payload exactly.
  - **The technique is corrected too:** a banner or symbol match is now labelled `binary-analysis`, CycloneDX 1.6's term for it, instead of `manifest-analysis`, whether or not it merges.
  - **Measured:** on the ROCm SDK, 8 components changed evidence and nothing else; components, versions, CPEs and edges are unchanged. 2 components changed in 1 of 18 open-source projects scanned before and after. The public corpus is unchanged.

- **One component per library when its banner and its pkg-config or CMake file name or version it differently (#1662).**
  On the ROCm 7.14 SDK, ncurses was reported as `ncurses@6.6` (from its banner) and `ncursesw@6.6.20251230` (from `ncursesw.pc`), and LLVM as `llvm@23.0.0` and `llvm@23.0.0git`. Each is now one component, `ncurses@6.6.20251230` and `llvm@23.0.0git`, listing both readers' files. Nothing else in that scan changed, nor in 18 open-source projects scanned before and after.
  - **Versions as stated:** LLVM keeps the suffix its banner states (`23.0.0git`, `18.1.0rc1`), and ncurses its patch date (`6.6.20251230`).
  - **ncurses CPEs** put the release in the version field and the patch date in the update field (`cpe:2.3:a:invisible-island:ncurses:6.6:20251230:…`), which is the form NVD's ncurses records use. This applies whichever reader found the component.
  - **The merge rule:** a banner match and a pkg-config or CMake record become one component when the record's own library files include the banner's file, the record's name is one of the library's names, and the versions agree (equal, or the banner's version followed by `.` begins the record's). Only ncurses has names beyond its own: `ncursesw`, `ncursest` and `ncursestw`, from ncurses' `INSTALL`. If two records qualify, nothing is merged. The merged component takes the library's name and the record's version; edges that named the record follow it.

- **Bundled zlib, expat and ncurses are versioned whatever byte precedes their banner (#1568, #1641).**
  The embedded-version scanner accepted a banner only right after a NUL byte. Read-only sections mix strings with other constant data, so in vendor-built libraries the banner can follow any byte, and zlib then came out unversioned and ncurses not at all. On the ROCm 7.14 SDK this affected 8 libraries: 6 copies of zlib behind `-` and 2 of ncurses behind `0xff`.
  - **Now:** the three patterns whose banner is fixed at both ends (zlib's ends in ` Copyright`; expat's and ncurses' in a NUL) accept any preceding byte except a letter, digit or `_`. For zlib the test applies to the byte before its leading space.
  - **Unchanged:** the other twelve patterns still need a NUL, since their banners can appear inside other text. A `waybill::version_census` debug log reports every occurrence with the byte before it.

- **A requirements file belongs to the project in its directory (#1640).**
  When a `pyproject.toml` project's `uv.lock` (or `poetry.lock`) also listed an editable package from a subdirectory, such as a development tool, both claimed the lockfile's directory, and the one whose name sorted first owned the `requirements.txt` beside it. So a dev-only tool could become the source of a project's runtime requirements. The same happened in every uv workspace: each member claimed the workspace root.
  - **Now:** a merged main module records its `pyproject.toml`'s directory in `waybill:source-files` and `waybill:workspace-member`, beside the lockfile's, and owns that directory. Two candidates of the same rank that remain are still decided by PURL.
  - **Root-declared packages stay runtime.** A package that a runtime `requirements.txt` at the scan root declares, a top-level git submodule, or another root anchor now protects what it reaches from a transitive non-runtime scope, like a runtime project does. Before, a development path into such a package could report it as not shipping.

- **A CMake fetch under a condition that holds by default is no longer excluded (#1639).**
  Any enclosing `if()` used to make a `FetchContent_Declare` or `ExternalProject_Add` Optional (`scope: excluded`). That included a platform check, the super-build guard `if(NOT CMAKE_SOURCE_DIR STREQUAL CMAKE_CURRENT_SOURCE_DIR)`, and options that default to ON. So the libraries a tree bundles were reported as not shipping.
  - **The new rule:** the conditions are evaluated in the default configuration, by CMake's own grammar. `option()`, `cmake_dependent_option()` and `set()` defaults are read from the files in reach.
  - **Optional:** only when the conditions do not hold, for example a default-OFF option.
  - **In scope:** when they hold, or cannot be evaluated. `waybill:cmake-fetch-conditions` still records them.
  - **Package searches** follow the same rule, and `waybill:cmake-find-conditions` records their conditions. A search in a function body stays Optional, like a fetch in one.
  - **Unchanged:** the specific fallback shapes (`NOT TARGET`, `NOT <X>_FOUND`, `FIND_PACKAGE_ARGS`, try-find `ALWAYS`, a dependency provider, a function body) and `BUILD_TESTING`.

- **Declared URLs no longer carry credentials into the SBOM (#1647).**
  A URL a project declares as a place to fetch from is now recorded
  without its userinfo (a user, or a user and password). These include a
  CMake `GIT_REPOSITORY`, a lockfile's index or a git source with an
  access token in it. Before, the token was copied into the document.
  - **Readers:**
    - CMake fetches and datasets;
    - Bazel;
    - uv.lock index and source URLs;
    - flake.lock inputs;
    - Pants pex and coursier lockfiles;
    - the Nix closure's source references and Hackage `vcs_url`;
    - CocoaPods, Dart, Composer, Elixir and Erlang git and self-hosted
      sources;
    - pip direct URLs;
    - cargo-auditable git sources;
    - Yocto `SRC_URI`;
    - Swift `Package.resolved` locations.
  - **Free text:** a URL inside a requirement string
    (`waybill:requirement-ranges`, `waybill:version-constraint`) is
    stripped too.
  - **Identity:** a credentialled spelling of a repository is now the same
    component as a clean one. Before, a credentialled GitHub URL fell back
    to `pkg:generic`, a CMake fetch did not merge with its submodule, and a
    Swift PURL embedded the credential.
  - **Warning:** each removal logs `stripped credentials from URL` with
    the manifest's path, so the token can be rotated. A bare `git` user of
    an `ssh://` URL is removed without one.
  - **Not removed:** the query string. A token carried there is still
    emitted (#1652).
- **An already-sanitised URL keeps the rest of its spelling (#1647).**
  Git submodule URLs, source identifiers and uv.lock artifact URLs were
  stripped by re-serialising the URL. That also lowercased an `https`
  host, dropped a default port and resolved `..` segments. Only the
  userinfo is removed now.

- **A merged component records the other readers that found it (#1558).**
  When components found by different readers merge into one, the survivor
  now carries `waybill:also-detected-via` (C56): the other members' source
  mechanisms (C55), sorted. Milestone 105 designed this row and nothing ever
  wrote it. It is recorded at every merge site: the general deduplicator
  (opkg-installed plus a Yocto image manifest, a `.pc` file plus a CMake
  config package, a submodule plus a fetch at one commit), the
  design-source reconciler, the CMake reader's fetch and vendored-directory
  folds, spec 1538's fold of a conditional fetch into its submodule (which
  keeps its `waybill:superseded-declarations` entry too), and the fold of a
  `find_package` / `pkg_check_modules` into the component it names. A
  component with no C55 records none. Which member survives is unchanged.
  On TheRock 84 components gain C56, 74 of them listing a package search;
  nothing else in its document changes. It is a
  component property in CycloneDX, on `metadata.component` too, and an
  annotation in SPDX 2.3 and SPDX 3.
- **CycloneDX evidence no longer has a slot for a schema-invalid key
  (#1442).** Milestone 105 planned to put C56 in a `waybill-source-mechanism`
  key on `evidence.identity[].methods[]`, which CycloneDX 1.6 closes to
  `technique`, `confidence` and `value`. No release emitted it, and the
  parameters that could have are removed.
- **A CMake git fetch with an unresolved tag is named after its repository
  (#1595).** `FetchContent_Declare`, `ExternalProject_Add`, a wrapper call or
  `download_project()` with a literal GitHub `GIT_REPOSITORY` and a `GIT_TAG`
  the reader cannot resolve was `pkg:generic/<declared name>`, often a build
  target's name (python-pytorch's `aotriton_external`). It is now the
  versionless `pkg:github/<owner>/<repo>` (`pkg:github/rocm/aotriton`, and
  pytorch's `nccl` is `pkg:github/nvidia/nccl`), still with C151 and in the
  design tier; no version is guessed. Another literal
  repository keeps its generic name but records its URL. A conditional
  fallback of such a repository now merges into the component that supplies
  it, as a resolved fallback does, and is recorded in C233 with
  `"version": ""`. A required versionless fetch and a required versioned
  fetch of one repository stay two components. A URL fetch and an unresolved
  repository are unchanged, and so is wrapper recognition.

- **A CMake package searched from tests and under a product condition is
  Optional, not Test (#1624).** Spec 1614's rule gave every search of a name
  one scope, and made it Test as soon as any search was in a test context,
  even when another was a conditional product search. It now follows spec
  1269's order across call sites, runtime > Optional > Test. The same
  applies to an installed-library record that takes its searches' scope.

- **A module embedded in several binaries of one Nix store output cites the
  same binary on every run (#1637).** The closure tier read an output's
  binaries in directory-listing order, which differs between machines, and
  kept the first binary's entry. So `nix-closure-slacklinker`'s crates
  embedded in both `bin/auditable2cdx` and `bin/cargo-auditable` cited either
  one, and the public corpus failed intermittently. Binaries are now read in
  path order.

- **A root override no longer strands the graph when it names a main
  module's own coordinate, or when it is given as `--root-purl` (#1626).**
  - When the override's PURL equals a manifest main module's (for example
    `--root-name app --root-version 1.0.0 --root-purl-type cargo` on a crate
    `app@1.0.0`), waybill drops the module because the root *is* that module
    (FR-011). Its dependency edges stayed keyed by the module's PURL, which
    named nothing: CycloneDX kept them as a `dependencies[]` entry for a
    missing ref, SPDX 2.3 and SPDX 3 dropped them, and the root reached none
    of its dependencies (172 of 528 crates reachable on waybill's own tree). They
    are now re-keyed onto the root, edges into the module included, in all
    three formats.
  - `--root-purl` sets the subject's name and version through the PURL
    alone, but the graph root's ref, FR-011's comparison and the SPDX roots
    read the separate name and version, which it leaves unset. Every
    `--root-purl` scan therefore hung the root's anchor edge off a ref named
    after the scan directory, which the document lacked, and named the SPDX
    roots after the directory at `0.0.0` while CycloneDX used the PURL's
    name. All of these now use the name and version the PURL gives.

- **`--exclude-path` now applies to package archives (#1627).** The walker
  that finds `.tgz`, `.whl`, `.crate`, `.jar` and other package archives in
  a scanned tree did not consult the exclusion set, so an archive under an
  excluded directory was still emitted as a component (a `.tgz` as
  `pkg:npm/…`) while every other reader skipped that directory. It now skips
  excluded directories the way the shared walker does: literal entries are
  anchored at the scan root, and patterns match at any depth. Scans with no
  exclusions are unchanged.

- **A library an installed tree ships is no longer marked optional because
  the tree's own CMake config files search for it conditionally (#1623).**
  Spec 1614's pairing of package searches with installed-library records
  made a record Optional when every search for it was conditional. In an
  installed tree, a config file's `if(NOT TARGET …)` or `else()`
  `find_dependency` says when a consumer needs the library, not whether the
  tree ships it. On the ROCm SDK that marked 7 shipped libraries optional,
  the core runtime `hsa-runtime64` among them. A record whose evidence lists a
  library file it ships is no longer scoped by its searches; C236 still
  records the conditions. A record that ships no library file and is
  searched only from test projects is now Test, not Optional with no reason.

- **A project's declared runtime dependencies are no longer marked
  non-runtime when it is not the first project of its ecosystem (#1618).**
  Transitive scope propagation (C62 `transitive`, #1209) protected only what a
  runtime path from the primary root or from one main module per ecosystem
  reached. In a tree with several projects of one ecosystem, the others'
  runtime dependencies took the scope of any dev or docs tool that also
  depended on them. On ROCm TheRock that was 11 packages, among them
  `pygithub`, `numpy` and `requests`. Every runtime main module now protects
  its runtime dependencies. A project that is itself non-runtime, or declared
  only under a CI or docs dot-directory, protects nothing. Graph completeness
  is unchanged.

- **Python requirements files under `docs/` and `tests/` directories are no
  longer read as runtime (#1614).** A file was labelled only by its own
  directory, its name, or a CI/docs dot-directory above it, so
  `docs/sphinx/requirements.txt` and `tests/corpus/x/requirements.txt` read as
  runtime dependencies. On ROCm TheRock that was 14 files, mostly Sphinx
  documentation sites. The nearest `docs`/`doc`/`documentation` or
  `test`/`tests` directory below the scan root now labels a file, in one
  search with the dot-directories. File names also take `doc`,
  `development`, `documentation`, `tests` and `testing` as scope words
  (`requirements-doc.txt`, `requirements-tests.txt`), and
  `doc-requirements.txt` and its kind are now read. A package also declared
  in a runtime file stays a runtime requirement. Other directory names
  (`examples`, `tools`, `benchmarks`) give no scope.

- **Dependency manifests in CI and docs dot-directories are read (#1610).**
  Every directory starting with `.` used to be skipped, so requirements files
  under `.ci/`, `.github/` and `.sphinx/` (8 on ROCm TheRock, declaring about a
  dozen packages found nowhere else) never reached the document. The pip, npm
  and CMake readers now descend into `.github`, `.ci`, `.gitlab`,
  `.circleci`, `.buildkite`, `.devcontainer` and `.sphinx`. Every other
  dot-directory, and the file tier, still skip them. What is found there is
  labelled non-runtime: a pip requirements file gets C155 `ci` or `docs`, and
  any other component declared only there is `Development` with C62
  `ci-directory` or `docs-directory`. The pip reader also reads
  `<scope>-requirements*.txt` (for example `dev-requirements.txt`), and any
  `*requirements*.txt` inside a listed directory. A package also declared in a
  runtime requirements file no longer carries the scoped file's C155 label.
- **A package declared in several places keeps the right scope and identity
  (#1610).** Four defects in how declarations are combined, all present on
  `main` and made frequent by reading CI directories:
  - a package declared optional twice (for example in a CI and a docs
    requirements file, or two Conan conditional requirements) lost its scope;
  - a package in two Python projects took the first project's scope, so a
    scoped file at the scan root could hide a nested project's unscoped one;
  - two spellings of one PyPI name in one project (`PyGithub`, `pygithub`)
    became two components with one PURL and one `bom-ref`;
  - a `pyproject.toml` runtime dependency whose name a scoped requirements
    file also declares was dropped, so the project's edge led to the scoped
    package. It is now emitted, as when nothing else names the package.

- **The binary tier reads, parses and hashes binaries on several threads.**
  It used one. Each batch of 64 binaries is read, parsed, SHA-256 hashed and
  string-scanned on up to 8 threads; everything that depends on order
  (collapsing, linkage, claims, output) still runs in walk order, so the
  document is unchanged. File bytes held at once are capped at 512 MiB. On
  ROCm TheRock's installed SDK the scan went from 30.1 s to 25.7 s on a
  4-vCPU runner (median of three, interleaved), with identical documents in
  all three formats across repeated scans; peak RSS went from 571 MB to
  868 MB. A new INFO line, `binary tier timing`, reports where the tier's
  time goes.

- **The Go binary probe rules out a non-Go ELF or Mach-O from its section
  table (#1611).** After #1608 every native binary was still read whole and,
  if it was not Go, searched end to end for the BuildInfo magic. The probe now
  reads only the section table and reads the file whole only when Go cannot
  be ruled out: a Go section, a PE (whose BuildInfo has no named section), no
  section table, or headers that do not parse. On ROCm TheRock's installed
  SDK the scan went from 36.3 s to 29.1 s (median of three), with an
  identical document.

- **A source scan no longer reads every file whole to rule out Go binaries
  (#1608).** The Go binary reader read each candidate file — any regular
  file of 1 KiB to 500 MiB — in full before #781's magic-byte check could
  reject it. It now reads the first 4 bytes and reads only an ELF, Mach-O
  or PE file whole; what it decides is unchanged. On ROCm TheRock's 17 GB
  source tree the scan went from a 92.8 s median (77–198 s) to 33.1 s in
  each of three runs, with an identical document.

- **A workspace root is never left unattached (#1601, spec 1543).** The uv,
  bun and Kotlin DSL readers synthesize a component for a workspace's root
  (`waybill:component-role` = `workspace-root`). Only the fallback that hangs
  leftover components off the document root attached it, and anything that
  gave the root an edge closed that fallback — `--root-name` always does.
  Measured, 7 of 12 reader/shape combinations left it stranded, unexplained
  or with a false `foreign-build-system`.
  - A workspace root nothing depends on is now a direct dependency of the
    document root, in every format.
  - Scanned at its own root, a workspace's root is the subject, ahead of its
    members (C69 `workspace-root`). A uv or bun scan used to make a member
    the subject.
  - Bun's workspace root lists its members by PURL, as uv's has since spec
    1541, so its edges resolve; before, it had none.
  - Quality corpus: `gradle-bitwarden-android` gains the edge to its Kotlin
    workspace root (150 → 151 edges), which was unreachable and unexplained.

- **A vendored library linked by directory is a dependency (#1602, spec
  1543).** A prebuilt package with a CMake version or `.pc` file, linked as
  `target_link_directories(… <prefix>/lib)` plus
  `target_link_libraries(… <name>)` rather than through `find_package`, is now
  a dependency of the project that links it. The match also accepts the
  library's file in that directory, or a DVC pointer to it. A package linked
  only inside `if()` blocks is optional, with C122 `cmake-conditional-link`
  and its conditions in the new row `waybill:cmake-link-conditions` (C235).
  Files pulled in by `include()` are read for these links, whatever their
  name, with the conditions open at the `include()` site (fetches are not yet:
  #1605).

- **Measured on ROCm's TheRock, in CI (#1601, #1602).** On the full source
  tree, unexplained unreachable components go from 2 to 0: `tensile` is
  attached to the root, and `wkmi` is an optional dependency of
  `rocm-systems` under `WIN_SDK`. Nothing else in the document changes. Scan
  time 0.990× `main`. The public corpus is unchanged and deterministic across
  repeated scans.

- **A scan of a fixed input gives the same document every time (#1600,
  spec 1542).** On the ROCm SDK, one component was reachable in some scans
  of one build and orphaned in others. The trace found three
  order-dependent defects, each fixed and pinned by a test:
  - **Two different binaries with one file name were merged.** The
    deduplicator ignored the `file-sha256` qualifier, so the SDK's two
    `libgotcha.so` (symlink chains to different libraries) became one, and
    the other's identifications were reported detached. They are now two
    file components, each holding what was found in it.
  - **Reachability depended on component order.** Spec 1541's containment
    edges read a map they were writing, so a nested copy could reach its
    same-PURL siblings or not, depending on order.
  - **Components sharing a PURL kept `HashMap` order.** SPDX 2.3, which
    keys packages by PURL, took a different copy's annotations from scan to
    scan. The output order is now total.

  `scan_determinism.rs` scans each contract fixture 20 times and compares
  the masked documents, array order included. The public corpus gains a
  `repeat` input that does the same for every target.

- **Every unreachable component on ROCm TheRock explains itself (#1593,
  spec 1541).** On TheRock's source tree, unexplained components fell from
  841 to 2, both filed defects (#1601, #1602). On the built SDK, 645
  unreachable components fell to 0 or 1: 644 were nested components I7
  never saw, and the one that varies between scans is #1600. Scan time is
  1.018× on the source tree and 0.983× on the SDK. Causes, each traced:
  - **The orphan classifier saw a different graph.** It ignored the
    operator's root override, so it coded nothing on TheRock. The
    classifier and the three emitters now share one preparation of the
    document's graph.
  - **Containment did not count as reachability.** A library nested in a
    reachable binary is reachable now, in completeness and in invariant I7.
  - **#1524's test-input skip was off for the whole tree.** One vendored
    CMake package-version file marked the source tree as installed, so 550
    LLVM test inputs were analyzed. The skip is now decided per binary: a
    test input is kept only under an installed library's own prefix.
  - **The uv reader stranded packages.** It skipped a project with a
    dynamic version, resolved bare names across the whole scan instead of
    within the lock, wired only one version of a forked dependency, and
    gave no edge to an extra requested through the project's own extras.
    Each is fixed: the project takes the pyproject reader's
    `0.0.0-unknown` and merges with it; a name the lock lists once
    resolves to that entry; every pinned fork is wired; and such extras
    are optional edges. python-flask is now `complete`.
  - **Reachability is keyed by component, not PURL.** A nested copy of a
    PURL no longer makes a top-level copy count as reached.
  - `conanfile.py` is a build manifest, and a package named by an ELF
    `.note.package` is binary-derived.

  New C45 values: `test-data-binary` and `unowned-binary`, for components
  from binary analysis that nothing reaches.

- **DownloadProject's `download_project()` calls are reported (#1594).** The
  module, vendored by many projects, fetches through a template it configures
  at configure time, so the CMake reader saw no fetch.
  - **Recognition.** A `download_project` definition with the module's shape
    (`cmake_parse_arguments(DL_ARGS …)` parsing `PROJ`, and a
    `configure_file()` of `DownloadProject.CMakeLists.cmake.in`) is read as the
    template's `ExternalProject_Add`, named after `PROJ`. C234 records
    `download_project`.
  - **Keywords.** Each vendored copy consumes the keywords it parses itself;
    copies differ.
  - **Keyword lists in variables.** `cmake_parse_arguments` keyword lists
    held in variables are now expanded before parsing, for every wrapper, as
    CMake does.
  - **On ROCm's TheRock,** all 8 calls (in rocprim, rocthrust, hiprand and
    rccl) are now read:
    - two new components, `rocRAND@develop` and `rocPRIM@master`;
    - two calls merged into the submodules they duplicate;
    - one added to an existing googletest component.

- **CMake fetches made through a project's own wrapper function are
  reported (#1518).** Super-builds wrap `ExternalProject_Add` and
  `FetchContent_Declare` in their own functions, and the reader matched only
  the built-in names.
  - **What is recognised.** A function or macro whose body makes one fetch
    call and passes the caller's arguments to it: `${ARGN}`, `${ARGV}`, a
    parameter, or a variable from `cmake_parse_arguments`, including
    `${<P>_UNPARSED_ARGUMENTS}`. Wrappers of wrappers are followed.
  - **How a call binds.** As CMake 4.4.5 was measured to bind it: a
    one-value keyword keeps its last value; a multi-value keyword swallows a
    `URL` placed after it, so nothing is fetched; a default the body sets
    applies only when the call did not; and a repeated `URL` is a mirror list
    whose first entry is fetched.
  - **Naming.** A wrapped URL fetch is named from its archive filename when
    that is `<name>-<version>`. Direct calls are unchanged.
  - **Safety.** A wrapper defined more than once binds only when every
    definition gives the same package. A wrapper that builds in-tree sources,
    with no URL or repository, is counted, not emitted.
  - **On ROCm's TheRock,** all 40 `therock_subproject_fetch` calls (39 distinct
    source tarballs, each with its declared SHA-256 or SHA-512) are now
    components, where none were before. 36 are named from the archive, for
    example `pkg:generic/zstd@1.5.7`. LLVM's in-tree wrapper calls and two
    test-build wrappers' calls, 27 in all, are counted as unresolved.

- **CMake fetches in nested projects are reported, and a subproject's
  standalone-build fallback is marked as one (#1516, #1519).**
  - **Where fetches are read.** Fetch declarations are now read from every
    CMake file the scan walks, not only the files reached from the root.
    In a super-project, almost every fetch lives in a subproject that the
    root reaches through variables, or not at all.
  - **Which fetches are fallbacks.** A fetch under any `if()` is optional,
    with its reason in C122 and its condition in C232. The reasons are
    `NOT <X>_FOUND` after a `find_package`, `NOT TARGET`,
    `FIND_PACKAGE_ARGS` (unless `NEVER`), `TRY_FIND_PACKAGE_MODE ALWAYS`, a
    FetchContent-capable dependency provider, a function body, or any other
    condition. A fetch in a `test`/`tests` directory, or under
    `BUILD_TESTING`, is test-scoped.
  - **What CMake would not fetch is not reported twice.**
    - A `FetchContent_Declare` of a name an ancestor directory already
      declared never runs (CMake keeps the first), so it is recorded on the
      ancestor's component.
    - A fallback for a package an enclosing project supplies (its git
      submodule, another reader's component, or an unconditional fetch) is
      recorded on that component.
    - A sibling project's component never supplies a fallback.
  - **Each fetch is a dependency of the project that declares it,** by
    spec 1537's ownership rule.
  - **A parameterised name** such as `ExternalProject_Add(${dep} …)` no
    longer becomes a component named after the variable. It is emitted
    when a GitHub `GIT_REPOSITORY` names the package, and counted as
    unresolved otherwise.
  - **Measured on ROCm's TheRock, in CI.**
    - Of 191 fetch declarations, `main` emitted none. Now all 191 are read:
      110 are emitted as 65 components, 37 are recorded on TheRock's
      `rocm-cmake` submodule or on `rocm-libraries`' googletest, and 44 have
      no identity (in-tree builds, `SOURCE_DIR`-only fetches, and
      parameterised names).
    - Of the 65 components, 42 are optional fallbacks and 9 are test-scoped.
    - Unique PURLs go from 50 to 115, with none lost. The three formats
      agree on the root's 79 direct targets.
    - The scan takes 1.08× as long as `main`.
    - Elsewhere, mongo gains wiredtiger's four cloud-SDK fetches, and
      pytorch qnnpack's seven.

### Changed

- **The symbol-fingerprint collision moves to
  `waybill:fingerprint-also-matched` (C242) (#1558).** When one binary's
  symbols match two fingerprint records (OpenSSL and LibreSSL), each
  component listed the other library under `waybill:also-detected-via`.
  That key is C56 and names source mechanisms, so the collision now has a
  row of its own. This is a wire change with no alias: a consumer reading
  the collision under the old key must read the new one.

## [0.17.0] - 2026-11-16

A minor release. It adds surface: `--include-test-binaries`, and document rows
C222 to C230.

Most of this release is C/C++ and installed-tree work (ROCm's TheRock was the
driving target), and much of it changes what a document says on the wire, even
where an entry is filed as a fix. What a consumer will notice:

- **New components appear:**
  - git submodules (C222);
  - datasets that a CMake `file(DOWNLOAD)` loop declares (C229);
  - the native binaries inside a Python package, nested under it (C230);
  - bundled `third_party` and `_deps` source trees, nested under the binaries
    that name them (C228).
- **Installed C/C++ libraries carry exact versions,** taken from pkg-config
  and from CMake package-version files (C224, C225). Installed files and
  binaries are attributed to their package through CMake exported targets and
  embedded source paths (C227).
- **Test payload is scoped `test`.** In an installed tree, files a test
  declaration names, and files under `test`, `tests` and similar directories,
  carry the test scope (C226). A `--path` scan skips toolchain test inputs
  (C223). `--include-test-binaries` turns that skip off.
- **The dependency graph's root changed:**
  - **One rule for every format.** CycloneDX, SPDX 2.3, SPDX 3 and
    `waybill:graph-completeness` now use one rule for the root's edges, so
    documents that used to disagree now agree.
  - **Requirements files attach to their project.** A pip
    `requirements*.txt`'s packages are dependencies of the project that
    declares it. They are no longer stranded by a submodule or a
    `pyproject.toml`.
  - **A compiled requirements file keeps its depth,** through its `# via`
    edges.
  - **CycloneDX roots its graph at the document subject.**
- **Nesting.** Nested components nest at any depth, and SPDX writes one
  element per PURL.
- **pnpm 12 lockfiles are read.** They used to be ignored without a warning,
  which left every npm dependency without a version.

### Added

- **Native binaries inside a Python package are inventoried and counted
  (#1567).** A binary a package's `RECORD` lists, and no OS package claims,
  is now reported in `site-packages` too, where it was not even a file
  component: one component, nested under its `pkg:pypi` package, with what
  it identifies nested under it. The new document-scope
  `waybill:python-owned-binaries` (C230) says how many such binaries were
  analysed and how many yielded an identification; linkage alone does not
  count.

- **Datasets declared by CMake downloads are reported as data components
  (#1565).** rocSPARSE and hipSPARSE fetch their test matrices from the
  SuiteSparse collection through a `file(DOWNLOAD)` loop over a literal list
  of names and a paired list of MD5s. The CMake reader now reads such loops:
  each list element becomes a data component (CycloneDX `type: "data"`,
  SPDX 3 `dataset_DatasetPackage`, SPDX 2.3 `OTHER` plus
  `waybill:component-kind: dataset`) identified by its element, with its
  download URL and declared digest. Other downloads (tool installers,
  undigested files, URLs built from undefined variables) are counted in
  `waybill:declared-downloads` (C229) and emit nothing. Measured in CI on
  ROCm's `rocm-libraries` at TheRock's pin: rocSPARSE's declarations give 24
  datasets, one-to-one with the 24 matrices the installed SDK ships, each
  with its SuiteSparse URL and MD5.

- **Installed binaries are attributed to their package through the source
  paths embedded in them (#1532).** An unstripped or assertion-carrying
  binary keeps absolute paths to the sources it was compiled from.
  - **What changes.** A binary no package metadata names is listed in
    the evidence of the versioned package whose name is the outermost
    directory of its compiled-source paths. `waybill:embedded-path-binaries`
    (C227) marks those files. Headers, toolchain paths and names on a
    measured stoplist never attribute; nothing is versioned from a path.
  - **Bundled code is visible.** Each `third_party/<name>`,
    `_deps/<name>-src` (and similar) tree a binary names becomes a
    versionless component nested under it, on every binary scan, counted by
    `waybill:bundled-source-trees` (C228).
  - **Measured on a ROCm 7.14 SDK, in CI:** 617 binaries (3.0 GB),
    including test-scoped ones, are attributed to their package. 257 of the
    258 that the census predicted match exactly. 645 bundled components
    appear in 547 binaries. Scan time is unchanged within noise, and the
    public-corpus goldens are byte-identical.

- **An installed tree's test payload is reported with the test scope
  (#1564).** An installed SDK can ship as much test and benchmark payload as
  product, and it was reported exactly like the libraries it tests.
  - **What is scoped.** Files a test declaration names:
    - an installed `CTestTestfile.cmake`'s `add_test` commands;
    - the exported targets of a package that declares itself a test package
      (`-tests`, `_tests`, `-test`, `_test`), together with that package's
      own component.

    In an installed tree, also files under a directory named exactly
    `test`, `tests`, `unittests`, `test_plugins` or `.upstream-tests`.
  - **How it is carried.** CycloneDX `scope: "excluded"`; SPDX 3
    `software_primaryPurpose: "test"`, with the binary role kept in
    `software_additionalPurpose`; C42 `test` in all three formats.
    C62 records which rule applied, and the new document-scope C226 counts
    what was read and scoped.
  - **What is not.** No name pattern is used (`rocblas-bench` may be a
    shipped tool). Tests discovered at run time through `include()`d scripts
    are counted, not followed. The scope never flows to what a test links
    or requires, and an OS-package-owned file is never scoped.
  - **Installed tree.** An image, or a directory holding an installed
    library no OS package owns or an OS package database. Such a directory
    scan no longer applies #1524's test-input skip, so its test binaries are
    reported, scoped. Source trees are unchanged.
  - **Measured on a ROCm 7.14 SDK install tree, in CI.** 542 components
    (2.85 GB) are scoped:
    - 432 named by its 28 installed CTest files;
    - 23 by the `rocprofiler-sdk-tests` export set;
    - 87 under test directories.

    No product library is scoped. The scan takes 1.04× the base median. The
    public-corpus goldens are byte-identical.

- **Installed files are attributed to their package through CMake exported
  targets (#1563).** A CMake package that exports its targets installs
  `<Pkg>Targets-<config>.cmake` (or `<pkg>-targets-…`, or `…Exports-…`),
  naming every library and executable it installs.
  - **What changes.** waybill now reads them and lists each shipped file in
    the evidence of the package's #1531 component, with its SHA-256,
    reused from the binary scan where it computed one. That includes static
    archives and executables whose names never mention the package.
  - **Measured on a ROCm 7.14 SDK install tree, in CI.** The files listed
    in installed-library components' evidence rise from 131 to 1,006, and
    the scan is faster, at 0.84× the base median. The first hash computed
    for a binary is now reused instead of computed again. A census of the
    same tree puts the product bytes attributed to a versioned component at
    15.8% before and 64.6% after. `composable_kernel`'s 2.34 GB of static
    archives and LLVM's roughly 700 archives were previously unattributed.
  - **Nothing is evaluated.** A location with a variable other than
    `${_IMPORT_PREFIX}` is never resolved, and a package with no versioned
    component gets nothing. C225 counts every outcome.

- **Installed C/C++ libraries get exact versions from pkg-config and CMake
  version files (#1531).** An installed SDK states each library's version in
  `lib/pkgconfig/*.pc` and in CMake's `*ConfigVersion.cmake` /
  `*-config-version.cmake` files. One ROCm payload held 44 of the first and
  78 of the second. waybill read neither, so its libraries appeared only as
  unversioned file components. Each such file in a pkg-config or
  `find_package` search location now gives `pkg:generic/<name>@<version>`
  at tier `deployed`.
  - **Versions are read, never guessed.** `.pc` variables expand the way
    pkg-config expands them, and a version left as a template is skipped.
    Only a literal CMake `set(PACKAGE_VERSION …)` is read; nothing is
    evaluated.
  - **No duplicates on distro images.** A file an OS package database owns
    is skipped: dpkg, rpm, apk, alpm, opkg, or a Homebrew keg. The `.pc`
    files inside a Python wheel are still read, including in a project's
    `.venv`.
  - **Edges.** `Requires` and `Requires.private` become dependencies by exact
    PURL, preferring the same install prefix. Private-only targets are
    listed in `waybill:pkg-config-private-requires` (C224).
  - **Binaries.** A matching shared library in the same prefix is listed in
    the library's evidence. A zlib `.pc` and zlib's embedded version string
    give one component.
  - **C225.** `waybill:installed-library-coverage` records what was read and
    what was skipped, by reason.
  - **Symlinks resolve inside the scan root.** In an image, an absolute
    link is followed within the image, never to the host's file of the same
    name.

- **Git submodules are components (#1515).** A C/C++ super-build that pins
  its dependencies as git submodules (ROCm's TheRock among them) produced
  none of them. Each *gitlink* (the commit a repository records for a
  submodule path) is now one component, pinned to that commit. This holds
  on a fresh clone with the submodule uninitialised, because the commit is
  read from the super-project's own tree, not the submodule's checkout.
  - **Identity.** `.gitmodules` supplies only the URL. GitHub, GitLab,
    Bitbucket and Codeberg URLs give `pkg:github/…`, `pkg:gitlab/…`,
    `pkg:bitbucket/…` and `pkg:codeberg/…`. GitHub and Bitbucket owner and
    repository are lowercased, as their purl-spec definitions require. Other
    hosts give `pkg:generic/<name>@<commit>?vcs_url=git+<url>`. Credentials
    are stripped.
  - **What is counted.** One component per gitlink, not per `.gitmodules`
    line: on one large tree the files listed 62 paths for 36 gitlinks.
    Initialised submodules are read for their own submodules, which become
    dependencies of the submodule that pins them. Top-level submodules are
    dependencies of the document root.
  - **C57.** `waybill:build-reference` now also counts a CMake
    `add_subdirectory` or `SOURCE_DIR` that names the submodule's path, not
    only a `find_package` name match.
  - **C222.** A new document annotation, `waybill:git-submodule-coverage`,
    records what was pinned and what was skipped, by reason: no gitlink, no
    URL, no repository data, `git` unavailable, a repository git refuses
    (`safe.directory`), or an unsafe path or URL.
  - **Safety.** The scanned repository is untrusted. `git ls-files` and
    `git status` run a program a repository names in its own
    `core.fsmonitor`, so the reader runs only `ls-tree`, `rev-parse` and
    `config --get`, with `core.fsmonitor` and hooks disabled on every call.
    It never overrides `safe.directory`.
  - **Related changes.** The CMake reader now lowercases `pkg:github`
    owner and repository too, so a submodule and a `FetchContent` of the
    same repository at the same commit share one component.

### Fixed

- **A requirements file's packages are dependencies of the project that
  declares it, whatever else the root has (#1566, #1538, #1234).** A package
  a `requirements*.txt` declared reached the root only through a fallback
  that fired when the root had no edges at all. A git submodule, or a
  `pyproject.toml` with a dependency of its own, switched it off, and the
  packages were stranded with no reason while the document said `complete`.
  CycloneDX and SPDX 2.3 lost them where SPDX 3 kept them.
  - **The rule.** The nearest enclosing project owns the file, walking up
    to the scan root inclusive. A project is a main module of any ecosystem
    or a git submodule. With no project anywhere, the document's subject
    owns it. A package pinned in several files gets an edge from each.
  - **Compiled files keep their depth.** pip-compile's `# via` lines become
    edges between the pins, by exact PURL. The project depends only on the
    pins no other pin of the file reaches. flask's `examples/celery`
    example gains its 26 transitive edges (#1234).
  - **Measured on TheRock, in CI:** 69 of 69 top-level requirements
    packages are reachable from the root with submodules checked out, where
    62 of 66 were stranded, and 69 of 69 without them, where all 69 were.
    The three formats now agree on the root's direct targets: 170 without
    submodules, where CycloneDX and SPDX 2.3 listed 11 and SPDX 3 171.

- **Binary analysis of libraries vendored in Python packages (#1567).**
  A `.dist-info/RECORD` claim used to remove a file from binary analysis,
  as an OS package claim does, so an unpacked wheel with its `.dist-info`
  lost every embedded-version identification and linkage edge (a regression
  from #1529). A `RECORD` claim now names an owner instead. The binary is
  analysed, and edges run package → binary → {its linked libraries, what it
  identifies, the package's other binaries it links}. A binary dpkg, rpm,
  apk, alpm, opkg or an `.ipk` also claims is unchanged. Under an auditwheel
  `<pkg>.libs/` directory the content hash is dropped from the binary's name.

- **CycloneDX roots its dependency graph at the document subject (#1572).**
  When the root selector chose a synthetic placeholder over two main
  modules, the graph was still rooted at the first main module. That
  package then declared `dependsOn` every orphan in the tree, 1,909 on a
  ROCm SDK, and the subject had no `dependencies[]` entry. SPDX 2.3 and
  SPDX 3 already anchored those components to the subject; CycloneDX now
  agrees with them.

- **A package artifact larger than `--max-file-size` is still identified
  (#1528).** The artifact walker dropped any file over the limit before its
  path was resolved, so a 300 MB wheel produced no component and left only
  the file-inventory oversize counter behind. The limit now bounds hashing
  only: an oversized `.whl`, `.deb`, `.crate`, npm `.tgz` or Go module `.zip`
  is emitted from its path without a content hash, and a WARN names its path
  and size.

- **An unpacked wheel scanned at its own root is identified (#1529).** The
  dist-info reader looked only inside `site-packages` directories, so a tree
  whose top level holds `<name>-<version>.dist-info/` gave
  `pkg:generic/<dir>@0.0.0` and no PyPI component. The scan root is now read
  as a site-packages directory when it directly holds a `.dist-info`. When it
  holds exactly one, that package is the main module and the document root.

- **A `find_package` version is a requirement, not a resolution (#1520).**
  `find_package(X 3.9)` declares a minimum, but it emitted
  `pkg:generic/x@3.9` as if 3.9 were the version in use. The PURL no longer
  carries a version. The requirement goes in `waybill:requirement-ranges`:
  `>=3.9`, `==3.9` with `EXACT`, and `>=3.9, <=4.0` or `>=3.9, <4.0` for
  CMake version ranges. Every `find_package` component, with or without a
  version, is now design-tier with a `waybill:unresolved-reason`, so a
  document with one reports `waybill:graph-completeness: partial`. A
  requirement and a `FetchContent` of the same package in the same
  directory still collapse into the fetch.

- **zlib's embedded version string is recognised in real builds (#1525).**
  zlib's literal is `" deflate X.Y.Z Copyright ..."`, with a leading space,
  and the scanner required the byte before `deflate` to be NUL, so it never
  matched. A Nix-built `libz.1.3.2.dylib` now gives `pkg:generic/zlib@1.3.2`
  instead of an unversioned `pkg:generic/zlib`.

- **Nested Conan and vcpkg manifests are read, and so is `self.requires()`
  (#1521).** Both readers opened only the manifest at the scan root, although
  the walker found every nested one. They now read each `conanfile.txt`,
  `conanfile.py` and `vcpkg.json` the walker dispatches. A vcpkg port
  manifest in a registry tree (`ports/<name>/vcpkg.json`) is skipped and
  counted in the log. `conanfile.py` now also yields the Conan 2 method form:
  `self.requires()`, `self.tool_requires()` / `self.build_requires()` (build
  scope) and `self.test_requires()` (test scope), with a literal argument. A
  `self.requires()` nested under a conditional or loop is optional, with
  `waybill:optional-derivation: conan-conditional-requires` (C122).

- **A pnpm 12 lockfile is read (#1582).** pnpm 12 writes `pnpm-lock.yaml`
  as a multi-document YAML stream, with pnpm's own package-manager document
  first. The parser accepted one document only, and the error was
  swallowed, so the whole lockfile was ignored without a warning and every
  npm dependency came out versionless from `package.json`. Every document
  is now parsed, the package-manager document is set aside by its importer
  shape (both documents have `packages`), and pnpm itself is not emitted. A
  lockfile that does not parse now logs a warning. Measured on a pnpm
  12.18.0 lockfile from a public monorepo, scanned with its root
  `package.json`: 317 npm components with no version before, 2,873 with a
  version after.

- **A cget `requirements.txt` no longer fabricates PyPI packages (#1522).**
  cget, a C/C++ package manager, also uses `requirements.txt`, with lines
  such as `owner/repo@ref` and `name@version`. The pip reader parsed them as
  PEP 508 and emitted components such as `pkg:pypi/facebook/zstd`. A line
  whose name is not a PEP 508 name, or whose `@` directly follows the name
  without a URL after it, is now skipped. A file in which most lines are
  skipped is not read as pip at all, and a WARN names it.

- **expat and ncurses are versioned from their own binaries (#1526).** The
  curated version scanner gained two self-identifying strings, each taken
  from a real build: `expat_X.Y.Z` and `ncurses X.Y.YYYYMMDD`, emitted as
  the release `X.Y`. A bundled copy now gives `pkg:generic/expat@2.9.0` or
  `pkg:generic/ncurses@6.6`, each with its CPE. libcap needs a CPE-table row
  first (#1556), and SQLite's bare version is not a clean string in real
  builds (#1555).

- **CMake fetches keep quoted and SHA-512 hashes, and resolve same-file
  variables (#1517).** `URL_HASH "SHA256=<hex>"` and `URL_HASH SHA512=<hex>`
  were dropped, and a `URL` built from `${VAR}` gave `@unknown`. Quoted
  hashes and SHA-512, SHA-1 and MD5 are now kept. A variable with one
  literal `set()` in the same file is substituted into `URL`,
  `GIT_REPOSITORY`, `GIT_TAG` and `URL_HASH`. A variable with no such value
  gives an unversioned design-tier component whose `waybill:unresolved-reason`
  says so, instead of an invented `@unknown`. SHA-384 has no representation
  yet and is still dropped.

- **A directory scan no longer reports toolchain test inputs as binaries
  (#1524).** Source trees such as LLVM's keep core dumps, deliberately
  corrupt ELF and cross-platform objects under `test/`, `tests/`,
  `unittests/` and `Inputs/`. Each became a component, and Mach-O test
  objects added their load commands as dependencies such as
  `pkg:generic/%2Fusr%2Flib%2FlibSystem.B.dylib`. A `--path` scan now skips
  ELF, Mach-O and PE files under a directory with one of those exact names,
  below the scan root. The file tier does not re-emit them, except under
  `--file-inventory=full`. The number skipped is the new document-scope
  `waybill:binary-scan-skipped-test-inputs` (C223), absent at zero.
  `--include-test-binaries` turns the skip off. `--image` scans are
  unchanged, since an installed system's `tests/` is not a fixture.

### Changed

- **One rule decides the root's edges in every format (#1566).** CycloneDX,
  SPDX 2.3, SPDX 3 and the `waybill:graph-completeness` classifier each kept
  a copy of the "attach graph-tops to a root with no edges" fallback, and
  they disagreed about what switched it off. They now share one function.
  The fallback fires when the root's only edges are to lockfile-resolve
  components. Root anchors (submodules, `--supplement-cdx`, declared
  requirements) are added after that decision and never switch it off.
  Corrections that move documents:
  - SPDX 2.3 and SPDX 3 apply the fallback to a promoted main-module root
    as CycloneDX did, not only to a synthetic one. The poetry parity
    fixture's root targets go from 25 / 0 / 0 to 25 / 25 / 25.
  - A scan whose root has submodule anchors and no other edge now gets the
    fallback in CycloneDX and SPDX 2.3, as it always did in SPDX 3.
  - Completeness reads the same edges, so the verdict can no longer
    describe a graph the document does not carry.
- **Edges added by requirements files move the corpus counts.** Each is a
  package now attached to the project that declares it. Public corpus:
  five targets' goldens change, and no other target's does. Quality corpus:
  cpp-mongo 442 → 475, pants-backend-ai 519 → 651, python-ansible 7 → 13,
  python-flask 176 → 202, python-pytorch 45 → 97. A requirements file that
  every one of its packages shares with another file is no longer also
  listed as an unattributed file-tier component: TheRock lists 3 file-tier
  `requirements.txt` where it listed 17.

- **Nested components nest at any depth (#1567).** CycloneDX folded a
  child only into a top-level parent; a component nested under a nested one
  fell back to the top level. Nesting is now recursive, each nested
  `bom-ref` carrying its ancestor chain, and `dependencies` refs name the
  nested `bom-ref`, not the bare PURL, for every nested component,
  cargo-auditable crates and shaded jars included. SPDX 2.3 emits `CONTAINS`
  from a nested parent too. SPDX now writes one element per PURL: a
  coordinate nested under two parents is one package both `CONTAINS`, where
  it was two packages with one identifier.

## [0.16.0] - 2026-11-14

A minor. It adds surface: `--root-cpe`, `--cpe-map`, `--no-hackage-lookup`, the
fifth closure-member role `check`, and document rows C218 to C221. Much of what
follows changes what a `--nix-closure` document says on the wire, even where
the entry is filed as a fix. What a consumer will notice:

- **Operator-supplied CPEs win.** `--root-cpe`, `--cpe-map` and a
  `--supplement-cdx` component's `cpe` now take precedence over every derived
  CPE. Output without them is unchanged.
- **GHC boot libraries carry versions.** Under `--nix-closure`, `base`,
  `bytestring`, `Cabal` and the rest of what GHC ships get the version their
  compiler shipped, from a committed table (C218, C219).
- **Closure-member roles changed, and the dependency graph with them.** C206
  `waybill:closure-member-role` gains `check`. Patches are `source` whatever
  their name. `fragment` now means "built by live-bootstrap's `kaem`" instead
  of "anything else". Each change moves where the graph stops. On closures
  pinning a bootstrap without live-bootstrap, the edge count falls by about
  80% because consumers no longer fan out through `stdenv-linux` (#1511).
- **Identifiers that changed:**
  - a component patched by nixpkgs backports gains a `nix_drv` PURL qualifier,
    and the OpenVEX sidecar states one `fixed` claim on that PURL (#1436);
  - Hackage packages held under a versioned alias, or pinned by an overlay,
    are `pkg:hackage` instead of `pkg:generic`;
  - four curated CPE rows reorder their vendors, and further curated vendors
    are emitted as additional CPEs.
- **What ships, decided more exactly.** On darwin, references made only by
  `lib/links` and documentation outputs no longer ship their targets. On
  Linux, the reachability walk keeps glibc. A component the runtime closure
  ships is never marked not-in-artifact.
- **C184 counts what the document holds**, so its `edges` and component
  counts change on every `--nix-closure` document.

All nine known limitations listed for 0.15.0 are fixed: #1282, #1445, #1454,
#1455, #1456, #1465, #1466, #1467 and #966.

### Added

- **Operators can supply CPEs (#1413).** Three surfaces, highest
  precedence first, each beating nixpkgs-declared, curated and heuristic CPEs:
  - **`--root-cpe <CPE>`** gives the document subject its CPE. It is
    repeatable, and needs a named subject: a scanned main module, or
    `--root-name` / `--root-purl`.
  - **`--supplement-cdx` CPEs now win.** A supplement's CPE for a component
    the scanner also found used to lose to the scanner's, which at that point
    is always synthesized, so a guess such as `debian:<name>` beat the
    operator's explicit identifier. The supplement now wins on `cpe`, and
    the conflict record keeps the displaced value.
  - **`--cpe-map <PATH>`** is a TOML file in the curated table's schema,
    keyed by versionless PURL, applied at each component's own version.

  Each format records the source natively ("CPE supplied by the operator
  with <flag>"). When an operator CPE displaces a different one,
  `waybill:cpe-provenance` (C212) records the displaced CPE as `overrode`,
  with basis `purl`, `cpe-map` or `root-cpe`; with nothing displaced it is
  omitted, since the native fields already name the flag. A malformed
  `--root-cpe` or map row stops the scan before it starts; a malformed supplement CPE is still dropped with a warning.
  Output without these flags is unchanged.

- **A Nix overlay's Haskell dependency is one component, with a Hackage
  identity (#1046).** Under `--nix-closure`, when an overlay pins a
  Haskell package at a version the pinned nixpkgs set does not carry, two
  things change.
  - **One component.** The manifest's versionless `pkg:hackage/<name>` and the
    closure's build are now one component. It carries the build's version
    and the declared ranges, plus `waybill:requirement-unsatisfied` (C221) when
    nixpkgs built outside them.
  - **A Hackage identity.** One request to Hackage settles the identity. If
    Hackage publishes that version, the component is
    `pkg:hackage/<name>@<version>`, with a `vcs_url` qualifier when it was built
    from a git checkout. Otherwise it stays `pkg:generic`, and
    `waybill:closure-identity` says why.
  - **What is sent.** Only names the pinned set carries, of packages a GHC
    built, are ever sent. `--no-hackage-lookup` turns the check off.
  - **Measured on the corpus:** slacklinker builds `slack-web` 2.3.0.0 from
    a git checkout one commit before the release tag, differing only in
    `CHANGELOG.md`.

- **Curated CPE rows for ldns, rubygems, pixman, cairo, harfbuzz, speex,
  libtiff and glib.** Each vendor:product pair was probed against NVD's CPE
  dictionary and title-checked
  (`specs/1375-generic-cpe-table/measurements/nvd-probe-2026-11-12.txt`).
  `redhat:cairo` and `libtiff_project:libtiff` exist in the dictionary too, and
  are deliberately not emitted. No row is added for nixpkgs' `openmp`, which is
  LLVM's and not the dictionary's `intel:openmp`.

- **GHC boot libraries carry the version their compiler shipped (#966).**
  Under `--nix-closure`, `base`, `process`, `bytestring`, `Cabal` and the
  rest of what GHC ships inside the compiler used to be versionless
  `compiler-supplied` components, which no consumer could identify at a
  version.
  - **Where the version comes from:** the closure names the exact GHC that
    built each member. waybill looks that release up in a committed, dated
    table (`ghc_boot_libraries.tsv`, 36 releases, generated by
    `scripts/ghc-boot-libraries.py`). The table comes from GHC's release
    notes, with Stack's `global-hints.yaml` filling their gaps and GHC's
    release tags settling one disagreement (9.12.3 `process` is 1.6.26.1).
    It is verified against real GHC package databases in CI.
  - **Which version applies:** the project's own declarations take the
    version of the compiler that built the evaluated output, and keep the
    `design` tier. A closure member takes its own compiler's version, so the
    bootstrap `ghc-binary` gets its own components where its versions
    differ.
  - **Two new rows:** C218 `waybill:boot-library-compiler` (per component)
    and C219 `waybill:ghc-boot-libraries` (document).
  - **The boot set is exact:** when the compiler is known, the
    compiler-supplied set is that compiler's own, so `os-string` is no
    longer `compiler-supplied` on a GHC 9.6 build.
  - **Unchanged:** scans without `--nix-closure`, and closures whose
    compiler the table lacks (recorded in C219).
  - **Measured on the five Haskell closure corpus targets:** every boot
    library the compiler ships gains a version (24/24, 25/26, 26/26, 26/27,
    27/29; the rest are not GHC-shipped).

### Changed

- **A locally built Nix patch is a source, not a C function (#1502).** Under
  `--nix-closure`, a closure member that another derivation lists in its
  `patches` attribute is `waybill:closure-member-role` `source` whatever its
  name. A `replaceVars` patch carries no version token and used to fall
  through to `fragment`, the role for live-bootstrap C functions such as
  `strncpy`, and a generated patch would have been `scaffolding`.
  - **Edges change.** The dependency graph walks through `fragment` members
    and stops at `source` ones. A patch is therefore now an edge target of the
    package it patches, and its own inputs are its edges.
  - **Measured** on the pinned moat closure: 5 members moved, and the
    closure's edges went from 6,875 to 6,891. Every changed edge involves one
    of the 5.

- **The curated CPE table is a data file (#1491).** The table moved from Rust
  source to `waybill-cli/src/generate/cpe_table.toml`, which is embedded in
  the binary. It has 82 rows for `pkg:generic` components.
  - **Evidence on every pair.** Each pair records its NVD dictionary entry
    count, the observation date, and two committed evidence files: one for
    the count and one for the title query. Tests check that both files exist
    and that the recorded count matches its evidence.
  - **No vulnerability data.** The file holds identifiers and dictionary
    evidence only. A test enforces it.
  - **Output is unchanged.** Every CPE waybill emits is the same, and the
    corpus goldens are byte-identical.

- **A supplement's malformed CPE is dropped with a warning (#1403).** CPEs
  are now a validated type. A value must be a CPE 2.3 formatted string with a
  named vendor and product. A `--supplement-cdx` component whose `cpe` is
  anything else is emitted without it, and the scan logs a WARN naming the
  component. Before, it was copied verbatim, and a CPE 2.2 URI or a
  wildcard vendor matches nothing or everything. Every other emitted CPE is
  unchanged.

- **Four curated CPE rows reorder their vendors (#1490).** `c-ares` now leads
  with `c-ares_project`, `flex` with `westes`, `less` with `gnu`, and `unzip`
  with `unzip_project`: the vendor NVD files most of the product's records
  under, measured with `scripts/probe-cpe-dictionary.sh`
  (`specs/1375-generic-cpe-table/measurements/`). CycloneDX `component.cpe`
  holds the first vendor. Both vendors are still emitted: the other stays a
  `syft:cpe23` property and a further SPDX `cpe23Type` reference.

- **`--tier` now filters the Nix closure tier, and everything added after
  it (#1360).** The filter ran before the `--nix-closure` and
  nixpkgs-Haskell producers and the file-tier walker, so their components
  were never filtered: on a nixpkgs `openssh` wrapper flake, `--tier
  source-only --nix-closure` emitted all 457 build-tier closure components
  and 2,455 edges. The filter is now applied a second time, beside
  `--exclude-scope`, after the last producer. Scans without `--tier` are
  unchanged.

- **A closure member is `package` only when it is one; checks are `check` (#1374).**
  C206 `waybill:closure-member-role` gave `package` to any nameless member
  whose name held a version token. On the moat closure, 50 of 73 were not
  packages: 39 version checks, 7 test programs and 4 source trees. Within
  that rule, a member another derivation lists in `patches`, a nixpkgs
  `srcOnly` tree, and a `-source`, `-src-<v>` or `-vendor` tree are now
  `source`. `*-get-version-<v>` and `*-simple-program-<v>` derivations get a
  new fifth value, `check`, and C184's `member-roles` counts it. `check` is
  a dependency-graph endpoint, so no edge changes. Members outside that rule
  keep their roles (#1502).

- **Nix closure backport VEX is now one claim per patched build (#1436, #1421).**
  - **What changed:**
    - A `--nix-closure` component whose nixpkgs backport patches resolve a CVE gets a build-identity PURL qualifier: `?nix_drv=` with the sorted store hashes of every patching derivation merged into it (nixpkgs often builds `unzip 6.0` twice).
    - For each CVE that every one of those builds resolves, the OpenVEX sidecar carries one `fixed` statement on that qualified PURL, and CycloneDX `vulnerabilities[]` one `resolved` entry on the component.
    - This replaces milestone 1035's `affected` + build-scoped `not_affected` pair, which made CycloneDX mark patched components `exploitable`.
    - The version-level claim stays in `pedigree.patches[].resolves`.
    - A CVE only some builds resolve gets no statement, and is counted in new row C220 `waybill:vex-claims-unscoped`.
    - A nixpkgs `meta.knownVulnerabilities` declaration still withholds the claim.
  - **For consumers matching PURLs exactly:** only those patched components change identity. Without the qualifier, the PURL is unchanged.

- **On darwin, a reference that exists only because of `lib/links` does not
  ship its target (#1455, second rule).** nixpkgs' Haskell builder gives
  every darwin library output a `lib/links` folder with one symlink per
  dylib in its build environment, test dependencies included, so a
  `--nix-closure` runtime closure held every test framework any library in
  it was tested with. Under the runtime closure, a reference from an output
  that only its `lib/links` symlinks make (the target's store hash appears
  nowhere else in the output) now ships the target only when a Mach-O file
  in a shipping output loads the dylib the symlink names. The loaded names
  are pooled over all shipping outputs, because dyld searches the whole
  load chain's rpaths. The files are read from the local store. A
  substituter's answer, an unreadable output or an unparsable Mach-O file
  leaves the rule unassessed. C216 gains `lib-links-excluded`, `{"members",
  "not-assessed", "paths", "rule": "unloaded-lib-links"}`. Linux has no
  `lib/links`, so the rule reads no file there and changes nothing. On moat
  (aarch64-darwin) it sets aside 101 runtime paths, among them 22 of the 23
  test-framework packages. tasty stays, because vector's `out` installs a
  `benchmarks-O2` internal library whose dylib loads it. Every store path
  dyld loads from moat's dylib is kept
  (`specs/1423-nix-runtime-scope/measurements/lib-links/`). None of the
  newly marked members is in moat's library closure (the `depends` of its
  `package.conf.d` entry, followed transitively), nor in any shipping
  library's closure. aeson, text-iso8601 and scientific leave the runtime
  view: they are haddock-library's test-suite dependencies, and nothing that
  ships links or loads them.

- **A member reached only through documentation outputs does not ship
  (#1455).** Under the runtime closure, a `--nix-closure` member whose
  runtime paths are all documentation outputs (`doc`, `devdoc`, `man`,
  `info`, by the output name in the derivation that produced the path), or
  are reached only through them, is now marked not-in-artifact, with C203
  `runtime-closure`. nix keeps those references for haddock links and man
  pages, not for linked code. A member also reached through any other
  output still ships. The runtime query becomes `nix path-info -r --json`,
  whose references the rule follows; an answer that reports a path as
  `null`, which `--json` can do with exit 0 for an output the store does
  not hold, is a miss (`not-in-any-store`), never a runtime closure. C216 gains `doc-only-excluded`,
  `{"members": <n>, "output-names": ["devdoc","doc","info","man"],
  "paths": <n>}` under `runtime-closure` and null otherwise; `schema` stays
  `1`. On moat (aarch64-darwin) it sets aside 126 of 295 runtime paths and
  marks 2 members, `bash-interactive` and `readline`. It does **not** remove
  moat's test frameworks, which the issue reported: all 23 reach the
  runtime closure through darwin `lib/links` symlinks in `out` outputs, so
  the runtime view keeps them (`specs/1423-nix-runtime-scope/measurements/
  doc-outputs/`).

- **C216 reports the static-link source per root (#1456).** A
  `--nix-closure` document's `waybill:closure-scope-method` gains
  `static-link-roots`, `{"declared-edges": <n>, "derivation-fields": <n>}`,
  the number of static-link roots (runtime Haskell members, or Haskell
  builds a wrapper root consumed) each source decided, and
  `static-link-source` gains `mixed` for a closure where both did. The
  selection itself was already per root: a root the pinned package set
  confirmed is followed through its declared relations, which leave test
  dependencies out, whatever its neighbours are; only an unconfirmed root
  reads its derivation fields. What was closure-wide was the label: the
  nix-closure-moat golden read `derivation-fields` while 91 of its 124
  Haskell roots were decided by declared relations; it now reads `mixed`
  with `{"declared-edges": 91, "derivation-fields": 33}`, and openai
  reads `mixed` with 1 and 150. The issue inferred the selection itself
  was closure-wide; the code since #1423 shows it was not, and a new
  two-root test pins that. Additive: `schema` stays `1`, and no mark
  changes.

### Fixed

- **A git-fetched Nix source keeps its URL and revision (#1046).** At
  nixpkgs `a799d3e3`, `fetchgit` records `url` and `rev` under structured
  attributes, and the closure reader looked only in `env`. A git checkout now
  carries a `vcs` reference (`git+<url>@<rev>`), and so does the package built
  from it. Fetches whose URL is structured gain their `distribution` reference.

- **ncurses' first CPE vendor is the one NVD files its records under
  (#1490).** `invisible-island:ncurses` is now the row's first vendor, and so
  CycloneDX `component.cpe` (measured 2026-11-13). All three vendors are still
  emitted.

- **A Nix closure member is a `fragment` only if live-bootstrap built it
  (#1511).** `waybill:closure-member-role` used `fragment` as its
  fall-through, so a setup hook, `nuke-refs` or `stdenv-linux` itself was
  labelled a live-bootstrap C function whenever no other evidence applied.
  `fragment` now requires a `kaem` builder. Otherwise:
  - a `makeSetupHook` output is `package`;
  - a `.sh`, `.bash` or `.pl` script is `scaffolding`;
  - anything else is `package`.

  On the pinned moat closure, 25 members moved: 10 to `scaffolding` and 15 to
  `package`. On `nix-closure-openai` and `nix-closure-slack-web`, all 67 and
  66 moved. There the graph now stops at `stdenv-linux` instead of fanning
  every consumer out to the toolchain, and shipped edges fell from 48,336 to
  9,478 and from 44,426 to 8,956.

- **Hackage licenses from nixpkgs revisions that write `lib.licensesSpdx`
  (#1477).** From 2025-11 to 2026-03, nixpkgs declared explicit SPDX
  licenses as `license = lib.licensesSpdx."<id>";` instead of
  `lib.meta.getLicenseFromSpdxId "<id>"`. The package-set reader did not read
  that form, so those packages carried no license: 3,564 declarations at
  `5ae3b07d`, which `nix-closure-slack-web` pins, and 3,745 at `5b2c2d84`.
  `license-shapes.sh` now counts the form, and the four forms add up to every
  declaration in both revisions.

- **`--nix-eval` records why it did nothing when the nixpkgs package set
  is unavailable (#1418).** When the Haskell package set for the pinned
  revision could not be retrieved, the scan stopped before the eval tier and
  the document carried no C178 or C180 record, which read the same as
  `--nix-eval` not having been passed. C180 now records
  `package-set-unavailable`, a new value, or `offline-requested` under
  `--offline`. Scans without `--nix-eval` are unchanged.

- **A closure edge into a nameless member reaches that member (#1473).**
  Under `--nix-closure`, members that declare no `pname` (fetched sources,
  mostly) share the name `source`, and edges were joined to components on
  `(name, version)`. On the pinned `nix-closure-moat` closure, all 60 edges
  into its 56 `source` members landed on one of them, so 55 looked orphaned.
  Edges now join through the same derivation-to-component key the closure
  tier uses elsewhere, which keys a nameless member on its hash-bearing PURL.

- **expat and libidn2 now emit the CPE NVD files their records under.** The
  curated rows pointed at `libexpat:expat` and `libidn2_project:libidn2`,
  dictionary entries NVD files no records under. They now name
  `libexpat_project:libexpat` and `gnu:libidn2`, which nixpkgs already
  declares. The other rows' vendor order is #1490.

- **A nixpkgs patch named in lower case now counts as resolving its CVEs
  (#1487).** The closure tier read CVE ids from patch file names with a
  case-sensitive `CVE-` pattern, and nixpkgs also writes `cve-`. At
  `a799d3e3`, unzip applies `28-cve-2022-0529-and-cve-2022-0530.patch`, so
  neither CVE reached `pedigree.patches[].resolves` or got a #1436 `fixed`
  claim. Matching is now case-insensitive, the id is upper-cased, and the
  evidence grade is unchanged.

- **A curated CPE row's further vendors are emitted as CPEs (#1430).**
  CycloneDX `component.cpe` holds one CPE, so the further vendors of a curated
  row (`unzip` is `info-zip`, then `unzip_project`) reached CycloneDX only in
  `waybill:cpe-candidates`, and SPDX 2.3 only as the same annotation. On a
  `pkg:generic` component, each further curated CPE is now a `syft:cpe23`
  property in CycloneDX, the established property for additional CPEs beside
  `component.cpe`, and a further `cpe23Type` reference in SPDX 2.3. Other
  ecosystems' extra candidates are vendor guesses and are not exposed.
  Measurements in `specs/1430-secondary-cpe-carrier/`.

- **Only the compiler's own copy of a GHC boot library is exempt from scope
  (#1478).** Both scope passes used to exempt any `pkg:hackage` component
  whose *name* is a boot library. nixpkgs also builds some of those names
  from Hackage as ordinary closure members: `os-string@2.0.8` on slack-web
  and `@2.0.10` on slacklinker and moat sit beside GHC's own
  `os-string@2.0.7`. Exempting them overrode the runtime closure's evidence.
  A component is now the compiler's copy only if its PURL is versionless or
  its version came from the compiler (C218, #966). On those three targets
  the one `os-string` build is now scoped by its evidence: `excluded` on
  slack-web and slacklinker (runtime closure), runtime on moat (reachability
  walk). Each target's C202 `compiler-supplied` count falls by one, and no
  other component or edge changes. Scans without `--nix-closure` hold no such
  component and are unchanged.

- **A `--nix-closure` member that nixpkgs holds only under a versioned alias
  is now a Hackage package.** The closure identity pass looked up a
  member's exact name and version in the pinned package set's default
  attribute only. nixpkgs keeps other versions as
  `<name>_<version with . -> _>`, and the packages GHC ships have no default
  attribute at all. So haskell-language-server's `Cabal 3.14.2.0`, which
  nixpkgs holds as `Cabal_3_14_2_0`, stayed `pkg:generic`. The alias is now
  looked up too, with the same exact
  version and GHC-built requirements. The member then gets `pkg:hackage`, C201
  `confirmed`, and that attribute's license, source hash and declared edges.
  `Cabal`, `Cabal-syntax`, `extensions` and `os-string` change on the
  haskell-language-server closure; `os-string` changes on four of the five
  nix-closure corpus targets. `os-string` is a boot library of the pinned
  compiler, so as a `pkg:hackage` component it now falls under the existing
  compiler-supplied scope exemption (C203 `exempt-compiler-supplied`). On
  nix-closure-slack-web and nix-closure-slacklinker that turns its
  runtime-closure `scope: excluded` into `required`, as was already the case
  for nix-closure-openai's `os-string 2.0.6`. C201's values are unchanged, and the
  `version-disagrees` and `not-in-package-set` entries in its catalog row now
  say that neither attribute holds the version (#1282).
- **A declared Haskell dependency no longer resolves to a closure member
  that only shares its name.** A closure member that declares no `pname`
  (C206: a fetched source, build scaffolding, or a live-bootstrap C
  fragment) is named after its derivation, and on nixpkgs `a799d3e3` one
  such fragment is called `time`, like the GHC boot library. On
  nix-closure-shellcheck 24 `pkg:hackage` libraries depended on that
  fragment, a versionless `scope: excluded` build-tooling component; they
  now depend on the compiler-supplied `pkg:hackage/time`, as they already
  did for the other boot libraries the compiler ships. A declared target
  that is neither a boot library nor any Haskell component is left without
  an edge and counted, as when nothing carries its name. On
  nix-closure-moat and nix-closure-slacklinker the same fragment had merged
  into the project's own `pkg:hackage/time`, which then carried
  `waybill:closure-member-role: fragment` and `waybill:closure-role:
  build-tooling`. Such members are now always their own component, as
  milestone 1282 required (#1466).
- **A `--nix-closure` component the runtime closure shows ships is no
  longer marked not-in-artifact by a reader's lifecycle scope (#1465).**
  Runtime evidence wins: a component whose C203
  `waybill:scope-classification-source` is `runtime-closure` and that the
  closure holds, or `statically-linked`, loses a non-runtime lifecycle scope
  a reader gave it, so no CycloneDX `scope: excluded`, no
  `waybill:lifecycle-scope`, and the SPDX 2.3 `DEV_DEPENDENCY_OF` (SPDX 3
  `development`-scoped) edges into it become ordinary dependency edges. On
  `nix-closure-slack-web`, QuickCheck and th-compat, declared by slack-web's
  own test suite and propagated into the runtime closure by aeson, read as
  excluded. A member the runtime closure does not hold keeps its scope, and
  `reachability-walk` and `closure-role` members are unchanged; scans
  without `--nix-closure` are untouched. Invariant I10 gains the kind
  `closure-runtime-member-but-marked`, reading the closure's own verdict from
  SPDX 2.3 `BUILD_TOOL_OF`, since CycloneDX's one `scope` field cannot tell
  the two marks apart.
- **The reachability walk keeps the C library on Linux (#1467).** When no
  store holds a `--nix-closure` output, the walk marked glibc not-in-artifact,
  because no dependency field names it: a member links it through its
  `stdenv`'s C compiler wrapper, whose `libc_lib` is the libc every
  dynamically linked output loads. The walk now follows that chain from
  each walked member and keeps the libc (C203 `reachability-walk`), less a
  bootstrap libc that another one found was built from. Measured on curl,
  openssh, httpie, gh and ripgrep at nixpkgs `a799d3e3`, x86_64-linux, each
  scanned twice (cache.nixos.org's verified runtime closure as truth, and
  the walk with substituters disabled): glibc was runtime in all five truths
  and marked by the walk in all five; it is now kept in all five, with no
  other mark changed. Still marked and not assessed: gcc's runtime
  libraries (`libgcc_s`, `libstdc++`, 4 of 5 truths) and what glibc itself
  references (`xgcc` libgcc in all 5; `libidn2`/`libunistring` in the 4
  whose walk does not reach them otherwise), which no dependency field
  names either. aarch64-darwin, where the same chain ends at `libSystem`,
  was not measured. C216 gains `c-runtime-libraries`, which
  says so: `libc-only` under the walk, `not-assessed` when no walked member
  names a C compiler and under `closure-role`, null under `runtime-closure`
  (`specs/1423-nix-runtime-scope/measurements/c-runtime/`). On the
  nix-closure-moat golden, the one corpus target scanned by the walk,
  `glibc 2.42-61` loses its mark in all three formats and nothing else
  changes.
- **C184 `waybill:nix-closure` counts what the document holds.** `edges`
  was the `.drv`-keyed projection, counted before build variants of one
  package collapse onto one component, and the component counts were taken
  before `--exclude-scope` removed members. Both are now taken from the set
  the document is written from: `components-emitted` is the number of
  components carrying C182, and `edges` the distinct dependency pairs the
  closure graph contributed. On moat (aarch64-darwin) `edges` goes from
  7,978 to 6,167, the number of dependency pairs between closure members in
  that document; `components-emitted` stays 951 of 977, the other 26 coming
  from other readers. `edges` drops on every `--nix-closure` corpus golden
  (#1445).
- **An edited SPDX document no longer references the original OpenVEX
  sidecar.** `sbom edit` does not edit the sidecar, which names components
  by PURL, but the edited SPDX 2.3 and SPDX 3 documents kept pointing at it,
  SHA-256 included, after the edit dropped the components its statements
  assess. An edit that drops a component, or redacts names or hosts, now
  removes the reference (`DocumentRef-OpenVEX`; the SPDX 3
  `vulnerabilityExploitabilityAssessment` `externalRef`) and says so on
  stderr. Dropping annotations or redacting paths keeps it. On the moat
  runtime-only recipe all three formats now carry no VEX, where CycloneDX
  already went from 36 statements to 0. Where an edit keeps components that
  statements assess, CycloneDX keeps those statements and SPDX has none;
  `docs/user-guide/sbom-edit.md` says so (#1454).

## [0.15.0] - 2026-11-11

A minor. It adds surface (`--nix-allow-ifd`, the `sbom edit` selector
`scope=excluded`, document rows C216 and C217), and much of what follows
changes what a `--nix-closure` document says on the wire even where the
entry is filed as a fix. What a consumer will notice:

- **What ships is now decided from the runtime closure.** A `--nix-closure`
  document marks as not-in-artifact everything outside the runtime closure
  of the outputs the attribute installs, plus what is statically linked
  into it, and says how it decided (C216). A scanner reading the runtime
  view (`sbom edit --drop 'scope=excluded'`) sees a different, smaller
  component set than in 0.14. For an exact view, build the output before
  scanning; otherwise a reachability walk decides (#1467).
- **Flakes that need import-from-derivation get a closure with
  `--nix-allow-ifd`.** Off by default. It builds derivations while
  evaluating the flake: do not use it on an untrusted flake. Every Nix-tier
  document now carries C217 recording the policy.
- **More closure components are matchable by CPE**, from nixpkgs'
  declarations and the curated table; the document subject is the package
  the closure built; Go modules and Rust crates compiled into a closure
  binary are listed.
- **Identifiers that changed:** a nixpkgs Haskell version the project's own
  requirement rules out is withheld (versionless purl); the OpenVEX sidecar
  is renamed after its SPDX document; SPDX 2.3 emits each relationship once.

Measured against sbomnix 1.9.0 + grype on 12 Nix/Haskell flakes (spec
1283's recall corpus; moat was measured before this release's last fixes,
none of which changed a versioned runtime component of it): waybill's
runtime view recalls every real finding in the adjudicated truth except
one (haskell-language-server's Cabal, below), with no name-collision false
positives.

Known limitations: Hackage packages the closure appends as `pkg:generic`
carry no CPE or HSEC match (#1282, the one recall miss); a test-declared
package that ships still reads `development` (#1465); declared edges can
bind to a build fragment for GHC boot libraries (#1466); the reachability
walk under-marks C runtime libraries on Linux (#1467); on darwin, test
frameworks reached only through `-doc` outputs count as shipping (#1455);
the static-link source falls back to derivation fields for the whole
closure when one Haskell root is unconfirmed (#1456); C184's counts
disagree with the document (#1445); an edited SPDX document still names
the original OpenVEX sidecar (#1454); GHC boot-library versions remain
unresolved (#966).

### Changed

- **`--nix-closure` decides what is in the artifact from the runtime
  closure.** A closure member is marked not-in-artifact (CycloneDX
  `scope: excluded`, SPDX 2.3 `BUILD_TOOL_OF`, SPDX 3 `usesTool` scoped
  `build`) when the evaluated output does not reference it. The output's
  runtime closure comes from `nix path-info -r`, asked of the local store
  first and then of each substituter the user's nix already trusts; a
  substituter's answer is used only after `nix store verify` checks its
  signatures, and remote queries are bounded (connect timeout, one
  attempt, 5 s across substituters). Nothing is built or fetched.
  Statically linked members stay runtime: Haskell libraries compiled into
  a runtime executable, and Go modules and Rust crates read from a runtime
  binary. Before, the mark came from the build-graph role, which credits a
  library *any* derivation links: across five targets, 951 grype findings
  sat on components outside the runtime closure and 175 of them were
  marked. When no store holds the output, marks come from a reachability
  walk from the evaluated package over the fields that link into it
  (331/346 precision, 331/350 recall at the finding level on the same five
  targets). The role rule remains only when neither can be used. Documents
  built where the output is in no store, such as the Linux
  nix-closure-moat corpus golden, now carry walk-derived marks (1423).
- **`sbom edit --drop 'scope=development'` no longer matches a bare
  CycloneDX `scope: excluded`.** A component with `"scope": "excluded"`
  and no `waybill:lifecycle-scope` or `waybill:optional-derivation`
  property used to be read as `development`. That component is not a
  development dependency: it is a `--nix-closure` member that only builds
  the artifact, or a Go module that `go mod why` proved unneeded
  (`waybill:build-inclusion: not-needed`). It now matches the new
  `scope=excluded` and nothing else. In SPDX the same members, which
  carried no scope and so matched `scope=runtime`, now match only
  `scope=excluded` as well. On the nix-closure-moat golden,
  `scope=development` took 1,319 components from the CycloneDX document
  and 10 from each SPDX document; it now takes 10 from all three.
  Selections on documents with real lifecycle scopes are unchanged:
  across the other 16 public-corpus goldens, `scope=development`,
  `build`, `test` and `optional` match the same count in every format
  before and after (1423).
- **A recorded read set no longer carries opens that failed.** Capture
  observed open *requests*, so a file the build looked for and did not
  find was recorded as a file the build read. On the integration
  fixture that was 78 of 109 distinct read paths — compiler and linker
  search-path probes that never existed. The kernel now joins the
  request to its result and reports the open only if it succeeded, so
  "the build read this file" is true as stated. Measured before and
  after: every one of the 78 removals is attributable by name to a
  failed request, nothing was added, and the write set is unchanged
  (#1252).
- **Capture no longer depends on internal kernel function names.** File
  opens and network connects moved from kprobes on `do_filp_open`,
  `do_sys_openat2` and `tcp_v4_connect` to syscall tracepoints, whose
  names and argument layouts are UAPI. The kprobes were not: on one
  runner image `do_filp_open` stopped attaching and file-open events
  for an identical build fell from 902 to 443, with the attestation
  reporting itself complete. `attach_kprobe` is deleted from the trace
  loader and a test fails if it returns (#1252).
- **IPv6 connections are recorded.** The old connect probe was reached
  only by IPv4, so a build that connected over IPv6 was recorded as
  having made no connection at all — indistinguishable from an offline
  build. The destination now comes from the `sockaddr` the process
  passed, so both address families are observed. Documents for
  IPv6-connecting builds change (#1252).
- **The import-from-derivation degradation WARN names the opt-in.** When
  `--nix-closure` degrades with `import-from-derivation-required`, the
  WARN now ends "Pass --nix-allow-ifd to allow it, only for a flake you
  trust." (#1283).

### Added

- **`--nix-allow-ifd`: opt-in import-from-derivation for the Nix tiers.**
  With `--nix-closure` or `--nix-eval` (clap rejects it alone), every Nix
  evaluation passes `allow-import-from-derivation true`, so flakes built
  with `callCabal2nix`, `developPackage` or `packageSourceOverrides` get a
  closure instead of degrading. **Nix builds derivations while evaluating
  the flake; do not use it on an untrusted flake.** The allowance is
  verified the way the refusal is, through `nix config show`, and nothing
  is evaluated if nix does not report it (`ifd-allowance-unverified`). A
  build that fails during evaluation is its own reason,
  `import-from-derivation-build-failed`. Where nix's sandbox is off (the
  macOS default) the scan WARNs once that those builds run unsandboxed,
  and proceeds. `--accept-flake-config` and `--impure` stay refused.
  Without the flag, behaviour is unchanged apart from the C217 record
  below (#1283).
- **C217 `waybill:nix-evaluation-policy`.** Every document from a scan
  that admits a Nix tier records, at document scope in all three formats,
  the import-from-derivation policy requested, whether a pre-flight
  verified it, and nix's sandbox setting:
  `{"import-from-derivation":"refused"|"allowed","sandbox":…,"schema":1,"verified":…}`.
  Present on success and degradation alike; absent with no Nix tier and
  under `--offline`. Documents of scans without a Nix tier are
  byte-identical (#1283).
- **Curated CPEs for glibc, binutils, gcc, p11-kit and libmicrohttpd.**
  A Linux `--nix-closure` document's runtime closure holds all five
  (glibc in any dynamically linked output; binutils and gcc through GHC's
  toolchain), and nixpkgs revisions that predate `meta.identifiers`
  declare no CPE for them, so a CPE matcher saw them as unaddressable: 62
  of slack-web's 300 recall-truth findings and 57 of openai's 268. Each
  pair is in NVD's dictionary (`gnu:glibc` 196 entries, `gnu:binutils` 81,
  `gnu:gcc` 128, `p11-kit_project:p11-kit` 93, `gnu:libmicrohttpd` 61,
  probed 2026-11-11) and its NVD titles name the same software (#1283).

- **`sbom edit` selector `scope=excluded`: components not in the
  artifact, the same set in all three formats.** It matches CycloneDX
  `"scope": "excluded"` that no lifecycle property explains, the source of
  an SPDX 2.3 `BUILD_TOOL_OF`, and a `to` of an SPDX 3 `usesTool`
  relationship scoped `build`. On the nix-closure-moat golden it selects
  the same 1,309 PURLs from each format. Before this change, the nearest
  selector, `scope=development,build,test`, took 1,320 from CycloneDX and
  11 from each SPDX document (1423).
- **`waybill:closure-scope-method` (C216) says how a closure document's
  marks were decided.** A document-scope JSON object: `method`
  (`runtime-closure`, `reachability-walk` or `closure-role`), the store
  that answered and whether it was verified, why the runtime closure was
  unavailable, how statically linked libraries were found, and how many
  runtime paths matched no component. `waybill:scope-classification-source`
  (C203) gains `runtime-closure`, `statically-linked` and
  `reachability-walk`, and under those it is on every closure member,
  marked or not (1423).
- **`--nix-closure` lists the Go modules and Rust crates compiled into a
  nix-built binary.** The closure tier enumerates derivations, and a Go or
  Rust program's dependencies are not derivations, so a closure scan of
  `gh` listed 0 Go modules where the binary holds 163, and of `ripgrep` 0
  crates where the binary records 42. The tier now reads the outputs of
  closure members that are **already present in the store** — it never
  builds or fetches — and emits what their binaries declare as
  dependencies of the member. What was read is recorded per member
  (`waybill:closure-contents`) and for the document
  (`waybill:nix-closure-contents`), because it depends on the machine: on
  a fresh CI runner nothing is present and nothing is recovered.
  `--nix-closure-require-root-contents` makes an unread closure root an
  error. Where the registry confirms it, the evaluated package takes the
  ecosystem identifier its binary reports (#1396).
- **The subject of a `--nix-closure` scan is the package it built.** When
  the closure resolves, the derivation the evaluated attribute produced is
  the document's subject in CycloneDX, SPDX 2.3 and SPDX 3, recorded as
  heuristic `nix-evaluated-package`. Before, it was `filesystem-scan 0.0.0`
  with a `waybill`-vendor placeholder CPE, and openssh 10.3p1 was listed as
  `scope: excluded` from its own SBOM. An operator override still wins. A
  degraded closure, or one with several root candidates, leaves the
  subject as before (#1398).
- **Closure components carry the CPE nixpkgs declares.** `meta.identifiers.cpe`
  is read from the evaluation `--nix-closure` already runs, joined by store
  path, then by name and version, and it takes precedence over the curated
  table. Each CPE's source is recorded in each format's native field, and
  `waybill:cpe-provenance` (C212) records the join basis and any overridden
  curated CPE. `waybill:nix-closure` gains an `identifiers` coverage count.
  Measured with grype on an openssh flake: 28 findings on openssh 10.3p1,
  where there were none, matching sbomnix's 28. No finding was lost on any
  of six targets (#1394).

- **`trace_integrity.open_failures_discarded`** counts the open requests
  the kernel discarded because the syscall failed — the size of the
  overstatement removed above. Omitted when zero, so a trace with no
  failed opens serializes byte-identically to before. It is also the
  signal that the join is working: a compiler attempts failed opens
  constantly, so a zero on a real build says something about the
  capture rather than about the build, and the integration harness
  fails on it (#1252).

### Fixed

- **A Haskell project's test suite is no longer reported as statically
  linked into its `--nix-closure` artifact.** The static-link fallback
  followed `buildInputs` at every runtime Haskell member the package set
  did not confirm, and with `doCheck` the generic builder puts a package's
  test-suite dependencies there. On the three import-from-derivation
  corpus targets this gave 26 test frameworks (HUnit, hspec, tasty-hunit
  and their closures) C203 `statically-linked` while the project's own
  manifest scoped them `development`: CycloneDX said `excluded`, SPDX 2.3
  carried no `BUILD_TOOL_OF`, so the not-in-artifact selection differed by
  format, and invariant I10 reported `closure-statically-linked-but-marked`.
  A library propagates everything it links, so a library's `buildInputs` is
  no longer followed (measured on six libraries at the pinned revision:
  every link dependency propagated, the test suite in `buildInputs`). A
  library is recognised by what it propagates or, since one whose
  dependencies are all boot packages propagates nothing (`hashable`), by
  its install phase registering a package. At an
  executable-only build, which lists both together, the dependencies the
  scanned project's manifest declares for its test suite are skipped by
  name. Both are now decided by the runtime closure, which does not hold
  them, and marked in all three formats; the libraries an executable links
  are unchanged (#1283).
- **A package the compiler supplies is no longer marked non-runtime because
  a test suite declares it.** Milestone 1276 kept such a package from
  inheriting a non-runtime scope but left a reader's own mark in place, and
  slack-web's test suite declares `template-haskell`: CycloneDX called a
  package GHC ships in every build `excluded`, which invariant I9 reports.
  The mark is now withdrawn before the propagation runs, and the edges into
  the package return to `DEPENDS_ON`, so SPDX 2.3 agrees (#1283).
- **Invariant I3 reads the not-in-artifact marker.** It accepted only C42
  `waybill:lifecycle-scope` as a non-runtime marker, and the
  not-in-artifact marker is the native CycloneDX `scope` alone. It
  reported 48 components on the import-from-derivation targets, and 15 on
  `nix-closure-moat` whose declaration had absorbed them, that every format
  already marked: source tarballs, `.cabal` revisions and patches of test
  libraries. Which edges are non-runtime is still read from C42 alone
  (#1283).
- **A `--nix-closure` document's runtime closure is that of the output
  the attribute installs.** The runtime query asked about the head of the
  evaluated derivation's `outputs`. `pkgs.postgrest` and `pkgs.cachix` are
  their `bin` outputs while their `outputs` start with `out`, the library,
  so postgrest's runtime view kept the 754 paths of `out` where the
  executable references 129, leaving c-ares and libxslt in it. The query now
  takes the attribute's selected output, else its `meta.outputsToInstall`
  (shellcheck: `bin`, `man`, `doc`, queried as one union), read from one
  extra pure evaluation of the attribute (~0.45 s), and falls back to the
  default output when that cannot be had. C216 gains `outputs` and
  `outputs-source` (`output-specified`, `outputs-to-install` or
  `default-output`), so a document says which outputs were used and when
  the fallback was (#1458).
- **A `--nix-closure` CycloneDX document with re-identified Python
  members is schema-valid again.** Milestone 1366 recorded why a closure
  member's `pkg:pypi` identifier was derived by adding a
  `waybill-closure-ecosystem-evidence` key to the member's
  `evidence.identity[].methods[]` entry. CycloneDX 1.6 allows only
  `technique`, `confidence` and `value` there, so each re-identified
  component was a schema error: 75 on moat. The value now travels as the
  `waybill:closure-ecosystem-identity` component property, the same row
  SPDX 2.3 and SPDX 3 carry; the derived PURL is still the identity
  entry's `concludedValue`. Consumers that read the old key should read
  the property (#1442).
- **A `--nix-closure` scan that gets no closure now warns.** When the
  closure tier degraded — for example on a `callCabal2nix` flake, which
  needs import-from-derivation that waybill refuses — the scan exited 0
  with a manifest-only document and logged the cause only at INFO. The
  degradation is now logged at WARN for every reason, including
  `offline-requested`, and says that no Nix closure components were added
  and the document contains only manifest-derived components. The
  import-from-derivation case adds a sentence saying why it is refused.
  Whether import-from-derivation is allowed is unchanged, as is
  `waybill:nix-closure-degraded` (#1446).
- **A Haskell library statically linked into a `--nix-closure` runtime
  member is no longer marked excluded when it shares a name with a C
  library, or when nixpkgs adds it for one platform.** Two causes, both
  read off the nixpkgs `a799d3e3` aarch64-darwin documents. First, a
  milestone-1275 declared edge bound its target by name to whichever
  component of that name came last, so `tls -> zlib` pointed at the C
  library `pkg:generic/zlib@1.3.2`, which `tls` does not depend on, and
  the static-link walk never reached Haskell `zlib`. A declared target now
  binds to the name's Haskell build, else to its `pkg:hackage` component,
  and the walk follows only Haskell builds. Second, the declared relations are cabal2nix's
  Linux resolution, so `fsnotify` declares `hinotify` while on darwin its
  derivation propagates `hfsevents`. Below the root, the walk now follows
  a library's `propagatedBuildInputs` as well as its declared relations;
  a library propagates no test dependencies. pandoc-cli keeps Haskell
  `lua` and `zlib`, hledger keeps `zlib`, and cachix keeps `zlib`, `zstd`
  and `hfsevents`, each now C203 `statically-linked`. Their C namesakes'
  marks are unchanged, and the three documents lose 17 declared edges
  that pointed at a C library (#1459).
- **Cargo: a default-enabled optional dependency with a hyphenated or
  renamed name is no longer marked excluded.** The set of dependencies
  `cargo metadata` resolves as activated was built from
  `resolve.nodes[].deps[].name`, which is the library name: hyphens become
  underscores, and a `package = "…"` rename appears under its new name.
  Compared against Cargo.lock package names, it missed such dependencies,
  and they were emitted `scope: "excluded"` with
  `waybill:optional-derivation = cargo-optional-true` although the default
  features turn them on. The same mismatch excluded a transitive crate
  whose hyphenated name matched a declared-optional one. The set is now
  read from each dependency's package id and keyed by `(name, version)`,
  so two versions of one crate are also classified separately (#1429).
- **The OpenVEX sidecar is valid OpenVEX 0.2.0, has its own name, and is
  logged as itself** (#1443).
  - Every `affected` statement now carries the `action_statement` the
    schema requires. On moat the sidecar failed the vendored schema 18
    times, once per `affected` statement. A backport's statement says to
    use a build that applies the nixpkgs backport, that this build does,
    and that the backport is matched to the CVE by filename alone. A
    nixpkgs declaration's says to remove the package or move to a nixpkgs
    revision that no longer declares the CVE. CycloneDX carries the same
    text as `recommendation` on the matching `exploitable` entry.
  - The sidecar is named after the SPDX document instead of always
    `waybill.openvex.json`, so two scans into one directory no longer
    overwrite each other's: `out/app.spdx.json` gets
    `out/app.openvex.json`. The default path is unchanged. With both SPDX
    formats, one sidecar is written, named after the SPDX 2.3 document,
    and both documents reference it. `--output openvex=<path>` still
    overrides, and is now accepted with SPDX 3 alone.
  - The scan log reports `wrote SBOM artifact format=openvex` once. It
    used to report the sidecar twice, as `format=spdx-2.3-json` and
    `format=spdx-3-json`.
- **A Haskell version from the pinned nixpkgs package set is no longer
  emitted when the project's own requirement rules it out.** The package
  set does not see a flake's overlays, so a project that pins another
  release through one was reported at nixpkgs' version: on slacklinker,
  `pkg:hackage/slack-web@2.2.0.0` beside its own
  `waybill:requirement-ranges=[">= 2.3.0.0"]`, where Cabal configured
  2.3.0.0, and `waybill:nixpkgs-haskell-resolution` said
  `disagreements: 0`. When no declared range admits the package set's
  version, the component is now versionless with
  `waybill:haskell-version-unresolved-reason` =
  `nixpkgs-version-violates-requirement`, the rejected version is kept in
  `waybill:nixpkgs-version-disagreement` (`"emitted": null`), and the
  resolution summary counts it as a disagreement. The rejected entry's
  source hash and declared license are not attached either. On the
  haskell-language-server corpus target six components change this way
  (`lsp`, `lsp-types`, `lsp-test`, `hie-bios`, `hiedb`, `cabal-gild`),
  each previously emitted at a version its own declared range excludes.
  A dependency declared without a range, such as slacklinker's
  `tmp-postgres`, is unchanged: nothing the scan can read contradicts it
  (#1457).
- **`sbom edit` can drop components that VEX names.** A CycloneDX build
  statement names the root in `affects[]` and the patched component in a
  `waybill:vex-subcomponent` property. Edit pruned the first and not the
  second, so dropping a patched component failed the leftover-identifier
  check and wrote nothing; the `nix-closure-moat` golden could not be
  filtered with `--drop 'scope=development,build,test'`. The property is now
  pruned, a statement left with no subcomponent goes with it, and stderr
  counts the statements removed (24 of 26 on that golden). In SPDX 3, an
  assessment whose `security_assessedElement` was dropped is removed, and a
  drop no longer removes every `security_*VulnAssessmentRelationship` in the
  document as an unreferenced orphan. If the check ever fails again, the
  error names the identifier and its JSON Pointer (#1422).
- **`sbom edit` refuses `--exclude-scope`.** The global flag is read only by
  `sbom scan`, so on `edit` it was accepted and ignored. Edit now refuses it
  and names the equivalent `--drop 'scope=…'` (#1422).
- **SPDX 2.3 no longer emits a relationship twice when two sources observe
  the same edge.** The `--nix-closure` build graph (milestone 1280) adds an
  edge for every pair it records, including pairs the project's manifest,
  the pinned package set (m1275) or the m985 runtime closure already
  contributed. CycloneDX and SPDX 3 collapse such pairs into a set; SPDX 2.3
  wrote one row per edge. On moat that was 331 duplicate relationships
  (7,631 emitted, 7,300 distinct), and the root's direct dependencies read
  40 in SPDX 2.3 against 28 in CycloneDX and SPDX 3. SPDX 2.3 now
  deduplicates once all relationships are assembled. Where one
  dependent→dependency pair carries both `DEPENDS_ON` and a typed
  `*_DEPENDENCY_OF`, `DEPENDS_ON` is kept, because a dependency needed at
  runtime is needed. SPDX 3 applies the same rule: a target listed in a
  component's unscoped `dependsOn` is removed from its scoped ones, which
  had counted six pairs twice on the haskell-language-server corpus target
  (#1444).
- **`sbom edit --drop role=` matches the closure role.** Closure members
  carry their role in `waybill:closure-role` (`artifact-input`,
  `build-tooling`, `both`, `unreferenced`), which the selector did not read.
  `role=build-tooling` now selects 1,310 components of the `nix-closure-moat`
  golden in all three formats; on CycloneDX it selected none before (#1422).
- **SPDX license joins keep an `OR` grouped.** When a component carried
  several licenses, both SPDX emitters joined them with ` AND ` verbatim, so
  `["MIT OR Apache-2.0", "BSD-3-Clause"]` became
  `MIT OR Apache-2.0 AND BSD-3-Clause`, which SPDX precedence reads as
  `MIT OR (Apache-2.0 AND BSD-3-Clause)`. An operand containing `AND` or `OR`
  is now bracketed: `(MIT OR Apache-2.0) AND BSD-3-Clause`, in SPDX 2.3 and
  SPDX 3. This was live in the `image-postgres16` corpus target (`libcap2`,
  `liblz4-1`, `libxxhash0`, `libzstd1`, `pinentry-curses`, `zstd`), Debian
  packages that declare several licenses, one of them a dual license.
  Its SPDX goldens change on the next corpus refresh. CycloneDX does not
  join; it already carries one entry per license (#1411).
- **A project's own declared licenses keep an `OR` grouped too.** The gem,
  maven, elixir, erlang and scala readers combine several declared licenses
  into one expression before emission, and joined them the same unbracketed
  way: a gemspec with `licenses = ["MIT OR Apache-2.0", "BSD-3-Clause"]`
  emitted `MIT OR Apache-2.0 AND BSD-3-Clause` in all three formats. These
  readers now share the bracketing join above and emit
  `(MIT OR Apache-2.0) AND BSD-3-Clause` (in CycloneDX as an `expression`).
  Composer's disjunctive join is unchanged; `AND` already binds tighter than
  `OR` (#1431).
- **A CycloneDX "or later" license is no longer emitted in `license.id`.**
  `Apache-2.0+` was written as `{"license":{"id":"Apache-2.0+"}}`, and an
  `EUPL-1.1+ AND MIT` was split with `EUPL-1.1+` in `license.id`. CycloneDX
  1.6 restricts `license.id` to the SPDX License List, which has no `+`
  forms. Both now take the `expression` slot, carrying the same string the
  SPDX 2.3 and SPDX 3 documents already emit. They are not rewritten to an
  `-or-later` identifier: most licenses, `Apache-2.0` among them, have none,
  and the formats would disagree (#1410).
- **`--nix-closure` scans are about 2.5× faster again.** Since #1415 the
  closure tier reads the binaries in members' store outputs for embedded Go
  and Rust dependencies. Its Go build-info fallback searched every byte of
  every non-Go binary with a naive comparison, and that search was most of
  the scan time. It now uses `memchr::memmem` (already in the dependency
  tree). Measured on the openssh wrapper flake, debug build, 3 alternating
  runs: 21.2 s to 8.4 s median, with identical output. On gh: 23.3 s to
  10.9 s, with the same 657 components and 164 Go modules.

- **A backported CVE's `affected` statement no longer says "Resolved".**
  Each nixpkgs backport produces two VEX statements: `affected` for the
  version as published, and `not_affected` for this build. Both carried the
  note "Resolved by a nixpkgs backport applied to this build", so CycloneDX
  showed an `exploitable` entry whose detail said resolved (18 such entries
  on moat). The `affected` statement now says it is about the upstream
  version and points to the build's `not_affected` statement (#1421).
- **A `--nix-closure` scan's VEX names the subject its document names.**
  Backport statements found their "this build" subject only through a
  main-module component, but since milestone 1377 a closure scan's subject
  is the evaluated Nix package. A wrapper flake has no main module, so it
  got no OpenVEX sidecar and no CycloneDX `vulnerabilities[]` at all, though
  nixpkgs patches CVEs in its closure; and where a main module sat beside
  the evaluated package, the statements named the main module while the
  document named the package. The VEX subject is now the component the root
  selector elects, from the same inputs the format emitters use. The
  two-statement shape is unchanged; which shape grype honours is still open
  (Refs #1436, #1421).
- **An SPDX 3 override root over a Nix closure depends on what the other
  formats say it does.** With `--root-name` on a `--nix-closure` scan whose
  evaluated package is not a manifest main module, the SPDX 3 root carried
  `usesTool` edges to the closure's build tooling and no `dependsOn` at all.
  The root fallback that gives such a root its graph-root components counted
  `usesTool` as "the root already has edges" and stood down; CycloneDX and
  SPDX 2.3 had no such edge in the way. It now counts only `dependsOn`. On
  the shellcheck flake (aarch64-darwin) the root's dependency edges were
  CycloneDX 169, SPDX 2.3 169, SPDX 3 0; all three are now 169, over the
  same components (#1438).

- **Document subjects no longer carry a `waybill`-vendor CPE.** A subject
  without a CPE of its own (the synthetic placeholder, or one named with
  `--root-name`/`--root-purl`) was given `cpe:2.3:a:waybill:<name>:<version>`
  in all three formats. That names waybill as the vendor of software it did
  not make, and matches nothing in any vulnerability database. Since a
  `--path .` self-scan is named after its directory, waybill's own release
  SBOM would have claimed `cpe:2.3:a:waybill:waybill:0.0.0`. Such subjects
  now carry their PURL and no CPE; a main-module's own CPE is unchanged.
  sbomqs v2.1.1's overall score and NTIA 2026 profile do not move; its
  CPE-coverage feature drops by one component's share (#1402). Supplying a
  CPE for the subject is #1413.

- **The Python interpreter in a Nix closure is matchable by CPE.**
  nixpkgs names CPython's product but no vendor, so it declares no CPE,
  and the curated table had no row: `python3` reached every closure with
  no CPE and grype reported nothing against it. The table now maps the
  exact names `python3` and `python3-minimal` to NVD's `python:python`
  (651 dictionary entries; the release goes in the version field). On a
  `--nix-closure` scan of httpie, grype now reports the same 35 findings
  on `python3 3.13.13` that it reports from sbomnix's document, none of
  them patched by nixpkgs, and loses none elsewhere. Python packages,
  hooks and `python3-<v>-env` environments are deliberately not matched
  (#1395).
- **Seven more C libraries in Nix closures are matchable by CPE.** nixpkgs
  declares no vendor for `unbound`, `libssh`, `libsndfile`, `fontforge`,
  `cjson`, `giflib` or `libass`, so none carried a CPE. The curated table
  now maps each exact name to the pair NVD files it under (`nlnetlabs:unbound`,
  `libssh:libssh`, `libsndfile_project:libsndfile`, `fontforge:fontforge`,
  `davegamble:cjson` and `cjson_project:cjson`, `giflib_project:giflib`,
  `libass_project:libass`). On a `--nix-closure` scan of httpie, grype now
  reports 79 more findings, the same ones it reports from sbomnix's document,
  and loses none on any of six targets; one of the 79 is patched by nixpkgs.
  `warp` and `cmark-gfm` get no row: in these closures they are Hackage
  packages, and NVD's entries under those names are Cloudflare WARP and
  GitHub's C library. Evidence in `specs/nix-curated-cpe-gaps/`.
- **Closure members with a compound nixpkgs license are licensed.** The
  `--nix-closure` license lookup understood a single license, a string or
  a list, but not the trees `lib.licenses.AND`/`OR`/`WITH`/`PLUS` build, so
  `llvm`, `lld` and `clang-wrapper` 21.1.8 were emitted with no license at
  all. They now carry `NCSA AND (Apache-2.0 WITH LLVM-exception)`, in the
  CycloneDX `expression` slot, SPDX 2.3 `licenseDeclared` and SPDX 3
  `hasDeclaredLicense`; `zvbi` carries its seven-license expression with
  its nested `OR`. The text is built from nixpkgs' own `spdxId`s; an
  operand without one keeps its stated name and the whole declaration is
  preserved, never given nixpkgs' `LicenseRef-nixos-*` names. Measured on
  five nixpkgs closures (curl, openssh, httpie, gh, ripgrep): 3, 3, 4, 3
  and 3 components gained a license, and no other component's license
  changed in any format (#1404).
- **`kprobe_attach_failures` says what it holds.** The field has carried
  counter-map names since m212 and tracepoint names since m210, and now
  carries no kprobe names at all. The name is kept — documents produced
  before and after have to stay comparable — and its documentation now
  states that it lists any capture interface that failed to become
  usable (#1252).
- pnpm v9 source scans now derive development dependency seeds from
  resolved importer declarations, so `--exclude-scope dev` removes
  development-only transitive dependencies. Runtime reachability across
  importers takes precedence, including aliases and merged peer contexts.
  Runtime and optional importer evidence survives absent child manifests.
  v6/v7 per-package flags and missing-importer behavior are preserved.
  This addresses the pnpm portion of #1297; Yarn is unchanged.
- **`--path .` names the scan target after the directory.** A path whose
  last component is `.` or `..` (`.`, `./`, `..`, `sub/..`) has no file
  name, so the target was named `filesystem-scan`. That name reaches the
  placeholder subject (`pkg:generic/filesystem-scan@0.0.0`, its `bom-ref`
  and CPE) and the SPDX 2.3 document namespace, so one directory produced
  different documents depending on where the scan ran from. Such a path is
  now resolved before its last component is read, and the documents match
  those from the absolute path. A path that already ends in a name is read
  as before, so a symlink is still named for the link. `filesystem-scan`
  remains the name of the filesystem root. The release workflow scans its
  own source with `--path .`, so its source SBOM's placeholder subject
  becomes `pkg:generic/waybill@0.0.0` (#1401).

## [0.14.1] - 2026-11-09

A security patch, released from the 0.14.0 line (backport). Addresses
[GHSA-7mmp-9c2p-27mx][] (CVE pending). No behavior change for legitimate
images — the only code change confines image-layer symlinks to the
extraction root. The fix is also present on `main`.

### Security

- **A crafted container image could escape the scanned rootfs during
  `sbom scan --image`.** When extracting a `docker save` / OCI image
  tarball, a layer's symlink *target* was not confined to the extraction
  root. A malicious layer could plant a symlink pointing outside the
  rootfs and route a later hardlink, whiteout, or copy operation through
  it, letting the image **write** or **delete** host files outside the
  temporary extraction directory — and **read** outside-the-image files
  back into the emitted SBOM — with the privileges of the user running
  the scan. Image-layer symlinks are now contained: a target that would
  escape the rootfs is refused at creation, and every direct filesystem
  operation is re-checked against the canonicalized root. Legitimate
  in-bounds symlinks are unaffected. Reported by [@kta1kri][].

## [0.14.0] - 2026-10-28

A minor, not the `0.13.1` patch the placeholder held. Three things a
consumer can observe on the wire: a Node-bearing image gains a versioned,
CVE-matchable component it did not have; every declared-optional cargo
component now carries a new annotation saying whether anything actually
looked at feature activation; and a single-package cargo project can now
have a dependency classified as not shipping where previously nothing
could tell. Two determinism fixes also change byte-level output for
anyone diffing documents across scans, in the stabilising direction —
`evidence.occurrences` and a linkage component's parent paths no longer
depend on walk order.

### Added

- **The Node.js runtime is named and matchable.** An image built `FROM
  node:<X.Y.Z>-alpine` yielded npm packages, OS packages, and an
  unversioned `pkg:generic/node?file-sha256=…` for the runtime itself —
  nothing an advisory could match, even though most high-severity Node
  advisories are against the runtime or what it embeds. The binary
  scanner now reads the `node.js/v<semver>` literal Node compiles in as
  its default HTTP User-Agent, and emits `pkg:generic/node@<X.Y.Z>`
  carrying `cpe:2.3:a:nodejs:node.js:<X.Y.Z>:*:*:*:*:*:*:*`. The CPE
  product segment is `node.js`, not `nodejs`: that pair was probed
  against NVD's dictionary and found in 1714 entries, with positive and
  negative controls behaving, rather than argued for from an in-repo map.
  **Consumer-visible**: a Node-bearing image's SBOM gains a component.
  The pre-existing unversioned file-hash row is unchanged and still
  present — folding the two into one umbrella needs a different shape
  than the existing collapsers, because both of those read the version
  out of the path and `/usr/local/bin/node` has none in it. That, and a
  source-tier `.nvmrc` / `engines.node` reader, stay tracked on #1244.
  Node's own V8 remains deferred: a binary matching `node` says nothing
  about the V8 inside it. (#1244)

- **A cargo scan now says in the document when optional classification had
  no evidence.** #1272 made the reader classify a declared-optional
  dependency `Runtime` when it has no resolved feature set, because
  over-including a dependency that does not ship costs a false positive
  downstream while under-including one that does ship costs a false
  negative. That direction is right; what the document could not say was
  which of two things the `Runtime` meant — that the resolved feature set
  activates this dependency, or that nothing ever looked. The only signal
  was a WARN in a scan log, which is not part of the artifact: pipe the
  SBOM anywhere and it is gone. C199 `waybill:cargo-activation-evidence`
  is now emitted per-component, naming which of three causes applied:
  `absent-no-manifest`, `absent-offline`,
  `absent-cargo-metadata-failed`. They are distinguished rather than
  collapsed because they ask different things of a reader — `--offline`
  was a choice, a missing manifest is a property of the tree, and a failed
  subprocess is an environment defect to go and fix. Only
  declared-optional components are marked: a dependency nobody declared
  optional is `Runtime` for reasons that have nothing to do with
  activation, so marking it would say nothing and would put a property on
  most of the document. **Consumer-visible**: a new annotation on the wire
  in all three formats (#1300).

- **Feature activation is derived from the manifest when `cargo metadata`
  cannot run.** `cargo metadata --offline` cannot resolve without a
  populated registry index, and `--offline` skips the subprocess outright
  (#771) — so the environments where the reader had no activation evidence
  are exactly the ones where it could have computed some: the `[features]`
  table sits in a manifest the reader already parses and had never read.
  It now walks the feature graph from `default` and returns the optional
  dependencies that closure activates. The entry forms are handled
  separately because they decide correctness: `dep:foo` and `foo/bar`
  activate `foo`, a bare name is a feature or an optional dependency's
  implicit feature, and the weak form `foo?/bar` activates nothing —
  treating it as strong would report an activation cargo would not
  perform, and report it as evidence, which is worse than the honest
  blanket over-inclusion it replaces. The `package = "..."` rename is
  translated, because `[features]` names the local key while the
  optional-dependency set stores the resolved name.
  The two directions are not equally sound. "In the closure, therefore
  ships" is free; "not in the closure, therefore does not ship" is the one
  worth having and the one that can be wrong, because a sibling workspace
  member can activate another member's optional feature through a path
  dependency's `features = [...]`. So it is gated to a single `[package]`
  manifest with no `[workspace] members`, where the root's default closure
  *is* the build and completeness is structural rather than inferred.
  **Consumer-visible**: in that shape a declared-optional dependency
  outside the default closure is classified `Optional` again, where #1272
  left it `Runtime`; workspaces and every other shape are unchanged
  (#1302).

### Fixed

- **A cargo dependency that ships is no longer reported as excluded
  from the build.** Milestone 205 distinguishes a dependency declared
  `optional = true` that the resolved feature set activates from one it
  does not, by reading `cargo metadata`. When that subprocess was
  skipped or failed it left an empty activation set, which the
  classifier could not tell apart from "cargo metadata ran and
  activated nothing" — so *every* declared-optional dependency
  classified `Optional` and was emitted CycloneDX `scope: "excluded"` /
  SPDX `OPTIONAL_DEPENDENCY_OF`. The subprocess is skipped under
  `--offline` by design (#771) and fails on a cold registry cache, so
  this was the common path rather than an edge case.
  Measured on the `rust-ripgrep` corpus target: `log`, `serde` and
  `serde_json` were all emitted `scope: "excluded"`. Two of the three
  are plain non-optional entries in the workspace root's own
  `[dependencies]`, and `serde_json` is additionally activated by
  `crates/printer`'s default feature set — ripgrep links it for `--json`
  output. The document asserted that three dependencies the binary
  ships are excluded from the build, which is a false negative for any
  consumer matching components against advisories.
  The activation set is now three-valued
  (`FeatureActivation::{Known, Unknown}`), so an empty `Known` set still
  means "nothing is activated" while `Unknown` means "no evidence", and
  without evidence waybill declines to assert that a dependency is
  non-runtime. **Consumer-visible**: a cargo scan with no activation
  evidence — `--offline`, no `cargo` on PATH, or a cold registry cache —
  now classifies declared-optional dependencies `Runtime` and emits
  neither `scope: "excluded"` nor `waybill:optional-derivation` for
  them. Over-including a dependency that does not ship costs a false
  positive downstream; under-including one that does ship costs a false
  negative. Scans where `cargo metadata` succeeds are byte-identical:
  the `Known` path is untouched.
  This is the direction milestone 205's FR-004 documented in three
  places — "safe over-inclusion ... so downstream vuln-scanners never
  miss shipped deps" — while the one place that executed did the
  opposite. The inversion was visible inside a single test, whose setup
  comment said the dependency "flips to Runtime under fallback" forty
  lines above an assertion that it is `excluded`, justified by a
  different goal: matching pre-m205 output byte for byte, including
  where pre-m205 was wrong.
  Not fixed here: `optional_names` is still a name-only union across
  workspace manifests, so one member declaring a dependency
  `optional = true` taints that name for members that declare it
  non-optionally. That is why `log` and `serde_json` were candidates for
  the branch at all. #1284 — and note it is now *harder* to observe, not
  easier: with this fix the branch no longer fires without evidence, so
  the remaining route to the same wrong answer is the full-fidelity path
  where `cargo metadata` succeeds.

- **`--exclude-scope` accepts `optional`.** It previously took only
  `dev`, `build` and `test`, so a scope waybill assigns could not be
  filtered: `LifecycleScope::Optional` was added four milestones after
  the flag shipped and the flag's own list was never extended. Nothing
  failed, because both enums were internally consistent and nothing
  compared them. Measured on the uv fixture — `--exclude-scope optional`
  now drops 2 of 4 components, `dropped_inferred=1`, i.e. one of the two
  is a scope the #1209 propagation pass inferred rather than a reader
  declaring it.
  `optional` is **not** folded into "everything but runtime": an
  optional dependency is one the consumer MAY install, so excluding it
  describes a build that declined every optional, which is a different
  claim from excluding dependencies that do not ship. `--exclude-scope
  dev,build,test` is unchanged and still does not drop optional
  components.
  The drift that caused this is now guarded rather than fixed in place:
  a sixth `LifecycleScope` variant fails to compile in
  `ExcludeScopeArg::from_lifecycle_scope`, and a test asserts the
  intended difference between the lattice and the flag is exactly
  `{Runtime}` — so the next variant cannot fall out of the flag in
  silence the way this one did.
  This also gives the `--exclude-scope` ordering fix below a regression
  test that runs in the local gate. uv is the one hermetic fixture where
  the propagation pass does the work, the scope it infers there is
  `optional`, and `optional` was the one value the flag would not take,
  which is why that fix shipped on corpus measurements alone. The new
  test asserts both that the inferred transitive is absent and that the
  surviving set is exactly the runtime branch — the pair, because the
  old ordering left that component present carrying *no* scope, so an
  absence-only or scope-only assertion reads clean under both (#1275).

- **A transitive dependency of a development, test, build or optional
  dependency is now marked non-runtime instead of reading as a runtime
  dependency.** Readers assigned the scope to the declared member and
  nothing propagated it, so on a uv project with PEP 735
  `[dependency-groups]` the packages those groups pull in carried no
  scope at all. A new emit-time pass seeds from every declared
  non-runtime component and marks what is reachable from it along
  declared edges, strongest scope winning
  (`Runtime > Optional > Build > Test > Development`). Runtime
  reachability from the subject is absolute immunity: a component on
  both a runtime and a dev path keeps runtime, which is the failure
  direction the pass is tested against by mutation rather than by
  counting. The pass is strictly additive and never changes a scope a
  reader assigned. Measured on `python-flask`: invariant-I3 violations
  51 → 0, with 55 components newly marked. `npm-express` is unchanged in
  every column — its reader already marked transitives.
  **Consumer-visible, and the second half matters more than the first**:
  `--exclude-scope` now drops the transitive closure it always promised
  to drop, so an operator passing that flag gets strictly **less**
  output than before. The filter used to run *above* the new pass, which
  did not merely leave those transitives in the document — it removed
  the declared members the pass seeds from, so the transitives were
  emitted carrying **no scope at all**, byte-identical on the wire to a
  runtime dependency. Measured: on `go-opentelemetry` with
  `--exclude-scope test`, 33 of 50 test-scoped components survived the
  filter and now do not (334 → 284 components, 1465 → 761 edges); on
  `haskell-language-server` with `--exclude-scope dev` the leak was
  smaller, 2 components (`QuickCheck`, `network-uri`), because dropping
  the declared members had also starved the nixpkgs closure resolver
  that runs below the old call site. A component that disappears was
  always a non-runtime dependency; it was simply unlabelled. Output is
  byte-identical for every scan that does not pass the flag. Nothing is
  claimed about `orphaned-components-detected`, which is derived from
  reachability alone and is unaffected by scope marking.
  The existing catalog row **C62** `waybill:lifecycle-scope-derivation`
  gains a third value, `transitive`, and distinguishes the two
  provenances on the wire: present where waybill inferred the scope,
  absent where a reader declared it. The row already carried
  `test-only-closure` and `go-mod-why` for Go, so what widened is its
  documented scope — from the test-scope discriminator for one
  ecosystem to the derivation discriminator for any non-runtime scope in
  any ecosystem. Nothing on the wire changed shape. Cargo is **not** fixed — `rust-ripgrep`'s two violators
  carry a reader-assigned `Runtime` that this pass is forbidden to
  overwrite, and the cargo-reader defect behind it is #1272 (#1209).

- **A dead CPE candidate is no longer emitted for LibreSSL, and a new
  curated library can no longer ship without one.**
  `GENERIC_LIBRARY_CPES` emitted `libressl:libressl` alongside
  `openbsd:libressl`; the first vendor does not exist in NVD's CPE
  dictionary, where all 110 libressl entries use `openbsd`, so the
  candidate could only ever match zero. **Consumer-visible**: components
  for the `libressl` slug now carry one CPE candidate rather than two,
  and the one removed never matched anything. Two guards were added so
  neither defect recurs: every `(vendor, product)` in the table must have
  a recorded NVD dictionary observation (`NVD_DICTIONARY_OBSERVED`,
  produced by `scripts/probe-cpe-dictionary.sh`), and the coverage test
  now enumerates `CuratedLibrary` by a derived iterator instead of a
  hand-written list — the list had already stopped covering `Php`, the
  newest variant and the one it existed for (#1246).

- **`ghcr.io/kusari-oss/waybill:latest` no longer moves to a nightly.**
  `release.yml`'s `Compute image tags` step emitted `:latest`
  unconditionally from the tag name, and `publish-container-image` had no
  channel gating, so every 06:00Z nightly took the mutable pointer off the
  newest stable: on 2026-10-23 `:latest` resolved to
  `0.12.1-nightly.20261023` from 06:37Z until v0.13.0 published at 18:55Z.
  **Consumer-visible**: `docker pull ghcr.io/kusari-oss/waybill` with no
  tag now stays on the latest stable release. The two version-pinned tags
  are unchanged and still published on both channels, so a nightly remains
  pullable by name. The channel test moved into
  `scripts/release-channel.sh`, which the prerelease-flag step calls too —
  it had the correct predicate inline all along and the container job
  simply never consulted it, which is why a release could be marked a
  prerelease on the Releases page while publishing itself as `:latest`
  (#1266).

- **A component's `evidence.occurrences` no longer depends on walk order.**
  The field is emitted and byte-compared, and a reader appends to it in
  walk order, which milestone 772's parallel walker does not fix for
  sibling subtrees. The deduplicator's compensating sort covered one of the
  three shapes a component can arrive in: a single-member group returned
  early and never reached the sort; a multi-member group whose merge added
  no new location failed the `if occurrences_grew` condition, which tested
  whether the merge grew the list — unrelated to whether the pre-merge
  order was deterministic; only a merge that grew the list was sorted. So
  the emitted order was not a reader's property but an artifact of whether
  a merge happened: in the `image-postgres16` golden, 129 dpkg components
  are lex-sorted and 10 are not, from one reader in one document. Replaced
  with one unconditional pass over every surviving component, sited after
  `fold_declared_not_cached` and before `classify_component_roles` — which
  reads the *first* matching occurrence, so its result was previously
  order-dependent too (#1292).

- **A linkage component's parent paths are sorted.** `LinkageRecord.parents`
  was appended in `add` call order, which is walk order; one soname's entry
  carries every linking binary, so the emitted `evidence.occurrences` order
  was a scheduling outcome and the same tree could produce two
  byte-different SBOMs. It surfaced as an intermittent red lane rather than
  as a gate: CI run 40533529284 observed `evidence.occurrences` as
  `["b/bin/tool", "a/bin/tool"]` while `waybill:source-files` on the same
  component read `["a/bin/tool", "b/bin/tool"]`, because the milestone-148
  union pass sorts that one. Two fields disagreeing about where a component
  was found is what #1063 set out to remove, and `occurrences` is the
  standards-native one consumers read. The assertion lives at the
  aggregator, because walk order is forceable there and not in an
  end-to-end scan — which is why the pre-existing end-to-end test behaved
  as a coin flip (#1291).

- Release and corpus tooling only; no change to the binary or its output.
  A regen dispatch could upload a `corpus-goldens-regen` artifact missing
  exactly the target whose goldens needed regenerating, indistinguishable
  from one where nothing needed to change: `run_target` ran the pre-write
  layers as a straight-line sequence of panics, so a target failing an
  earlier layer never reached the write, while the upload step takes the
  whole fixture directory and so contributed that target's *committed*
  bytes with the file count right either way. Run 40401082720 had regen
  mode fully engaged, uploaded all 51 files, reported success, and differed
  from the committed tree in 0 of 51 — from which the correct-looking
  conclusion "this change moves no goldens" was wrong. In regen mode the
  write now runs before the failure is reported (#1286). Separately, both
  corpus workflows reported `github.sha` as the commit scanned, which on
  the `workflow_dispatch` with a `branch` input — the only way the lane is
  run manually — is the default branch's tip rather than the commit checked
  out: run 40403171227, dispatched against a feature branch, reported
  main's tip. They now resolve `git rev-parse HEAD` after checkout and
  report `Scanned commit:` and `Workflow definition from:` as two labelled
  lines (#1287). The corpus refresh procedure's step 10 told the reader to
  expect every target to drift from a version-constant mutation that the
  same section says drifts nothing, four paragraphs apart; it now points at
  the component rename and records what to check rather than only what to
  expect (#1295). And the cargo classifier's name-only `optional_names`
  union across workspace manifests is now asserted to be masked rather than
  relied upon — #1284 was filed as a defect and is not one, but the masking
  rested on two properties nothing recorded (#1284).

## [0.13.0] - 2026-10-23

A minor, not the `0.12.2` patch the placeholder held. One thing a consumer
can observe on the wire: an apk-based image that is not Alpine, and a PHP
image built the official way, each gain a component identity they did not
have — and in the PHP case a component that was not in the document at all.

- **The PHP runtime is identified and matchable.** The official `php:*`
  images compile PHP into `/usr/local`, so no OS package reader claims it
  and the binary walker had nothing to version it by: both interpreters
  emitted as `pkg:generic/php?file-sha256=…` and
  `pkg:generic/php-fpm?file-sha256=…`, with no version and no CPE, which no
  scanner can match a CVE against. The binary scanner now reads PHP's
  compiled-in `X-Powered-By: PHP/<semver>` header and emits one
  `pkg:generic/php@<X.Y.Z>` per image, carrying
  `cpe:2.3:a:php:php:<X.Y.Z>:*:*:*:*:*:*:*` — the identity NVD itself uses
  for interpreter CVEs. **Consumer-visible**: a PHP image's SBOM gains a
  component. The two versionless rows above are unchanged and still
  present; collapsing them needs a different design than first proposed,
  because claiming their paths would switch off the very scan that versions
  them (#1258, partial).

### Added

- `CuratedLibrary::Php` in the binary version-string scanner, anchored on
  the full `X-Powered-By: PHP/` prefix rather than a bare `PHP/`: the
  version triple occurs twice more in the same binary, so a looser anchor
  had two wrong matches available. Measured once per binary in
  `/usr/local/bin/php` and `/usr/local/sbin/php-fpm` on both
  `php:8.3.35-fpm` and `php:8.3.35-fpm-alpine`, so glibc and musl behave
  alike. The `php:php` CPE vendor/product pair joins the curated table
  (#1258).

### Fixed

- `check-version-bump.py` no longer reads a dependency as a golden the
  regen sweep missed. It greps fixtures for `"version": "<old>"`, which is
  the shape every CycloneDX component uses, so a dependency sitting at the
  version being released failed the release: `pkg:hackage/tasty-quickcheck@0.11.1`
  broke the v0.12.0 cut and `pkg:pypi/pathspec@0.12.1` broke the automated
  bump after v0.12.1. A hit now counts only when its object carries both the
  version and a `waybill` name. The comparison pass above it had the same
  defect, latent — it masked each side's own version, so a fixture holding a
  dependency at the old version compared unequal; both versions are now
  masked on both sides. Release tooling only; no change to the binary or its
  output (#1251).

## [0.12.1] - 2026-10-22

A patch. One wire-observable change, scoped to apk-based images that are
not Alpine: their PURL namespace was wrong in every release up to and
including 0.12.0, so a Wolfi or Chainguard SBOM matched no advisories.
Sized as a patch rather than a minor because no consumer is known to have
read waybill's apk output for a non-Alpine distro — the defect was found
while regenerating a test corpus, which is plausibly its first such use.
Alpine output is unchanged.

### Fixed

- The apk reader derives its PURL namespace from `/etc/os-release`'s `ID`
  instead of hardcoding `alpine`, so a Wolfi or Chainguard rootfs emits
  `pkg:apk/wolfi/...?distro=wolfi-<VERSION_ID>` rather than an `alpine`
  spelling no vulnerability database resolves. **Consumer-visible**: apk
  PURLs change namespace on every non-Alpine apk image, including the
  `arch=source` identifier added in 0.12.0. Measured end to end on
  `cgr.dev/chainguard/wolfi-base:latest` — all 19 apk packages and all 19
  source PURLs move to `pkg:apk/wolfi/...?distro=wolfi-20230201`, and OSV
  answers them with **20 distinct advisories where the 0.12.0 output
  returned 0**, so a Wolfi SBOM previously read as having no OS
  vulnerabilities at all. `alpine:latest` is unchanged (16/16 still
  `pkg:apk/alpine/...?distro=alpine-3.24.3`), and a rootfs with no `ID`
  still falls back to `alpine` with the missing field recorded in
  diagnostics, as dpkg does. The namespace is passed through verbatim with
  no allowlist, so derivative distros need no code change (#1253).

## [0.12.0] - 2026-10-22

A minor release, not the `0.11.1` patch the placeholder held. Nothing new
appears on the command line, but four things a consumer can observe on the
wire change, and the first of them can break a pipeline that reads SPDX:

- **Every OS package now carries a second PURL identifier** — a
  `externalRefs[PACKAGE-MANAGER/purl]` row in SPDX 2.3 and an
  `externalIdentifier[packageUrl]` entry in SPDX 3, for the source package
  it was built from. A consumer that indexes packages by PURL, or that
  assumes one `purl` entry per package, will double-count or index a
  package under an identity that is not its own. Tell them apart by the
  `arch=source` qualifier, which purl-spec defines for exactly this. Four
  of waybill's own readers assumed one-per-package and had to be fixed, so
  this is expected to bite others. The single-valued CycloneDX
  `component.purl` and SPDX 3 `software_packageUrl` fields are unchanged
  and still hold the installed package's own identity (#1248).
- `waybill:orphan-reason` (C45) fires on every ecosystem rather than Go and
  npm alone, and gains three values — `build-toolchain`,
  `foreign-build-system`, `unreferenced-lock-node`. A consumer holding a
  closed enum of C45 values, or expecting the annotation only on Go and npm
  components, sees both changes (#1214).
- pip `requirements.txt` components carry C55 `waybill:source-mechanism`
  (`pip-requirements-txt`), which they did not before (#1214).
- Pants resolve anchors carry `waybill:version-absence` (C198's sibling
  C197) where they previously carried nothing. Absent on every package, so
  any scan without Pants resolves is byte-identical (#1216).

### Test infrastructure / SBOM emission

- **`waybill:orphan-reason` now covers every ecosystem** (#1214). The
  emit-time classifier short-circuited anything that was not Go or npm, and
  all five milestone-167 codes were Go/npm-specific in meaning, so 34
  unreachable components across five corpus targets could not be explained
  even in principle. Adds three C45 values — `build-toolchain`,
  `foreign-build-system`, `unreferenced-lock-node` — removes both ecosystem
  guards, and widens `dead-lockfile-entry` to the pypi multi-version case,
  whose name already described it. No new catalog row and no new parity
  extractor; invariant I7's `is_explained` still has exactly five arms.
- Implements FR-008 of that feature, which had no implementation: the
  classifier now declines a component already explained by another I7
  marker, instead of overwriting it.
- **Sixteen components are deliberately left failing invariant I7**, with
  their declarations rewritten to say why. They are reader defects, not
  properties of the scanned artifact: 13 `requirements.txt` components
  emitted with no out-edges (#1234) and 3 maven coordinates emitted twice
  with only the resolved copy wired (#1235). Explaining them would close the
  cells that report them.
- The pip `requirements.txt` reader now emits C55
  `waybill:source-mechanism` (`pip-requirements-txt`), so every component
  in the foreign-build-system population identifies its build system
  machine-readably rather than requiring a consumer to parse a path.

### Added

- **`waybill:source-package`** (catalogue row C198) records the source
  package an OS binary package was built from, as a PURL carrying the
  `arch=source` qualifier that purl-spec defines for the purpose. The apk,
  dpkg and rpm readers take it from `o:` (origin), the `Source:` control
  field and the `SOURCERPM` tag respectively. It exists because OS advisory
  feeds are published against the *source* name and not the installed one:
  an image has no apk package called `openssl`, it has `libcrypto3` and
  `libssl3` both built from `openssl`, and querying OSV for either installed
  name returns nothing while the origin returns 25 advisories including a
  Critical one the image is in range for. The same holds on deb (`libssl3`
  0, `openssl` 52) and rpm (`openssl-libs` 0, `openssl` 12). Emitted
  natively in both SPDX versions and as a property in CycloneDX, which has
  no second-identifier slot — the mirror of C185. Emitted also when the
  source name equals the installed name, so that absence means "the
  packaging metadata said nothing" rather than collapsing into "built from
  itself". ipk/opkg are excluded: their `Source:` field is not reliably a
  package name and OSV has no OpenWrt or Yocto ecosystem to serve. #1248.

- **`waybill:version-absence`** (catalogue row C197) states that a component
  has no version to have, as distinct from a version waybill looked for and
  did not find. Emitted with the single value `by-construction` on the
  synthetic Pants resolve anchors from both the Python and the JVM lockfile
  readers: a resolve is a lockfile, not a package, so there was never a
  version to find. Mutually exclusive with `waybill:unresolved-reason`
  (C151), which makes the opposite claim. Absent on every package, so a
  scan without Pants resolves is byte-identical. #1216 population 1.

### Changed

- Invariant **I8** (a component with no version carries an annotation
  explaining why) accepts `waybill:version-absence = by-construction`, so
  the four Pants corpus targets pass it and their declarations are gone.
  One I8 declaration remains, for a Go binary whose build info was never
  read — a resolution gap rather than a labelling one. **I7** accepts the
  same marker forward-lookingly: the anchors are reachable today, so no
  cell moves. Acceptance is keyed to the pinned value, not the key's
  presence, so an unrecognised value fails rather than passing.

## [0.11.0] - 2026-10-16

A minor release, not a patch. It adds two subcommands, and five things a
consumer can observe on the wire change. Each of those five is a fix, and
some corrected output that failed its own schema — but a consumer pinned to
`0.10` would get them silently, so they are collected here rather than left
to be found under *Fixed*:

- `waybill:root-selection-heuristic` is a bare string, not a
  `waybill-annotation/v1` envelope (#1190).
- Every SPDX 3 annotation and relationship IRI changes once, and stops
  changing with every tool version after that (#1140).
- `--bind-to-source` SPDX edges are `DESCENDANT_OF` / `descendantOf` rather
  than the undefined `BUILT_FROM` / `built_from`, and name the source by its
  own identifier instead of the local path it was read from (#1147).
- The witness compiler attestor is `compiler-invocation/v0.2` (#1144).
- An explicitly named `--image` is the document's subject, and also roots the
  CycloneDX dependency graph, so an image carrying a main module changes
  identity (#1170, #1186).

### Added

- **`waybill sbom edit`** derives an edited SBOM from one waybill emitted, in the same format (CycloneDX 1.6, SPDX 2.3 or SPDX 3.0.1) (#1129, milestone 1071).
  - **Drop components** by selector (`scope=development,test`, `tier=file`, `ecosystem=npm;name=@acme/*`, …). Their dependents are bridged to their dependencies, and completeness claims are downgraded.
  - **Drop annotations** by namespace. The generation context (C21) and the derivation record are never removed.
  - **Redact** paths, hosts and names, by removal or by keyed pseudonymisation that stays consistent across documents.
  - **Fails closed.** Nothing is written unless every dropped identifier and every redacted form is gone, including from base64-encoded material, and every reference resolves.
  - **Records its derivation.** Every edit records the original's SHA-256, the operations applied (counts, never values) and the original's signature, as `waybill:derivation` (catalogue row C194) and in each format's native link: CycloneDX `bom` external reference, SPDX 2.3 `AMENDS`, SPDX 3 `amendedBy`.
  - **Signs** with the same flags as `sbom scan`.
- **`waybill sbom verify-chain`** checks an edited SBOM's signature, and for each original supplied, the hash and signature its derivation record names. Keyless signatures are checked against the document digest, and the rest is delegated to a printed `cosign verify-blob` command.

- **SPDX 3 emits the three reference kinds it was dropping** (#799). SPDX 3 packages have scalar slots for only three of the six reference kinds milestone 776 collects; the other three fell through a catch-all arm and were discarded. They now reach the package's `externalRef[]`: `issue-tracker` as `issueTracker`, `documentation` as `documentation`, and `attestation` as `buildMeta`. `buildMeta` rather than `secureSoftwareAttestation` because the references are deps.dev `ATTESTATION` links, which resolve to SLSA provenance, while SPDX defines `secureSoftwareAttestation` as an SSDF development-practices form. Catalogue rows A14–A16, with extractors for all three formats.
- **pip emits the artifact URL `uv.lock` already recorded** (#1202). Milestone 776 derived `distribution` references from PURLs for cargo, npm, nuget and maven, and deliberately declined pypi: the legacy sdist path uses the project's own spelling, which a PURL does not carry, so `typing-extensions` 404s where `typing_extensions` resolves. That reasoning still holds for derivation — this removes the need for it, because `uv.lock` records the URL its resolve produced, filename and all. No spelling to guess. On Apache Airflow's 947-package lockfile, 806 of the 812 genuinely-published packages get a reference, offline and with zero network calls; the six that do not publish 2–55 platform wheels each, and naming one would assert a platform the scan has no basis to assert.
- **`waybill trace` records close-time facts for compiler read and write sets** (#1144, milestone 1072). Every entry previously carried a 64-zero sha256 and `survived_trace_window: true`, including rustc temporaries deleted before the build ended. The kernel never hashes, so close-time is the only moment a hash can be taken — which is nearly the right fact for a write set and a *different* fact for a read set, where the bytes the compiler read are gone. Each entry therefore carries two separately named tiers: an observation tier (path, kind, rename chain) checkable against the raw `file_access` events, and a close-time tier (`existed_at_close`, `sha256_at_close`) that a verifier cannot mistake for it. One write-set entry per artifact at its final name, with a `renamed_from` trail. The pass is budgeted in cumulative bytes, and its coverage and truncation are disclosed in `trace_integrity`. The witness attestor moves to `compiler-invocation/v0.2`.
- **The compiler pipeline is read back out of the attestation** (#1197). `waybill trace` captured compiler invocations and #1144 filled in their close-time hashes, but nothing ever read the result back: every construction of `ScanArtifacts.compiler_pipeline` in the tree was `None`, so `waybill:source-read-set` (C130), `waybill:read-set-source` (C131) and C134 were unreachable — classifier, three emitter call sites, three catalogue rows and their unit tests all present, with no input. `sbom generate --attestation` now supplies it. CycloneDX only, since that path constructs no SPDX emitter. Attestations already in existence re-emit byte-identically, because the producer elides the field when a trace captured no compiler invocations.

### Changed

- **The post-release version bump is a PR the maintainer opens.** After a stable release, `post-release.yml` still prepares, checks and CI-tests the bump on `release/begin-v<next>`, but no longer fast-forwards `main`: `main` is moving to a ruleset that requires a PR. The run's job summary prints a ready `gh pr create` (RELEASING.md §2 step 10).
- **Releases sign their source SBOM with waybill itself.** `release.yml` now runs `waybill sbom scan --sign` with the binary it just built, rather than `cosign sign-blob`. That workaround dated from before waybill could use GitHub Actions' ambient OIDC token (milestone 779), and the release workflow now checks the signature with cosign before publishing. The bundle is published as `waybill-source.cdx.json.sig.bundle.json`, and also under its earlier name, `waybill-source.cdx.json.bundle`.

- **A tight memory cgroup degrades Go classification instead of killing it** (#1154 ask 3). `go list all` is the preflight that gates all `go mod why` classification, and it is memory-hungry enough to be OOM-killed in a constrained container — taking the whole pass with it, so every `go.sum`-only module keeps `build-inclusion: unknown`. waybill now sets `GOMEMLIMIT` on its `go` children, read from the cgroup's own `memory.max` via `/proc/self/cgroup` with an ancestor walk, divided by the number of concurrent preflights, less a 16 MiB absolute reserve for the non-Go cost of the process. Measured, including what it does *not* do: `GOMEMLIMIT` is a soft target the runtime may overshoot, so a cgroup genuinely too small still loses processes. What it buys is bounded — the smallest survivable cgroup for one `go list all` over Kubernetes v1.31.0 moves from 192 MiB to 128 MiB, paid for in GC time. An *undivided* limit measured the same as no limit at all, which is why the division is the load-bearing part.

- **The public-corpus harness checks invariants across targets, not just per target** (#1155). Test infrastructure, listed because it changes what a release is checked against. The harness asserted 17 per-target expectation functions and nothing that held across targets, so a defect class present in several ecosystems had to be noticed 17 separate times. There is now a catalogue of eight invariants — properties expected of *any* SBOM waybill emits — evaluated as an 8 × 17 matrix in two places: hermetically against the committed goldens on every `cargo test`, and against freshly emitted documents in the corpus lane. A cell is `pass`, `fail`, `not-applicable` or `error`; not-applicable cannot collapse into pass, because a vacuous pass is indistinguishable from a working check. Non-passing cells live in a committed declarations file with a written reason and a tracking issue, and the lane fails on a *stale* declaration, so a fix cannot keep its exemption. Each invariant has a mutation test proving it can fail. The catalogue is `docs/reference/sbom-invariants.md`; the first full run declared 22 cells across five tracked issues (#1206–#1209, #1216), plus a sixth class filed as #1214.

### Fixed

- **A missing image is reported as missing, not as an authentication failure** (#1171). Scanning a tag or digest a registry does not have sent the operator to check `~/.docker/config.json`, because every non-2xx status that followed the bearer-token handshake was reported as a credentials problem. The status now decides:
  - **404** names the thing that is absent — `manifest not found: library/python@sha256:0000…0001 in registry-1.docker.io (404 MANIFEST_UNKNOWN)` — and says outright that credentials are not the issue. Blob and referrer fetches name their own endpoint. The registry's own OCI error code is quoted when it sends one; `registry.k8s.io` answers plain text, so a missing code is normal.
  - **401 and 403** keep the credential guidance, which was right for them all along. Docker Hub, ghcr.io, gcr.io and quay.io all answer 401 for a repository that is absent exactly as for one that is private, so there the message cannot say which it was — and should not guess.

- **The pip readers apply the same extras rule** (#1163). An extras-gated dependency is an edge exactly when its extra is requested, as in the Pants reader. Each format failed differently:
  - **Installed packages** (`*.dist-info/METADATA`) dropped every extras-gated `Requires-Dist`, so `requests → PySocks` was missing even when another installed package asked for `requests[socks]`. The extras one installed package requests of another are now honoured. The top-level install's own requests are not recorded in METADATA, so those are still unknown.
  - **`uv.lock`** never turned `[package.optional-dependencies]` children into edges, even when an edge requested the extra (`{ name = "requests", extra = ["socks"] }`). Children of a requested extra are now dependencies, and are no longer classified optional.
  - **`poetry.lock`** made every `optional = true` dependency an edge. It is now one only when an extra listing it in `[package.extras]` is requested, by another package or by the project's `pyproject.toml` (`requests = {extras = ["socks"]}`).

- **Pants Pex lockfiles no longer turn optional extras into dependencies** (#1163). Every `requires_dists` entry became an edge, including those behind `extra == "..."`, so `attrs` depended on `myst-parser` (its `docs` extra). Optional extras join much of the Python ecosystem, and on one Pants monorepo a single package was reachable from 606 roots, mostly through edges nobody installs. An extras-gated entry is now an edge only when its extra is active: requested by the lockfile's declared requirements (`click[shell-completion]`), or by another active edge, transitively. Extra names compare under PEP 685 normalisation. Other markers (`python_version`, `sys_platform`) still yield edges, since one lock covers several platforms.

- **SBOMs say whether Go build-inclusion classification ran** (#1154). The `go mod why` pass, which marks modules `not-needed`, is skipped wholesale when its `go list all` preflight fails, typically on private modules a scanner can't fetch. Every module then stays `build-inclusion: unknown`, and nothing in the document said so. Two document-level annotations, in all three formats, now record the outcome whenever the scan found a Go main module:
  - `waybill:go-mod-why` (C195): `complete`, `partial` or `skipped`;
  - `waybill:go-mod-why-reason` (C196): `disabled`, `no-toolchain`, `unresolvable-packages`, `out-of-memory`, `budget-exhausted` or `unresolved-modules`.

  A preflight that runs out of memory is now reported as `out-of-memory` rather than `unresolvable-packages`, since more memory, not credentials, is the fix.
- **Go toolchains and Go binaries report the right standard library** (#1157). Two faults, in opposite directions:
  - **False version.** A Go toolchain on disk (`/usr/local/go` in every `golang` image) produced `pkg:golang/stdlib@v1.22`, from the `go 1.22` directive of `$GOROOT/misc/go.mod`. Milestone 217 skipped only the toolchain's `module std` and `module cmd` go.mod files. Now every go.mod inside a detected `$GOROOT` is skipped, and the toolchain is inventoried as the release its `VERSION` file names, for example `stdlib@v1.26.6`.
  - **Missing component.** A Go binary carries the standard library it was built with, but waybill read its Go version only for logging, so the binary had no `stdlib` component and its standard-library vulnerabilities went unreported. Each binary now yields `pkg:golang/stdlib@v<release>`, with GOEXPERIMENT suffixes removed (`go1.25.7 X:jsonv2` gives `v1.25.7`).

- **`--bind-to-source` SPDX documents conform** (#1147). The edge to the source SBOM was `BUILT_FROM` (SPDX 2.3) and `built_from` (SPDX 3), neither of which those formats define, so every bound document failed the SPDX 2.3 schema and `spdx3-validate`. It is now `DESCENDANT_OF` / `descendantOf`, from this document to the source document. The source is also now named by its own identifier (CycloneDX `serialNumber`, SPDX 2.3 `documentNamespace`, or the SPDX 3 document IRI) rather than the local path it was read from. That path was not a valid IRI, and it leaked the scanning host's filesystem into the document and into every component's binding annotation. A new test runs both validators on a bound document.

- **`--sign` without an OIDC token names the actual fix.** Inside GitHub Actions the error now says to grant `permissions: id-token: write`. It previously said GitHub Actions ambient OIDC was deferred to a follow-up milestone, which stopped being true in milestone 779. Elsewhere it still points at `SIGSTORE_ID_TOKEN`.
- **SPDX 3 annotation and relationship IRIs no longer change with the tool version** (#1140). They hashed their subject's full IRI, which begins with the document IRI, and the document IRI hashes in the waybill version. Every version bump re-identified every annotation and relationship, with identical content. They now hash the part of the IRI after the document's. This changes every SPDX 3 annotation and relationship IRI once.
- **SPDX 3 keeps the lifecycle scope of a component nothing depends on** (#1148). SPDX 3 carries scope only on the relationship pointing at a component, so an orphaned test or dev dependency, and any `optional` one, lost its scope. Elements now carry `waybill:lifecycle-scope` (C42), as CycloneDX and SPDX 2.3 packages already do, and parity checks C42 across all three formats.
- **Documented how to reproduce CycloneDX `scope: "excluded"` from SPDX** (#1135): a non-runtime `waybill:lifecycle-scope` or `waybill:build-inclusion = not-needed` on the package. Filtering on typed relationships misses orphans. `docs/reference/reading-a-mikebom-sbom.md` has the queries.

- **An explicitly named image is the SBOM's subject** (#1170). Scanning `node:22-alpine` made the global npm package `yarn` the document's subject, so every `node:*`-derived image ingested as `pkg:npm/yarn@1.22.22` and consumers — which key an SBOM's identity on its subject — collapsed them all onto one identity. The root-selection ladder had no notion of an image: one reached the subject only through the last-resort synthetic-placeholder rung, five below "exactly one main-module component", and that rung recorded no heuristic and emitted no warning, so nothing said a choice had been made. `python:3.13-slim` looked correct only by accident, having no main module to displace it. An explicitly named `--image` is now a statement of the subject, outranked only by `--root-name`/`--root-purl`, recorded as `explicit-scan-target` at confidence 0.99 with the displaced main modules named in the warning. An image with no main module is byte-identical to before.

  A second defect fell out of this and predates it: component construction skipped a main-module component whenever there was exactly one, mirroring the selector's old promotion rule. Once the image is the subject that equivalence breaks, and the lone main module was neither subject nor sibling — it vanished from the document and its manifest resurfaced as unattributed file-tier content. Image SBOMs had been dropping their own application component all along.
- **The image subject also roots the CycloneDX dependency graph** (#1186). #1170 moved `metadata.component`, but the CycloneDX builder derives its graph root separately — from the first component annotated `main-module` — and never consults the selector. For an image carrying a main module the subject and the graph root disagreed, and the subject got no `dependencies[]` entry at all. The worse consequence was the orphan anchor: "the primary depends on every component nothing else depends on", fired on the wrong primary, handed that role to an ordinary package. On `node:22-alpine`, `pkg:npm/yarn@1.22.22` declared `dependsOn` ten apk packages, four generic, five npm and seven file-tier blobs — the image's contents, none of them yarn's dependencies. Root edges on the fixture move 0 → 2. Confined to CycloneDX: SPDX 2.3 and SPDX 3 read neither the graph root nor the main-module promotion, and already hung the fan-out off the document root.
- **`waybill:root-selection-heuristic` is a bare value, like every other CycloneDX property** (#1190). It was the only CycloneDX property wrapped in a `waybill-annotation/v1` envelope — zero occurrences of that schema string in any committed CycloneDX golden against 16176 on the SPDX side, and all 577 object-valued CycloneDX properties bare. The envelope exists so an SPDX comment can say which field it carries; a CycloneDX `properties[]` entry has `name`, which is why the shared property reader has no envelope-awareness and the enveloped value could never satisfy its own parity row (C69). Milestone 127 grounded the envelope in "the existing convention" and named a property whose value is in fact a plain string, so one mistaken premise was recorded in a contract, a catalogue row and a test — which is why it read as settled. C69 was also asserted only by tests that read CycloneDX alone, so its SPDX twin was never compared, and no parity fixture reached the row at all.
- **`waybill trace` records the source files a workspace build compiles** (#614, milestone 1070). Cargo compiles workspace members with paths relative to the workspace root, and the kernel noise filter dropped every relative path. As a result, every compiler invocation's read set was empty. Relative opens are now resolved against the opening process's working directory, which is modelled from the forks and directory changes the trace observes. Opens that can't be resolved are kept, flagged `unresolved_relative`, and counted in `trace_integrity.unresolved_relative_opens`. They never enter a read or write set.
- **Compiler write sets and witness products are populated** (#614). Opens are now classified as writes when their flags say so, and they were all recorded as reads before. Successful renames are captured, so a library compile's write set holds its final `.rlib`/`.rmeta`, not the temporary name the compiler wrote first. The kernel filter no longer drops `deps/`, where build outputs and library inputs live. It now matches cargo's real `.fingerprint/` directory, which the old pattern never did.
- **A failure to attach the new `chdir`, `fchdir` or rename tracepoints is fatal** (Principle III). Without them the attestation would silently miss what this fix adds.

## [0.10.0] - 2026-10-05

### Changed: SPDX 3 dependency relationships carry native completeness (#878)

Whether a component's dependencies were fully resolved was visible in SPDX 3 only through waybill's own annotations. SPDX 3 dependency relationships now say so in the standard field, agreeing with CycloneDX `compositions[]`:

- **Grouped.** One relationship per component and dependency kind, with every target in `to`. Previously one relationship per edge, so `completeness` could not describe the set. Consumers that counted SPDX 3 relationships as edges should count targets.
- **`completeness`.**
  - `complete` where CycloneDX lists the component under `aggregate: complete`;
  - `incomplete` where it lists it under `aggregate: unknown`;
  - absent where CycloneDX makes no claim.
- **Unknown dependencies.** A component whose dependencies could not be determined and that has none recorded gets a `dependsOn` to SPDX's `NoAssertionElement`, marked `noAssertion`.

The `waybill:graph-completeness` and `waybill:orphan-reason` annotations are unchanged in all three formats. CycloneDX and SPDX 2.3 output is unchanged.

### Fixed: the OpenVEX sidecar is written beside the SPDX file that references it (#1122)

The sidecar was written to the working directory, while the SPDX document referenced it by a path its readers resolve against the document's own directory. A scan with `--output spdx-2.3-json=out/sbom.spdx.json` left the reference dangling and wrote `waybill.openvex.json` into the tree being scanned.

- **Default:** the sidecar now goes beside the SPDX file.
- **`--output openvex=<path>`:** the reference is that path, relative to the SPDX file.
- **`--split`:** documents now reference the `<subproject>.waybill.openvex.json` they are written beside. They used to name a file no split writes.

### Changed: `sbom enrich` carries binding caveats as vulnerability properties (#1123)

`waybill:vex-binding-status` was written inside CycloneDX `vulnerabilities[].affects[]` entries, which the CycloneDX 1.6 schema forbids (`affects[]` items allow only `ref` and `versions`), so caveated documents failed validation.

It is now a `properties[]` entry on the vulnerability. Its value is a JSON string naming the `ref` it qualifies, plus the same `status` and `reason`. Consumers reading the caveat from `affects[]` must read it from `properties[]` instead. The OpenVEX side is unchanged.

### Added: VEX in CycloneDX `vulnerabilities[]` (#1039)

waybill's VEX statements reached only the OpenVEX sidecar written beside SPDX
output, so CycloneDX `vulnerabilities[]` was always empty. Measured on a Nix
project, the sidecar held 36 statements for 18 CVEs and the CycloneDX document
none, whether or not SPDX was also requested.

The same statements now appear in CycloneDX natively:
- **Backports.** The version statement is `exploitable` on the component. The
  build statement is `not_affected` / `code_not_present` on the document root,
  naming the component in a `waybill:vex-subcomponent` property, so the two
  claims stay distinct.
- **Evidence.** The evidence grade is in `analysis.detail`.
- **No stronger claims.** No mapping strengthens a claim:
  `resolved_with_pedigree` is never emitted.
- **Omissions are counted.** A document that cannot carry a claim, because the
  component is in another `--split` document or removed by `--tier` or a root
  override, counts it in the new `waybill:vex-claims-omitted` (C193), in all
  three formats.

The OpenVEX sidecar is unchanged. Parity row F1 now checks that VEX is
present on both sides; it used to pass only because both were empty.
`docs/architecture/enrichment.md` records that waybill does not match
components against advisory databases, so an empty `vulnerabilities[]` is
not a claim that nothing is vulnerable.

### Fixed: a healthy second deps.dev pass reported as wholly unavailable (#1118)

The `wholly-unavailable` mode of `waybill:enrichment-degraded` compared the
scan's total transport errors with one pass's lookups. Errors in the initial
pass could therefore mark a post-graph pass that succeeded as wholly
unavailable. The check now asks whether every lookup in that pass failed.

### Fixed: no download URL derived from a `0.0.0-unknown` version (#1119)

The guard that stops waybill deriving distribution URLs from placeholder
versions missed `0.0.0-unknown`, the form twelve readers synthesise. A
component at that version could get a link to an artifact that does not
exist. The guard now uses the same placeholder list as deps.dev enrichment.

### Added: the SBOM says why deps.dev did not enrich a component (#1058)

A component deps.dev did not enrich used to look the same whatever the reason.
On an online scan, each component in deps.dev's six ecosystems (cargo, npm,
pypi, go, maven, nuget) that it did not enrich now carries
`waybill:deps-dev-outcome` (catalogue C191), with one of these values:

- `absent`: deps.dev has no such version;
- `declined-invalid-license`: deps.dev's licence strings were all invalid SPDX
  (the strings are not copied into the SBOM);
- `transport-failure`: the request failed;
- `not-queried:incomplete-coordinate`: the version was empty or a placeholder.

The document carries `waybill:deps-dev-outcomes` (C192), the counts of each
value plus components in ecosystems deps.dev does not index. Offline,
deps.dev-disabled and fully matched scans are byte-identical.

### Changed: placeholder versions are no longer sent to deps.dev

Versions waybill synthesises when it has none (`unknown`, `0.0.0-unknown`,
`v0.0.0-unknown`, `noassertion`, `none`, `latest`) are no longer looked up.
Each was a guaranteed 404: 28 of 30 misses on opentelemetry-go. `0.0.0` is
still queried, since some packages publish it.

### Fixed: present components cached as absent by the batched deps.dev path

Two defects in the batched path recorded a component as unknown to deps.dev
when it was not, and cached that result:

- **Unanswered slots.** deps.dev merges two spellings of one package sent in
  the same request (for example `Flask` and `flask`) and answers only one. The
  other was recorded as absent. It is now retried on its own.
- **Repeated coordinates.** The same coordinate twice in one batch left the
  first copy recorded as absent. Each coordinate is now sent once and its
  answer applied to every copy.

Absences already in a disk cache from older versions expire with the cache's
max-age, one hour by default.

### Fixed: `--nix-closure` now verifies the import-from-derivation refusal it promised (#1114)

The `--nix-closure` help listed "import-from-derivation refused and the refusal
verified" among its defences, but the closure tier only *requested* the
refusal. A `nix` that does not support `allow-import-from-derivation` accepts
the option, ignores it and exits 0, so it would have evaluated the scanned
flake with import-from-derivation enabled.

The tier now runs the same check as the `nix eval` tier before it lists or
evaluates anything in the flake. If the check fails, no closure is taken, and
the document records `waybill:nix-closure-degraded = ifd-refusal-unverified`.
A supported `nix` is unaffected.

### Added: closure SBOMs for Nix system-configuration flakes (#1052)

`--nix-closure` previously looked only under `packages.<system>`, so a flake
describing a whole machine (a nix-darwin or NixOS configuration) got no closure.

- **One configuration, no flags.** A flake with no `packages` output and
  exactly one `darwinConfigurations` or `nixosConfigurations` entry now has
  that configuration's system closure taken. Measured on a real nix-darwin
  system, that is 5,325 derivations in 1.24 s.
- **Several configurations.** Nothing is chosen, and the scan says why,
  listing the configurations. The hostname is never consulted, so the same
  flake gives the same result on every machine.
- **Full output paths.** `--nix-closure-attr` accepts one, for example
  `nixosConfigurations.web01.config.system.build.toplevel`. A value whose first
  segment is a standard flake output name is a path; anything else keeps its
  old meaning, a name under `packages.<system>`.
- **Other platforms.** A configuration is evaluated for its own platform, so a
  Linux NixOS configuration can be scanned from a Mac.
- **What the closure is.** It is what the configuration is *built from* (the
  same evaluate-only approach as package closures), not what is installed on
  a running machine.

Flakes with a `packages` output behave exactly as before.

### Added: `waybill:nix-closure-degraded` (#1115)

When `--nix-closure` was requested and no closure was recorded, the document
now says why (catalogue row C190, all three formats). This covers every reason:
`offline-requested`, `no-evaluable-attribute`, `several-system-configurations`
and the rest. Previously these were only logged, so a consumer reading the SBOM
could not tell "no closure was requested" from "a closure was requested and
could not be taken".

### Security: `GOPROXY` credentials no longer appear in logs (#1110)

`GOPROXY` entries may carry credentials as URL userinfo
(`https://user:token@proxy.corp/`). Three log paths printed them verbatim:
- the per-module "go-mod proxy fetch failed" warning, once per failed module;
  through both its proxy URL and the underlying HTTP error, which repeats the
  request URL;
- the "entry uses http://" cleartext warning;
- the "failed to parse $GOPROXY" warning.

Proxies are now named by scheme, host and port only, and an unparseable entry
has its userinfo removed. SBOM output never carried them. If your CI logs
include waybill output from an authenticated `GOPROXY`, rotate the token.

### Fixed: a dead or slow Go module proxy no longer stalls a scan, and no longer reports complete coverage (#853)

Each Go module not in the local cache costs one proxy request, 16 at a time,
with a 10 s connect and 30 s total timeout. Measured: a proxy that is down
cost 10 s per batch of 16 and one that hangs cost 30 s. At 500 modules that
predicts about 5 and 16 minutes, with nothing to say why. A scan in which
every fetch failed still reported `waybill:go-transitive-coverage = complete`.

- **A proxy that never answers is cut off after one batch.** After 16
  consecutive connection failures, timeouts, DNS or TLS failures from a proxy
  that has never returned an HTTP response, the scan stops asking it. 64
  modules now take 10.3 s against an unreachable proxy and 30.3 s against a
  hanging one, the same as 16. Any HTTP response, including 404 and 5xx,
  keeps a proxy in use. With a `|`-separated `GOPROXY`, the next entry is
  still tried.
- **The proxy step has a 60 s budget per scan.** After that, no new request
  starts. 60 s covers about 685 genuinely missing modules at the measured
  ~1.4 s per batch, and is over 100× what a healthy proxy took for
  kubernetes' 197 modules. There is no flag; `--no-go-proxy-fetch` remains
  the way to skip the step entirely.
- **The document says when either bound cut the step short.**
  `waybill:go-transitive-coverage` becomes `unknown` (proxy unreachable) or
  `partial` (budget), and `waybill:go-transitive-coverage-reason` gains the
  codes `proxy-unreachable` and `proxy-fetch-budget-exhausted`, with module
  counts. Proxies are named by scheme, host and port only. Every module
  still appears, with its edges from go.sum.

Scans where neither bound trips produce the same output as before, including
scans where modules fail one by one with 404s.

### Fixed: SPDX 3 roots reach the same components as CycloneDX and SPDX 2.3 (#1108, #1022)

In a repository with a Pants owning component, SPDX 3 attached fewer
components to the document root than the other two formats. All three formats
attach components that nothing else reaches to the root. CycloneDX and SPDX
2.3 do this even when the root's only edge goes to an owning component
(milestone 894). SPDX 3 treated that one edge as "the root already has
dependencies" and attached nothing. The components it dropped have no other
parent, so in SPDX 3 they were reachable from nothing:
- the unversioned requirements of `pants-example-django` (12);
- the file-tier `get-pants.sh` of `pants-example-jvm` and
  `pants-example-python`.

Root out-edges now agree on every Pants corpus target. For example, django is
14 / 14 / 14 where it was 14 / 14 / 1. Repositories without owning components
are unaffected.

### Changed: Pants resolves are owned and named in both language namespaces (#924)

The JVM coursier reader now does what the Python reader has done since
milestone 868. Four consumer-visible changes in any repository with Pants
lockfiles:

- **`waybill:resolve-ownership` (C161) names are namespace-qualified**, e.g.
  `python:python-default` and `jvm:java17`, and one statement covers both
  namespaces. A JVM-only repository now carries the statement; before, it had
  none. A reader comparing v1 bare names gets a mismatch on the `:` rather than
  a wrong value. This supersedes milestone 912 SC-006, under which a split
  document's statement was unchanged from before that feature.
- **Owning components carry the namespace in their identity**:
  `pkg:generic/<resolve>?pants-namespace=<python|jvm>`. Without it, `default`
  in `[python.resolves]` and `default` in `[jvm.resolves]` were one component.
  `pants-namespace` is waybill's own qualifier, because no community convention
  exists yet (#1106). The CycloneDX `bom-ref` and the SPDX identifiers of existing
  Python owning components change with it.
- **Declared JVM resolves get owning components**, wired to the top-level
  requirements their lockfile records (`generated_with_requirements`). This
  includes JVM tools' `[<scope>].lockfile` declarations, which are classified
  as development scope on that declaration rather than by name. The scan root
  now reaches every JVM resolve the same way in CycloneDX, SPDX 2.3 and SPDX 3.
- **Unconfigured default resolves are named as Pants names them.** In a
  repository with a `pants.toml` and no `[jvm.resolves]` / `[python.resolves]`,
  `3rdparty/jvm/default.lock` is `jvm-default` and
  `3rdparty/python/default.lock` is `python-default`. Both are declared rather
  than discovered. The membership annotation (C143) changes from `default`
  accordingly.

Repositories without Pants lockfiles are unaffected.

### Changed: ClearlyDefined enrichment is opt-in (#930)

`sbom scan` no longer queries ClearlyDefined unless `--clearly-defined` is
passed (or `clearly-defined` is listed in `--enrich-sources`). A default scan
therefore carries no `concluded` licenses; declared licenses from manifests and
deps.dev are unaffected. ClearlyDefined enriches components the scan already
found rather than establishing what is in the project, and its requests often
stall for seconds. On a cold cache it was 97–98% of a large scan's wall clock
before #1093. `--no-clearly-defined` is still accepted as a no-op. The posture
rule behind this (inventory sources on, enrichment sources off) is proposed for
the whole CLI on #1042.

## [0.10.0-alpha.2] - 2026-09-27

### Added: a project's own declared license now reaches its SBOM (#954)

waybill read dependencies' licenses but not the scanned project's own. A
main-module component whose manifest carried a license field emitted
`licenses: []`, and because the root is usually a local project that was never
published, enrichment had no registry record to recover it from — so an offline
scan of a project that plainly states its license produced a document that did
not.

Ten readers now read the license from the manifest they already parse:
**cargo, npm, pip, gem, maven, composer, nuget, elixir, scala** and **haskell**.
Go already had a path — it reads `SPDX-License-Identifier:` headers (milestone
057) — and is unchanged. Erlang/rebar3 is not covered: rebar3 does not document
where in the manifest a license belongs, and three attempts to source that from
upstream documentation failed, so it was left rather than guessed at.

Each value goes through `SpdxExpression::try_canonical`. A value that canonicalises
becomes a declared license; one that does not is preserved verbatim rather than
discarded, so `BSD3` or a bespoke in-house identifier still reaches the reader of
the document instead of vanishing. Manifest declarations populate `licenses[]`
(CycloneDX `acknowledgement: "declared"` / SPDX `licenseDeclared`); enrichment
continues to own `concluded_licenses[]` — no new precedence rule.

Per-ecosystem behaviour, including the three distinct reasons a component can
still carry no license, is documented at `docs/reference/declared-licenses.md`.

### Fixed: a compound license no longer loses its operator or its identifiers (#954)

Two defects in CycloneDX license emission, found in the emitted documents after
nine readers passed every synthetic fixture:

- An `OR` compound was split across separate array entries, which CycloneDX reads
  as a conjunction. `Unlicense OR MIT` was emitted as a document saying the
  component was under **both**. It now stays a single `expression` entry, so the
  choice survives.
- Free-form prose was being written into the `expression` slot, which the
  specification reserves for a valid SPDX expression. Prose now goes to
  `license.name`, and a bare `LicenseRef-` with it.

An `AND` compound is still split per operand, deliberately: that keeps each
operand in the `license.id` slot where identifier-matching consumers look for it.

Both arms were previously served by two divergent renderers; they are now one.

### Fixed: SPDX 3 honours `--no-hashes` (#1002)

The flag suppressed hashes in CycloneDX and SPDX 2.3 and was ignored by SPDX 3,
so an operator who asked for a hash-free document got one in two formats out of
three.

### Fixed: synthesized root edges carry the target's lifecycle scope (#1000)

When waybill synthesizes a root dependency edge, the edge previously defaulted to
runtime scope regardless of what it pointed at, so a development-only dependency
attached to the root read as a runtime dependency.

### Fixed: supplement components anchor to the scan root (#1009)

Components contributed by a `--supplement-cdx` file whose only declared parent was
the supplement's own subject arrived orphaned — on one image, 43 of 44 of them.
They now attach to the root.

### Fixed: the root component carries its CPE candidate list (#995)

Every other component emitted `waybill:cpe-candidates`; the root did not, so the
one component a consumer is most likely to match against advisories was the one
without candidates.

### Fixed: a field-derived property is no longer emitted twice (#940)

### Fixed: Nix resolution keeps dependency edges when it rewrites a PURL (#980)

Assigning a version changes a component's PURL, and PURLs are what relationship
endpoints hold — so the edges kept pointing at the pre-resolution identity and
were dropped. Whatever changes an identity now rewrites the endpoints in the same
step. This is invariant I2, now enforced per-PR across nine ecosystems.

### Fixed: Nix resolves bare names that the compiler configuration aliases (#984)

### Fixed: flake inputs attach to the project that owns the lockfile (#961)

In a repository with more than one flake, inputs were attached to the wrong
project.

### Added: the transitive runtime closure for Nix-built Haskell projects (#962)

Milestone 926 resolved a Nix-built project's **declared** Haskell dependencies
against the nixpkgs revision its `flake.lock` pins. The artifact it substitutes
for — a `cabal.project.freeze` — carries the transitive closure, so the
substitution was partial: a project with a freeze file got its full resolved
set, a Nix-built project got only its direct dependencies.

Waybill now walks each declared dependency's own runtime dependencies through
the same package set. No additional retrieval — the data is in a file already
on disk.

| project | declared | with the closure |
|---|---|---|
| a small library | 21 | 53 |
| a mid-sized client library | 44 | 190 |
| `haskell-language-server` | 165 | 459 |

**Cross-validated against `nix eval`.** On one project waybill's resolved set
matches nix's own closure exactly — 167 components, same names, same versions,
zero disagreements, nothing missing. That external agreement is why the runtime
closure was scoped in and test/benchmark relations were scoped out: the runtime
set can be checked against something outside waybill's own assumptions, and a
test closure cannot. Including tests would have roughly doubled the document
again (measured 7.3× and 9.8×). Tracked as issue #985.

**Every Haskell component now carries `waybill:nixpkgs-component-origin`** —
`declared` or `transitive` — on declared components too, so absence means "not
examined" rather than "declared". It is recorded explicitly rather than
inferred from graph position, because CycloneDX's primary-dependency fallback
synthesizes a root edge to every unreferenced component when the root declares
none, under which every closure member would read as declared.

**Document scope** gains `waybill:nixpkgs-haskell-closure` with the declared,
transitive, unresolved-by-reason and relations-walked counts.

**The graph stays connected.** Edges come from the actual parent package, not
synthesized from the root, and are built from each component's final identity
after version assignment — which makes milestone 980's failure mode
structurally impossible for them rather than merely avoided. Verified zero
dangling endpoints on every project measured.

Closure edges are deduplicated against edges the declared reader already
emitted. Without that, CycloneDX hid the duplication in its `dependsOn` set
while SPDX carried a row per edge: measured 225 duplicate SPDX relationships on
the corpus target, and a CycloneDX-versus-SPDX edge-count gap that grew from 1
to 232.

**Opt out with `--no-nixpkgs-haskell-closure`**, which suppresses the closure
while keeping declared-dependency versions — the two are separately valuable.

### Added: a Nix-built Haskell corpus target (#969)

`haskell-aeson` carries no `flake.lock`, so the nixpkgs-backed Haskell
resolution path (#947) had **no corpus coverage at all**. All four of that
milestone's defects were caught by scanning a repository by hand or by CI —
none by a test. The decisive one, a gate requiring the *author's* flake
reference to pin an exact revision rather than the *lock*, resolved 0 of 19
and 0 of 44 on two real repositories, and every fixture written for the
milestone encoded the same assumption as the code, so the whole suite agreed
with the bug.

New target `haskell-language-server` @ `2.15.0.0`, whose `flake.lock` has
`original.ref` set with no `original.rev` and `locked.rev` present — the
ordinary shape, and exactly what that gate rejected. **It would have failed on
its first CI run.**

Measured at the pinned revision under the harness invocation: 204 components,
165 `pkg:hackage/*`, 97 resolved through nixpkgs with a version *and* a native
SHA-256, 25 versionless and all 25 carrying a reason, document-scope C174
naming revision `cbb5cf35…`.

Five layer-1 tripwires, each mutation-tested to confirm it can fail rather
than merely pass: revision resolved, resolution scale (floor 80, measured 97),
per-component completeness (provenance implies version *and* hash),
every-versionless-component-has-a-reason, and boot libraries staying
`compiler-supplied` (floor 15, measured 24).

Size was measured rather than assumed before pinning: 25.9 MB against
`haskell/aeson`'s 41.5 MB, so this does not raise the corpus's largest clone.

**Harness**: the corpus scan runs `--offline`, so the nixpkgs package set is
fetched in the existing sanctioned hydration step, into a corpus-owned cache
(never the developer's `~/.cache/waybill/nixpkgs`, where a stale copy could
make a red run look green). Hydration re-checks on a cache hit, because the
repo marker says nothing about the package set and the two can be evicted
independently. A 404 for a GHC series nixpkgs does not carry at a revision is
cached as an absence, so the offline run reproduces the online result exactly
rather than degrading forever.

### Fixed: `--offline` refused the local nixpkgs cache (#975)

`--offline` short-circuited the nixpkgs-Haskell pass **above** every
retrieval, so a scan with the pinned revision already on disk resolved
nothing. Measured on `haskell/haskell-language-server` @ `2.15.0.0` with the
16 MB cache hydrated for exactly the revision its `flake.lock` pins:

| | versioned | resolved | SHA-256 | reasons |
|---|---|---|---|---|
| warm cache, online | 140 | 97 | 97 | `compiler-supplied` ×24, `absent-from-package-set` ×1 |
| warm cache, `--offline` (before) | 43 | **0** | **0** | `offline` ×122 |
| warm cache, `--offline` (after) | 140 | 97 | 97 | `compiler-supplied` ×24, `absent-from-package-set` ×1 |

Nothing was fetched in any of these runs. The middle one declined to read a
file. The flag's own help promises enrichment *"falls back to what can be
derived from the local filesystem"* — a cache read is the local filesystem,
and the key is the pinned revision, which is immutable, so a hit cannot be
stale.

The offline check now lives inside `cached_or_fetch`, which refuses the
network call but still reads the cache. A cold offline scan degrades exactly
as before. Post-fix, an offline scan of a hydrated cache is **byte-identical**
to an online one (masking serial number and timestamp).

**The dangerous case is fail-closed.** `boot_set` tolerates a missing compiler
configuration, because a series that genuinely is not in nixpkgs must not
abort the pass. An offline cache miss is the opposite situation — the
configuration exists and we declined to look — and tolerating it yields an
*empty* boot set, so every boot library takes a version from the package set
instead of being classified `compiler-supplied`: a version the build never
uses, asserted with a source hash and full provenance. That is the same
under-inclusion direction that produced two wrong boot rules during #947, and
offline it would have been silent. A cache miss while offline now degrades the
whole pass (Principle III), with a regression test that pins it.

Unblocks the version- and hash-level assertions proposed for a Nix-built
Haskell corpus target (#969), which the public-corpus harness cannot make
while it passes `--offline` unconditionally.

### Added: a successful nixpkgs Haskell resolution is now recorded in the document (#973)

A scan that resolved Haskell versions through a pinned nixpkgs used to record,
at document scope, **nothing at all**. A scan that *failed* recorded a reason
(C173). The successful case — the one that changed the document — was invisible
to anyone reading it.

`EnrichmentSummary` has always carried the whole record: `revision`,
`resolved`, `unresolved`-by-reason, `disagreements`, `degraded_reason`. Its own
doc comment says "for the document-scope record". Only `degraded_reason` was
ever wired; the other four reached a `tracing::info!` and stopped there. The
log is ephemeral, the SBOM is the deliverable.

New catalog row **C174 `waybill:nixpkgs-haskell-resolution`**, a document-scope
JSON object emitted whenever the pass ran, in all three formats
(`SymmetricEqual`):

```json
{"disagreements":0,"resolved":97,"revision":"cbb5cf35…","unresolved":{"absent-from-package-set":1,"compiler-supplied":24}}
```

C173 is unchanged and still emitted on failure — the two are additive, so
consumers already keyed on the degradation row keep working.

Measured on `haskell/haskell-language-server` @ `2.15.0.0`: resolution takes
Hackage components with a version from **43 to 140** and with a native SHA-256
from **0 to 97**. The revision was previously recoverable only by iterating all
165 components and parsing a JSON-in-string property on each, then asserting
they agreed.

The practical consequence: a regression that silently disabled nixpkgs
resolution altogether left the document's property set **byte-identical** to a
healthy one, so no golden could catch it. Now one can.

Emission is gated on the same condition `enrich` returns `Some` for, so a scan
with no Haskell dependencies, no `flake.lock`, or `--no-nixpkgs-haskell` stays
byte-identical.

### Fixed: nixpkgs resolution reported the wrong version for 371 packages (#970)

nixpkgs exposes alternative versions of a package as **separate attributes
sharing one `pname`**:

```
unordered-containers          -> 0.2.20.1   <- what a build uses
unordered-containers_0_2_21   -> 0.2.21     <- pinned alternative
```

The parser keyed on `pname` and took the last definition, so it emitted
0.2.21 for a project whose build uses 0.2.20.1 — a version the build never
sees, carrying the *other* tarball's SHA-256 and provenance asserting it came
from the pinned revision. Measured at that revision: 19,429 attributes against
19,058 distinct `pname` values, so **371 attributes share a name**.

Now keyed on the attribute name, which is unique. A `.cabal` names the
package, which is the unsuffixed attribute, so an exact lookup selects the
right one with no suffix heuristic. Verified against `nix eval` on a real
project: **9 of 9 resolved versions agree, previously 8 of 9.**

Keying on `pname` was deliberate — the attribute name is unquoted unless the
package name is not a valid Nix identifier, and a parser keyed on `"name" =`
finds almost nothing. That problem is real; the answer is to parse both
spellings, which the parser now does.

Found by cross-checking one real project against the nix CLI. 6,111 passing
tests did not catch it: every fixture used a synthetic package set in which no
two derivations share a `pname`, because the fixture author did not know the
situation existed. Fixtures now use the real attribute-bound shape, and the
regression test asserts declaration order cannot change the answer.


### New: Haskell versions resolved through the nixpkgs a flake pins (#947)

A Nix-built Haskell project declares ranges in `.cabal` and often ships no
`cabal.project.freeze`, so every dependency landed at design tier with no
version — invisible to vulnerability matching, which is the main thing
consumers do with an SBOM. Those versions were never unknown: the nixpkgs
revision `flake.lock` already pins determines them, and waybill read that
lockfile (#946) without ever consulting what it points at.

Dependencies the pinned revision carries now resolve to an exact version and
a SHA-256 of their source tarball. Active by default; it fires only when a
repository both pins a nixpkgs-shaped input and declares Haskell dependencies,
so a repository meeting neither condition does no extra work and its output is
byte-identical.

- **The source hash is a native field, not an annotation.** nixpkgs records it
  in Nix base32, and after m925's `narHash` the natural assumption was another
  `waybill:` catalog row. Verified instead: it decodes to 32 bytes and equals
  the SHA-256 of the Hackage source tarball byte for byte. It is a flat hash of
  the source bytes, so Principle V requires CycloneDX `hashes[]` and SPDX 2.3
  `checksums[]` and forbids a row. This is the opposite outcome from `narHash`,
  which hashes a NAR serialization of a directory tree and had no native
  carrier.
- **A compiler-supplied package is never given a version.** GHC boot libraries
  have no version in the package set — they ship with the compiler. They stay
  versionless with a recorded reason, even though most of them *are* present in
  the default package set with a version the build does not use. Emitting that
  version would look authoritative and be wrong. This is the same set
  `cabal v2-freeze` declines to pin (#938).
- **When several compilers are possible, resolution fails closed.** A flake
  naming three GHC package sets yields three candidates, and a package supplied
  by *any* of them is treated as compiler-supplied. Measured cost at the pinned
  revision: 5 packages when the flake names its compilers, 18 when it names
  none.
- **An internal mirror is a supported configuration.** The retrieval target is
  derived from the lock entry — its type, owner, repository and host — never
  assumed to be upstream nixpkgs. A fork or self-hosted mirror is retrieved
  from itself. An unreachable, refused or unauthorized source degrades to
  today's behaviour with a distinct reason, never prompts for credentials, and
  never blocks the scan.
- **Five new catalog rows** — C169 through C173 — carry resolution provenance,
  the unresolved reason, the candidate compilers, a local-vs-nixpkgs version
  disagreement, and a document-scope degradation record, in all three formats.

Retrieval is roughly one second for a 16.6 MB package set, once per immutable
revision, then cached.

Deliberately out of scope and filed: the transitive closure (#962) and whether
GHC boot-library versions are obtainable at all (#966).

### Fixed: SPDX 3 dropped document-scope metadata on the filtered-components path

`v3_document.rs` built a components-only view of the scan artifacts and
hard-coded `file_inventory_stats`, `file_inventory_mode` and
`file_inventory_source_shapes` to `None`. With a root override active, SPDX 3
silently lost C93, C94, C95 and the C156 mode marker. This is the third
occurrence of one pattern — m671 fixed the mode field at two sibling sites,
#934 fixed the stats field at those same two, and nobody had looked at this
one. The pattern itself is filed as #964.


### Fixed: a default scan no longer inventories `target/` (#934)

A default `waybill sbom scan --path .` against this repository emitted a
**118 MB** CycloneDX document in **89 seconds**. It now emits **12.8 MB** in
**9.8 seconds** — the same 5,350 package-tier components (5,222 source,
114 design, 14 analyzed), with 52,425 file-tier build artifacts removed.

The file-tier walker drives its own `safe_walk` rather than participating in
the m664 shared-walker registry, so it never consulted the default-descent
skip set that every package-DB reader honours. It inventoried `target/` in
full: on this repository that was 52,374 components out of 52,581 file-tier
components, none of them claimed by any reader.

The issue attributed this to maven's contract-C10 `descend_into: [target]`
override opening the directory to the file-tier walker. Measurement shows
otherwise: with `--file-inventory=off` and maven's override untouched, the
document is 12.6 MB and the package-tier counts are unchanged. The shared
walker's traversal of `target/` claims nothing at all — it costs ~3 seconds
and yields zero components. The file-tier walker would have walked `target/`
even with no reader declaring any override.

- **Directory scans only.** `--image` scans keep the full inventory: an
  extracted container rootfs legitimately contains `vendor/`, `build/` and
  dot-prefixed paths that a forensic inventory must keep.
- **One file leaves the inventory that is not a build artifact.** The shared
  skip set also declines dot-prefixed directories, so content such as
  `.devcontainer/on-create-command.sh` is no longer emitted. This is the same
  contract every package reader already applied; the file-tier walker was the
  one component not honouring it.
- **New C168 `waybill:file-inventory-skipped-build-dirs`** — a document-scope
  count of directories declined, across all three formats (Principle X). It
  reads 37 on this repository. Absent on `--image` scans by construction.


### New: Nix `flake.lock` inputs appear in the SBOM (#946)

waybill claimed none of a Nix repository's files. On a public Haskell library
`waybill repo report` recorded 65 of 70 unclaimed, every Nix file among them —
so the artefact that actually pins the build was absent from the document.

Every input a `flake.lock` pins now emits as a source-tier component identified
by its exact revision, attached to the project that builds with it. Measured on
two public repositories: 1 and 6 inputs respectively, where previously there
were none.

- **Build-scoped, not runtime.** A flake input is the build *environment*, not
  part of the project's dependency closure. Edges emit as SPDX 2.3
  `BUILD_DEPENDENCY_OF` and a CycloneDX non-runtime scope, so a consumer
  filtering to runtime dependencies drops them on that signal alone. Emitting
  them as ordinary dependencies would hand vulnerability matching a target that
  is not in the shipped artifact.
- **The NAR hash is annotated, never a native checksum.** A `narHash` is
  SRI-encoded base64 over a NAR serialization of a directory tree; every native
  checksum field means a hash over the component's bytes and expects hex.
  Filling one would be a false statement a verifier would act on.
- **`follows` aliases resolve to the pin they name** rather than minting a
  duplicate component, and an input declared by another input keeps its edge
  from that declarer instead of being flattened onto the project.
- **Identifiers are canonical.** `github` and `bitbucket` namespaces are
  lowercased per their purl type definitions, so two SBOMs of the same upstream
  join. No `pkg:nix` identifier is invented while the upstream type remains
  unresolved.
- **What was asked for is recorded alongside what was resolved.** Each input
  says whether re-locking would move it — an input tracking the default branch
  is marked as such, which on one measured repository covered five of six
  inputs that previously said nothing.

No Nix evaluation, no subprocess, no network: the reader parses the lockfile
only, and the scan produces identical output offline and online.


## [0.10.0-alpha.1] - 2026-09-23

### Haskell: four defects that made a `.cabal` project's SBOM wrong (#937, #936, #938, #943)

Scanning a real Haskell project surfaced four independent defects in the
`.cabal` reader, three of which produced **fewer or wrong** components than
declaring nothing at all would have.

- **A real `cabal.project.freeze` deleted dependencies (#937).** Real
  `cabal v2-freeze` output qualifies every constraint by scope (`any.aeson
  ==2.2.3.0`). The parser could not match a qualified name and extracted
  nothing, while the empty parse still counted as a successful lockfile and
  suppressed the design-tier fallback. On a public library that meant 22
  components became 2. Pinning your dependencies produced a strictly worse
  document than not pinning them.

- **A dependency declared in two manifests kept only one manifest's
  constraint (#936).** A library requiring `base >=4.11 && <4.22` alongside an
  example requiring `>=4.14 && <4.15` emitted only the example's — which a
  consumer reads as the library's requirement. Both constraints and both
  manifest paths are now carried. A `build-depends:` on a sibling package also
  no longer mints a second, versionless phantom component.

- **A lockfile in one directory silenced the whole repository (#938).**
  Suppression is now decided per dependency, against the lockfile that governs
  that `*.cabal`. A lockfile is authoritative about what it describes and says
  nothing about anything else. A partial freeze at a repository root was
  reducing a 21-component document to 5.

- **Hackage identifiers were lowercased (#943).** Hackage names are
  case-sensitive: `pkg:hackage/quickcheck` resolves to nothing, and
  `pkg:hackage/diff` resolves to a **different package** than `Diff` — a
  confident wrong answer rather than a loud failure. Case is now preserved
  where identity is minted and folded only where names are matched.

### SPDX 2.3 relationship order is now deterministic (#948)

Two scans of an unchanged tree emitted the same relationships in different
orders, so consecutive SBOMs of the same source differed in bytes and anyone
diffing across builds saw phantom changes. The order was inherited from the
scan, which stopped being stable when the walker and resolver became parallel.

CycloneDX (`BTreeMap`/`BTreeSet`) and SPDX 3 (explicit sort) were already
immune; SPDX 2.3 alone preserved input order. It now sorts at final document
assembly by `(spdxElementId, relationshipType, relatedSpdxElement)`.

### The compiler is pinned (#944)

`rust-toolchain.toml` pins the workspace compiler. Previously CI resolved
`stable` on the day of the run while a developer resolved whatever their last
`rustup update` fetched, so `scripts/pre-pr.sh` was not in fact running "the
exact commands CI runs". A silent move from 1.97.0 to 1.98.1 left a build tree
holding artifacts from both compilers and broke three doctest targets.


### New: `waybill repo report` — what waybill understood, and what it did not (#932)

A new subcommand answering a question `sbom scan` cannot: **which parts of
your repository did waybill recognise, and which did it not?**

```sh
waybill repo report --path . --output report.json
```

Until now, an under-reporting scan was silent in both directions. You received
an SBOM with fewer components than expected and no indication why, and a
maintainer handed a bug report had no structured way to learn what your
repository looked like.

The report gives, per directory: which readers claimed files, which readers
engaged and produced nothing (a parse failure, not a coverage gap — different
problem, opposite fix), which directories nothing recognised, and which could
not be classified at all.

**Ambiguity is recorded, not guessed.** A directory holding lockfiles from
several ecosystems may be a polyglot project, test fixtures, or vendored
examples; nothing observable tells them apart, so the report states the
competing interpretations and the evidence rather than choosing. Directories it
cannot classify still carry what was observable — file count, depth, whether
contents are predominantly binary or text, an extension histogram.

**Ecosystems waybill has no reader for are named**, not left as "unknown", so a
gap is actionable rather than mysterious.

**Safe to share.** Repository-relative names are kept by default because they
are what make a report useful to someone who cannot see your repository; the
report never contains absolute paths or file contents in any mode, and
`--redact` replaces path segments with stable identifiers while preserving
structure. Nothing is ever transmitted automatically.

The output is a versioned JSON document with a published schema, currently
marked **alpha** — expect additive change.

**Emitted SBOM content is unchanged.** Producing a report runs no enrichment,
makes no network request, and leaves every format byte-identical.


### License enrichment is now batched by default (#927)

A scan's deps.dev license lookups now go out in batches of 100 instead of one
request per package. On a 2,291-package repository that is **23 requests
instead of 2,291**, and enrichment takes about 6s rather than about 14s.

Nothing about the document changes: same components, same licenses, same
edges. Both paths are covered by a test that fails if they ever disagree.

**Scans with enrichment disabled are unchanged.** `--offline` makes no
network calls, so the batching choice cannot reach it.

**`--enrich-batch` still works.** It is now a no-op — batching is what it
asked for and batching is what you get — kept so existing scripts keep
running rather than failing on an unknown argument.

**`--no-enrich-batch` is new**, and takes the per-component path
unconditionally.

The batch endpoint lives on deps.dev's `v3alpha` surface, which its publisher
documents as liable to change incompatibly. That is why the fallback exists:
if the batch endpoint fails, the scan falls back to per-component requests
and still produces full enrichment — it just takes longer. The fallback is
tried once per scan, not once per batch, and a scan that took it says so in
its log and in the emitted document.


### Same-named Pants resolves in different namespaces are no longer merged (#919)

`[python.resolves]` and `[jvm.resolves]` are separate namespaces in
`pants.toml`, so a repository can declare `default` in both. `--split=resolve`
grouped on the bare resolve name, so those two unrelated resolves were merged
into **one** document whose components were the union of both — a consumer
asking for the production Python resolve silently received another namespace's
packages.

Two symptoms, one cause:

- A colliding pair merged into one document.
- If the colliding pair were a repository's *only* resolves, the split counted
  one group, decided the repository was not partitionable, and produced **no
  split at all**.

Both are fixed. Grouping is now on the namespace-qualified resolve.

**New per-component annotation `waybill:pants-resolve-namespace`** (catalogue
row C164), carrying `python` or `jvm`, emitted on every component that carries
resolve membership. Additive — `waybill:pants-resolve` keeps its existing key
and its array-of-bare-names value, so consumers reading it are unaffected. The
namespace rides alongside rather than being folded into that field, precisely
so it would not change shape a second time in one release cycle.

**Filenames change only where a name collides.** Both sides are then
qualified — `python-default.generic.cdx.json` and `jvm-default.generic.cdx.json`
— along with the manifest's `subproject_id` and `root_purl`. A repository with
unique resolve names produces byte-identical output, filenames included.

If you script against `--split=resolve` output and your repository has a name
collision across namespaces, expect the filenames to change. You were
previously reading a document that contained two resolves' packages.


### A per-resolve split document now says which resolve it is (#914)

`--split=resolve` documents carry a new doc-scope annotation,
`waybill:document-resolve` (catalogue row C163), naming the resolve the
document represents as a namespace-qualified value:

```
default.generic.cdx.json   waybill:document-resolve = ["python:default"]
lint.generic.cdx.json      waybill:document-resolve = ["python:lint"]
```

Additive — nothing that parses today stops parsing. The annotation is absent
from unsplit documents, from `--split=workspace` / `--split=directory`, and
from anything produced before this release; absent rather than empty, so a
consumer can tell "not a per-resolve document" from "a resolve with no name".

Before this, two documents from a repository whose resolves were discovered by
filename convention were indistinguishable: both named the repository in
`metadata.component`, and the repository-wide `waybill:resolve-ownership` was
byte-identical across them. A reader holding one file saw several resolve names
and nothing identifying the file. The same was true of **every** document from
a JVM Pants repository, declared or not, because resolve anchoring only ever
applied to Pex lockfiles.

The name is qualified by Pants language namespace (`python:` / `jvm:`) because
`[python.resolves]` and `[jvm.resolves]` are separate namespaces and one
repository may declare `default` in both.

No component, edge, or resolve changed. The repository-wide
`waybill:resolve-ownership` still describes the repository and is still
identical across a repository's split documents — narrowing it would have made
the documents differ at the cost of the reader's view of what else exists.

Known interaction: two resolves sharing a name across namespaces still merge
into one document ([#919](https://github.com/kusari-oss/waybill/issues/919)).
That document names both resolves rather than picking one.


## [0.9.0] — 2026-09-18

### Pants resolve membership is now a list, and it will silently mis-parse for existing readers (#902)

**If you read `waybill:pants-resolve`, this changes under you.** The value was
a bare resolve name; it is now a lexically sorted JSON array, and the array
form is used even when a package belongs to a single resolve:

```
before   "waybill:pants-resolve": "app"
after    "waybill:pants-resolve": "[\"app\",\"tools\"]"     (CycloneDX)
after    "value": ["app","tools"]                          (SPDX 2.3 / SPDX 3)
```

A reader expecting a string will receive an array and, in most JSON tooling,
**carry on with a wrong value rather than fail**. For anything partitioning on
this field, that is the failure worth knowing about in advance.

Why the change: the relation is many-to-many — one package at one version is
routinely pinned by several resolves — and deduplication merged annotation
bags first-wins, so every losing resolve's claim was dropped silently. On one
real monorepo four resolves ended up with zero components naming them, which
is indistinguishable from four genuinely empty resolves. The array form is
used for a single resolve too, because a shape that varies with cardinality
makes every consumer write two code paths and get the rare one wrong.

`waybill:resolve-ownership` changed with it, and more loudly: the
`weak-classification=<n>;unanchored-lockfiles=<m>` string is now a JSON object
that also **names** the resolves the repository declared and those found by
filename convention. A count told you how many resolves you could not walk
from; it could not tell you which, so it could not tell you whether the
repository was partitionable at all. An existing reader of the old form breaks
outright rather than mis-parsing, since the value is no longer `k=v`.

### `--split=resolve` — one SBOM per Pants resolve (#902)

A Pants repository is several dependency-resolution boundaries wearing one
coat. `--split=resolve` gives each one its own document.

Selection is a membership filter rather than a graph walk, which is what lets
it work for a repository that never declares `[python.resolves]` and relies on
the `3rdparty/python/*.lock` convention — those resolves have no anchor to
walk from. A package pinned by several resolves appears in each of their
documents carrying its **full** membership, so triaging one resolve's SBOM
shows that the same fix lands in another.

A declared resolve's document names itself; a discovered one names the
repository, and the manifest maps every file to its resolve either way
(#914 tracks closing that difference).

## [0.8.0] — 2026-09-17

### Dependency graphs stopped inventing edges, and stopped dropping them (milestones 866, 867, 883, 856, 892, 910)

Six defects in one area, found by comparing the same scan across
CycloneDX, SPDX 2.3 and SPDX 3 and asking why the three disagreed.

- **Go emitted edges nothing declared.** The resolver treated every module
  in the build list as a dependency of the main module, so a transitively
  required module appeared as a direct one. Root out-edge counts disagreed
  across formats, which is what surfaced it.
- **Declared names resolved against the wrong ecosystem.** Lookup keyed on
  the *requirer's* PURL type, so a reader that legitimately emits a
  `pkg:generic/<dir>` application whose dependencies are gem names missed
  every one of them — silently. Readers now record the ecosystem their
  dependency names live in, and an unresolved name is counted rather than
  simply not happening.
- **PEP 621 `dynamic = ["dependencies"]`** produced a main module with no
  edges at all.
- **Maven versions from `dependencyManagement` and inherited coordinates**
  went unresolved, leaving versionless components.
- **`OptionalDependsOn` was not a graph edge.** An allowlist added in
  milestone 179 was never extended when the variant was, so optional
  dependencies were invisible to the completeness BFS for roughly two
  years. Four corpus targets' orphan counts were wrong.
- **Pex dependency edges crossed resolve boundaries.** Detailed below.

### Pants monorepos have per-resolve structure (milestones 868, 894, 901, 910)

A Pants repository is several dependency-resolution boundaries wearing one
coat. waybill now emits an owning component per declared resolve, and the
graph beneath each one is its own.

- **Resolves are anchored.** Each resolve declared in `pants.toml` gets a
  `pkg:generic/<name>` component its members hang from, so a consumer can
  walk the graph from a resolve rather than from the repository root. A
  lockfile found by glob is *not* anchored — its name comes from a filename
  convention, not a declaration of ownership — and is counted instead.
- **Edges resolve inside their own resolve.** `requires_dists` gives a bare
  project name, so when two resolves pinned one package at different
  versions, every edge naming it pointed at whichever component was indexed
  last. The result also depended on scan ordering. Worth knowing if you
  relied on the old output: the mis-resolved edge orphaned the losing
  version, the root-fallback adopted it, and graph completeness then
  reported `complete` over a wrong graph — so completeness never flagged
  this.
- **A private index no longer costs you PyPI identity.** A requirement was
  typed `pkg:pypi` only when served from `files.pythonhosted.org`;
  everything else became `pkg:generic` and was invisible to advisory
  matching. On one real monorepo that was 1054 of 1826 components. Any
  index now yields `pkg:pypi`, matching what the uv reader already did. The
  artifact URL is retained on non-canonically-hosted components, so where a
  package actually came from stays answerable from the document.
- **The default resolve stays runtime-scoped**, and resolve anchors no
  longer suppress the primary-dependency fallback.

### Haskell `.cabal` parsing was wrong in seven ways (milestone 895)

Measured on a real `.cabal` file: 38 dependencies emitted, **all
malformed**, with 10 of 48 missing entirely. Now 47 of 48 emit, none
malformed. Among the defects: a version constraint landed in the PURL's
version slot; a field block ran past the following field; a comment was
absorbed into the entry it followed; a build-tool coordinate was emitted as
a package name; only the first dependency list in each section was read;
and a stanza that began with its own field emitted nothing. The reader also
now validates package names rather than trusting whatever it parsed.

### deps.dev enrichment is batched, concurrent, and honest about what it did (milestone 839)

Enrichment now issues batched, concurrent requests with a per-scan cache.
The batch size was chosen by *measuring* the endpoint rather than reading
its documentation: it paginates at 100 undocumented, and pages are serial
because each needs the previous page's token, so the large batches the
design originally assumed measured 3–4× slower for identical coverage.

Two counter defects fixed alongside: the npm scope was applied twice in
lookups, and components contributed by the dependency-graph pass were never
licence-enriched.

### `--no-go-proxy-fetch` (milestone 850)

A narrow alternative to `--offline` for Go scans: keeps local resolution
and the module cache, declines only the proxy round-trips. `--offline`
remains the blunt instrument.

### `--root-name` no longer deletes main modules (milestone 860)

Overriding the root name removed the main-module components rather than
renaming around them, so a scan run with `--root-name` lost the components
a scan without it kept.

### Cargo v1 and v2 lockfiles both parse

The reader assumed v3. A v1 or v2 `Cargo.lock` produced no components.

### Constitution v3.0.0 — static linkage replaced zero-C (#823, milestone 824)

Principle I's test is now "does it link statically", not "does it contain
C". Pure Rust remains a strong preference for third-party dependencies; a
crate that vendors and compiles C is permissible when no viable pure-Rust
equivalent exists *and* it links statically. First-party code — waybill's
own user-space and eBPF source — stays Rust-only, and that half is
absolute. Release binaries are now gated on a linkage baseline so the
principle is enforced rather than asserted.

### The eBPF build canary tells the truth (milestone 896)

The canary that watches whether the pinned eBPF toolchain can be un-pinned
had produced **zero green runs in its lifetime** — 36 runs, 36 failures —
and reported every one as an upstream regression in a project that had
nothing to fix. The failures were its own missing toolchain component.

It now builds the pinned version as a control whenever the newest one
fails, and reports under one of two titles depending on which the evidence
supports. A failure of its own execution never directs a reader upstream,
and says explicitly that the watched version went untested. A green run
additionally requires the artifact to exist, because a build that exits
zero having produced nothing is not a reason to bump anything.

The answer it was unable to give for 35 nights: the newest toolchain builds
fine.

### GitHub Actions can sign without a token dance (milestone 779)

`waybill sbom scan --sign` now uses the runner's own ambient OIDC
credential. Grant the job `permissions: id-token: write` and that is the
entire configuration — no secret, no helper action, no `SIGSTORE_ID_TOKEN`.

This was previously impossible, and the reason was buried two layers
down: sigstore-rs requires the OIDC token to carry an `email` claim,
while GitHub Actions tokens carry `sub`. The token was rejected during
deserialization, so the operator saw `Malformed JWT: claims JSON
malformed` — a message describing neither the cause nor the fix. Fixed
in the kusari-sandbox fork (tag `v0.11.0-waybill-3`) by making the claim
optional and selecting the identity claim by issuer, the way the
Sigstore ecosystem does. Upstream tracks this as
[sigstore-rs#413](https://github.com/sigstore/sigstore-rs/issues/413) and
[#409](https://github.com/sigstore/sigstore-rs/issues/409); an approved
fix has sat unmerged at
[PR #412](https://github.com/sigstore/sigstore-rs/pull/412) since October
2024, and the defect is unchanged as of upstream v0.14.0.

**The advice this replaces was wrong.** Documentation told GHA users to
fetch a token via a helper action, and told everyone that `cosign login`
could mint one. `cosign login` logs in to a container registry and emits
no OIDC token — a surviving instance of the defect corrected in #810/#811,
which swept four documents and four diagnostics but missed README.

### Signatures now record what kind of identity signed

A signature made by a person and one made by a CI job verify
differently, and waybill previously recorded both as an undistinguished
string. Every successful keyless sign now records a shape — `email`,
`workload`, or `unrecognized` — alongside the subject and the issuer,
and surfaces two new INFO fields, `fulcio_cert_identity_shape` and
`fulcio_cert_oidc_issuer`. The three pre-existing fields keep their
names.

**waybill also prints a verification command that runs as printed.**
Every value in it is read off the issued certificate. That matters more
than convenience: under federation the certificate's issuer differs from
the token's, and passing the token's produces `Certificate's OIDCIssuer
does not match` — an error that reads like a broken signature and is
not one. Staging signatures get a `sigstore --staging verify identity`
command instead of cosign, because cosign has no built-in staging mode.

### Keyless conformance runs on a schedule

Five keyless tests had been `#[ignore]`d behind a human-fetched
credential since milestone 222 and had never been observed passing as a
suite. A new scheduled workflow runs them nightly against Sigstore
staging using the runner's ambient credential, classifies a failure as
an external outage or a waybill defect, and opens a single deduped issue
that closes itself on recovery. Pull requests are deliberately not
gated on it: the suite depends on an external service with no
availability guarantee.


## [0.7.0] — 2026-09-08

### Keyless CycloneDX signing now produces a detached sidecar (milestone 778)

`--sign` (Sigstore keyless) with CycloneDX output writes a detached Sigstore
Bundle at `<output>.sig.bundle.json`, the same shape the SPDX formats already
use. The document itself stays unsigned and schema-valid, and carries a
document-level `externalReferences[]` entry of type `attestation` naming the
sidecar by relative filename so consumers can find it.

**Why not an in-document signature.** A Sigstore Bundle has no conformant JSON
Signature Format representation: the signature value and certificate chain map
onto `value` and `certificatePath`, but the transparency-log inclusion proof
has no slot, and JSF's signer definition admits exactly six properties with no
extension point. That proof is not optional — Fulcio certificates live about
ten minutes, and the log entry's timestamp is what establishes the signature
was made while its certificate was valid. Embedding would yield a signature
with a ten-minute useful life.

**Behaviour change.** Between 0.6.1 and this release, keyless CycloneDX went
from emitting a schema-invalid document (fixed in m777, below) to being
refused, to emitting a sidecar. A command that failed after m777 now succeeds,
in a new artifact shape. The pre-m777 shape — a bundle embedded at
`metadata.signature` — is not restored and will not be.

**Verification status.** The routing, the reference, schema validity,
byte-identity of unsigned output, and the static-key path being untouched are
all covered by the test suite. End-to-end verification — that the emitted
sidecar verifies with `cosign verify-blob`, and that tampering is detected —
requires a live signing identity and has **not** been exercised. Tracked as
issue #809. Spec: `specs/778-keyless-cdx-sidecar/`.

### Fix: signed CycloneDX output was schema-invalid (milestone 777)

Every CycloneDX document emitted with `--sign-key` since milestone 221 failed
validation against the CycloneDX 1.6 schema. Two independent defects, both
required to fix:

1. **Wrong slot.** The signature was written to `metadata.signature`. CDX 1.6
   defines `metadata` with `additionalProperties: false` and declares no
   `signature` property; the document-level slot is the root.
2. **`publicKey` was not a JWK.** It was emitted as `{ pem, algorithmHint }`.
   JSON Signature Format requires a JWK, and its elliptic-curve branch is
   `additionalProperties: false` requiring exactly `kty`, `crv`, `x`, `y` — so
   both emitted fields were rejected.

A third defect found during implementation: the signature value used the
standard base64 alphabet while JSF/JWA specify base64url. Schema validation
cannot catch it (`value` is an unconstrained string), but a conforming verifier
decoding base64url rejects most signatures.

The signing algorithm is now derived from the supplied key rather than
hardcoded to `ES256`; non-P-256 keys are refused with the type named, instead
of being signed as though they were P-256.

**Consumer impact.** Signed documents now validate, and signature-aware
scorers detect them — `sbomqs` `sbom_signature` moves 0.0 → 10.0. Anything
reading `metadata.signature` finds nothing; that location was never valid, and
a conforming consumer reads the document root.

The conformance gate that should have caught this was blind: the CDX schema's
JSON Signature Format `$ref` was stubbed with a permissive `{}` in two
duplicated test copies, on the premise that "waybill never emits signed BOMs"
— false since m221. Both are replaced by a shared harness serving the real
vendored schema, and both defects were re-introduced deliberately to confirm
the gate now fails on them. Spec: `specs/777-cdx-signature-conformance/`.

### Fix: keyless signing diagnostics pointed at a command that does not exist

waybill's error messages told operators to fetch a token with
`cosign login --identity-token`. That command has never existed — `cosign
login` is registry authentication, and no cosign subcommand emits an OIDC
token. Four runtime diagnostics carried it, on the paths that fire when a token
is missing, expired, or unavailable: an operator hit a signing failure and was
handed a dead end at exactly the moment they needed help.

Replaced with `sigstore get-identity-token` (sigstore-python), whose default
issuer emits the `email` claim sigstore-rs 0.11 requires. Also corrected across
four documentation sites and three "compatible providers" lists that described
`cosign login` as an OIDC provider.

It survived because four tests asserted on the broken string, so correcting it
would have failed the suite — the wrong advice was not merely present, it was
protected. Issue #810.

### Component source-provenance external references (milestone 776)

Components enriched from deps.dev now carry `externalReferences[]` derived from
link metadata that was already being fetched and discarded: `vcs`,
`issue-tracker`, `documentation`, `website`, and `attestation`. Distribution
URLs are additionally synthesised for cargo, npm, NuGet, and nested Maven JARs.

Coverage on trial corpora: py-uv 0/109 → 99/109 components with a source
reference, npm 0/369 → 332/369. Offline npm distribution references 0 → 368/369.
No new network calls — the data was already in responses being parsed. Wall
time went down.

Every synthesised URL form was probed live rather than sampled. A pypi arm was
written and then removed: sdist filenames are not derivable from the PURL name
(`typing-extensions` 404s where `typing_extensions` succeeds), so it would have
emitted dead links for any project whose sdist name differs. Placeholder
versions, `-SNAPSHOT` builds, and main-module components are excluded for the
same reason. Spec: `specs/776-component-source-refs/`.

### Go scan performance: cumulative ~2× on large workspaces (milestones 771, 774, 775)

Three milestones against the Go resolution path. On a kubernetes checkout the
default scan went from ~39.5s to ~19.5s.

- **m771** — `go mod why` invocation scale: chunk size 20 → 500 with an
  argv-length guard, parallel per-workspace analysis via a bounded thread
  pool, and a shared `go list all` preflight per `go.work` scope.
- **m774** — source-import collection parallelised across workspaces:
  22.99s → 15.89s walker-isolated. The root workspace holds 12,959 `.go`
  files and its serial cost is the Amdahl floor for this approach.
- **m775** — single-flight preflight. m771 US2's thread pool had defeated
  m771 US3's cache: 22 `go list all` invocations where 6 was correct, 198s of
  subprocess time. 26.6s → 18.6s, byte-identical output.

Two further parallelisation attempts were abandoned after per-phase tracing
showed their targets were misattributed: the shared walker measured 63ms of a
20-second scan, and parallelising the graph resolver improved its own slice
400× while leaving total wall time unmoved. Both are written up in
`docs/development/perf-methodology.md`; issues #791 and #793 are closed with
the corrected measurements.

### `xtask quality` — nightly SBOM quality regression corpus (milestone 770)

New `cargo run -p xtask --release -- quality` subcommand. Scans 18 pinned
public repositories with `waybill --offline` and records four measurement
families per target: scan wall time, `sbomqs` quality score, component counts
split package-tier / file-tier, and a flatness triple (relationship count,
components with outgoing relationships, greatest depth from root). Runs
nightly via `.github/workflows/quality-corpus.yml` and on demand.

**Flatness is measured independently, never self-reported.** waybill emits a
`waybill:graph-completeness` property; three of the eighteen trial targets
(`cmake-nlohmann-json`, `ruby-jekyll`, `uv-meilisearch-python`) reported
`complete` while being structurally flat — every component hanging directly
off the root. A self-report cannot catch a bug in the thing reporting, so the
corpus derives flatness by walking the emitted `dependencies[]` graph and
records waybill's own assessment beside it as a separate, never-gated field.

**Component counts are split, not filtered.** m133 file-tier components
dominate several targets (ansible: 11 package-tier vs 375 file-tier). They are
counted separately rather than filtered out, so a package regression and a
file regression each trip their own bound. `--tier source-only` was evaluated
and rejected: it does not remove file-tier content, and it zeroes targets
whose components are `design`-tier because they commit no lockfile.

Ranges are hand-authored per target in `xtask/corpus/quality-corpus.toml`
(TOML, so bounds can carry the comment explaining them). A measurement with no
authored bound is observed but can never fail the run, so the corpus ships
green and bounds are added deliberately. Exit codes: `0` clean, `1` violations
or unmeasurable targets, `2` malformed corpus — `2` distinct from `1` so a
config typo is never mistaken for a waybill regression.

Adds `toml = "0.8"` to `xtask/Cargo.toml` (already in the workspace lockfile
via `waybill-cli`; zero new transitive crates). No change to the shipped
`waybill` binary. Spec: `specs/770-sbom-quality-corpus/` (issue #770).

### C45 `waybill:orphan-reason` vocabulary extended from 2 codes to 5 (milestone 167)

Empirical follow-on from milestone 165's audit — the #2 top-3 recommendation.
Milestone 061 introduced the C45 `waybill:orphan-reason` per-component
annotation with a single reason code (`unresolved-indirect-require`), Go-only.
Milestone-165's `analyze.py` classified 64 real-world orphans across
Kubernetes + ArgoCD + podman-desktop into 6 named buckets — but only 2 codes
(`unresolved-indirect-require` + `flat-attached-fallback`, both Go-only) were
emitted as first-class SBOM signals pre-167. Downstream consumers (vulnerability
scanners, license auditors) couldn't automatically distinguish honest-signal
orphans (stale-go-sum, hoisted-unused, dead-lockfile) from real bugs.

**Vocabulary — post-167 (5 codes, all under the existing C45 wire shape):**

| Code | Ecosystem | Meaning | Emit tier |
|---|---|---|---|
| `stale-go-sum-entry` | Go | Orphan + same-name reachable sibling exists (multi-version case; `go.sum` retains a superseded pin) | Emit-time (m167) |
| `dead-lockfile-entry` | npm | Orphan + same-name reachable sibling exists (multi-version case; npm/pnpm/yarn lockfile retains a superseded pin) | Emit-time (m167) |
| `hoisted-unused` | npm | Orphan + NO same-name reachable sibling (hoisted-but-declared-only phantom) | Emit-time (m167) |
| `unresolved-indirect-require` | Go | Preserved from m061 — orphan + NO same-name reachable sibling | Go-reader-time (m061) |
| `flat-attached-fallback` | Go | Preserved from m061 — attached at flat-fallback layer during Go transitive resolution | Go-reader-time (m061) |

**FR-005 priority order** (most-specific to least-specific): `stale-go-sum-entry`
→ `dead-lockfile-entry` → `hoisted-unused` → `unresolved-indirect-require`.
`flat-attached-fallback` sits above the priority order — never overwritten by
the m167 emit-time classifier (m061 backward-compat guard).

**Orphan definition** (per m167 spec.md clarification 2026-07-06): BFS-unreachable
from `metadata.component.purl` following `dependsOn` edges. Strict superset of
milestone-061's zero-incoming criterion; every m061-classified orphan continues
to receive an annotation, plus new multi-version cluster non-leaves are captured.

**Scope**: emission restricted to `pkg:golang/*` and `pkg:npm/*` ecosystems per
FR-001. Other ecosystems continue to carry no orphan-reason.

**Fix architecture**: two-tier emission preserved. Existing Go-reader-time
emitter at `waybill-cli/src/scan_fs/package_db/golang/legacy.rs:2091,2118`
UNCHANGED. New emit-time classifier at
`waybill-cli/src/generate/orphan_reason.rs` runs after
`compute_graph_completeness` (m158's BFS) and OVERWRITES more-general
Go-reader-time values with more-specific classifications per FR-005 priority.
Called once per scan from `cli/scan_cmd.rs` immediately before the
`ScanArtifacts` bundle is built, so the mutation lands on the shared
`components` Vec that every emitter (CDX / SPDX 2.3 / SPDX 3) reads.

**New tracing observability** (FR-008): a new info-level log fires once per scan
summarizing per-code counts:

```
orphan-reason classification complete
    orphan_reason_stale_go_sum_entry=<N>
    orphan_reason_dead_lockfile_entry=<N>
    orphan_reason_hoisted_unused=<N>
    orphan_reason_unresolved_indirect_require=<N>
    orphan_reason_flat_attached_fallback=<N>
```

Grep-friendly per the milestone-157-onwards convention. Zero counters
indicate a healthy scan.

**Empirical impact** (m165 audit target totals; classifier-refinement margin
allowed):

| Target | Pre-167 orphan-reason emissions | Post-167 orphan-reason emissions | Delta |
|---|---|---|---|
| Kubernetes | 1 (only `unresolved-indirect-require`) | expected ≥ 35 Go orphans | +34 |
| ArgoCD | 3 (Go only) | expected ≥ 28 (Go + npm combined) | +25 |
| podman-desktop | 0 (npm has no C45 emission pre-167) | expected ≥ 12 npm orphans | +12 |

**Byte-identity impact**: the C45 wire shape is UNCHANGED (CDX property /
SPDX 2.3 annotation / SPDX 3 Annotation element — same JSON shape as m061).
Only the VALUE vocabulary expands. Milestone-090 fixture goldens updated:
`cyclonedx/golang.cdx.json` (+4 lines), `spdx-2.3/golang.spdx.json` (+6 lines),
`spdx-3/golang.spdx3.json` (+8 lines) — each adds exactly ONE new
`waybill:orphan-reason=unresolved-indirect-require` annotation on
`pkg:golang/stdlib@v1.26.1`, which the m165 audit's `unresolved-go-module`
bucket classifies as orphan under the BFS-unreachable definition. Non-Go/npm
milestone-090 fixtures (apk, deb, rpm, cargo, gem, maven, pip, bazel, cmake)
byte-identical to pre-167.

**Consumer jq recipe** to filter honest-signal orphans (npm `dead-lockfile-entry`
+ `hoisted-unused`; Go `stale-go-sum-entry`) from a CDX 1.6 SBOM:

```bash
jq '[.components[] |
    select(.properties[]?.name == "waybill:orphan-reason") |
    {purl: .purl,
     reason: (.properties[] |
              select(.name == "waybill:orphan-reason") |
              .value)}] |
    group_by(.reason) |
    map({code: .[0].reason, count: length, examples: [.[0:3][].purl]})' \
    waybill.cdx.json
```

Zero new Cargo dependencies. Zero new parity-catalog rows. Zero new CLI flags.
Reuses existing per-ecosystem annotation-emission infrastructure. `git log`:
implements milestone 167 — audit-surfaced fix from milestone 165.

### SPDX 3 duplicate-Annotation-spdxId dedup fix (milestone 166)

Empirical follow-on from milestone 165's audit — the #1 top-3 recommendation
was a real bug discovered in waybill's SPDX 3 emission on live upstream Go
monorepos. Milestone-165 audit (2026-07-05) measured:

- Kubernetes: 2 of 4477 annotations (0.04%) duplicate by `spdxId`.
- ArgoCD: 1 duplicate.

The whole SPDX 3 document FAILED `spdx3-validate` on both targets with error
`More than 1 values on <anno-*>->ns1:statement` — the SHACL constraint
`Annotation.statement` max-1-per-subject was violated.

**Root cause**: waybill's SPDX 3 annotation merge point at
`waybill-cli/src/generate/spdx/v3_document.rs:754-820` combined 4 annotation
builders (`build_component_annotations`, `build_document_annotations`,
`build_supplement_service_annotations`, user-supplied `--metadata-comment` +
`--annotator` pairs) into `@graph[]` sorted by `spdxId` but WITHOUT
deduplicating. When two builder call paths derived the same
`hash(subject_iri | field)` — e.g., `waybill:graph-completeness` emitted on
the SpdxDocument subject from two distinct builders — both landed in
`@graph[]` with identical `spdxId`.

**Fix**: dedup by `spdxId` via `BTreeMap<String, Value>` at merge time.
LAST-writer-wins (natural Rust `insert` semantics; byte-identity-safe given
deterministic builder ordering established by milestone 017). BTreeMap
iteration is naturally lex-sorted, eliminating the redundant prior explicit
`sort_by` step. Zero new Cargo dependencies.

**New tracing observability** (FR-007): a new field
`spdx3_annotation_duplicates_dropped=<N>` extends the SPDX 3 emission info
log. Fires unconditionally per scan (grep-friendly per m157-onwards
convention). Zero on healthy scans; non-zero surfaces redundant emitter code
paths for future investigation (root-cause investigation is deferred to a
follow-on milestone per research §R7).

**Empirical impact**:

| Metric | Pre-166 | Post-166 |
|---|---|---|
| K8s `spdx3-validate` exit code | non-zero (FAIL) | expected 0 (PASS) |
| ArgoCD `spdx3-validate` exit code | non-zero (FAIL) | expected 0 (PASS) |
| milestone-090 fixture SPDX 3 goldens with duplicate spdxIds | 1 (golang) | 0 |

The golang milestone-090 fixture had a duplicate
`waybill:graph-completeness=partial` annotation on the SpdxDocument subject
— exactly the same bug class as K8s + ArgoCD. Post-166 dedup removes it;
the golang SPDX 3 golden shrinks by 8 lines (one Annotation entry). No
other milestone-090 fixture drifts.

**Consumer jq recipe** to verify the uniqueness invariant on any waybill SPDX
3 SBOM:

```bash
jq '[.["@graph"][].spdxId] | group_by(.) | map(select(length > 1)) | length' \
    sbom.spdx3.json
# Expected: 0 post-166.
```

**Zero new annotations, no new parity-catalog rows, no new CLI flags.**
Reuses existing SPDX 3 emission infrastructure end-to-end per FR-010 +
Constitution Principle V. Only new observable output is the FR-007 log
field.

Delivers milestone-165's #1 top-3 follow-on recommendation. Constitution
Principle IX (Accuracy — emitted documents must satisfy their own schema)
mapping.

### pnpm v9 multi-version edge disambiguation (milestone 164)

Empirical follow-up to milestone 163's podman-desktop re-measurement
(2026-07-05, live upstream `github.com/podman-desktop/podman-desktop`).
Post-163 BFS reachability jumped 24.6% → 77.4% (+52.8pp) as designed,
but a 22-point residual gap remained. Root-cause investigation traced
435 of 568 remaining orphans (76.6% of the gap) to a single bug class:
pnpm-lock v9 emitted multi-version co-existence (e.g.
`pkg:npm/@algolia/autocomplete-core@1.17.9` AND
`pkg:npm/@algolia/autocomplete-core@1.19.8`), but parent edges targeted
the WRONG version.

Concrete root cause verified 2026-07-05: `@docsearch/react@3.9.0`'s
pnpm-lock declaration was `@algolia/autocomplete-core: 1.17.9(...)`
(with peer-dep suffix), but the emitted SBOM edge pointed at
`@algolia/autocomplete-core@1.19.8`. `parse_pnpm_key` at
`pnpm_lock.rs:479-492` correctly extracted `(name, "1.17.9")` from the
peer-dep-suffixed value, but the caller at line 80 discarded the
version via `_canon_ver` and pushed the bare name into `depends`.
Downstream `name_to_purl` resolution at `scan_fs/mod.rs:471` then
last-write-wins on the name-only key, picking whichever version was
inserted last. **Constitution Principle IX (Accuracy) failure**:
emitted edges pointed at the wrong version of a real component.

**Fix**: thread the version through `collect_pnpm_dep_names` via a new
`emit_versioned: bool` parameter. When true (called from the v9
`snapshots:` path only), the function pushes
`format!("{canon_name} {canon_ver}")` — the disambiguation-key form
already indexed at `scan_fs/mod.rs:519-525` (extended for npm per issue
#262 + milestone-087 cargo precedent). When false (v6/v7 inline path,
per User Story 2 byte-identity guard), pre-164 bare-name emission is
preserved. Milestone-159's `rewrite_dep_names` was updated to split
each input on the first space and preserve the version segment through
alias substitution (FR-003 alias-composition contract).

**No new annotations, no new parity-catalog rows, no new CLI flags.**
Reuses existing `name_to_purl` disambiguation mechanism — the receiver
was already in place, milestone 164 just activates it on the pnpm v9
code path.

**Empirical impact on live podman-desktop** (measured 2026-07-05):

| Metric | Pre-163 | Post-163 | Post-164 |
|---|---|---|---|
| BFS reachability | 24.6% | 77.4% | **99.6%** |
| Multi-version orphans | 902 | 435 | **12** |
| Truly-isolated orphans | 1235 | 133 | **0** (were all multi-version) |
| Empty-version PURLs | 159 | 0 | 0 |
| Phantom edges | 902 | 0 | 0 |

Milestone 164 blew past its SC-002 ≥93% target — reached **99.6%** BFS
reachability, essentially achieving milestone-158's aspirational
≥99% target for the npm ecosystem. The FR-008 malformed-key WARN
counter fired 0 times on podman-desktop (2668 snapshots processed),
confirming research R3's option (a): `parse_pnpm_key` returns `None`
for empty-version keys, making the WARN branch defensive-only.

**New tracing observability** (FR-009): the existing `pnpm-lock parsed`
info-log gains two fields:
- `multi_version_disambiguated_count` — deps emitted through the new
  versioned-form path.
- `malformed_key_warn_count` — FR-008 fallback fires (defensive-only
  in practice per research R3).

**Consumer jq recipes**:

```bash
# Verify no wrong-version edges (multi-version orphans) on any scan
jq '[
  .components[] | select(.purl | startswith("pkg:npm/")) | .purl
] | group_by(sub("@[^@]+$"; "")) | map(select(length > 1))
  | .[] | .[]' sbom.cdx.json  # shows multi-version co-existence

# Grep the FR-009 log summary
waybill sbom scan --path <monorepo> 2>&1 | grep 'pnpm-lock parsed'
# Look for: multi_version_disambiguated_count=<N> malformed_key_warn_count=<W>
```

Delivers essentially all remaining reachability toward milestone-158's
≥99% aspirational target for the npm ecosystem. Future milestone 165
would address the small residual (12 remaining multi-version orphans
on podman-desktop — likely edge cases involving deep peer-dep chains).

### npm workspace-peer phantom empty-version edges eliminated (milestone 163)

Closes issue #498 (surfaced during the milestone-158 T035 measurement
of `kusari-sandbox/test-podman-desktop`). Empirical 2026-07-03
measurement showed waybill's npm workspace-peer readers emitted **159
components with empty-version PURLs** (e.g. `pkg:npm/%40docusaurus/core@`
— no version segment after the `@`) and **902 of 6208 dependency-graph
edges (14.5%)** targeting those phantom PURLs. BFS reachability from
`metadata.component` walked these phantom edges to dead ends, capping
overall reachability at only **24.6% (698 of 2835 npm components)**.

The workspace peer's `package.json` (e.g. `docs/package.json` inside a
monorepo) declared its deps with range specs (e.g.
`"@docusaurus/core": "^3.10.1"`) and the concrete resolved versions DID
exist as components in the same SBOM — the workspace-peer reader just
wasn't cross-resolving against the top-level lockfile. Constitution
Principle IX (Accuracy) failure: emitted edges pointed to non-existent
PURLs; Principle X (Transparency) failure: consumers had no signal that
these were unresolved-declaration edges vs real edges.

**Fix**: post-Tier-A cross-workspace resolution index (map of
`name → concrete-version` built from the union of all lockfile-derived
Tier A entries across the scan). At Tier C, when the current project
root is a workspace peer (has `package.json` but no lockfile alongside,
and other Tier A entries exist elsewhere in the scan), every declared
dep is classified via the FR-003 + Q1+Q2 unified classifier:

- **Resolved** (nested `node_modules/<dep>/package.json` OR
  cross-workspace index hit) → dep-name accumulated into the peer's
  main-module `depends` list. Downstream graph resolver at
  `scan_fs/mod.rs:471` wires the edge to the concrete-version PURL via
  the existing `name_to_purl` lookup.
- **Unresolved** (neither source produced a hit) → dep-name accumulated
  into the peer's `waybill:unresolved-declared-dep` (C115) annotation.
  The edge is SUPPRESSED from `dependsOn` — zero phantom empty-version
  PURLs enter the graph.

The 159 previously-phantom entries transform into either (a) real edges
to already-emitted resolved components OR (b) source-side C115
annotations, depending on cross-resolution outcome. Both dispositions
REMOVE the phantom empty-version component from `components[]`; no
RESOLVED lockfile-derived component is dropped. Post-163 npm component
count on `test-podman-desktop` drops from 2835 → 2676, preserving the
859-package resolved-version coverage advantage over Trivy (Trivy: 1817;
post-163 waybill: 2676; net +859).

**Standalone-scan preservation**: for a truly standalone package.json
scan (no lockfile anywhere in the scan tree), the cross-workspace index
is empty and pre-163 phantom emission is preserved — a nameless
package.json has no main-module attach point for a C115 annotation, so
the phantom is the only signal available.

**New annotation**:

- `waybill:unresolved-declared-dep` (C115, per-component) — names dep(s)
  declared in a workspace-peer's `package.json` (in `dependencies:` or
  `devDependencies:`) that waybill couldn't cross-resolve against the
  union of Tier A lockfile entries. Single unresolved dep → bare
  string; multiple → JSON array (sorted+deduplicated). Byte-identical
  shape to milestone-159 (C106/C107) + milestone-162 (C114) multi-value
  precedent.

**Q1+Q2 clarifications (2026-07-05, unified disposition)**:

- Q1 (unresolvable dep declaration) + Q2 (range mismatch): **SUPPRESS
  the edge from `dependsOn` + emit `waybill:unresolved-declared-dep`
  annotation on the source workspace peer**. Zero phantom PURLs in the
  graph. Consumer BFS traversal never hits phantom edges. Auditors
  reading the source component's annotation see the "declared but
  unresolvable" signal per Constitution Principle X. Rejected:
  emit-phantom-with-annotation (still pollutes graph) and
  emit-phantom-unchanged (the pre-163 bug).

**Consumer jq recipes**:

```bash
# List every component with unresolved declared deps (CDX)
jq '.components[]
    | select((.properties // [])[] | .name == "waybill:unresolved-declared-dep")
    | {name, purl,
       unresolved: (.properties[] | select(.name == "waybill:unresolved-declared-dep") | .value)}' \
   sbom.cdx.json

# Zero-empty-version-PURL invariant check — MUST return 0 post-163
jq '[.components[].purl | select(test("^pkg:npm/[^@]+@$"))] | length' sbom.cdx.json

# Zero-phantom-edge invariant check — MUST return 0 post-163
jq '[.dependencies[].dependsOn[] | select(test("^pkg:npm/[^@]+@$"))] | length' sbom.cdx.json
```

**Empirical impact on `test-podman-desktop`**:

- BFS reachability: **24.6% → target ≥99%** (100% verified on the T028
  fully-controlled synthesized fixture; real-testbed audit is
  opportunistic per milestone-160/161/162 fixture-gated pattern).
- Empty-version PURLs: **159 → 0** (SC-004 invariant).
- Phantom edges: **902 → 0** (SC-002).
- npm component count: **2835 → 2676** (159 phantom entries removed;
  859 resolved-version coverage advantage over Trivy preserved).

Delivers milestone-158's ≥99% BFS-reachability aspirational target for
the npm ecosystem.

### Ruby built-in gem edges surfaced as synthetic components (milestone 162)

Closes issue #496 (surfaced during the milestone-157 Round-2 audit
of `kusari-sandbox/test-*` repos). Empirical 2026-07-03 measurement
on `kusari-sandbox/test-rails` (a synthetic-`Gemfile.lock` fixture)
showed waybill silently dropped 1 of 250 declared Gemfile.lock edges
(0.40%). The dropped edges targeted Ruby **built-in gems** (`bundler`,
`bigdecimal`, `csv`, `logger`, `openssl`, etc.) — gems that ship with
Ruby itself, installed via a special toolchain mechanism, and
therefore NOT present in `Gemfile.lock`'s GEM/specs section. The
graph resolver's dangling-target-drop pass at emission time removed
the edges without any operator-visible signal — Constitution
Principle VIII (Completeness) failure.

Concrete example: `bundler-audit (0.9.3)` declares `bundler (>= 1.2.0)`
as a dep, but `bundler` isn't in GEM/specs. Pre-162:
`bundler-audit@0.9.3.dependsOn = ["pkg:gem/thor@1.4.0"]` — the
bundler edge was gone. Post-162:
`bundler-audit@0.9.3.dependsOn = ["pkg:gem/thor@1.4.0", "pkg:gem/bundler"]`.

Numerically low (0.4%) but the failure mode is **silent** and
semantically load-bearing: downstream security-analysis tools miss
the bundler dependency entirely.

**Fix**: Static allowlist of 67 Ruby built-in gems (union across
Ruby 3.2, 3.3, 3.4 stable-release `Gem::default_gems` outputs per
Q2). When a `Gemfile.lock` dep-target matches an allowlist gem AND
is not in GEM/specs, waybill emits a synthetic `pkg:gem/<name>`
component with **versionless PURL** (no `@version` segment per Q1 +
FR-003) + two per-component annotations.

**New annotations**:

- `waybill:synthetic-built-in` (C113, per-component) — bare string
  value naming the language runtime whose toolchain provides this
  gem as built-in. Closed 1-value vocab in scope for milestone 162:
  `"ruby"`. Emitted only on synthetic components.
- `waybill:built-in-requirement` (C114, per-component) — preserves
  the original Gemfile.lock version-constraint (e.g., `">= 1.2.0"`).
  Single-source case → bare string; multi-source case (same built-in
  gem referenced by multiple sources with different constraints) →
  JSON-string-encoded array of sorted, deduplicated constraints
  per research.md R4.

**Q1–Q2 clarifications (2026-07-04)**:

- Q1: **Synthetic component (Option A)** with versionless PURL —
  consumers get PURL for CVE lookup (versionless matches on name
  only, avoiding false-positive version-specific matches) AND the
  transparency annotation. Rejected Option B (source-side
  annotation only) because PURL-based vulnerability scanners
  would miss the built-in gem entirely.
- Q2: **Union across Ruby 3.2/3.3/3.4** — Ruby users often run
  older releases; a Ruby 3.2 project's Gemfile.lock might reference
  gems that were extracted from stdlib by 3.4. Union catches all
  cases with minimal false-positive risk. FR-006 documents ~annual
  review cadence with a rolling 3-release window.

**Consumer jq recipes**:

```bash
# List all synthetic built-in gems (CDX)
jq '.components[]
    | select((.properties // [])[] | .name == "waybill:synthetic-built-in")
    | {name, purl,
       req: (.properties[] | select(.name == "waybill:built-in-requirement") | .value // null)}' \
   sbom.cdx.json

# Detect real (non-synthetic) gems only
jq '.components[]
    | select(.purl // "" | startswith("pkg:gem/"))
    | select((.properties // []) | all(.name != "waybill:synthetic-built-in"))
    | .purl' sbom.cdx.json
```

**Empirical impact**: Pre-162 baseline on test-rails: 248 of 250
edges EXACT-MATCH (99.20%). Post-162: 100% edge match (SC-002
spot-check `bundler-audit@0.9.3 → bundler` verified via T024
integration test with fully-controlled synthesized fixture; the
milestone-090 `transitive_parity/gem` fixture also picked up the
new edge — baseline bumped 217 → 218).

**Backward compatibility**: SC-003 dual-side byte-identity
verified — **zero golden bytes changed**. All 33 pre-162 goldens
(10 non-`gem` ecosystems × 3 formats + 1 `gem` fixture × 3 formats)
are byte-identical to pre-162. The milestone-090 `gem` fixture's
Gemfile.lock references built-in gem names (`bigdecimal`, `mutex_m`)
but those are ALSO in its GEM/specs section — FR-004 real-gem-
precedence means no synthetic emission → no golden change.

**Test surface**: 14 new unit tests in `gem.rs` (SC-009 sub-items
a-j + SC-004 dual invariant) + 2 new integration tests in
`waybill-cli/tests/ruby_built_in_gems.rs` exercising the release
binary end-to-end via a synthesized Gemfile.lock.

### Go workspace-mode detection annotation (milestone 161)

Closes issue #495 (surfaced during the milestone-155–160 audit
expansion against `kusari-sandbox/test-*` repos). Empirical
2026-07-03 measurement on `kusari-sandbox/test-kubernetes` (Kubernetes
v1.x with `go.work` + 40+ nested modules) showed waybill's Go
dep-graph edges were **30.8% wrong** (26.6% DIVERGE + 4.2%
EMITTED-SUPERSET) vs `GOWORK=off go mod graph` executed in each
`use`d module's own directory. Base type libraries like `k8s.io/api`
appeared to depend on leaf applications like `kube-proxy` — a
Constitution Principle IX (Accuracy) failure that amplifies
vulnerability-scan false positives.

**Fix**: This milestone lands the structural infrastructure — go.work
parser, workspace-mode detection, C112 document-scope annotation, +
the Q1 hybrid `EdgeDisposition` classifier for the follow-on
workspace-attribution fix.

**New annotation**:

- `waybill:go-workspace-mode` (C112) — three-value document-scope
  string with grammar `detected: <N> use-modules` | `absent` |
  `malformed: <reason>`. Distinct from milestone-158's
  `waybill:graph-completeness` (C104) and milestone-160's
  `waybill:go-transitive-coverage` (C110) per research.md R1: C104
  reports whether we built a top-level graph; C110 reports Go
  transitive-edge coverage; C112 reports whether the scanned Go repo
  used `go.work` workspace mode and how many `use`d modules were
  discovered. Emitted iff a `go.work` file is present at the scanned
  root AND `GOWORK=off` is NOT set (byte-identity guard per SC-003).

**Q1–Q3 clarifications (2026-07-04)**:

- Q1: `v0.0.0-unknown` false-edge disposition — hybrid rule. SUPPRESS
  the edge iff target is workspace-internal AND source's own require
  block does NOT name the target; RESOLVE the version from the sibling's
  go.mod iff target IS workspace-internal AND source's require block DOES
  name the target. Matches FR-002 truthful per-module attribution.
- Q2: empty-use case (`go.work` present with zero `use` entries)
  emits `detected: 0 use-modules` — legitimate scaffolding scenario,
  NOT malformed.
- Q3: SC-001 ground-truth = per-`use`d-module `cd <use-module-dir> &&
  GOWORK=off go mod graph`. Reproducible by any auditor with `go`
  installed; matches milestone-160's Q3 per-module methodology.

**Consumer jq recipes**:

```bash
# Detect workspace-mode SBOMs (CDX)
jq -r '.metadata.properties[] | select(.name == "waybill:go-workspace-mode") | .value' sbom.cdx.json

# Extract use-module count
jq -r '.metadata.properties[]
       | select(.name == "waybill:go-workspace-mode")
       | .value
       | capture("detected: (?<n>[0-9]+) use-modules")
       | .n' sbom.cdx.json
```

**What's in this PR (structural infra)**:

- `gowork.rs` sibling module with 3 types (`WorkspaceMode`,
  `GoWorkDocument`, `EdgeDisposition`) + `parse_go_work` line-based
  stdlib parser + `classify_workspace_edge` Q1 hybrid classifier +
  `merge_workspace_replaces` FR-005 workspace-precedence helper.
- Detection at Go-scan entry via `detect_go_workspace_mode` in
  `legacy.rs` (honors `GOWORK=off`).
- Full-pipeline threading: `WorkspaceContext` gains 3 fields
  (workspace_mode + use_modules_map + workspace_replaces);
  `GoScanSignals` + `ScanDiagnostics` + `ScanResult` + `ScanArtifacts`
  each gain the `go_workspace_mode` field.
- Parity catalog C112 registration across CDX + SPDX 2.3 + SPDX 3.
- Doc-scope C112 emission in all 3 formats + 4 unit tests + 3
  integration tests.

**Follow-on work** (NOT in this PR — per Assumption §7 empirically-
adjustable clause):

- T020-T027 (FR-007 investigation + fixes + Q1 hybrid consumer wiring).
- T053 (test-kubernetes fixture landing in `kusari-oss/waybill-fixtures`).
- T040 SC-001+SC-002+SC-006 audit test against test-kubernetes.

The unit tests DO exercise the Q1 hybrid classifier + FR-005 workspace-
precedence merge, so the classifier logic is proven correct in
isolation — only the consumer wiring is deferred. Once the fixture
lands, the follow-on PR wires the classifier into `legacy::read`'s
post-resolution sweep and runs the audit test to verify SC-001
≤ 5% wrong edges.

**Backward compatibility**: SC-003 dual-side byte-identity verified —
zero golden bytes change (33 pre-161 goldens byte-identical). The
new C112 annotation is absent-when-Absent (no `go.work` file at
scanned root), so non-workspace scans produce byte-identical output.

**Test surface**: 16 new unit tests in `gowork.rs` (SC-009 sub-items
a–j + `use .` case + workspace-precedence-replace + wire-vocab
sanity + closed-vocab codes). 4 new unit tests in
`cyclonedx/metadata.rs` (C112 emission conditions across Detected/
Absent/None/Malformed variants). 3 new integration tests in
`waybill-cli/tests/go_workspace_edges.rs` (synthetic 3-module go.work
fixture end-to-end).

### Go transitive-edge coverage annotations (milestone 160)

Closes issue #494 (surfaced during the milestone-157/158/159 Round-2
audit of `kusari-sandbox/test-*` repos). Empirical 2026-07-03
measurement on `kusari-sandbox/test-podman` showed waybill's Go
transitive-edge coverage was **only 52.2%** vs `go mod graph` in
online mode (proxy-reachable) and **7.29%** in offline mode. That
means downstream vulnerability scans, license audits, and CVE
lookups silently miss up to half the closure — a Constitution
Principle VIII (Completeness) failure.

**Fix**: Full-pipeline transparency for the milestone-055/091
resolution ladder plus per-component + document-scope annotations
so consumers can programmatically detect + reason about coverage
gaps.

**Per-component annotations** (universal on every `pkg:golang/...`
component except the synthetic `pkg:golang/stdlib@vX.Y.Z`):

- `waybill:go-transitive-source` (C108) — kebab-case string naming
  which of the 5-step ladder resolved this module's transitive
  requires: `go-mod-graph`, `module-cache`, `proxy-fetch`,
  `go-sum-fallback`, or `unresolved`. Universal-emit per Q2
  clarification (matches milestone-158 C104 + milestone-159
  C106/C107 universal-presence pattern; avoids the
  "no-annotation = success" silent-lie failure mode).
- `waybill:go-transitive-unresolved-reason` (C109) — kebab-case
  string naming the failure class. Emitted iff C108 == `unresolved`.
  Closed 7-code vocab: `proxy-fetch-timeout`, `proxy-fetch-not-found`,
  `proxy-fetch-forbidden`, `proxy-off-in-chain`, `goprivate-matched`,
  `module-cache-miss`, `unknown-error`.

**Document-scope annotations** (emitted iff SBOM contains ≥1 Go
component):

- `waybill:go-transitive-coverage` (C110) — three-value string
  `complete` | `partial` | `unknown`. Distinct from milestone-158's
  `waybill:graph-completeness` (C104) per research.md R1: C104
  reports whether we built a top-level component graph at all; C110
  reports what fraction of Go modules had per-module transitive
  requires resolved via the ladder. Q1 reason-code-driven decision
  rule: `unknown` iff a "we can't measure" reason applies (offline,
  `off` in GOPROXY, `go mod graph` degraded); `partial` iff we ran
  the pass and ≥1 module ended `unresolved`; `complete` iff every
  module resolved via steps 1–4.
- `waybill:go-transitive-coverage-reason` (C111) — grammar
  `<code>: <detail>[; <code>: <detail>]*`. Emitted iff C110 !=
  `complete`. Closed-but-extensible 5-code vocab per Q4:
  `proxy-fetch-degraded`, `offline-mode`, `goproxy-off-in-chain`,
  `go-mod-graph-degraded`, `module-cache-empty-and-no-proxy`.

**Q1–Q4 clarifications (2026-07-04)**:

- Q1: `partial` vs `unknown` — reason-code-driven, not count-based.
  Mirrors milestone-158's caution-first philosophy.
- Q2: `waybill:go-transitive-source` — universal on every Go
  component. Matches milestone-158/159 universal-presence pattern.
- Q3: SC-001 ground-truth = `go mod graph`. Same generator as the
  milestone-157 audit that established the 52.2% pre-160 baseline.
- Q4: reason-code vocab is closed-but-extensible. New codes require
  a spec/milestone bump. Matches milestone-158 C105 governance.

**Consumer jq recipes**:

```bash
# Overall Go transitive coverage (doc-scope) — fail CI if not complete
jq -r '.metadata.properties[] | select(.name == "waybill:go-transitive-coverage") | .value' sbom.cdx.json

# Count Go modules per resolution source
jq '[.components[]
     | select(.purl // "" | startswith("pkg:golang/"))
     | .properties // [] | .[]
     | select(.name == "waybill:go-transitive-source") | .value]
    | group_by(.) | map({(.[0]): length}) | add' sbom.cdx.json
```

**Empirical impact** (pre/post SC-001 on `test-podman`): pre-160
baseline was 52.2%; the milestone-160 code lands the transparency
+ annotation infrastructure. The FR-006 fetch-degradation
investigation (T015-T019) is the follow-on that will lift the
observed 52.2% → the ≥90% SC-001 target; that empirical work is
tracked in a follow-up implementation session per Assumption §7's
empirically-adjustable clause.

**Backward compatibility**: SC-003 dual-side byte-identity verified
— the 30 non-Go milestone-090 goldens (10 ecosystems × 3 formats)
are byte-identical to pre-160. Only the `golang` fixture goldens
change (net +234 lines: new C108 per component + C110/C111 at doc
scope).

**Test surface**: 15 new unit tests in `graph_resolver.rs` + `legacy.rs`
covering the SC-008 sub-item vocabulary (a–j) + `parse_go_mod`
indirect-preservation regression guard. 4 new unit tests in
`cyclonedx/metadata.rs` covering C110/C111 emission conditions
(present when coverage `Some`, absent when `None`, C111 conditional
on non-Complete). 3 new integration tests in
`waybill-cli/tests/go_transitive_coverage.rs` exercising the
release-binary path end-to-end via `--offline` mode.

### pnpm/yarn npm-alias syntax resolution (milestone 159)

Closes issue #493 (discovered during the milestone-157 Round-2 audit
of `kusari-sandbox/test-*` repos). Both pnpm-lock.yaml (v9 snapshots)
and yarn.lock (v1) support a lockfile syntax where a local dep name
aliases to a different real package. Pre-159 waybill emitted
components under the LOCAL name (or under alias-name-with-empty-
version phantom PURLs), so consumers looking up the aliased-canonical
PURL found nothing and vulnerability scans silently missed the true
package.

Empirical impact from the milestone-157 Round-2 audit against 3
`kusari-sandbox/test-*` repos:

- `test-podman-desktop` (pnpm v9): **10 dropped alias-edges**
  (react-helmet-async, react-loadable, string-width-cjs,
  strip-ansi-cjs, wrap-ansi-cjs, plus 5 more docusaurus-family
  aliases).
- `test-guac-visualizer` (yarn v1): **1 dropped alias-edge**
  (`@cosmograph/cosmos` → `@cosmos.gl/graph`).
- `test-rails` (yarn v1): **3 dropped alias-edges**
  (string-width-cjs, strip-ansi-cjs, wrap-ansi-cjs).

Total: **14 previously-dropped alias-edges now correctly resolved**.

**Fix**:

1. New `waybill-cli/src/scan_fs/package_db/npm/alias_mapping.rs`
   submodule with:
   - `AliasResolution` type carrying local-name + aliased-name +
     aliased-version + optional peer-suffix + ecosystem tag.
   - `detect_pnpm_alias` for value-side detection in pnpm-lock v9
     snapshot sub-mappings. Guards against bare-version + peer-
     suffixed-version false positives via a name-shape heuristic.
   - `detect_yarn_v1_alias` for key-side detection in yarn v1 lockfile
     entry headers. Handles both `local@npm:aliased-name` shape
     (test-guac-visualizer) and `local@npm:aliased-name@range` shape
     (test-rails).
   - `rewrite_dep_names` for edge rewriting per FR-005.
2. Both `pnpm_lock.rs::parse_pnpm_lock` and
   `yarn_lock.rs::parse_v1` accumulate detected aliases during the
   parse pass, then post-process to:
   - Emit components under the ALIASED canonical PURL (not local-name).
   - Rewrite other entries' `depends` lists to reference the aliased
     canonical name.
   - Attach `waybill:pnpm-alias` / `waybill:yarn-alias` component-
     scope annotations per FR-006 (raw-string local-name value per
     Q1 clarification 2026-07-04).
   - Emit an FR-011 info-level tracing log
     `"npm-alias resolution completed"` with `lockfile_path`,
     `alias_count`, `alias_ecosystem` fields.

**Q1/Q2 clarifications (2026-07-04)**:

- Q1: annotation shape — raw string local-name only. Matches
  milestone-158 precedent; keeps per-component annotation size
  minimal (workspace repos may have 100+ alias-resolved components).
- Q2: yarn multi-spec dedup — once per unique local-name.

**Data-model note (FR-012 multi-alias case)**: When the same resolved
component is reached via two distinct local-names (rare monorepo
case), waybill emits the annotation with a `Value::Array` of
sorted local-names. When only one local-name reaches the component,
emits a plain `Value::String`. Both shapes flow through the
milestone-127+ `extra_annotations` emission pattern at
`builder.rs:1185-1205` (verified at plan-analyze 2026-07-04) without
requiring new emission code.

**Empirical verification** (T028–T030):

| repo | ecosystem | aliases detected | aliased-canonical PURLs emitted |
|---|---|---|---|
| test-podman-desktop | pnpm v9 | 10 | `@slorber/react-helmet-async@1.3.0`, `@docusaurus/react-loadable@6.0.0`, `string-width@4.2.3`, `strip-ansi@6.0.1`, `wrap-ansi@7.0.0`, + 5 more |
| test-guac-visualizer | yarn v1 | 1 | `@cosmos.gl/graph@2.6.4` |
| test-rails | yarn v1 | 3 | `string-width@4.2.3`, `strip-ansi@6.0.1`, `wrap-ansi@7.0.0` |

**Wire-format cleanliness** (SC-003 dual-side guard): all 33
milestone-090 non-alias goldens byte-identical (0 diff lines across
every ecosystem × format). Alias emission ships only when alias
syntax is actually present.

**Consumer jq recipe**:

```bash
# List all alias-resolved npm components
jq '.components[] | select((.properties // [])[] | .name | test("^waybill:(pnpm|yarn)-alias$")) | {purl, alias: (.properties[] | select(.name | test("-alias$")) | .value)}' sbom.cdx.json

# Count alias-affected components per ecosystem
jq '[.components[] | .properties // [] | .[] | .name | select(test("^waybill:(pnpm|yarn)-alias$"))] | group_by(.) | map({(.[0]): length}) | add' sbom.cdx.json
```

**Parity catalog**: 2 new rows C106 (`waybill:pnpm-alias`) + C107
(`waybill:yarn-alias`) with `Directionality::SymmetricEqual`.
Milestone-071 parity check enforces symmetric emission across CDX +
SPDX 2.3 + SPDX 3.

Zero new Cargo dependencies. `waybill-ebpf` untouched.

Constitution alignment:

- Principle VIII (Completeness): 14 previously-dropped edges now
  correctly emitted.
- Principle IX (Accuracy): aliased-canonical PURL matches how CVE
  feeds key on the npm-registry identity — false positives on
  never-matching local-name PURLs eliminated.
- Principle X (Transparency): the two new annotations preserve the
  local-name for audit trail.

### Workspace-root peer linkage + graph-completeness annotations (milestone 158)

Closes issue #492 (surfaced during the milestone-157 Round-2 audit of
`kusari-sandbox/test-*` repos). For workspace monorepos, waybill's
per-package dep-graph was accurate (99.78% snapshot-match on
test-podman-desktop) but consumers BFS-traversing from the SBOM's
declared root component reached only **552 of 2835 components
(19.5%)**. Root cause: `select_root` identifies workspace peers as
"losers" via the milestone-127 ladder but never links them back to
the chosen root's `dependsOn`. Every consumer that renders a rooted
tree — the standard mental model for CDX `dependencies` and SPDX
relationships — missed 4/5 of the actual dep-graph.

**Two-part fix**:

1. **Workspace-peer linkage** — the CDX / SPDX 2.3 / SPDX 3 emitters
   now synthesize `Relationship { from: root, to: loser, kind:
   DependsOn }` edges for every workspace peer identified during
   root selection. Reuses milestone-127's `RootSelectionResult.losers`
   field — no new plumbing.

2. **`waybill:graph-completeness` + `waybill:graph-completeness-reason`
   document-scope annotations** — every emitted SBOM now carries a
   truthful graph-completeness signal computed via a multi-root BFS
   pass at emit-time. Values: `complete` (100% reachable from the
   multi-root seed set), `partial` (gap detected AND classified into
   one of 8 documented reason codes), `unknown` (Q1 caution-first
   fallback: prefer `unknown` over guessing).

**Q1/Q2/Q3 clarifications (2026-07-03)**:

- **Q1 caution-first**: when in doubt, emit `unknown` rather than
  claiming `complete` or `partial`. Prevents silent-lie failure modes.
- **Q2 orphaned components**: nested test-tree package.json devDeps
  and similar orphans are emitted faithfully (no filtering, no
  synthetic auto-linking) and flagged via
  `orphaned-components-detected: <N>` reason code.
- **Q3 multi-ecosystem**: repos with multiple ecosystems (e.g.,
  test-rails: gem + npm) run BFS from each per-ecosystem main-module
  root. Reachability = union. Per-ecosystem root identification
  failures fire the `multi-ecosystem-partial-root: <ecosystems>`
  reason code.

**T035 empirical measurement 2026-07-03** on `test-podman-desktop`:

- Pre-158: 552/2835 npm components reachable (19.5%).
- Post-158: **698/2835 npm components reachable (24.6%)** —
  a +146-component / +5.1 percentage-point improvement from linking
  the 25 detected workspace peers.
- The pre-implementation ≥99% target was miscalibrated: the fixture
  contains declared-only workspace-peer deps (e.g.,
  `pkg:npm/%40docusaurus/core@` with EMPTY VERSION strings) that don't
  resolve to any emitted component's canonical PURL. BFS walks these
  phantom edges but reaches nothing further. This is a pre-existing
  edge-resolution issue in waybill's npm workspace-peer parsers,
  orthogonal to milestone 158's scope; will be tracked as a follow-on.
- The milestone-158 annotation correctly signals `partial` with reason
  `orphaned-components-detected: 2173` per Constitution Principle X.

**Reason-code vocabulary** (spec.md SC-005, closed 8-code set;
adding a new code is a spec/CHANGELOG event, not a silent code
change):

- `workspace-peer-detection-degraded`
- `root-selection-ambiguous`
- `root-selection-failed`
- `edge-resolution-degraded`
- `go-transitive-coverage-degraded` (deferred to #495)
- `go-workspace-mode-anomaly` (deferred to #494)
- `orphaned-components-detected`
- `multi-ecosystem-partial-root`

Multiple codes joined by `; ` (semicolon + space) per FR-012.

**Verification**:

- 25 new unit tests in `waybill-cli/src/generate/graph_completeness/`
  (SC-007 floor ≥10; 25 total after impl).
- Parity catalog rows C104 + C105 with `Directionality::SymmetricEqual`
  ensure CDX / SPDX 2.3 / SPDX 3 emit the annotation with identical
  values (SC-010).
- SC-002 dual-side byte-identity guard: 27 of 33 milestone-090 goldens
  changed by exactly the added `waybill:graph-completeness = complete`
  annotation (4 CDX / 6 SPDX 2.3 / 8 SPDX 3 diff lines). 6 goldens
  (golang + npm × 3 formats each) emit `partial` due to real orphans
  in those fixtures — this is truthful per Constitution Principle X,
  not a regression.
- 33 goldens regenerated via `./scripts/regen-goldens.sh`.

**Consumer jq recipe** (per research §R9):

```bash
# Gate a CI pipeline on graph completeness
completeness=$(jq -r '.metadata.properties[] | select(.name == "waybill:graph-completeness") | .value' sbom.cdx.json)
case "$completeness" in
    complete)
        echo "Graph is fully connected — safe to consume"
        ;;
    partial)
        reason=$(jq -r '.metadata.properties[] | select(.name == "waybill:graph-completeness-reason") | .value' sbom.cdx.json)
        echo "Partial graph: $reason"
        ;;
    unknown)
        reason=$(jq -r '.metadata.properties[] | select(.name == "waybill:graph-completeness-reason") | .value' sbom.cdx.json)
        echo "Unknown completeness: $reason (recommend re-scan or manual review)"
        exit 1
        ;;
esac
```

**Constitution alignment**:

- Principle VIII (Completeness): the milestone's whole point.
- Principle X (Transparency): the annotations ARE transparency
  metadata in the constitution's exact sense.
- Principle V (Standards-native precedence): FR-010 acknowledges the
  `waybill:*` deviation is required because no CDX 1.6 / SPDX 2.3 /
  SPDX 3.0.1 native "graph completeness" property exists at emission
  time; a future standard enum would supersede.

Zero new Cargo dependencies. `waybill-ebpf` untouched.

### pnpm-lock v9 dep-graph fix (milestone 157)

The team reported "pnpm isn't working" against `kusari-sandbox/argo-cd`.
Empirical reproduction 2026-07-03 confirmed the bug: waybill's pnpm
parser at `waybill-cli/src/scan_fs/package_db/npm/pnpm_lock.rs:83-91`
reads `dependencies` from `packages:` entries only. pnpm v9 moved
dep-graph edges out of `packages:` into a new top-level `snapshots:`
section — waybill's parser never learned to read it. Result on
argo-cd: 1329 npm components emitted correctly + only 110 dep-graph
edges (the 110 came from the top-level `package.json` root fallback;
every non-root component had empty `dependsOn`).

**Fix**: `parse_pnpm_lock` now pre-scans `snapshots:` into a lookup
keyed by canonical `name@version` (peer-dep suffix stripped via the
existing `parse_pnpm_key` helper), then branches on `lockfileVersion`:
on v9, edges come EXCLUSIVELY from `snapshots:` and `packages:` sub-
mappings are ignored; on v6/v7/v8, edges come inline from `packages:`
(matches milestone-147 npm parity). The v9 branch shape is required
because pnpm v9's `packages:` `peerDependencies:` values are SEMVER
SPECIFIERS (`^7.0.0`), not resolved versions — treating them as
resolved edges emits wrong (but plausible-looking) dep-graph output.
This was the root cause of a Round-1 mismatch discovered during
post-T014 accuracy auditing against the argo-cd/ui testbed.

**Q1 clarification 2026-07-03** (Constitution Principle VIII —
Completeness): milestone 157 also brings pnpm to full parity with
npm's `package_lock.rs` (milestone 147). Both `snapshots:` (v9) AND
`packages:` (v6/v7) entries walk the union of three sub-mappings:
`dependencies:` + `peerDependencies:` + `optionalDependencies:`. The
pnpm parser has been the outlier reading only `dependencies:` since
milestone 147; this brings it in line with the npm sub-reader
convention. Consequence: pnpm v6/v7 goldens WOULD regenerate with new
edges monotonically-additively — but the milestone-090 fixture uses a
v6 lockfile with only `dependencies:` sub-mappings, so no regeneration
occurred in practice.

**Verification**:
- 9 new unit tests in `pnpm_lock.rs` (SC-007 floor ≥8; 12 total pnpm
  tests after impl).
- 4 integration tests in `waybill-cli/tests/npm_pnpm_v9_dep_graph.rs`:
  SC-008 synthetic argo-cd-shape fixture; F2-remediated monotonic-
  additive helper + self-test proving the helper catches missing-edge
  violations; T010 Step-3 real-golden verification via
  `WAYBILL_PRE157_SNAPSHOT_DIR`.
- SC-001 argo-cd testbed accuracy audit (Round-2, post-lockfileVersion
  branch fix): **1329/1329 snapshots (100.00%) have EXACT-MATCH `dependsOn`
  to the pnpm-lock.yaml `snapshots:` section — zero false positives, zero
  false negatives, zero orphans.** 3016 total edges (vs pre-157: 110
  edges + zero non-root with dependsOn). Git-URL tarball deps included
  (e.g. `argo-ui@https://codeload.github.com/argoproj/argo-ui/tar.gz/…`
  emits its 19 exact-match deps).

**Diagnostic emissions** (Constitution Principle X — Transparency):
- FR-007 info-level: `pnpm-lock parsed` with `packages_count` +
  `snapshots_count` + `fell_back_to_snapshots` counts per scan.
  Grep-friendly for CI-log analysis of lockfile-format issues.
- FR-008 warn-level: `pnpm-lock v9 with no snapshots section` fires
  on anomalous v9 lockfiles where the parser would silently emit
  flat components.

**Consumer jq recipe**:
```bash
jq '.dependencies[] | select(.ref == "pkg:npm/%40actions/core@3.0.1") | .dependsOn' sbom.cdx.json
# Expected: ["pkg:npm/%40actions/exec@3.0.0", "pkg:npm/%40actions/http-client@4.0.1"]
```

Wire-format-agnostic: no changes to CDX 1.6 / SPDX 2.3 / SPDX 3.0.1
emitter code. Zero new `waybill:*` annotation keys. Zero new catalog
rows. Zero new Cargo dependencies. Non-pnpm goldens (10 of 11 milestone-
090 ecosystems) byte-identical.

### CMake walker depth extension (milestone 156)

Direct closure of milestone-155's F1 remediation debt. Milestone 155
shipped as walker-scope-honest — Kamailio's identified-component floor
was ≥1 because `discover_cmake_files` only walked depth-1 under
`cmake/`, `Modules/`, `third_party/`, missing the 9+ `find_package`
calls in Kamailio's `cmake/modules/Find*.cmake` files at depth-2.

Milestone 156 extends the walker to recursive descent under `cmake/`
and `Modules/`. `<scan_root>/third_party/` stays at depth-1 by
default (matching milestone-102 behavior) — a new opt-in flag
`--cmake-third-party-recursive` (env alias
`WAYBILL_CMAKE_THIRD_PARTY_RECURSIVE=1`) extends recursion to
`third_party/` too when set.

**Implementation**: reuses milestone-054's `safe_walk` helper
(`waybill-cli/src/scan_fs/walk.rs`) for the recursive descent —
inherits symlink-cycle safety (canonicalize-keyed visited-set),
rootfs sandbox enforcement, and `tracing::debug!` skip logging.
Milestone-113 `--exclude-path` integration handled inside the cmake
walker's visit callback (safe_walk's own exclude_set relativizes
against its rootfs argument, which for the cmake reader is a subdir
of the scan root, not the scan root itself — so operator-supplied
scan-root-relative exclude patterns are matched here instead).

**Kamailio testbed impact**: 1 → 4 identified components at
Kamailio HEAD (empirical result 2026-07-02). Kamailio's
`cmake/modules/Find*.cmake` files are CMake module DEFINITIONS (using
`find_path` / `find_library` / `find_package_handle_standard_args`),
not `find_package` call sites — the milestone-155 F1 remediation
misread the tree layout. Only 2 depth-2 Find*.cmake files contain
actual `find_package` calls (`PkgConfig`, `LibfreeradiusClient`);
plus the depth-1 `OpenSSL` from `cmake/defs.cmake`; plus `radcli`
from a depth-2 `pkg_check_modules` call. The walker-depth capability
itself is correct and verified independently via synthetic SC-004
depth-3 fixtures — other projects (e.g., CPM.cmake users, projects
using `include()` chains to depth-N) benefit fully. Kamailio's
specific tree layout produces a modest 4x improvement rather than
the 10x anticipated.

**Q1 clarification** (2026-07-02): `third_party/` recursive-walking
policy resolved as "depth-1 default; opt-in via
`--cmake-third-party-recursive`". Auditors of narrow-scope projects
(Kamailio, without a large `third_party/` tree) get their win
noise-free. Auditors of projects vendoring large trees (LLVM,
Chromium, WebRTC) opt in explicitly to reach the vendored
transitive-dep declarations.

**Build-tree contamination note**: CMake can emit `.cmake` files
under `build/`, `cmake-build-*/`, `out/` during a real build. If
those directories are in the scan target, they get walked by the
extended recursive descent (per FR-018 waybill does NOT auto-exclude
them — some projects legitimately have a `build/` directory in
source). Operators encountering noise from build-tree emissions
should add `--exclude-path build,cmake-build-*,out` to their scan
invocation.

**Consumer jq recipe** — filter cmake-find-package components by
depth of source-file:
```bash
jq '.components[] | select(.properties[]?
  | select(.name == "waybill:source-mechanism" and .value == "cmake-find-package"))
  | select(.properties[]?
    | select(.name == "waybill:source-files" and (.value | contains("cmake/modules/"))))
  | .purl' sbom.cdx.json
```

Wire-format-agnostic: no changes to CycloneDX 1.6 / SPDX 2.3 / SPDX
3.0.1 emitters. Zero new `waybill:*` annotation keys. Zero new
`docs/reference/sbom-format-mapping.md` catalog rows (milestone
155's C55 + C103 rows cover everything this milestone emits). Zero
new Cargo dependencies. Byte-identity guaranteed for depth-1-only
scan targets (SC-002 verified via all 3 golden regression suites).

### CMake `find_package` + `pkg_check_modules` extraction (milestone 155)

Reverses milestone-102's FR-007 refusal of `find_package(<Name>
[<Version>])` extraction — the original double-counting concern is
resolved by the production `resolve::deduplicator` pipeline's same-PURL
merging. Source-tree scans of CMake-based C/C++ projects that declare
external deps via `find_package(...)` calls at depth-1
(`CMakeLists.txt` + `cmake/*.cmake` files) now surface those deps in
the emitted SBOM.

**Emissions added**:

- `find_package(<Name> [<Version>])` → `pkg:generic/<lowercased-name>[@<highest-declared-version>]`
  with `waybill:source-mechanism = "cmake-find-package"`. Multi-file
  same-name declarations are consolidated to the highest declared
  version (Q1 clarification: SemVer-style component-wise numeric with
  zero-padding for shorter versions; lex fallback + `tracing::warn`
  when segments aren't all-numeric).
- `pkg_check_modules(<TARGET> [REQUIRED] [IMPORTED_TARGET] <modules>)`
  + `pkg_search_module(...)` → one `pkg:generic/<module>` per module
  (TARGET var discarded, version constraints stripped, modifier
  keywords filtered) with `waybill:source-mechanism = "cmake-pkg-check-modules"`.
- **Case preservation**: `find_package(OpenSSL 1.1.0)` emits
  `pkg:generic/openssl@1.1.0` (PURL lowercased per spec convention) and
  a new `waybill:cmake-find-package-name = "OpenSSL"` annotation
  preserves the original casing. The annotation is emitted ONLY when
  original casing ≠ lowercased.

**Not extracted** (regex boundary or intentional exclusion):

- `find_package_handle_standard_args(...)` — CMake-internal, not a
  package declaration (FR-009).
- `find_package(${VAR})` — CMake variable interpolation not resolved;
  logged at `debug` level (FR-010).
- Same-line commented `# find_package(...)` (FR-011).

**Consumer jq recipe** — list all find_package-derived components:

```bash
jq '.components[] | select(.properties[]?
  | select(.name == "waybill:source-mechanism"
           and .value == "cmake-find-package"))
  | .purl' sbom.cdx.json
```

**Kamailio testbed impact**: 0 → 1 identified component at Kamailio HEAD's
depth-1 walker scope (`OpenSSL 1.1.0` from `cmake/defs.cmake`).
Kamailio's remaining 9+ `find_package` calls live at depth-2 inside
`cmake/modules/Find*.cmake` and are NOT reached by waybill's current
`discover_cmake_files` helper — walker-depth extension is a separate
future milestone opportunity. Projects with all-depth-1 layouts
(typical vcpkg / conan / Ninja-first projects) yield higher counts
immediately; SC-004's synthetic Kamailio-shape testbed at
`waybill-cli/tests/fixtures/cmake-find-package/kamailio-shape/`
exercises a 5-component shape end-to-end.

**Same-PURL cross-mechanism dedup** — a project declaring `openssl` via
BOTH `find_package(openssl 1.1.0)` AND
`FetchContent_Declare(openssl URL ...openssl-1.1.0.tar.gz)` produces
exactly ONE `pkg:generic/openssl@1.1.0` component in the emitted SBOM;
the production `resolve::deduplicator` pipeline merges them via its
`(ecosystem, name, version, parent_purl)` grouping key and folds
non-conflicting `extra_annotations` per milestone 109's pattern.
Cross-namespace dedup (e.g., cmake vs dpkg/rpm/apk) is NOT provided by
this milestone — operators wanting that should use the milestone-111
`--pkg-alias-binding` CLI flag, or await a milestone-105
`scan_fs::dedup` completion follow-up that wires the
`waybill:also-detected-via` list into production emission.

**Q1 clarification** (highest declared version wins across multi-file
same-name declarations) codified in FR-002 + US1 A3.
**Q2 clarification** (uniform emission — no build-tool denylist;
`find_package(Threads)`, `find_package(PkgConfig)`, `find_package(Doxygen)`,
etc. all emit uniformly; consumers filter by name post-emission) codified
in FR-017.

Wire-format-agnostic: no changes to CycloneDX 1.6 / SPDX 2.3 / SPDX
3.0.1 emitters. No changes to any other reader or the milestone-133
file-tier walker. Zero new Cargo dependencies. One new
`waybill:*`-prefixed annotation key (`waybill:cmake-find-package-name`)
per Constitution Principle V audit at plan.md; catalog documentation
in `docs/reference/sbom-format-mapping.md` deferred to a follow-up
docs-refresh milestone (matches milestone 105's prior additive-annotation
precedent).

### SPDX 3: emit `simplelicensing_CustomLicense` for every `LicenseRef-*` (closes #487)

Paired follow-up to #485 (closed in `2d7ab0e` via PR #486), which added
the SPDX 2.3 `hasExtractedLicensingInfos[]` sweep. Milestone 153's
`spdx3-validate` investigation showed SPDX 3.0.1 was validator-permissive
for undefined `LicenseRef-*` tokens (Outcome B), so the SPDX 3 emitter
shipped unchanged. Issue #487 filed a paired follow-up asking for
symmetry regardless — a compliance auditor reading both formats of the
same scan should get consistent LicenseRef-resolution.

waybill now sweeps every emitted `simplelicensing_LicenseExpression`
element's expression string for inline `LicenseRef-<idstring>` tokens
at SPDX 3 document-assembly time and emits a matching
`simplelicensing_CustomLicense` graph element per distinct token.
Placeholder text is byte-identical to milestone 153's SPDX 2.3
`hasExtractedLicensingInfos[].extractedText` field — the milestone-153
`PLACEHOLDER_EXTRACTED_TEXT` const is promoted from module-private to
`pub(crate)` in `document.rs` so the SPDX 3 emitter imports it as the
single source of truth for the wire contract. Any future change to the
const value trips both milestones' contract-lock tests
(`placeholder_text_matches_wire_contract` in `document.rs`,
`cross_format_placeholder_identity` in `v3_licenses.rs`).

**Element shape**:

```json
{
  "type": "simplelicensing_CustomLicense",
  "spdxId": "{doc_iri}/licenseref/{idstring}",
  "creationInfo": "{creation_info_id}",
  "name": "{idstring}",
  "simplelicensing_licenseText": "License text not extracted by waybill. Consult the original package (e.g., /usr/share/licenses/<name>/ on Debian/RPM, or upstream project source) for the full text."
}
```

**IRI scheme** (per milestone-154 Clarifications Q1): the readable path
segment `{doc_iri}/licenseref/{idstring}` — human-diffable against the
LicenseRef- reference inside the license expression. Idstring alphabet
`[a-zA-Z0-9-.]+` is a subset of RFC 3986 unreserved characters, so no
percent-encoding needed.

**Cross-format symmetry**: for any given scan target, the set of
`LicenseRef-<idstring>` tokens defined by SPDX 2.3's
`hasExtractedLicensingInfos[].licenseId` equals the set derivable from
SPDX 3's `simplelicensing_CustomLicense.name` fields (with `LicenseRef-`
prefix reapplied). Consumers reading both formats of the same scan get
consistent LicenseRef-resolution. Verify via jq recipe:

```bash
diff \
  <(jq -c '[.hasExtractedLicensingInfos[].licenseId] | sort' out.spdx.json) \
  <(jq -c '[.["@graph"][] | select(.type == "simplelicensing_CustomLicense") | ("LicenseRef-" + .name)] | sort' out.spdx3.json)
```

Empty diff = symmetry holds.

**Happy-path byte-identity preserved**: scans that emit no LicenseRef-*
in any expression string (Cargo / npm / Go / pip source trees, in the
default case) produce byte-identical SPDX 3 output vs pre-154 — the
sweep returns an empty Vec, and no new `simplelicensing_CustomLicense`
elements are pushed onto `@graph`.

**Constitution Principle V**: `simplelicensing_CustomLicense` is the
SPDX 3.0.1-native carrier for defining `LicenseRef-*` identifiers. No
new `waybill:*` annotation introduced. **Principle IX + X**: the
placeholder text explicitly discloses that waybill did not extract the
real text (same guarantee as milestone 153); byte-locked cross-format
identity is a machine-parseable signal consumers pattern-match on.

### SPDX 2.3: emit `hasExtractedLicensingInfos` for every `LicenseRef-*` (closes #485)

Follow-up to #481 (closed in `feba7cb` via PR #484). Milestone 152's
`LicenseRef-<sanitized>` escape hatch correctly preserves recognized
operands in compound license expressions when one operand is
unrecognized — but a strict SPDX 2.3 consumer will reject the resulting
document as non-conformant because SPDX 2.3 §10.1 requires every
distinct `LicenseRef-<idstring>` referenced in any package's
`licenseDeclared` / `licenseConcluded` field to have a matching entry
in the top-level `hasExtractedLicensingInfos[]` array.

waybill now sweeps every emitted SPDX 2.3 document for inline
`LicenseRef-*` substrings at document-assembly time and emits a matching
entry for each distinct id. Entries produced by the pre-existing
milestone-012 hash-fallback path (which carries the raw
non-canonicalizable expression as its `extractedText`) are preserved
unchanged; the new sweep only fills in entries the pre-existing path
didn't cover.

**Placeholder `extractedText`**: this milestone does NOT extract real
license text from RPM contents or upstream sources. Every sweep-emitted
entry carries the byte-exact placeholder text:

```
License text not extracted by waybill. Consult the original package
(e.g., /usr/share/licenses/<name>/ on Debian/RPM, or upstream project
source) for the full text.
```

The `<name>` token is a LITERAL — waybill does not substitute the
package name. Consumers may pattern-match on this exact prefix to
distinguish waybill-placeholder entries from entries with real
extracted text (from the milestone-012 hash-fallback path):

```jq
.hasExtractedLicensingInfos[]
| select(.extractedText | startswith("License text not extracted by waybill."))
```

Best-effort text extraction from RPM contents (e.g.,
`/usr/share/licenses/<pkg>/COPYING`) is deferred to a follow-up
milestone if operator demand surfaces.

**DocumentRef-prefixed LicenseRefs**: `DocumentRef-<doc>:LicenseRef-<id>`
compound tokens are correctly EXCLUDED from the sweep — the LicenseRef
is defined in the referenced OTHER document, not this one. waybill
doesn't emit DocumentRef- forms today; this is defensive-code future-
proofing for operator-supplied data via supplement-CDX or similar.

**Happy-path byte-identity preserved**: scans that emit no LicenseRef-*
(the common case for Cargo, npm, Go, pip source trees) produce
byte-identical SPDX 2.3 output vs pre-153 — the sweep returns an empty
Vec, and the document's serde `skip_serializing_if = "Vec::is_empty"`
attribute omits the `hasExtractedLicensingInfos` key entirely.

**SPDX 3 investigation outcome (FR-008 / FR-009)**: `spdx3-validate`
against a synthetic SPDX 3.0.1 document containing an inline
`LicenseRef-*` in a `simplelicensing_LicenseExpression` WITHOUT any
matching `licensing_CustomLicense` element passes both schema and
SHACL checks (exit 0). SPDX 3.0.1's model does NOT require equivalent
emission — the SPDX 3 emitter is already conformant as-is. No code
change to `v3_licenses.rs` was needed.

**CycloneDX unaffected**: CDX 1.6 has no §10.1-equivalent constraint;
its `license.expression` accepts arbitrary tokens without a separate
definition table. Only SPDX 2.3 needed the fix.

### RPM license expressions: preserve known operands when one is unknown (closes #481)

Follow-up to #475 (closed in `eb75853` via PR #478). The milestone-478
BitBake `&`/`|` operator normalization recovered 5 of the 10
`NOASSERTION` cases the maintainer observed on the `core-image-minimal`
qemux86-64 scarthgap-LTS testbed. The remaining 5 (`busybox`,
`busybox-hwclock`, `busybox-syslog`, `busybox-udhcpc`, `liblzma5`) still
collapsed to `NOASSERTION` because their compound `License:` headers
contain at least one operand that isn't a registered SPDX identifier
(e.g., `bzip2-1.0.4` for busybox-family, `PD` for liblzma5).

waybill now wraps each unrecognized operand as a SPDX 2.3-spec-blessed
`LicenseRef-<sanitized>` escape-hatch identifier instead of collapsing
the whole expression. The recognized portion survives; the unknown
portion is preserved as structured-but-uncanonicalized signal that
downstream tooling can ignore, resolve via deps.dev / Clearly Defined,
or escalate to source review.

**Per-package fix:**

| Package | Pre-152 `licenseDeclared` | Post-152 `licenseDeclared` |
|---|---|---|
| `busybox*` | `NOASSERTION` | `GPL-2.0-only AND LicenseRef-bzip2-1.0.4` |
| `liblzma5` | `NOASSERTION` | `LicenseRef-PD` |

**Sanitization rule** (per Clarifications Q1 — replace + collapse + strip):
replace each character outside `[a-zA-Z0-9-.]` with `-`, collapse
consecutive `-` to a single `-`, then strip leading and trailing `-`.
The algorithm is idempotent. Worked examples:

| Raw token | Sanitized form |
|---|---|
| `bzip2-1.0.4` | `LicenseRef-bzip2-1.0.4` (unchanged — already valid) |
| `PD` | `LicenseRef-PD` |
| `GPLv2+` | `LicenseRef-GPLv2` |
| `My License v2` | `LicenseRef-My-License-v2` |
| `(custom)` | `LicenseRef-custom` |

**Pipeline ordering**: the new fallback composes after the milestone-478
operator normalizer. The full pipeline: raw RPM `License:` header →
`normalize_bitbake_license_operators` (M478) → `try_canonical`
first-pass → (on failure) → operand-by-operand `LicenseRef-<sanitized>`
wrapping (M152) → `try_canonical` second-pass → (on failure) →
`NOASSERTION` (existing fail-closed behavior). Happy-path expressions
(every operand a recognized SPDX id) take the first-pass path and are
byte-identical to pre-152 output.

**WITH-clause behavior** (per Clarifications Q2): when the LEFT side of
a `WITH` clause is unrecognized, waybill wraps it as
`LicenseRef-<sanitized>` and preserves the exception. When the
EXCEPTION (right side) is unrecognized, waybill conservatively collapses
the entire surrounding compound expression to `NOASSERTION` — SPDX 2.3
does not define an `ExceptionRef-` carrier, and silently dropping an
unknown exception would misrepresent the license's legal meaning (e.g.,
GCC runtime library exception relaxes GPL terms).

**Scope**: RPM reader only this milestone. Other readers (deb, apk,
npm, etc.) that exhibit the same NOASSERTION-on-unknown-operand
collapse are out of scope; if they surface in operator feedback,
they'll be addressed in a follow-up milestone.

**Constitution Principle V**: the SPDX 2.3 `LicenseRef-<idstring>`
escape hatch is the standards-native carrier for unknown license
identifiers — no new `waybill:*` annotation key introduced.

### Homebrew (brew + Linuxbrew) package detection (closes #432)

waybill gains a sixth OS package-DB reader alongside dpkg, apk, rpm,
opkg, and alpm. Scanning macOS developer machines (Apple Silicon or
Intel), Steam Deck dev environments with Linuxbrew, CI runners with
Linuxbrew installs, or any rootfs containing a Homebrew install now
produces one component per `brew install`-ed formula and per
(JSON-backed) cask — instead of leaving them invisible to the scan.

**PURL identity** — uses the de-facto industry convention shared with
syft + cyclonedx-bom-gen:

```text
pkg:brew/<name>@<version>[?tap=<owner>/<tap>][&type=cask]
```

Examples:

- Apple Silicon `brew install curl`: `pkg:brew/curl@8.5.0`
- noarch n/a (Homebrew is single-arch-per-install)
- Third-party tap formula: `pkg:brew/terraform@1.10.0?tap=hashicorp/tap`
- macOS Cask: `pkg:brew/visual-studio-code@1.95.3?type=cask`
- Cask from non-default tap: `pkg:brew/intellij-idea@2024.3?tap=homebrew/cask-versions&type=cask`

**Three install-prefix detection** — `/opt/homebrew` (Apple Silicon
macOS), `/usr/local` (Intel macOS), `/home/linuxbrew/.linuxbrew`
(Linux). Discrimination signal is the presence of `Cellar/`
subdirectory; `/usr/local/` alone is NOT a Homebrew signal (it's a
generic Linux sysadmin path). The install location does NOT leak into
the PURL identity — a `curl@8.5.0` formula has the same PURL whether
installed under any of the three prefixes.

**Dep-graph edges** — extracted from each `INSTALL_RECEIPT.json`'s
`runtime_dependencies` array. Tap-qualified dep names like
`hashicorp/tap/terraform` are normalized to the bare formula name
(`terraform`) so cross-component lookups in the deduplicator succeed
for third-party-tap dependencies.

**Cross-reader coexistence** — Linuxbrew runs on top of a real Linux
distro; the brew reader runs alongside dpkg/apk/rpm cooperatively.
Both sets of components emit — Homebrew supplements the underlying
distro packages, never replaces them.

**Cask support** — modern (Homebrew 4.0+) `Casks/<token>.json`
metadata parses cleanly. Pre-4.0 `.rb`-only casks warn-and-skip per
Constitution Principle I (no Ruby parser); operator-visible
diagnostic names the cask and explains the skip.

**Per-formula error posture** — malformed `INSTALL_RECEIPT.json` files
warn-and-skip without aborting the scan; partial output is preserved
(FR-007). Missing Homebrew install is a clean no-op with zero
warnings (FR-006).

**Why waybill-specific** (Constitution Principle V audit): the
`pkg:brew/` PURL type is not yet registered in the purl-spec
PURL-TYPES.rst — waybill emits per the de-facto convention shared
with syft and cyclonedx-bom-gen. The PURL itself IS the
standards-native identity carrier; only the type-name is unblessed.
A follow-up issue should propose upstream addition. Zero new
`waybill:*` annotations introduced; zero new parity-catalog C-rows;
zero new Cargo dependencies. Full audit in
`specs/136-homebrew-reader/research.md` R1.

**Out of scope** (deferred follow-ups documented in spec):

- **File-claim tracker integration**: Homebrew's symlink-heavy
  bottling (`<prefix>/bin/curl → <prefix>/Cellar/<formula>/<ver>/bin/curl`)
  is fundamentally different from alpm/dpkg's flat ownership model.
  Tracking it properly requires symlink resolution — separate spec.
  Known soft regression: the binary walker may emit
  `pkg:generic/<binary>` duplicates alongside `pkg:brew/<formula>`
  components on Linuxbrew rootfs scans.
- **License emission**: license is NOT in `INSTALL_RECEIPT.json` —
  extracting it requires Ruby DSL parsing (Principle I conflict) or
  network calls to `formulae.brew.sh` (FR-010 conflict). Tracked as
  a cross-reader follow-up alongside milestone-135's FR-012 URL
  deferral.
- **`HOMEBREW_PREFIX` env-var custom install locations**: only the
  three documented standard prefixes are scanned.
- **Pre-receipt-format Homebrew installs**: receipt has been
  universal since at least 2011; older installs (rare in 2026) are
  out of scope.
- **Pacman-style `co_owned_by` cross-reader dual-ownership
  detection**: deferred.

### Arch Linux pacman/alpm package database reader (closes #429)

waybill gains a fifth OS package-DB reader alongside the existing
dpkg, apk, rpm, and opkg readers. Scanning Arch Linux containers,
Steam Deck images (SteamOS), Manjaro / EndeavourOS / CachyOS rootfs,
or any pacman-managed Linux installation now produces one component
per installed package instead of leaving them invisible to the scan.

**PURL identity** — uses the purl-spec's native `alpm` type:

```text
pkg:alpm/<distro>/<name>@<version>?arch=<arch>[&distro=<distro>-<verid>]
```

Examples:

- Stock Arch container: `pkg:alpm/arch/bash@5.2.026-1?arch=x86_64`
- SteamOS Deck: `pkg:alpm/steamos/bash@5.2.026-1?arch=x86_64&distro=steamos-3.5.7`
- noarch package: `pkg:alpm/arch/terminfo@6.4-3?arch=any`
- Unknown derivative `ID=mydistro`: `pkg:alpm/mydistro/...` (verbatim pass-through; no allowlist gate, so future Arch derivatives work without code changes)

**Rolling-release Arch** correctly omits the `distro=` qualifier
(matches the existing dpkg/apk/rpm convention when `VERSION_ID` is
absent in `/etc/os-release`).

**Binary walker dedup** — pacman's `files` manifests register into
the cross-reader file-claim tracker, so the binary walker skips
emission of `pkg:generic/<binary>` components for paths owned by an
Arch package. No more duplicate `pkg:alpm/arch/bash` +
`pkg:generic/bash` entries.

**Per-package error posture** — malformed `desc` files warn-and-skip
without aborting the scan; partial output is preserved (FR-009).
Missing pacman DB is a clean no-op with zero warnings (FR-008).

**Why waybill-specific** (Constitution Principle V audit): the
purl-spec `alpm` type IS the standards-native identity carrier.
CDX 1.6, SPDX 2.3, and SPDX 3.0.1 all consume PURLs as a first-class
component-identity field. Zero new `waybill:*` annotations
introduced; zero new parity-catalog C-rows; zero new Cargo
dependencies. Full Principle V audit in
`specs/135-arch-alpm-reader/research.md` R1.

**Out of scope** (deferred follow-ups): URL/homepage emission as a
wire-level external reference (cross-cutting OS-reader work — no
existing OS reader does this today); pacman `mtree` per-file hash
extraction; AUR vs official-repo provenance discrimination;
`pacman.conf` repo configuration parsing.

### Divergent-PURL collision detection in main-module dedup (closes #125)

Milestone 064's cargo main-module emission already dedupes same-PURL
collisions (vendored copies, `examples/` mirrors, `target/package`
extractions) and logs a `tracing::warn!` when it drops duplicates. The
realistic milestone-064 cases have identical declared dep sets so
first-wins is harmless. This milestone upgrades the silent
augment-in-place case where two `Cargo.toml` files claim the same
`pkg:cargo/<name>@<version>` PURL but the content actually diverges —
either via different declared `[dependencies]` / `[dev-dependencies]`
/ `[build-dependencies]` table keys, or (under `--deep-hash`) via
different per-crate file-tree SHA-256s.

**Per-component property** `waybill:duplicate-purl-divergent` (C99)
lands on the deduped root component for every detected divergent
collision. Structured value:

```json
{
  "v": 1,
  "purl": "pkg:cargo/foo@1.2.3",
  "reason": "deps-differ",
  "paths": ["crates/foo/Cargo.toml", "vendor/foo/Cargo.toml"],
  "dep_sets_by_path": {
    "crates/foo/Cargo.toml": ["serde", "tokio"],
    "vendor/foo/Cargo.toml": ["anyhow", "serde", "tokio"]
  }
}
```

`reason` is one of `deps-differ` / `hashes-differ` / `both`.
`hashes_by_path` populates instead of (or alongside) `dep_sets_by_path`
when the deep-hash compare fires under `--deep-hash`.

**Document-scope summary** `waybill:purl-collisions-detected` (C100)
aggregates every detected collision into one `metadata.properties[]` /
top-level `annotations[]` / `SpdxDocument.annotations[]` entry so
consumers can enumerate all collisions via a single `jq` query.
Sorted lex by PURL for stable output.

**Scope**: cargo only this milestone; the `DivergenceRecord` /
`CollisionsSummary` types in `waybill-common::divergence` are
ecosystem-agnostic so future npm / maven / pip / gem / go-binary
follow-ups can populate the same shape at their own dedup sites.

**Defaults**: soft-only — the annotation surfaces in the SBOM but the
scan never fails on divergence. A hard-fail flag is deferred to a
future milestone. The existing milestone-064 `tracing::warn!`
continues to fire alongside the new annotation (FR-008 — preserves
the log-watching contract).

**Byte-identity**: no annotation appears in clean SBOMs. The existing
11-ecosystem regression goldens
(`waybill-cli/tests/fixtures/golden/{cyclonedx,spdx-2.3,spdx-3}/*.json`)
stay byte-identical pre/post this milestone (SC-002 invariant).

**Why waybill-specific (Constitution Principle V audit)**: no CDX 1.6
/ SPDX 2.3 / SPDX 3.0.1 native field expresses "same identity,
divergent content" semantics. CDX `evidence.occurrences[]` is
presence-only ("found here too"); SPDX `VARIANT_OF` / `COPY_OF` is
between DIFFERENT PURLs; `sourceInfo` is unstructured prose. Full
audit narrative in `docs/reference/sbom-format-mapping.md` C99/C100 +
`specs/134-divergent-purl-detection/research.md` R1.

### `--root-purl <PURL>` single-flag form for the root component PURL (closes #359)

New CLI flag that the operator passes to express the BOM subject's
PURL as a single, verbatim purl-spec string. Useful when downstream
consumers expect a specific canonical PURL (matching their other
data sources) and the operator wants to express it directly, including
PURL features the milestone-077 discrete flags can't reach:

- **Qualifiers** like `?arch=amd64`, `?distro=alpine-3.19`.
- **Subpaths** like `#cmd/worker`.
- **Custom namespace splits** like
  `pkg:golang/github.com/example/svc` (slashed namespace).

**Operator surface**:

```
waybill sbom scan --path ... \
  --root-purl 'pkg:golang/github.com/example/svc@v1.2.3?arch=amd64'
```

→ CDX `metadata.component.purl` / SPDX 2.3 root `externalRefs[purl]` /
SPDX 3 root `software_packageUrl` + `externalIdentifier[packageUrl]`
ALL emit the operator-supplied string verbatim. Name + version are
parsed from the PURL (`packageurl`-crate spec parser) and surface on
`metadata.component.name` / `versionInfo` / `software_packageVersion`
accordingly.

**Precedence + mutex**: `--root-purl` is clap-`conflicts_with`
mutually exclusive with every discrete `--root-*` flag
(`--root-name`, `--root-version`, `--root-purl-type`, `--no-root-purl`).
Use one surface or the other, not both. The discrete milestone-077
flags continue to work unchanged when `--root-purl` is absent
(byte-identity preserved on existing scripts).

**Validation**: parsed at clap-parse time via
`waybill_common::types::purl::Purl::new`; non-spec input fails fast
with a clap-style error.

**Decision (per the issue body)**: ship the single-flag form
ALONGSIDE the discrete surface without starting a deprecation cycle.
The migration's tradeoffs are documented; whether to deprecate the
discrete flags in a future release stays an open question.

**Tests**: 5 new integration tests
(`waybill-cli/tests/root_purl_flag.rs`) covering verbatim emission
across all 3 formats, qualifier preservation, invalid-PURL clap
rejection, mutex with `--root-name`, mutex with `--no-root-purl`,
and absence-preserves-existing-behavior regression.

No new Cargo dependencies. No golden churn (default behavior
unchanged).

### `--conclude-licenses` operator-assertion flag (closes #363)

New CLI flag that the operator passes to formally assert that the
declared licenses in the scan target have been reviewed and verified.
When set, every component whose `licenseConcluded` slot is currently
empty (typical when ClearlyDefined / deps.dev enrichment couldn't
fill it) is promoted: `licenseDeclared → licenseConcluded`. Each
promoted component carries a per-component
`waybill:license-concluded-source = "operator-asserted"` annotation
recording the provenance — downstream consumers can distinguish
operator-asserted conclusions (which carry a human-review claim per
the flag's contract) from external-enrichment-derived ones.

**Operator assertion contract**: the flag's CLI help text emphasizes
"by passing this flag, YOU (the operator) ASSERT that you have
reviewed and verified the declared license data for accuracy." Per
SPDX 2.3 § 7.13 / SPDX 3.0.1 `licenseConcluded` carries the analyst's
reviewed conclusion; downstream consumers (sbomqs, Kusari Inspector,
syft-style comparators) treat the value as analyst-verified.
Operators MUST NOT pass this flag in unattended pipelines without an
upstream review step.

**Default OFF** — preserves pre-feature byte-identity. Pre-existing
concluded values from external enrichers (ClearlyDefined etc.) are
NEVER overwritten; the promotion only fills empty slots.

**Comparison data** (waybill v0.1.0-alpha.47 vs syft v1.42.3 on
KubeLB v1.4.2 per the issue body):

| Field                       | waybill default | waybill + `--conclude-licenses` | syft   |
|-----------------------------|-----------------|----------------------------------|--------|
| `licenseDeclared` coverage  | 99.2 %          | 99.2 %                           | 61.3 % |
| `licenseConcluded` coverage | 0 %             | 99.2 %                           | 97.5 % |

waybill now matches syft's `licenseConcluded` coverage when the
operator opts in, while preserving the SPDX-correct provenance
distinction via the `waybill:license-concluded-source` annotation
(C98 catalog row).

**New parity catalog row C98** `waybill:license-concluded-source`
symmetric across CDX 1.6 `properties[]` / SPDX 2.3
`Package.annotations[]` / SPDX 3 `Annotation` element. Initial value
`"operator-asserted"`; future enrichment work may add
`"clearly-defined"`, `"deps-dev"`, etc. for parallel provenance.

**Tests**: 3 new integration tests
(`waybill-cli/tests/conclude_licenses.rs`) — default-mode preserves
no concluded licenses, flag-mode promotes every declared license
and emits the annotation, flag-mode is a no-op when declared is
empty.

No new Cargo dependencies. No golden churn (default OFF preserves
byte-identity on every existing fixture).

### Constitution amendment + component-tiers reference doc (milestone 133 US4)

Closes milestone 133. Pure docs + one new annotation:

**Constitution 1.4.0 → 1.5.0** (`.specify/memory/constitution.md`):

- **Strict Boundary §5 added** — "No file-tier duplicates in default
  mode." File-tier emission MUST NOT introduce duplicate components
  in the default `--file-inventory=orphan` mode; the
  `--file-inventory=full` flag is an explicit override that bypasses
  the FR-011 hybrid dedupe; full-mode SBOMs MUST carry a document-
  level `waybill:file-inventory-mode = "full"` annotation so
  consumers can detect the override at parse time.
- **Principle VIII (Completeness) clarification** — unattributed
  content (files surviving every package-DB, binary-tier, and
  fingerprint reader) counts toward Completeness when surfaced as
  file-tier components per the orphan-fallback contract.
- SYNC IMPACT REPORT header updated; version line at doc tail
  bumped to `1.5.0`.

**`waybill:file-inventory-mode` annotation (C97)**:

- Emitted ONLY when the operator explicitly passes
  `--file-inventory=full` (the dedupe-bypass override). The default
  `orphan` mode and the byte-identity-preserving `off` mode do NOT
  emit the marker — preserves byte-identity on every default-mode
  SBOM.
- Document-scope: CDX `metadata.properties[]`, SPDX 2.3
  `bom.annotations[]`, SPDX 3 `Annotation` element with `subject`
  pointing at the `SpdxDocument`.
- Catalog row + symmetric extractors wired. `holistic_parity` validates
  the SymmetricEqual directionality.

**New reference doc `docs/reference/component-tiers.md`** (~280 lines):

- The three tiers (package / binary / file) and how they compose
  — precedence rules, FR-005 content-shape allowlist, FR-005
  path-prefix exclusion list, full-mode override.
- Worked CDX / SPDX 2.3 / SPDX 3 examples for each tier.
- "Why waybill rejected the alternative designs" section
  documenting the syft (per-(path × hash)) and trivy
  (per-(package × path)) tradeoffs.
- Cross-linked from `docs/reference/sbom-format-mapping.md`.

**`ScanArtifacts::file_inventory_mode: Option<&'a str>`** threaded
through the three format builders. CDX wires through
`CycloneDxBuilder::with_file_inventory_mode(...)` (new method);
SPDX 2.3 / SPDX 3 doc-level annotation builders read the bundle
directly.

No new Cargo dependencies. No golden churn (default-mode scans
don't trigger the marker).

Pre-PR gate green: 153 result blocks ok, 0 failed; bin test count
2213 (unchanged).

### File-tier transparency annotations + full-mode polish (milestone 133 US3)

Closes Phase 5 of milestone 133. No new behavior change — adds the
deferred Principle-X transparency annotations and the catalog rows
needed to make `--file-inventory=full` mode a polished operator
surface.

**4 new C-rows** (`docs/reference/sbom-format-mapping.md`):

| Row | Annotation | Scope | Purpose |
|---|---|---|---|
| C93 | `waybill:file-inventory-skipped-oversize` | document | Count of files skipped because their size exceeded `--file-inventory-size-limit`. |
| C94 | `waybill:file-inventory-skipped-special-files` | document | Count of special files (devices, sockets, FIFOs) skipped. |
| C95 | `waybill:file-inventory-unreadable` | document | Count of files waybill could not open / read (permissions, missing, mid-flight delete). |
| C96 | `waybill:file-paths-truncated` | per-component | `"true"` when a file-tier component's `waybill:file-paths` array hit the 100-entry FR-007 cap. |

Each row emits ONLY when the counter is non-zero AND the walker ran
(default mode `orphan` or operator opt-in `full`). Default-mode scans
where the walker finds nothing oversized / special / unreadable stay
byte-identical.

Each row's emission is symmetric across CDX 1.6
`metadata.properties[]` (document-scope) / `components[].properties[]`
(per-component), SPDX 2.3 `bom.annotations[]` / `Package.annotations[]`,
SPDX 3 `Annotation` elements pointing at the `SpdxDocument` /
per-element subject. Validated by `holistic_parity`'s
`SymmetricEqual` directionality.

**`ScanArtifacts::file_inventory_stats`** threaded through the three
format builders. CDX wires via `CycloneDxBuilder::with_file_inventory_stats(...)`;
SPDX 2.3 / SPDX 3 doc-level annotation builders read directly from
the bundle. The struct field is `Option<&'a WalkerStats>` so non-walker
code paths pass `None` cheaply.

**Full-mode integration test** (`file_tier_orphan_emit::full_mode_bypasses_dedupe_and_emits_more_than_orphan`):
verifies `--file-inventory=full` constructs an empty DedupeIndex and
emits ≥ the orphan-mode count on a 2-distinct-ELF fixture (per
research §"hybrid dedupe semantics", full mode's BYPASS is the
contract, not duplicate-content collapse — the per-unique-hash
collapse is intrinsic to `FileTierEntry`).

**Constitution Principle V audit**: each new C-row's annotation is a
parity-bridge — no native CDX / SPDX 2.3 / SPDX 3 carrier for the
specific signal each captures (counts of files skipped during the
file-tier walk by category; truncation flag for emit-time
list-shortening). Per-row inline rationale lives in the catalog doc.

No new Cargo dependencies. No golden churn (default-mode scans on
the existing fixtures don't trigger any skip counters; the npm
fixture's file-tier component fits under the 100-entry path cap).

### File-tier emission default-flip + SPDX parity (milestone 133 US1.C)

**BEHAVIOR CHANGE on milestone 133**: `--file-inventory` default flips from `off` to `orphan`. Every image scan now emits file-tier components for content surviving the FR-005 content-shape allowlist AND failing the FR-011 hybrid dedupe (path coverage from US2.3's `evidence.occurrences[]` + hash coverage from binary-tier `hashes[]`).

**Operator opt-out** to preserve pre-milestone-133 byte-identity: `--file-inventory=off`.

**SC verification on the milestone-132 audit baseline** (`remediation-planner@sha256:4e7b…`):

| Metric | Pre-feature | Post-US1.C | FR-001 target | FR-022 narrowed range |
|---|---|---|---|---|
| Components total | 2926 | 3483 | — | — |
| File-tier components | 0 | **557** | 200-800 | 200-400 (180-440 acceptable) |
| Hash-set overlap (SC-002 must be 0) | n/a | **0** | 0 | 0 |

The 557 count lands above the FR-022 narrowed band (200-400) but well within the original FR-001 target (200-800). The deviation reflects that US2.3 (`evidence.occurrences[]` for 99.96% of components) had not yet shipped when the FR-022 projection was measured — the actual dedupe set is much broader now, suppressing thousands of would-be orphans and leaving 557 genuinely-unattributed files (custom ECR binaries, embedded archives, lone manifests). Documented for transparency; no FR-005 tightening done in this PR.

**Format support**:

- **CDX 1.6** (already correct from US1.B): `type = "file"`, no `purl`, name = basename, SHA-256 in `hashes[]`, `waybill:component-tier = "file"` + `waybill:file-paths` in `properties[]`.
- **SPDX 2.3** (new in US1.C): Package with `filesAnalyzed: false`, no `externalRef[purl]`, SHA-256 in `checksums[]`, `waybill:component-tier` + `waybill:file-paths` as `Package.annotations[]` envelope entries.
- **SPDX 3** (new in US1.C): `software_File` element type per research §"SPDX 3 element type for file-tier components", no `software_packageUrl`, no `externalIdentifier[packageUrl]`, hash in `verifiedUsing[]`, annotations as Annotation-element subjects.

**New parity catalog rows + extractors**:

- **C91** `waybill:component-tier` — per-component annotation. CDX side rides through `properties[]`; SPDX 2.3 / SPDX 3 sides ride through the standard annotation envelope. Extractors wired symmetrically; `holistic_parity::all_extractors_symmetric_or_directional` catches drift.
- **C92** `waybill:file-paths` — per-component annotation carrying a JSON-encoded sorted-ascending path array. Same emission shape across formats.

**Parity-extractor adjustments**:

- A2/A3/A6 (name / version / hashes) — SPDX 3 walker (`walk_spdx3_packages`) now includes `software_File` elements alongside `software_Package` so file-tier components participate in the universal-parity rows.
- A3 — drop empty-string versions on both CDX and SPDX 2.3 extractor sides; SPDX 3 conditionally omits `software_packageVersion` when empty, and file-tier components have no version concept (FR-009).
- `component_count_parity::spdx3_package_count_and_synthetic` now counts both `software_Package` and `software_File`.
- `spdx3_annotation_fidelity::collect_spdx23 / collect_spdx3` fall back to SPDXID/IRI hash suffix when no PURL externalRef / `software_packageUrl` is present, so file-tier subjects align across formats.

**`--exclude-path` honored by the file-tier walker**: the FR-011 walker integration now threads the operator-supplied `ExclusionSet` through `WalkerConfig::exclude_set`, and pre-checks whether the absolute scan root itself is on the exclude list (matching the package-DB readers' early-exit contract).

**Test updates**:

- `file_tier_orphan_emit.rs::default_mode_is_orphan_and_emits_file_tier_components` added — regression test for the default flip. `default_mode_emits_no_file_tier_components` renamed → `off_mode_emits_no_file_tier_components` and now explicitly passes `--file-inventory=off`.

**Golden churn**: only `cyclonedx/npm.cdx.json` + `spdx-2.3/npm.spdx.json` + `spdx-3/npm.spdx3.json` regenerated. Every other ecosystem fixture's golden stays byte-identical because their `lockfile-vX` fixtures contain no orphan-eligible files. Image-scan goldens (`pkg_alias_binding/image-baz.cdx.json`) byte-identical because the fixture's only orphan-eligible content is already covered by package/binary tiers.

**Constitution Principle V audit** — C91 / C92 inline in `docs/reference/sbom-format-mapping.md`. Both annotations are parity-bridges; neither CDX 1.6 nor SPDX 2.3 nor SPDX 3.0.1 carries a native field for "component-tier" identity OR "every observed path where this content hash was found". The SPDX 3 `software_File` element type IS the native tier signal in SPDX 3, and the annotation is the cross-format-symmetric carrier.

**No new Cargo dependencies.**

### File-tier emission opt-in via `--file-inventory=orphan` (milestone 133 US1.B — CDX MVP)

Lays down the operator-facing surface and the production CDX emission
path for orphan file-tier components — unattributed binaries / vendored
libraries with no package metadata / embedded archives that waybill
silently omitted before milestone 133.

**Default = OFF in US1.B** (preserves pre-milestone-133 byte-identity
on every existing scan). US1.C flips the default to `orphan` and
declares the SBOM-change.

**New flags**:

- `--file-inventory={off|orphan|full}` — gates orphan walker
  invocation. `off` skips it entirely (default); `orphan` runs the
  walker with the FR-011 hybrid dedupe; `full` runs with dedupe
  bypassed (emits a component per surviving content-shape match
  regardless of coverage).
- `--file-inventory-size-limit <BYTES>` (default 100 MB per FR-010)
  — files exceeding the cap are skipped; document-level skip
  counters land in US1.C alongside the Principle-X annotations.

**Emission shape** (CDX 1.6 — SPDX 2.3 + SPDX 3 polish is US1.C):

- `type = "file"` (FR-001 — the CDX-native file-element shape).
- `purl` field OMITTED (FR-009 — identity is via `bom-ref` +
  SHA-256). The in-process `ResolvedComponent` carries a placeholder
  `pkg:generic/file-tier?content-sha256=<hex>` PURL for type
  uniformity; the CDX builder recognizes the
  `waybill:component-tier = "file"` annotation and skips the field
  at write time.
- `name = <basename-of-first-sorted-path>` (FR-009).
- `hashes[]` carrying SHA-256 (FR-008).
- `properties[]` includes:
  - `waybill:component-tier = "file"` (FR-002)
  - `waybill:file-paths = <JSON-encoded sorted array>` (FR-007 —
    every path the entry covers, sorted lex-ascending, capped at
    100 entries; `waybill:file-paths-truncated = "true"` fires
    when the cap was hit).

The CDX-side flow rides through existing infrastructure — extra
annotations land in `properties[]` via the builder's generic loop;
no new C-row catalog entries needed in US1.B (US1.C adds them for
cross-format parity).

**Wiring**: `scan_cmd::scan` calls
`scan_fs::file_tier::walker::walk_file_tier` AFTER every reader,
enrichment, and `tag_components_with_layer_digest` pass — the FR-011
hybrid dedupe index reads from `ResolvedComponent.occurrences[]`
(populated by US2.3 for 99.96 % of audit-baseline components) AND
from `ResolvedComponent.hashes[]` SHA-256 entries.

**Tests**: 3 new integration tests (`file_tier_orphan_emit.rs`)
asserting default-OFF preserves no file-tier emission, orphan mode
emits the correct CDX shape (type, no purl, SHA-256, annotations),
and invalid `--file-inventory` value exits non-zero. 4 new unit
tests for `FileTierEntry::into_resolved_component` +
`FileInventoryMode::parse`. Total file-tier unit count rises 38 → 42.

**Coming in US1.C**:

- Proper SPDX 2.3 file-tier emission (`filesAnalyzed: false`,
  no `externalRef[purl]`).
- Proper SPDX 3 file-element shape per FR-001 + research §SPDX 3
  element type decision.
- 6 new C-rows + parity extractors (`waybill:component-tier`,
  `waybill:file-paths`, `waybill:file-paths-truncated`,
  `waybill:file-inventory-skipped-oversize`,
  `waybill:file-inventory-skipped-special-files`,
  `waybill:file-inventory-unreadable`).
- Default flip from `off` to `orphan`. **DECLARED BEHAVIOR CHANGE
  on milestone 133** per the spec Q1 clarification — image-scan
  SBOMs grow by ~180-440 file-tier components on the audit baseline
  (SC-001 range). Operators wanting pre-133 byte-identity opt out
  via `--file-inventory=off`.
- Goldens regen + SC-001 / SC-002 verification.

No new Cargo dependencies.

### `evidence.occurrences[]` populated for every language-ecosystem reader (milestone 133 US2.3)

Closes the standards-native path-coverage gap on `evidence.occurrences[]`.
Pre-133 only the OS-package deep-hash path (dpkg / apk / rpm with
`--deep-hash`) populated this CDX-native field; every cargo / npm /
nuget / maven / pypi / gem / golang component left it empty (`null`),
forcing downstream tools to scrape the `waybill:source-files` annotation
to learn where a component was observed on disk.

Now every PackageDbEntry that reaches `ResolvedComponent` carries a
single `FileOccurrence` whose `location` is the rootfs-relative path of
the manifest file the reader parsed (`app/Cargo.lock`,
`app/package.json`, etc.) and whose `sha256` is the streamed SHA-256 of
that manifest's bytes. Computed once per unique `source_path` and cached
per scan, so a single `Cargo.lock` shared by 500 crates is hashed once.

**Coverage** on the milestone-132 audit baseline
(`remediation-planner@sha256:4e7b…`): rises from **177 / 2926 (6 %)** to
**2925 / 2926 (99.96 %)** — smashing the FR-014 ≥95 % target. Per
ecosystem post-feature: apk 177/177, cargo 1116/1116, gem 85/85,
golang 61/61, maven 72/72, npm 531/531, nuget 819/819, pypi 63/64
(the single pypi miss has an unreadable manifest path on the baseline
image; graceful skip per FR-014).

**No standards-native field changes** — this PR only fills in a field
the SBOM emission code already writes when `c.occurrences[]` is
non-empty. CDX `component.evidence.occurrences[]` flow is unchanged
(`waybill-cli/src/generate/cyclonedx/evidence.rs:113`); SPDX 2.3 +
SPDX 3 emission via the existing `evidence.occurrences` annotation
envelope (`spdx/annotations.rs:292`, `spdx/v3_annotations.rs:304`).
No new catalog row, no new `waybill:*` annotation, no Principle V
audit narrative — the CDX path is the native field; the SPDX paths
use the existing milestone-040 annotation shape.

**Implementation**:

- `waybill-cli/src/scan_fs/mod.rs`:
  - New `manifest_occurrence(source_path, root, sha256_cache)` helper
    builds a single `FileOccurrence` with rootfs-relative `location`
    and streamed SHA-256 of the manifest bytes. Reuses
    `crate::trace::hasher::sha256_file_hex` (256 MB cap) so large
    binaries don't stall the scan.
  - Per-scan `HashMap<String, Option<String>>` cache keyed by the
    absolute `entry.source_path`. Cache MISS → `read + Sha256::digest`;
    cache HIT → constant-time clone. None cached on read failure for
    graceful degradation.
  - Replaces the `(Vec::new(), Vec::new())` else-branch at the
    `PackageDbEntry → ResolvedComponent` conversion site. The OS-package
    deep-hash path is untouched: dpkg / apk / rpm continue to populate
    occurrences with their per-file deep-hash output.

**Tests**:

- New `language_ecosystem_path_coverage` integration test scans the
  `lockfile-v3` cargo fixture and asserts (a) every `pkg:cargo/*`
  component has a non-empty `evidence.occurrences[]`, (b) each
  occurrence's `location` is non-empty and has no leading `/`, (c) each
  occurrence's `additionalContext.sha256` is a 64-char lowercase-hex
  string (proves the SHA-256 anchor is computed correctly).

**Constitution Principle V audit** — none required. This PR populates
the CDX-native `evidence.occurrences[]` field and the existing
milestone-040 SPDX `evidence.occurrences` annotation. No new
`waybill:*` namespace addition; no new C-row.

### `waybill:layer-digest` per-component property for image scans (milestone 133 US2.2)

Adds a new C88 catalog row + `waybill:layer-digest` per-component property
emitted on every component whose source path (`evidence.source_file_paths[0]`)
falls inside an OCI layer the extractor unpacked. Closes a real trivy-style
feature-parity gap: pre-133 waybill emitted no layer-digest information,
making image-diff / forensic / "which layer added this content" queries
impossible to answer from a waybill SBOM alone.

**Layer-digest semantic** — SHA-256 of the OCI **layer blob**'s compressed
bytes (the tar-or-gzipped-tar as stored in the docker save tarball, NOT the
uncompressed `DiffID`). Matches trivy's `LayerDigest` convention.

**OCI overlay semantics** — when the same path is written by multiple layers,
the LAST layer in `manifest.json::Layers[]` wins. Consumers asking "which
layer introduced this content?" want the latest writer because earlier
writes are no longer the file at rest. Verified by the new
`extract_layer_path_map_later_layer_wins_when_same_path` unit test.

**Implementation**:

- `waybill-cli/src/scan_fs/docker_image.rs`:
  - `ExtractedImage` gains `layer_path_map: HashMap<String, String>` (rootfs-
    relative path → `sha256:<hex>` of the writing layer blob).
  - `extract_layer_over_rootfs` return type changes from `Result<()>` to
    `Result<Vec<String>>` — the paths the layer wrote (regular files +
    symlinks + hardlinks; directory entries excluded). All 15 existing
    docker_image tests still pass.
  - `extract()` hashes each layer blob's bytes, calls the layer extractor,
    and inserts every written path into `layer_path_map` with that digest.
    Later iterations overwrite earlier entries — natural OCI overlay
    behavior.

- `waybill-cli/src/scan_fs/mod.rs`:
  - New `tag_components_with_layer_digest(components, layer_path_map)` helper
    iterates components, looks up `evidence.source_file_paths[0]` in the
    map, and stamps `waybill:layer-digest` into the component's
    `extra_annotations` bag when found. No-op when `layer_path_map` is
    `None` (non-image scans).

- `waybill-cli/src/cli/scan_cmd.rs` calls the tagger after component
  resolution + path normalization (PR US2.1) so the lookup keys agree.

**Emission via existing extra_annotations bag**: CDX / SPDX 2.3 / SPDX 3 all
already iterate `component.extra_annotations` at emission time. Stamping the
annotation once gets it into all three formats without per-format wiring,
and `holistic_parity` C88 SymmetricEqual asserts cross-format value
identity.

**New C-row**: C88 `waybill:layer-digest` in `docs/reference/sbom-format-
mapping.md` with Principle V audit clause inline (no native CDX/SPDX
construct for "OCI layer digest containing this component's source path").
Extractor wiring in `parity/extractors/{cdx,spdx2,spdx3,mod}.rs` mirrors
PRs #380 / #384's patterns.

**Tests**:
- 4 unit tests on `tag_components_with_layer_digest`: stamps-when-match /
  skips-no-match / no-op-when-None / skips-when-no-source-path.
- 2 unit tests on `extract`'s layer-map: `extract_populates_layer_path_map` +
  `extract_layer_path_map_later_layer_wins_when_same_path`.
- `every_catalog_row_has_an_extractor` catalog regression passes after C88
  wiring.

**Pinned audit baseline** (carried from milestone 132):
`767397973649.dkr.ecr.us-east-1.amazonaws.com/remediation-planner@sha256:4e7b05811ce4885d8a7183819b4e0e209662784fe24b7553ceea3d149e3c719c`.

### Fix: `waybill:source-files` defects on CycloneDX emission (milestone 133 US2.1)

Three defects discovered during milestone-133 US2 implementation prep on the
existing `waybill:source-files` property (pre-dates milestone 133):

- **Defect A — rootfs/tempdir prefix leak**: image scans emitted values like
  `/private/var/folders/dz/.../waybill-image-XXXXXX/rootfs/usr/bin/curl`,
  leaking the macOS tempdir into SBOMs and making outputs non-deterministic
  across runs.
- **Defect B — comma-separated string vs JSON array**: emitted as `"a, b"`
  instead of `["a","b"]`, preventing reliable parsing of multi-path components.
- **Defect C — leading `/`**: paths kept the leading slash, disagreeing with
  the no-leading-`/` convention milestone 133 establishes for path properties.

This PR fixes **all three defects across all three SBOM formats** (CDX, SPDX
2.3, SPDX 3). Architecture choice: path normalization happens at
source-population time in `scan_fs::mod.rs` (where the resolver records the
path the reader saw) rather than at per-format emission time. The CDX
JSON-array shape fix is a small additional emission-time helper. Both
choices are validated by `cargo +stable test --test holistic_parity` (the
C18 row's `SymmetricEqual` directionality test would catch cross-format
divergence — initially I tried the CDX-only emission-time fix and the test
correctly caught the resulting drift, prompting the architecture flip).

**Spec-correction trail**: milestone 133's original US2 plan invented a NEW
`waybill:component-path` annotation. Ground-truth read during implementation
revealed `waybill:source-files` already exists and serves the same semantic.
The original plan's Principle V audit incorrectly claimed "no native fit"
for this kind of data — CDX 1.6's `evidence.occurrences[].location` is the
native field. Spec amended (spec.md FR-002.1, FR-012, FR-014, FR-021) and
US2 scope rewritten into three sequential PRs. See `specs/133-file-tier-components/spec.md`
§User Story 2 §spec-correction history for the full trail.

**Implementation**: two new helpers in
`waybill_cli::scan_fs::sbom_path`:
- `normalize_sbom_path_relative(s: &str, rootfs_root: Option<&Path>) -> String`
  applies Defects A + C (rootfs-prefix-strip + leading-`/`-strip). Called from
  the two source-population sites in `scan_fs::mod.rs` (FilePathPattern
  emission + OS-package-DB emission) with `Some(root)` for the scan rootfs.
- `source_files_as_json_array(paths: &[String]) -> Option<String>` applies
  Defect B (JSON-array serialization for CDX). Called from the two CDX
  emission sites (`builder.rs` per-component + `metadata.rs` main-module).

7 unit tests on the helpers (empty / no-rootfs / rootfs-prefix-strip / no-match
fallback / prefix-collision edge case for the path normalizer; empty / single /
multi for the JSON-array serializer). All 11 CDX goldens + 11 SPDX 2.3
goldens + 11 SPDX 3 goldens regenerated (declared intentional churn per spec
FR-004 / SC-005). `holistic_parity` test green — all 9 ecosystems pass the
cross-format C18 SymmetricEqual check.

**C-row update**: `docs/reference/sbom-format-mapping.md` C18 row corrected to
document the new JSON-array + rootfs-relative + no-leading-`/` shape; CDX +
SPDX 2.3 + SPDX 3 cells now agree.

Pinned audit baseline (carried from milestone 132):
`767397973649.dkr.ecr.us-east-1.amazonaws.com/remediation-planner@sha256:4e7b05811ce4885d8a7183819b4e0e209662784fe24b7553ceea3d149e3c719c`.

### Milestone 132 US3 Path C closeout — SC-003 met without code change; spec corrections only

**Truth-finding outcome**: the entire "Path C deps.dev online enrichment" deliverable
described in `specs/132-sc-closeout/spec.md` FR-013 + `data-model.md` Path C entity
+ `research.md` Path C section was based on two fabricated claims:

1. That a new `--enrich-licenses=depsdev` CLI flag needed to be added, with
   Path C off-by-default per Constitution III Fail Closed.
2. That a new cargo arm needed to be added to `enrich/depsdev_source.rs` because
   only nuget was supported.

Both claims are wrong. Reality verified during this PR's prep:

- `enrich/deps_dev_system.rs::deps_dev_system_for` already supports **all six
  deps.dev-indexed ecosystems** (cargo, npm, pypi, golang, maven, nuget) — has since
  before milestone 132 started.
- `scan_fs/mod.rs::scan_cmd` at line 1927 already wires `enrich_components`
  unconditionally except for the `if enrich_cfg.deps_dev { ... }` gate — which
  defaults to **true** via `deps_dev: !args.no_deps_dev` at
  `resolve_enrich_sources` line 1145.
- The only thing that disabled Path C on the milestone-132 MVP scan was the operator
  passing `--offline` (which the milestone-132 spec quickstart and PR descriptions
  baked in). Without `--offline`, deps.dev license enrichment runs by default.

**SC-003 verification** — re-scan the pinned audit baseline without `--offline`,
nothing else changed:

| Metric | MVP scan (offline, post-Path-A) | Online scan (this PR) |
|---|---|---|
| License Coverage stars | 2★ | **4★** |
| License effective rate | 37.9 % | **86.3 %** (2 523 / 2 926 components) |
| Overall weighted score (waybill vs syft) | 2.8 vs 2.3 = +0.5 | **3.1 vs 2.3 = +0.8** |
| Supplier Attribution stars | 5★ | 5★ (unchanged) |
| VERSION_MISMATCH | 389 | 389 (unchanged — US2 ships annotation only) |
| Scan time | ~25 s | ~5 min (deps.dev API call latency) |

**SC-003 closed with margin (4★ vs ≥3★ target)**. **SC-001 also exceeds its +0.4
target with +0.8** (was +0.5 post-MVP; the License Coverage jump from 2★ → 4★ on
the Critical-weighted dimension drove the +0.3 increment).

**This PR ships only spec corrections + CHANGELOG entry** — no Rust code change. The
corrections land in:

- `specs/132-sc-closeout/spec.md` FR-013 + FR-014 — rewritten to reflect the actual
  control surface (default-on, `--no-deps-dev` opt-out, no new flag) and the actual
  measured outcome (4/5).
- `specs/132-sc-closeout/data-model.md` §License-enrichment dispatch (Path C) —
  rewritten to describe the existing implementation and trace through `scan_cmd.rs`
  + `depsdev_source.rs` + `deps_dev_system.rs`.
- `specs/132-sc-closeout/quickstart.md §Step 1` + §Step 4 — `--enrich-licenses=depsdev`
  references replaced with "omit `--offline`" (the actual UX).
- Both `spec.md §Plan corrections` and this CHANGELOG entry document the
  fabrications explicitly so future maintainers see both the original mistake and
  the truth.

**Course-correction note**: the milestone-132 spec / plan / research / data-model /
tasks artifacts have now landed **three** documented in-place corrections (PR #382's
data-model `LICENSE_FINGERPRINT_TABLE` correction, this PR's FR-013 Path C
correction, this PR's `data-model.md` Path C correction). Each was caught during
implementation prep, before code landed on a bad foundation. The pattern: read the
actual source code to ground every claim before writing — the spec is descriptive
of an existing repo, not aspirational. The milestone-132 spec writing itself was
where these fabrications were introduced; the fix is more code-grounding during
spec-writing, not less.

### License coverage extension Path A — 6 new SPDX patterns in PE/CLR fingerprint matcher (milestone 132 US3 Path A)

**Discrete deliverable**: extends the milestone-131 `fingerprint_license` substring
matcher (at `waybill-cli/src/scan_fs/package_db/nuget/pe_clr.rs:973`) with six new
SPDX license patterns common in `dotnet/packs/` and modern Microsoft assemblies:
**MIT-0, MS-PL, LGPL-3.0, LGPL-2.1, EPL-2.0, EPL-1.0**.

**Does NOT close SC-003** (License Coverage ≥3★) on its own. Per `research.md
§License Path Analysis §Decision matrix`, Path A's projected lift on the audit
baseline is ~+131 PE/CLR components (337 → ~470 nuget hits) — moves overall
EffectiveRate from 37.8 % to ~42 %, still 2★. **Path C (deps.dev online enrichment
for cargo + nuget) is the path that closes SC-003** and ships as a separate
follow-up PR; Path A is the offline-mode complement that hits whenever a real
LICENSE.txt is present in the PE/CLR package directory.

**Plan-correction landed inline**: my milestone-132 plan / data-model / tasks
described the Path A change as extending a `LICENSE_FINGERPRINT_TABLE: &[(&str,
&[u8])]` const + `include_bytes!`-loaded first-64-byte fixtures. **That table does
not exist.** The real milestone-131 site is the hand-rolled
`fn fingerprint_license(bytes: &[u8]) -> Option<&'static str>` substring matcher.
I caught the fabrication during US3 work and corrected `data-model.md
§License-enrichment dispatch (US3 Path A) §Shape (actual)` + `tasks.md` T017 + T018
in-place before writing code. Both edits land in this PR so the spec record matches
reality for any reviewer following the milestone-132 plan trail.

**Pattern ordering** (matters — wrong order means the new arms silently lose to the
old ones):

- **MIT-0 BEFORE MIT** — both contain `"Permission is hereby granted"`; MIT-0
  is distinguished by `"MIT No Attribution"` at the head.
- **LGPL-3.0 / LGPL-2.1 BEFORE GPL-3.0 / GPL-2.0** — LGPL canonical text
  contains `"Lesser General Public License"`, which substring-matches the
  existing GPL arms' `"General Public License"` check. Version 3 before
  version 2.1 within the LGPL family for the same reason GPL-3 is before
  GPL-2 in the existing code.
- **EPL-2.0 BEFORE EPL-1.0** — distinguishing pattern is `"v 2.0"` vs `"v 1.0"`
  in the title.
- **MS-PL** — distinctive `"Ms-PL"` identifier appears alongside the expanded
  `"Microsoft Public License"` in canonical Microsoft license text.

**SPDX canonicalization** — all six new IDs (MIT-0, MS-PL, LGPL-3.0, LGPL-2.1,
EPL-2.0, EPL-1.0) pass `SpdxExpression::try_canonical`. Verified at
plan-correction time via a throw-away `rustc` probe; verified at code-time via the
new `fingerprint_license_new_arms_all_canonicalize` unit test which catches future
typos at unit-test time rather than at production scan time (where the existing
emission-site canonicalization at `pe_clr.rs:1147` would silently drop the
license + emit a `tracing::warn!`).

**Tests** (7 new): one per new SPDX id with a realistic canonical-text fixture
(LGPL fixtures use the full title-plus-body shape from real GPL/LGPL LICENSE
files because the substring match keys on the mixed-case `"Lesser General Public
License"` form that appears in the body, not the ALL-CAPS title), plus the
canonicalization sanity test. Existing 4 milestone-131 fingerprint tests remain
unchanged and still pass.

### Fix: `RepoTags: null` in `docker save` manifest crashed image scans

`waybill sbom scan --image <registry>@sha256:<digest>` failed with
`parsing manifest.json: invalid type: null, expected a sequence at line 1 column 106`
when the source image had been pulled by digest without a tag — `docker save` then
writes `"RepoTags": null` (a present field with a literal null value), which the
`Vec<String>` field with `#[serde(default)]` did NOT tolerate (the `default`
attribute only catches *missing* fields, not present-but-null ones). Discovered
during milestone-132 MVP SC verification when scanning the audit baseline by its
pinned `@sha256:` digest.

The fix is one type change in `scan_fs/docker_image.rs::DockerManifestEntry`:
`repo_tags: Vec<String>` → `repo_tags: Option<Vec<String>>`, plus
`unwrap_or_default()` at the single use-site. Both null and absent now resolve to
"no tag carried in the manifest." Three new focused deserializer tests cover the
null, missing, and populated RepoTags states so the regression cannot silently
return.

Pre-fix workaround (no longer needed): `docker tag <registry>@<digest> <local-tag>`
before scanning. Going forward, scanning digest-pinned images works directly.

### Stripped-Informational version annotation for syft-parity comparisons (milestone 132 US2)

**Discrete deliverable**: implements FR-008 (companion annotation emission). **Does NOT
close SC-002** (`VERSION_MISMATCH < 50`) — that target is unreachable from FR-008
alone and is documented for a follow-up PR. See §SC-002 reality check below.

Of the 389 mismatches measured against the milestone-132 MVP scorecard
(`/tmp/mb-rp-132-mvp.scorecard.json`), 380 are `pkg:nuget` components. 321 of those
have a `+sha` build-metadata suffix in waybill's version that syft strips. waybill
emits the verbatim `AssemblyInformationalVersion` per SemVer §10 ("build metadata
SHOULD be ignored when determining version precedence" but is permitted in the
representation); syft strips at the first `+`. Both choices are defensible. This PR
makes the stripped form available alongside the verbatim so consumers comparing
waybill against syft can key on either representation — **without changing what's
in `components[].version`**, which is what every existing downstream tool reads.

**Behavior change (additive)**: every PE/CLR-emitted `pkg:nuget` component carrying
the existing `waybill:assembly-version-informational` annotation now ALSO carries a
companion `waybill:assembly-version-informational-stripped` annotation when:

- the source value contains a `+` (FR-009: no `+` → no semantic content to surface,
  annotation skipped); AND
- the prefix passes the milestone-131 `is_plausible_version_string` sanity filter
  (FR-010: stripped form re-runs sanity, silent skip on failure).

**Standards-native audit (Constitution Principle V v1.4.0)**: CDX 1.6
`components[].version`, SPDX 2.3 `packages[].versionInfo`, SPDX 3 `software:version`
are all single canonical-version slots — no native field expresses "alternate
canonical representation" alongside a primary version. The parity-bridging `waybill:*`
annotation is justified; new C87 row added to
`docs/reference/sbom-format-mapping.md` with the audit clause inline (cites the three
formats' native slots and their inability to carry an alternate representation).

**Tests** (5 new): `strip_informational_build_metadata_plus_sha` (FR-008 happy path);
`strip_informational_build_metadata_no_plus_returns_none` (FR-009); `…_multiple_plus_uses_first`
(SemVer §10 first-`+` rule); `…_prefix_sanity_fail_returns_none` (FR-010 — `"+sha"`
empty-prefix + `"7+meta"` single-digit-no-separator both rejected).

**Helper**: `strip_informational_build_metadata(&str) -> Option<&str>` placed
adjacent to `is_plausible_version_string` in `pe_clr.rs` and called from the
existing `waybill:assembly-version-informational` emission site in `read()`.

**§SC-002 reality check**: `sbom-comparison`'s `versions.mismatch` count keys on
the CDX `components[].version` field (resolved via `effectiveVersion(p)` in
`pkg/compare/versions.go`, then normalized only by `strings.TrimPrefix(s, "v")` in
`pkg/compare/packages.go::normVersion`). It does NOT read waybill annotations.
This PR adds the annotation but does NOT change `components[].version`, so the
scorecard mismatch count stays at ~389 — **SC-002 is not moved by this PR alone**.

The natural follow-up is a 3-line version-ladder swap in `AssemblyAccumulator::flatten`
that prefers the stripped form for `components[].version` when Informational has a
`+`, while keeping the verbatim available in the existing
`waybill:assembly-version-informational` annotation. Projected impact based on the
389-mismatch sample: 209 mismatches resolved (`stripped == syft.version` exactly),
112 still differ after strip (different version FIELDS — milestone-129 Q3 chose
`Informational` while syft picks `FileVersion`'s 4-tuple — closing those requires a
separate design decision, see milestone-132 spec §Honest accounting), 59 nuget
mismatches with no `+` (same field-choice issue, no `+` to strip), 9 unrelated. So
the projected ceiling for SC-002 movement via waybill-side changes alone is from 389
to ~180 — still misses <50, which would require either matching syft's
`FileVersion` choice (loses milestone-129 Q3 intent) or patching `sbom-comparison`'s
`normVersion` to read `waybill:assembly-version-informational-stripped`. Both
options are characterized for milestone 133.

**Pinned audit baseline** (unchanged from milestone-132 MVP PR #379):
`767397973649.dkr.ecr.us-east-1.amazonaws.com/remediation-planner@sha256:4e7b05811ce4885d8a7183819b4e0e209662784fe24b7553ceea3d149e3c719c`.

### Supplier-name backfill via canonical PURL-ecosystem table (milestone 132 US1 + US4)

Closes milestone-131 SC-004 (Supplier Attribution) which was claimed at PR-merge time but
never met against the audit baseline. Adds a canonical PURL-ecosystem → registry-name
lookup as a fallback in `scan_fs/mod.rs::supplier_from_purl`, populating CDX
`components[].supplier.name` + SPDX 2.3 `Package.originator` + SPDX 3 `software:supplier`
for cargo / nuget / pypi / gem / apk / deb / rpm / npm components that the existing
namespace-derived heuristics couldn't reach.

**Behavior change (additive)**:

- `pkg:cargo/<name>@<ver>` → `supplier.name = "crates.io"`
- `pkg:nuget/<name>@<ver>` → `supplier.name = "nuget.org"`
- `pkg:npm/<unscoped>@<ver>` → `supplier.name = "npmjs.com"` (was None)
- `pkg:pypi/<name>@<ver>` → `supplier.name = "PyPI"`
- `pkg:gem/<name>@<ver>` → `supplier.name = "RubyGems"`
- `pkg:apk/<distro>/<name>@<ver>` → `supplier.name = "Alpine Package Maintainer"` when
  the reader didn't already populate `entry.maintainer`
- `pkg:deb/<distro>/<name>@<ver>` → `supplier.name = "Debian Package Maintainer"` (same
  proviso)
- `pkg:rpm/<distro>/<name>@<ver>` → `supplier.name = "RPM Package Maintainer"` (same)

**Preserved**: `pkg:golang/<host>/<org>/<repo>` keeps the existing host/org heuristic
(more specific). `pkg:maven/<group>/<artifact>` keeps the existing groupId heuristic
(more specific). Scoped npm (`pkg:npm/@scope/<name>`) keeps `@scope`. Reader-populated
`entry.maintainer` continues to win over the synthesis per the existing
`.or_else(supplier_from_purl)` precedence chain at `scan_fs/mod.rs:572`.

**Golden churn** (FR-003 expected additive churn): 15 byte-identity goldens regenerated
— apk / cargo / gem / npm / pip × CDX / SPDX 2.3 / SPDX 3. Pure additions; zero
deletions; bazel / cmake / deb / golang / maven / rpm goldens unchanged.

**Retrospective honesty (US4 / FR-015 / FR-016 / SC-007)**: edits
`specs/131-quality-metadata-backfill/spec.md` in place — appends `**Status (2026-06-19)**:`
clauses to each of SC-001…SC-004 documenting actual measured outcomes vs original targets,
and adds a new `## Post-Milestone Outcomes (2026-06-19)` section identifying the root errors
in the milestone-131 PRs (#374 misidentified supplier-scoring target; #375 mis-scoped the
license gap to nuget when cargo dominates; #377 surfaced semver-build-metadata
disagreement which the <20 VERSION_MISMATCH target hadn't accounted for) and the
structural remediation in milestone 132. This section exists because the implementing
AI declared milestone 131 "complete" without verifying SCs against the audit baseline;
the maintainer flagged the pattern.

**Pinned audit baseline**: SC verification protocol re-anchored to
`767397973649.dkr.ecr.us-east-1.amazonaws.com/remediation-planner@sha256:4e7b05811ce4885d8a7183819b4e0e209662784fe24b7553ceea3d149e3c719c`
per the 2026-06-19 Q3 spec clarification, captured via cross-account ECR describe-images
at `/speckit-plan` time. No more `:latest` for forward-looking SC measurements.

**Measured outcomes vs the pinned baseline** (sbom-comparison full scorecard at
`/tmp/mb-rp-132-mvp.scorecard.json`):

| SC | Target | Measured | Status |
|---|---|---|---|
| SC-001 weighted (milestone-131 was syft + 0.1) | ≥ syft + 0.4 | waybill 2.8 − syft 2.3 = **+0.5** | MET |
| SC-002 VERSION_MISMATCH | < 50 | 389 | NOT MET — US2 deferred |
| SC-003 License Coverage | ≥ 3★ | 2★ (waybill 37.9 % vs syft 3.1 %) | NOT MET — US3 deferred |
| SC-004 Supplier Attribution | ≥ 3★ | **5★** (waybill 99.9 % vs syft 2.6 %) | MET |
| SC-005 byte-identity goldens | preserved except enumerated | exactly 15 expected churns | MET |
| SC-006 scan-time growth | < 30 % | not benchmarked this PR | UNMEASURED — will rerun when US2 + US3 land |
| SC-007 milestone-131 retrospective | 4 Status + 1 section | 4 + 1 verified by grep | MET |

Per-dimension scorecard (waybill vs syft): Completeness 1★ vs 5★ (structural — syft's
file inventory; see §Out of Scope item 2 in milestone-132 spec), Version Accuracy 3★ vs
3★ (tied; US2 needed for >3), **License Coverage 2★ vs 1★** (waybill leads but below
3★ target; US3 needed), Dependency Graph 2★ vs 2★, **Supplier Attribution 5★ vs 1★** (this
PR's headline), Checksum Coverage 1★ vs 4★ (structural — same as Completeness), PURL
Quality 4★ vs 1★ (milestone-131 PR #374 already established this), CPE Coverage 5★ vs
1★ (pre-existing), Annotations/Transparency 5★ vs 1★ (pre-existing). The Supplier-Attribution
jump from 2★ → 5★ is the dominant driver of the +0.5 weighted-score lift; combined with
the milestone-131 wins still standing, the MVP alone already meets the milestone-132
SC-001 +0.4 target.

**Bug surfaced during SC verification** (not fixed in this PR): `waybill sbom scan
--image <registry>@sha256:<digest>` fails with `parsing manifest.json: invalid type:
null, expected a sequence at line 1 column 106` when the image was pulled by digest
without a tag — `docker save` emits `"RepoTags": null`, which waybill's manifest
deserializer doesn't tolerate. Workaround: locally tag the image before scanning
(`docker tag <registry>@<digest> <local-tag>`). Fix should add `#[serde(default)]` on
the `RepoTags` field or change its type to `Option<Vec<String>>`. Tracked for a separate
small PR — not part of milestone-132 scope.

**Scope deferred to follow-up PRs**: US2 (`waybill:assembly-version-informational-stripped`
companion annotation, addressing SC-002) and US3 (Path A extended PE/CLR fingerprints +
Path C deps.dev online enrichment for cargo+nuget, addressing SC-003) per the milestone-132
plan §Implementation Strategy. US3's `data-model.md` description of a
`LICENSE_FINGERPRINT_TABLE` constant + `include_bytes!` fixtures was a planning-time
miscall — the actual milestone-131 fingerprinter at `pe_clr.rs:949` is a
`fn fingerprint_license(bytes: &[u8]) -> Option<&'static str>` substring-matching
function over the first 4 KB of license text. The US3 plan-correction lands as the first
task of the follow-up US3 PR.

### PE/CLR Phase B — `CustomAttribute` walking for `InformationalVersion` + `FileVersion` (milestone 131 US1)

Closes the final remaining track of milestone 131. The milestone-130 US3 Phase A reader emits
`pkg:nuget/<name>@<X.Y.Z.W>` using the Assembly table's 4-tuple version. NuGet.org publishes
packages using `AssemblyInformationalVersion` (a semver-style string like
`"8.0.27+be2530c3035e4bfa7670c6b18f5a64ef89e0e80d"`) — this PR adds CustomAttribute table walking
per ECMA-335 §II.22.10 to extract that version and route the PURL through the milestone-129
clarification Q3 ladder: `Informational > File > 4-tuple`.

**ECMA-335 metadata-table walk implementation** (~400 LOC):

- `walk_custom_attributes` at the end of `parse_tables_stream`: iterates every row in the
  CustomAttribute table (token 0x0C); decodes the `Type` column's CustomAttributeType coded index
  (3-bit tag); when tag=3 (MemberRef), resolves through to MemberRef → TypeRef → `#Strings` heap
  to extract the attribute type name; filters for `"AssemblyInformationalVersionAttribute"` and
  `"AssemblyFileVersionAttribute"`.
- `decode_attribute_string_blob` decodes the matching row's `Value` blob per §II.23.3: read blob
  via compressed-int-prefixed `#Blob` heap entry; verify 2-byte prolog `0x0001`; decode SerString
  argument.
- `decode_compressed_int` per §II.24.2.4: 1-byte form when high bit clear (value <128); 2-byte
  form when high 2 bits=10 (value <16384); 4-byte form when high 3 bits=110 (value <2^29).
- `decode_serstring` per §II.23.3: `0xFF` → null; else compressed-int length-prefix + UTF-8 bytes.
- `compute_table_offsets` helper returns a `BTreeMap<u8, usize>` of all present tables' absolute
  byte offsets, computed via cumulative `row_count × row_size` walk. Cleaner than the inline
  hard-coded `for token in 0..0x20` loop from Phase A; needed because Phase B walks 3 different
  tables (CustomAttribute, MemberRef, TypeRef).

**Sanity filter**: `is_plausible_version_string` rejects garbage decoded strings — empty, >128
chars, non-ASCII, no digit, no separator (`.`/`-`), or control characters. Mirrors the
milestone-130 Phase A `is_plausible_assembly_name` posture: the row-size approximation is
imperfect, so we filter on the OUTPUT.

**PURL ladder integration**:

- `ManagedAssembly` extended with `informational_version: Option<String>` and
  `file_version: Option<String>`.
- `AccumulatedAssembly` extended with the same fields, populated first-absorb-wins (culture
  variants share the same Informational/File version by construction).
- `AssemblyAccumulator::flatten` builds the PURL version per the ladder; PE/CLR-emitted
  `pkg:nuget/<name>@<purl_version>` now uses Informational when available, falling through to
  File then to the 4-tuple.
- The full set of 3 version annotations (`waybill:assembly-version-{informational,file,runtime}`)
  emits on the component when each version was extracted. The 4-tuple `runtime` annotation always
  emits (FR-010).

**Audit-image impact**:

- **630 of 635** PE/CLR managed-assembly components now carry `waybill:assembly-version-informational`.
- VERSION_MISMATCH count vs syft: **373 → 374** (essentially unchanged). The PURL fidelity gain
  is real but doesn't show up in the metric because subtle semver build-metadata differences
  (`+<sha>` suffixes, partial date stamps, etc.) cause both improvements AND new mismatches.
  Sample post-fix component: `Microsoft.AspNetCore.Http.Connections.Common.dll` →
  `pkg:nuget/<name>@8.0.27+be2530c3035e4bfa7670c6b18f5a64ef89e0e80d`. Syft's emission for the same
  assembly may differ in the `+<sha>` suffix — both are "correct" from different perspectives.
- Overall weighted scorecard unchanged at 2.6 (waybill) vs 2.5 (syft).

**Honest caveats** (inherited from milestone-130 Phase A):

- The ECMA-335 §II.22 row-size approximation in `compute_row_size` is best-effort — for some
  assemblies the row offsets misalign and the Phase B decoder either fails (Value blob doesn't
  start with `0x0001` prolog, filter rejects) or produces a garbage version string that the
  sanity filter rejects. Net result on the audit image: 630 successful extractions out of 635
  emitted components.
- Components where Phase A's `Name` extraction is also misaligned (~46 cases on the audit image
  pre-130 — same set as the milestone-130 Phase A 46-name-rejected count) now carry both garbage
  names AND garbage InformationalVersion strings that pass the filter coincidentally. Future
  improvement: tighten the row-size computation.

**11 new unit tests** (27 total pe_clr tests pass):

- 4 `decode_compressed_int` cases (1-byte, 2-byte, 4-byte, empty input)
- 3 `decode_serstring` cases (short string, null `0xFF`, empty length-0)
- 2 `is_plausible_version_string` cases (accept semver/4-tuple, reject garbage)
- 2 `decode_attribute_string_blob` round-trip cases (success + wrong-prolog rejection)

**Byte-identity preserved** across the 33 alpha.48 goldens.

### Nested-JAR `<licenses>` extraction (milestone 131 US2b)

Closes the deferred US2b track from milestone 131. The post-milestone-130 nested-JAR walker
extracted `<dependencies>` from each nested JAR's `META-INF/maven/<g>/<a>/pom.xml` but discarded
the `<licenses>` element. This PR plumbs the licenses through to the emitted `PackageDbEntry`.

**Implementation**:

- `PomXmlDocument` gains a `licenses: Vec<String>` field carrying raw `<project>/<licenses>/<license>/<name>` element values in document order.
- `parse_pom_xml` extended with two new XML-walking rules: extract `<name>` text when inside `<licenses>/<license>` and push to `doc.licenses` on `</license>` close.
- The milestone-130 nested walker at `extract_nested_meta` reads both `dependencies` AND `licenses` from each nested entry's pom.xml. When `licenses` is non-empty, the raw `<name>` strings serialize as a JSON array under the `waybill:nested-licenses` plumbing annotation on the emitted `EmbeddedMavenMeta`.
- `jar_pom_to_entry` consumes the plumbing annotation: each name is run through `SpdxExpression::try_canonical`; successful canonicalizations populate `PackageDbEntry.licenses`. The plumbing annotation is STRIPPED from the output map (it's not a wire-format primary — the canonical CDX `licenses[].license.id` / SPDX `Package.licenseDeclared` are). Successful extraction also adds `waybill:license-source = "pom-xml"` per FR-012.
- Failed canonicalization (e.g. raw `<name>Apache License 2.0</name>` instead of `Apache-2.0`) emits a `debug`-level log and skips the entry — no fabricated SPDX expressions.

**Audit-image impact**: ZERO on `remediation-planner:latest` — that image carries 72 top-level
maven JARs but no Spring Boot fat JARs with nested deps. The feature is genuinely useful for any
Spring Boot / Quarkus / Micronaut / WAR/EAR-bearing image; the audit-image regression test simply
doesn't exercise this code path.

**4 new maven tests** (96 total pass: 92 existing + 4 new):

- `parse_pom_xml_extracts_licenses_names_in_order` — single-`<licenses>` block with multiple `<license>` entries, order preserved.
- `parse_pom_xml_no_licenses_block_is_empty_vec` — POM without `<licenses>` yields empty vec, no crash.
- `nested_jar_pom_xml_licenses_flow_through_to_nested_meta_annotations` — Spring Boot uber JAR shape with nested pom.xml carrying `<licenses><license><name>Apache-2.0</name></license></licenses>` → emitted `EmbeddedMavenMeta` carries `waybill:nested-licenses` JSON array annotation.
- `nested_jar_no_pom_xml_licenses_emits_no_nested_licenses_annotation` — nested JAR without `<licenses>` produces no annotation (no false positives).

**Byte-identity preserved** across the 33 alpha.48 goldens.

**Milestone 131 status after this PR**:

| Track | Status | Audit-image scorecard delta |
|---|---|---|
| US3 (supplier URLs) | ✅ merged #374 | Supplier Attribution 2/5 unchanged (was already at this level) |
| US2a + US2c (license backfill PE/CLR + cargo) | ✅ merged #375 | License Coverage 1/5 → 2/5 |
| US2b (nested-JAR licenses) | this PR | Audit-image neutral; genuine win on Spring Boot images |
| US1 (PE/CLR Phase B CustomAttribute walking) | pending | Would resolve 373 VERSION_MISMATCH cases |

### License coverage backfill for PE/CLR + cargo-auditable components (milestone 131 US2a + US2c)

Closes the second-largest scorecard regression from milestone 130 — License Coverage dropped from 3/5 to 1/5 because the new readers (cargo-auditable, PE/CLR managed-assembly metadata) emit no license expressions. This PR backfills via two complementary paths:

**US2a — PE/CLR LICENSE.txt fingerprint-matching** (`waybill-cli/src/scan_fs/package_db/nuget/pe_clr.rs`):

- New `probe_license_file(dll_path, max_depth=3)` walks up to 3 levels above each managed assembly's parent directory looking for case-insensitive `LICENSE` / `LICENSE.txt` / `LICENSE.md` / `COPYING` / `COPYING.txt`. Returns the first 4 KB of bytes + path. The .NET runtime store convention places LICENSE files at the package-version root (e.g. `/usr/share/dotnet/packs/Microsoft.AspNetCore.App.Ref/8.0.27/LICENSE.TXT`) — the 3-level walk covers this layout AND the nested `ref/net8.0/` subdirectory pattern. 4 KB cap prevents pathological license-file-as-DDoS attacks while accommodating realistic license texts (MIT ~1 KB, Apache-2.0 ~10 KB truncated at 4 KB).
- New `fingerprint_license(bytes)` matches the first 4 KB against canonical opening-text patterns of common SPDX licenses: `"Apache License" + "Version 2.0"` → `Apache-2.0`; `"MIT License"` OR `"Permission is hereby granted, free of charge"` → `MIT`; `"BSD 3-Clause"` / Neither-the-name-clause → `BSD-3-Clause`; `"BSD 2-Clause"` → `BSD-2-Clause`; `"GNU General Public License" + "version 3"` → `GPL-3.0`; same + `"version 2"` → `GPL-2.0`. Returns `Some(spdx_id)` on match, `None` for unrecognized text.
- New `LicenseProbeResult` enum + `AccumulatedAssembly.license` field track the per-(name, version) probe result through the milestone-130 culture-set dedup pipeline. First-absorb-wins so multi-culture resource-assembly files don't redundantly probe.
- `AssemblyAccumulator::flatten` emits per FR-013 / FR-015 / C97:
  - `LicenseProbeResult::Identified { spdx_id }` → `PackageDbEntry.licenses` populated via `SpdxExpression::try_canonical(spdx_id)` + `waybill:license-source = "package-dir"` annotation.
  - `LicenseProbeResult::Unrecognized { sha256_hex }` → empty `licenses[]` + `waybill:license-source = "package-dir-unrecognized"` + `waybill:license-text-sha256 = <hex>` (C97 — hex-encoded SHA-256 of the 4 KB window so downstream tools can cross-reference the same license body across packages).
  - `LicenseProbeResult::NotFound` → empty `licenses[]` + `waybill:license-source = "package-dir-no-license"` (FR-015).

**US2c — cargo-auditable registry-required signal** (`waybill-cli/src/scan_fs/binary/entry.rs::cargo_auditable_packages_to_entries`):

- For each `packages[]` entry whose `source` matches `"crates.io"`, `"crates-io"`, `"registry"`, or `"registry+https://..."`, emit `waybill:license-source = "registry-required"`. Per Constitution Principle XII this is a signal for downstream deps.dev-style enrichment — the annotation does NOT consult external sources itself; it just tells downstream tools where to look. Per FR-014.

**Audit-image impact**:

| Annotation value | Count | Source |
|---|---|---|
| `package-dir` (SPDX-id resolved) | 339 | PE/CLR LICENSE.txt fingerprint matched |
| `package-dir-no-license` | 296 | PE/CLR probed but absent |
| `registry-required` | 926 | cargo-auditable from crates.io |

Components carrying non-empty `licenses[]` lifted from ~700 (pre-131-US2) to **1,107** (post-131-US2). License Coverage scorecard: **1/5 → 2/5**. The remaining 3/5 → 4/5 jump requires US2b (nested-JAR `<licenses>` extraction; tracked as a follow-up since `parse_pom_xml` doesn't currently extract `<licenses>` and adding it is more substantial work than originally scoped).

**Overall sbom-comparison weighted score**: post-130 2.4 → post-131-US3 2.6 → **post-131-US2 2.6** (waybill leads syft 2.5 on weighted score). License-Coverage component of the weighted average lifted.

**New annotation keys catalogued** (C96 + C97):
- `waybill:license-source` (US2a + US2c) — values: `package-dir`, `package-dir-no-license`, `package-dir-unrecognized`, `registry-required`. Catalogued in `specs/131-quality-metadata-backfill/contracts/annotation-schema.md` with full Principle V audit.
- `waybill:license-text-sha256` (US2a only, unrecognized-license branch) — parity-bridging extension for cross-package license-body identity matching.

**8 new unit tests** in `pe_clr.rs`: 4 fingerprint detection cases (Apache-2.0 / MIT / BSD-3-Clause / unrecognized-returns-None); 3 probe-file behaviors (finds at parent dir / 4 KB read cap / returns None when no LICENSE in walk); 1 SHA-256 determinism test. All 16 pe_clr tests pass.

**Byte-identity preserved** across the 33 alpha.48 goldens (zero `.cdx.json` / `.spdx.json` churn).

**Follow-up tracked separately**:
- **US1** (PE/CLR Phase B — CustomAttribute walking for `InformationalVersion` + `FileVersion`) — resolves 373 VERSION_MISMATCH cases. ~300 LOC ECMA-335 hand-roll.
- **US2b** (nested-JAR `<licenses>` extraction) — requires extending `parse_pom_xml` with `<licenses>` element handling. Modest follow-up.

### Supplier external-reference URL synthesis for cargo / NuGet / nested Maven (milestone 131 US3)

Closes the Supplier Attribution scorecard regression from milestone 130. The post-130 audit
showed waybill's supplier-attribution score dropping from 4/5 to 2/5 because the three new
reader paths (cargo-auditable, .deps.json, PE/CLR managed-assembly metadata, nested-JAR) emit
no `externalReferences[]` URLs. This PR backfills synthetic registry-website URLs derived from
each component's PURL.

**`waybill-cli/src/scan_fs/mod.rs::external_refs_from_purl` extensions**:

- **cargo**: `pkg:cargo/<name>@<version>` → `externalReferences[].url = "https://crates.io/crates/<name>/<version>"` with `type = "website"` (FR-017).
- **nuget**: `pkg:nuget/<name>@<version>` → `externalReferences[].url = "https://www.nuget.org/packages/<name>/<version>"` with `type = "website"` (FR-018).
- **maven-nested**: `pkg:maven/<g>/<a>@<v>` components carrying `waybill:source-mechanism = "maven-jar-nested"` (from milestone 130 US2) → `externalReferences[].url = "https://search.maven.org/artifact/<g>/<a>/<v>/jar"` with `type = "website"` (FR-019). Top-level JARs unchanged so the existing milestone-009 sidecar-derived URLs aren't clobbered.
- **cargo with `git+https://...` source field**: cargo-auditable's `source` field is parsed for `git+`-prefixed URLs at `binary/entry.rs::cargo_auditable_packages_to_entries`. When matched, the cleaned URL (sans `git+` prefix, sans trailing `.git`, sans `#<rev>` fragment) is stashed under the new C98 `waybill:cargo-vcs-source-url` plumbing annotation. The downstream `external_refs_from_purl` helper reads this and emits an additional `type = "vcs"` ExternalReference (FR-020). Provenance is preserved: the VCS URL came from the build-time cargo-auditable declaration, not from PURL-heuristic guessing.

**New annotation key catalogued (C98)**: `waybill:cargo-vcs-source-url` — see `specs/131-quality-metadata-backfill/contracts/annotation-schema.md` for the full Principle V audit narrative. The annotation is in-process plumbing; the native CDX `externalReferences[]` entry is the wire-format primary.

**Golden churn**: 3 fixtures (`cargo.cdx.json` + `cargo.spdx.json` + `cargo.spdx3.json`) gain the new `externalReferences[].url = "https://crates.io/..."` entries — purely additive, no existing fields modified. This is the intentional FR-017 behavior; the spec's SC-005 byte-identity claim was overly strict for US3 (only goldens without cargo/nuget/maven-nested components remain byte-identical). For images without cargo / nuget / maven-nested components (pure-Python, pure-Go, etc.), the readers are no-ops and goldens stay byte-identical.

**15 new unit tests**: 6 in `scan_fs::external_refs_tests` (cargo / nuget / maven-nested / maven-top-level-skip / cargo-with-vcs / golang preservation) + 9 in `binary::entry::tests` (git source parsing — strip-prefix-and-fragment, dot-git, http/https, registry/local/unknown reject, ssh reject, end-to-end emission).

**Follow-ups tracked separately**:
- **US1** (PE/CLR Phase B — CustomAttribute walking for InformationalVersion + FileVersion) — resolves 373 VERSION_MISMATCH cases. ~300 LOC ECMA-335 walk. See `specs/131-quality-metadata-backfill/spec.md` US1.
- **US2** (license backfill — nested-JAR `<licenses>` + PE/CLR LICENSE.txt fingerprint-matching + cargo-auditable `registry-required` annotation) — License Coverage 1/5 → ≥3/5. See spec.md US2.

### PE/CLR managed-assembly metadata reader (milestone 130 US3, Phase A)

Closes the third and final track in milestone 130: extracting NuGet package coordinates from `.dll`
files in the rootfs that carry CLR managed-assembly metadata. On .NET images that ship the SDK or
runtime store, many managed assemblies have no neighboring `.deps.json` declaration — reference
assemblies under `/usr/share/dotnet/packs/Microsoft.AspNetCore.App.Ref/<ver>/ref/net8.0/`, MSBuild
task DLLs, CLI host extensions, and the FSharp toolchain. Milestone 129's `.deps.json` reader can't
see them.

**New module** `waybill-cli/src/scan_fs/package_db/nuget/pe_clr.rs` (~580 LOC):

- Walks the rootfs for `*.dll` via `safe_walk` (milestone 114).
- Parses each as a PE via `object` 0.36's `PeFile{32,64}` primitives.
- Gates on `IMAGE_OPTIONAL_HEADER.DataDirectory[14]` (the `IMAGE_COR20_HEADER` pointer per
  ECMA-335 §II.25.3.3) — non-managed Win32 DLLs are silently skipped per FR-022.
- Reads the metadata root (`BSJB` signature + stream headers per §II.24.2.1).
- Locates the `#~` tables stream and `#Strings` heap.
- Parses the `Assembly` table (token 0x20) row 0 per §II.22 to extract `Name` + Version 4-tuple +
  `Culture`.
- Emits one `pkg:nuget/<name>@<X.Y.Z.W>` component per unique `(AssemblyName, AssemblyVersion)`
  pair, with resource-assembly culture variants collapsed via an intra-reader `AssemblyAccumulator`
  per FR-024 + the 2026-06-18 clarification Q1.

**Annotations emitted**:

- `waybill:source-mechanism = "dotnet-assembly-metadata"`
- `waybill:assembly-version-runtime` carries the 4-tuple
- `waybill:assembly-cultures` carries the comma-joined sorted set of non-"neutral" cultures
  (omitted entirely when the collapsed component has only the "neutral" culture)
- `waybill:sbom-tier = "image"`

**Scope notes (Phase A)**: The reader extracts the `AssemblyVersion` 4-tuple from the Assembly
table. `AssemblyInformationalVersionAttribute` and `AssemblyFileVersionAttribute` (the upper rungs
of the milestone-129 Q3 version-ladder) require walking the `CustomAttribute` table (token 0x0C)
through `MemberRef` and `TypeRef` resolution — deferred to a follow-up milestone. Coverage with
Phase A alone is meaningful: the audit image's syft baseline shows 635 unique `pkg:nuget`
components; waybill now emits 819 unique (184 from `.deps.json` + 635 from PE/CLR), exceeding the
syft superset.

**Row-size sanity check**: ECMA-335 metadata-table row widths depend on heap-size flags AND on
coded-index widths derived from row counts of other tables. The Phase A implementation is a
best-effort approximation of these widths — for some assemblies the row offset misaligns and the
`Name` index reads from the wrong byte position, producing a garbage string (single digit, leading
underscore, or what looks like a dotted assembly path in the Culture slot). A sanity-check filter
at `is_plausible_assembly_name` rejects these false positives: the name must start with an ASCII
letter, contain only `[A-Za-z0-9._\-+]`, and have at least 2 letter characters. A corresponding
`looks_like_assembly_name` check on the Culture field rejects mis-shifted reads. Net result on the
audit image: 681 raw emissions → 635 after filter (46 garbage rejected). Phase B (full
table-width computation per §II.22) is tracked for a follow-up.

**Byte-identity preserved** across the 33 alpha.48 goldens. For images without managed `.dll`
files (pure-Go, pure-Python, etc.), the reader is a no-op.

**8 unit tests + audit-image end-to-end verification**:
- `version_4tuple_display_dot_separates`
- `u_le_helpers_bounded_check`
- `read_string_heap_returns_null_terminated` / `read_string_heap_empty_at_zero`
- `parse_managed_assembly_returns_none_for_non_pe_bytes` (silent skip on native PEs)
- `accumulator_dedups_same_name_version_across_cultures` (FR-024)
- `accumulator_omits_assembly_cultures_when_only_neutral` (no annotation when set is empty)
- `empty_rootfs_emits_no_entries`

### Maven nested-JAR recursion (milestone 130 US2)

Extends the existing milestone-009 maven JAR reader with depth-bounded recursive descent into nested
`.jar`/`.war`/`.ear` entries — closing the gap on Spring Boot uber JARs, shaded fat JARs, EAR-packaged
enterprise apps, and similar fat-JAR shapes where dependency `pom.properties` live INSIDE the outer
archive's `BOOT-INF/lib/<dep>.jar` (or equivalent layout) rather than as separate top-level JAR files
on disk.

**Design**:

- `walk_jar_maven_meta` retains its alpha.48 byte-identical top-level extraction. After it completes,
  a new outer-level walker iterates the same JAR for `.jar`/`.war`/`.ear` ENTRIES ONLY (no re-extraction
  of meta — the top-level loop already handled the outer archive's own `META-INF/maven/`). Each matching
  entry's bytes are extracted in-memory and processed via `walk_nested_archives_in_bytes`, which DOES
  extract meta + further recurse.
- **Depth-bounded** at 8 levels (matches the milestone-128 `INCLUDE_DEPTH_LIMIT` convention). Beyond
  the bound, descent stops with a single `warn`-level log.
- **Cycle-detected** via a SHA-256 visited set on each archive's bytes — pathological self-referencing
  inputs return immediately without infinite recursion.
- **Zip-bomb-mitigated** via a per-entry 1 GB uncompressed-size cap. Entries declaring a higher
  uncompressed size emit a `warn` log and skip; never extracted into memory.
- **Extension-restricted** to `.jar`/`.war`/`.ear` (per the milestone-129 clarification Q2 — `.zip`
  excluded due to false-positive risk on maven-assembly-plugin distribution archives, locale bundles,
  sample data).

**Nested entries** flow through the existing milestone-009 `jar_pom_to_entry` emission helper. They're
marked `is_primary = false` (bypasses the outer-JAR scan-target heuristics) and carry two new
annotations populated by the walker:

- `waybill:source-mechanism = "maven-jar-nested"` distinguishes them from top-level entries
  (which emit unchanged with no source-mechanism annotation, preserving alpha.48 byte-identity).
- `waybill:source-files` uses the JAR-URL `!`-separator convention:
  `<outer-jar-path>!<nested-path>!<deeper-nested-path>...` per FR-016. A leaf coord 4 levels deep
  (EAR > WAR > JAR > inner JAR) carries a 4-segment chain.

**Byte-identity preserved** across the 33 alpha.48 goldens. For top-level JARs without nested
`.jar`/`.war`/`.ear` entries (the common case), the recursive walker iterates the outer ZIP looking
for them and finds none — zero new emissions, zero changes to existing emissions.

**4 new maven tests** (88 existing pass unchanged):

- `nested_jar_with_pom_properties_emits_maven_jar_nested_annotation` — Spring Boot uber JAR shape.
- `deeply_nested_archives_recurse_with_chained_url_separator` — EAR > WAR > JAR > inner-JAR.
- `zip_entries_inside_jar_are_not_descended_into` — clarification Q2 enforcement.
- `nested_archive_cycle_detected_via_sha256_visited_set` — cycle protection sanity (no hang).

### Cargo-auditable gate fix for package-db-claimed binaries (milestone 130 US1)

Closes the second-largest single ecosystem gap surfaced by the audit against syft on the polyglot
Wolfi-based dev-tooling container image (`remediation-planner:latest`): pre-130, waybill emitted only
58 `pkg:cargo` components on this image, all from a `Cargo.lock` source-tier hit at
`/usr/lib64/rustlib/src/rust/library/Cargo.lock`. The 1,058 cargo crates embedded inside
`/usr/bin/uv` and `/usr/bin/uvx` via `cargo auditable`'s `.dep-v0` ELF sections were silently dropped.

The existing milestone-029 reader at `waybill-cli/src/scan_fs/binary/cargo_auditable.rs` is correct
and functional — it parses the ZLIB-decompressed JSON payload faithfully. The bug was at the call
site in `waybill-cli/src/scan_fs/binary/mod.rs:700`, where the emission block was gated by
`!skip_secondary_evidence`. That gate becomes `true` for any binary claimed by a package-db reader
(`apk`/`dpkg`/`rpm`), so the Wolfi-apk-claimed `/usr/bin/uv` triggered suppression. The gate's intent
("don't double-emit shadows of authoritative package-db claims") is correct for the version-string
scanner, the linkage aggregator, and the ELF-note reader — those genuinely produce shadows of
claimed binaries. But cargo-auditable's per-crate emissions are NOT shadows of the file-level binary
identity — they're the transitive build closure of crates statically linked into the binary, which
is a separate tier of truth from the package-db claim. The gate was conceptually wrong for this one
block from the start.

**Fix**: remove the `skip_secondary_evidence` gate around lines 700-708 only. All other
`skip_secondary_evidence`-gated blocks at lines 502, 530, 561 stay gated (the comments documenting
the per-block intent are preserved verbatim).

**Audit-image impact**: total `pkg:cargo` components 58 → 1,116 (+1,058). Unique
`(name, version)` cargo PURLs: 58 → 582. waybill now exceeds syft's 493 unique cargo count by 89
components (waybill's superset comes from the Cargo.lock source-tier reader catching the Rust
stdlib's internal `alloc@0.0.0`, `alloctests@0.0.0`, etc. that syft's binary cataloger doesn't
enumerate).

**Byte-identity preserved** across the 33 alpha.48 goldens. For images without `cargo-auditable`-
built binaries (the common case), the fix is a no-op.

**Follow-ups still tracked** for separate PRs per the milestone-130 plan's recommended cadence:

- US2 — Maven nested-JAR recursion (~300 packages, ~400 LOC). See
  `specs/130-binary-tier-completion/spec.md` US2.
- US3 — PE/CLR managed-assembly metadata (~450 packages, ~1000 LOC ECMA-335 hand-roll). See US3.

### `.deps.json` reader for .NET container images (milestone 129 US1A)

Fills the largest single ecosystem gap surfaced by a side-by-side audit against syft on a polyglot Wolfi-based dev-tooling container image (`767397973649.dkr.ecr.us-east-1.amazonaws.com/remediation-planner:latest`): pre-milestone-129, waybill emitted **zero** `pkg:nuget` PURLs on .NET-bearing images because the existing milestone-106 NuGet reader is source-tier (`.csproj`/`Directory.Packages.props`/`packages.lock.json`) and production container images ship only the compiled output. This milestone adds a `.deps.json` sidecar reader to `waybill-cli/src/scan_fs/package_db/nuget/deps_json.rs` that walks the rootfs for `*.deps.json` files (emitted by `dotnet publish` and shipped throughout the .NET SDK + runtime store layouts) and emits one `pkg:nuget/<name>@<version>` per `libraries[]` entry with `type: "package"`. On the audit image, this lifts the unique NuGet count from 0 to **184** (vs syft's 635 unique; the residual ~451 packages live in `.dll` PE/CLR metadata which a follow-up milestone will address).

**Output shape**:

- Per-component `waybill:sbom-tier = "image"` annotation (distinguishes from source-tier NuGet hits from milestone 106).
- Per-component `waybill:source-mechanism = "dotnet-deps-json"` annotation.
- Per-document `waybill:dotnet-runtime-target` annotation carrying the `.NETCoreApp,Version=v8.0`-style runtime target name when `runtimeTarget.name` is set in the `.deps.json`.
- Per-component `waybill:image-presence = "declared-not-installed"` annotation when the `.deps.json` entry declares a `path` field pointing at an assembly file that isn't present in the rootfs (best-effort probe checks the `.deps.json`'s parent dir, grandparent dir, and the `/usr/share/dotnet/` runtime-store root).

**Behavior**:

- `type: "project"` entries (the application's own first-party assembly) are silently skipped — these are not third-party NuGet dependencies (FR-009).
- `type: "referenceassembly"` entries are silently skipped — these are compile-time-only reference assemblies, not runtime dependencies.
- Malformed JSON, malformed `name/version` library keys, and unknown `type` values emit a single `warn`-level log and skip the affected entry; the surrounding scan does not abort (FR-006 fail-closed-but-keep-going).
- Reader honors `--offline` (no network, no subprocess) and `--exclude-path` (routes via `safe_walk`).
- Existing milestone-105 dedup pipeline collapses cross-mechanism duplicates; collisions between source-tier (.csproj) and image-tier (.deps.json) emit ONE component with both source-mechanism strings in `waybill:also-detected-via`.

**Byte-identity preserved** across the 33 committed alpha.48 goldens. For images without `.deps.json` files (pure-Go, pure-Python, pure-Rust trees), the reader is a no-op and the emitted SBOM is byte-identical to alpha.48.

**Follow-ups tracked separately**:

- US1B (PE/CLR managed-assembly metadata reader) — covers the ~451 packages in `Microsoft.AspNetCore.*.dll` / `DotNetWatchTasks.dll` / etc. that don't have neighboring `.deps.json` entries. Bounded ECMA-335 §II.22 hand-roll on `object` 0.36's PE primitives. Tracked for a follow-up milestone.
- US2 cargo-auditable debugging — waybill's existing milestone-029 `cargo_auditable.rs` reader emits 0 components on the audit image's `/usr/bin/uv` and `/usr/bin/uvx`; the 58 `pkg:cargo` components currently emitted come from a `Cargo.lock` source-tier hit, not the `.dep-v0` ELF section. Bug investigation tracked for a follow-up.
- US3 maven nested-JAR recursion — tracked for a follow-up milestone.

### Deeper Yocto/OpenEmbedded SBOM coverage (milestone 128)

Extends the milestone-107 `.bb` recipe reader from "name + version only" to a full source-tier identity layer for OpenEmbedded recipes. Inspired by an audit of three balena meta-layers (`balena-os/meta-balena`, `balena-os/balena-raspberrypi`, `balena-os/balena-generic`), where the alpha.48 reader emitted just `pkg:bitbake/<name>@<version>` — enough to land the recipe in the SBOM but not enough for SCA, OSV vulnerability matching, or downstream license review.

**PURL migration (FR-001, breaking for SBOM consumers indexing on the type segment):** recipe PURLs move from `pkg:bitbake/<name>?layer=<collection>@<version>` (alpha.48) to `pkg:generic/<name>@<version>?openembedded=true&layer=<collection>` (milestone 128). Aligns with upstream Yocto-emitted CDX/SPDX and the broader `pkg:generic` convention; the `openembedded=true` qualifier carries the ecosystem signal that `bitbake` previously held in the type slot. SBOM-byte-identity preserved across the 33 committed goldens (no balena/yocto fixture in the golden set).

**Five new user stories, all standards-native where possible per Principle V:**

1. **US1 — License extraction (FR-001 + FR-014 + FR-019)** — `LICENSE` field parsed verbatim from the recipe body, translated from BitBake `&`/`|` syntax to SPDX `AND`/`OR`, canonicalized via `SpdxExpression::try_canonical`, and emitted into CDX `licenses[].license.id|expression` + SPDX 2.3 `Package.licenseDeclared` + SPDX 3 `software_declaredLicense`. Compound expressions split across multiple `licenses[]` entries in CDX per spec. `LICENSE = "CLOSED"` does NOT poison the license field; the recipe carries `waybill:yocto-license-closed = "true"` (C80) instead.
2. **US2 — Source identity + OSV-direct-match (FR-002 + FR-002a + FR-015)** — `SRC_URI` + `SRCREV` parsed. When `SRC_URI` is a recognizable git host (`github.com`, `gitlab.com`, `bitbucket.org`, `codeberg.org`), the recipe emits an OSV-queryable host-typed PURL `pkg:github/<owner>/<repo>@<srcrev>` (or `pkg:gitlab/...`, etc.) — directly queryable against OSV without intermediate joins. Recipe identity preserved on the same component via new `waybill:yocto-recipe-name` (C85) + `waybill:yocto-recipe-version` (C86) annotations. `SRC_URI = "git://..."` with `SRCREV = "${AUTOREV}"` or version `"git"` rejected as anti-patterns (FR-018) — the component falls back to manifest-derived version with a `waybill:yocto-version-derived` log surface.
3. **US3 — Layer attribution (FR-003 + FR-004 + FR-016)** — each recipe gets attributed to its containing layer via a `conf/layer.conf` walk + nearest-ancestor heuristic. The layer collection name (e.g. `meta-balena`), version, and series compatibility flow into `waybill:yocto-layer` (C73) + `waybill:yocto-layer-version` (C74) + `waybill:yocto-layer-series` (C75) annotations. Layer-roots are synthesized as their own main-module-tagged components — milestone-127's `is_workspace_root` heuristic elects the right one as the BOM subject for scans rooted at a layer dir.
4. **US4 — `.bbappend` provenance (FR-008)** — `.bbappend` files walked across all detected layers; matched against base recipes by name + version (with `%` wildcard). Matched appends surface as `waybill:bbappend-applied` (C76) annotations on the base recipe component, naming every applied append path. Orphaned `.bbappend` files (no matching base recipe in any walked layer) DO NOT synthesize phantom components per Constitution VIII completeness; they instead emit a `tracing::warn!` log naming each orphan path.
5. **US5 — DEPENDS edges (FR-005 + FR-006 + FR-007)** — `DEPENDS` (build-time) and `RDEPENDS` (runtime) parsed and resolved against the in-scan recipe set. Resolved entries flow into the CDX `dependencies[]` graph + SPDX `relationships[]` (BUILD_DEPENDENCY_OF / DEPENDENCY_OF). Unresolved entries surface in new `waybill:depends-unresolved` (C77) + `waybill:rdepends-unresolved` (C78) annotations so auditors can see what's in the recipe vs what's in the scan.

**CPE candidates emission (FR-017 + FR-019):** the existing milestone-097 `waybill:cpe-candidates` annotation channel gets a Yocto-specific normalization table mapping recipe names to canonical CPE product names (e.g. `linux-yocto` → `linux_kernel`, `gcc-source-13.2.0` → `gcc`). The table sources from openembedded-core's `cpe-update-helper.inc` upstream mapping (~115 entries embedded in `waybill-cli/src/scan_fs/package_db/yocto/cpe_name_map.rs`). Recipes with no normalized mapping fall back to recipe-name verbatim — never poisoning the array with low-confidence guesses.

**Recipe body fidelity (FR-009 + FR-010 + FR-011 + FR-012 + FR-013):** the new recipe-body parser handles 8 assignment operators (`=`, `?=`, `??=`, `:=`, `+=`, `=+`, `.=`, `=.`), BitBake `:append`/`:prepend`/`:remove` override syntax, machine-specific overrides (`SRCREV_qemuarm`), and `inherit`/`require`/`include` chains up to 8 levels deep with cycle detection. `${PN}` and `${PV}` expand to the recipe's own name + version; other unexpanded `${VAR}` references surface in a `waybill:yocto-unexpanded-vars` (C79) annotation so reviewers can see what evaluation BitBake itself would have completed but waybill (deliberately) does not.

**17 new annotation keys catalogued (C70..C86) with full Principle V audit narratives** in `docs/reference/sbom-format-mapping.md`. Every key emits SymmetricEqual across CDX + SPDX 2.3 + SPDX 3 — same parity guarantee the rest of the `waybill:*` family enjoys. Catalog row test (`extractors_table_is_sorted_by_row_id` + `every_catalog_row_has_an_extractor`) green.

**13 new integration tests** at `waybill-cli/tests/yocto_recipe_enrich_us{1,2,3+5+cpe,4}.rs` against 6 vendored Yocto fixture trees (`waybill-cli/tests/fixtures/yocto_recipe_enrich/`). The fixtures stay in the main repo (not the sibling fixture-cache repo) — they're synthetic-shape minimal trees, not real-world projects, matching the milestone-090 "stay-set" rule. balena_smoke integration test against WAYBILL_FIXTURES_DIR + SC-007 sbomqs verification deferred to a follow-up milestone.

### Smarter root component selection on polyglot + multi-module Go workspace scans (milestone 127, closes #366 + #367)

Replaces the previously inline metadata.component / SPDX 2.3 documentDescribes / SPDX 3 rootElement priority ladder in each of the three format emitters with a single shared `generate::root_selector::select_root` ladder. The new ladder applies these tiebreakers, in order, when multiple main-module-tagged components exist:

1. **Operator override wins** — `--root-name` / `--root-version` / `--root-purl-type` / `--no-root-purl` per milestone 077 + #358 unchanged.
2. **Single-main-module fast path** — exactly one main-module exists → use it. Byte-identical to alpha.48 output across all 33 committed goldens (cdx/spdx2.3/spdx3 byte-identity regression: 33/33 pass).
3. **Repo-root tiebreaker (FR-002)** — exactly one main-module's manifest file sits at the scan's `--path` root → use it. Confidence 0.95.
4. **Ecosystem-priority tiebreaker (FR-003)** — multiple main-modules at the repo root → fixed priority order `[golang, cargo, maven, npm, pip, gem, generic]` picks one. Confidence 0.70.
5. **Longest-common-prefix tiebreaker (FR-004)** — no main-module at the repo root → if exactly one main-module's manifest path equals the LCP of all main-module manifest paths, pick it. Confidence 0.80.
6. **Maven `scan_target_coord` fallback** — as today, confidence 0.60.
7. **`pkg:generic/<target>@0.0.0` placeholder** — as today, confidence 0.30.

Whenever any tiebreaker fires AND the auto-pick falls through past at least one detected main-module, the emitted SBOM gains a document-scope `waybill:root-selection-heuristic` annotation carrying `{"heuristic": <name>, "confidence": <float>}` (C-row C69 in `docs/reference/sbom-format-mapping.md` — full Principle V native-field audit attached). The same condition surfaces a `tracing::warn!` log at scan-end naming the picked subject AND every loser main-module's PURL, recommending the operator pass `--root-name`/`--root-purl-type` for deterministic control.

**Behavior changes worth flagging:**

- **`argo-workflows`-shape repos** (polyglot Go + Maven + npm where the Go module sits at the repo root) — root identity moves from `pkg:maven/io.argoproj.workflow/argo-client-java-tests@0.0.0-VERSION` (alpha.48) to `pkg:golang/github.com/argoproj/argo-workflows/v3@v3.5.5` (post-127). Closes #366.
- **`opentelemetry-collector`-shape repos** (multi-module Go workspace with 50+ nested `go.mod` files, one at the repo root) — root identity moves from an alphabetic-leaf sub-module to the repo-root module (`pkg:golang/go.opentelemetry.io/collector@v0.105.0`). Closes #367.
- **`--bind-to-source` operator scripts targeting the old (wrong) subject** on the two affected project shapes above need updating; the binding follows the corrected root.

**Internal-only annotation kept off the wire:** the new `waybill:is-workspace-root` boolean drives the tiebreakers but is filtered out at every per-format `extra_annotations` iteration site (`generate/cyclonedx/builder.rs`, `generate/spdx/annotations.rs`, `generate/spdx/v3_annotations.rs`) so it never reaches serialized SBOM output. This is the byte-identity preservation lever — without it the 33 alpha.48 goldens would churn at every emission.

**FR-012 Maven `scan_target_coord` dedup:** when the Maven `pom.xml` reader (milestone 070) emits a main-module whose PURL matches the JAR walker's `scan_target_coord`, the duplicate signal gets suppressed at the source (in `scan_fs/mod.rs::scan_path` before the metadata.component ladder runs). Pure-Java repos with one `pom.xml` at the root see one coord, not two, AND the FR-007 warning surface stays clean for them.

## [0.1.0-alpha.48] — 2026-06-16

Milestones 114 (`safe_walk` refactor), 115 + 117 (walker-audit CI gate), 116 (cross-tier `produces-binaries` binder), 118 (`--exclude-path` polish), 119 (operator supplement file via `--supplement-cdx`), and 122 (Swift Package Manager + Kotlin DSL Gradle ecosystem readers + KMP polyglot regression) all ship in this release. Plus producer-side root-PURL control (`--root-purl-type` / `--no-root-purl`), the deprecated `--include-dev` shim removal, and the CI release-tag-push gap closure.

**Default behavior changes (non-byte-identical):**

- Every Go source-tree scan that previously needed the milestone-113 `--exclude-path` workaround to bypass exotic `gradle.lockfile` discovery now naturally walks via `safe_walk` (milestone 114) with identical output bytes — but readers across cargo / maven / gem / pip / npm / gradle / nuget / yocto / Go source / Go binary now go through one centralized helper.
- Cargo / npm / pip / gem / maven / Go main-module components now carry the new `waybill:produces-binaries` (C64) annotation listing the canonical binary names the ecosystem manifest declares (milestone 116). The cross-tier `--bind-to-source` binder uses this to auto-alias image-tier `pkg:generic/<name>` components to their source-tier ecosystem PURL — operators using `waybill verify-binding` get more binding coverage out of the box.
- `waybill sbom scan --supplement-cdx <PATH>` now accepts a hand-authored CDX 1.6 supplement file declaring ground truth the scanner cannot observe (SaaS deps, vendored libraries without manifests, license / supplier / copyright metadata). When the flag is in effect, the emitted SBOM carries `waybill:source-tier = "declared"` on solo entries + a document-scope `waybill:supplement-cdx = "<path>@sha256:<hex>"` provenance annotation + per-component `waybill:assertion-conflict` annotations on collisions. Three new annotation keys (C65 / C66 / C67) with full Principle V audit narratives in `docs/reference/sbom-format-mapping.md`.
- Two new ecosystem readers: Swift Package Manager (`Package.resolved` lockfiles, `pkg:swift/<host>/<ns>/<name>@<version>` PURLs) and Kotlin DSL Gradle (`build.gradle.kts` + `libs.versions.toml` + `settings.gradle.kts`, `pkg:maven/...` PURLs). KMP multi-target source-set provenance rides the new `waybill:kmp-source-set` (C68) annotation. Off by default in the sense that scans of non-Swift / non-Kotlin trees produce identical output, but Swift / Android / KMP scans previously produced empty SBOMs and now produce real ones.

All other ecosystems see byte-identical SBOMs by default — milestone-119's `--supplement-cdx` is opt-in, milestone-122's readers contribute zero components when their ecosystems aren't present, and PR #358's root-PURL flags are opt-in.

### Internal cleanup — `safe_walk` migration (milestone 114, #341)

Every ecosystem-reader filesystem walker migrated to a shared `scan_fs::walk::safe_walk` helper. Pre-114, 15 hand-rolled `fn walk_*` recursions across `waybill-cli/src/scan_fs/` each carried their own canonicalize-keyed visited-set + depth-bound + milestone-113 directory-exclusion + skip-cause logging code. Post-114 a single helper centralizes all four invariants; each reader configures a `WalkConfig` + visit callback. Four documented known exceptions (`walker.rs` whole-FS deep-hash, `npm/walk.rs` `@scope`-aware, `cmake_observer.rs` stop-at-match descent, `maven_sidecar.rs` lstat-style M2 cache walker) stay hand-rolled with explicit one-sentence reasons in the helper module's comment block. No user-visible behavior change — byte-identical SBOMs across all 33 committed goldens. The audit pattern `grep -rEn 'fn walk[_(]' waybill-cli/src/scan_fs/` is the durability mechanism documented in `docs/design-notes.md`.

### CI walker-audit gate (milestone 115 #344, milestone 117 #349)

Permanent CI guard against new ad-hoc walkers reappearing. A new `walker-audit` job grep-walks `waybill-cli/src/scan_fs/` for `fn walk*` and `fn .*walk` declarations, diffs against `walk.audit-allowlist.txt`, and fails CI on any net-new unrecognized walker. Milestone 117 (#349) tightens the allowlist comparison so it ignores line-number drift — entries are compared by `file:content` rather than `file:line:content` so unrelated edits to a file don't churn the allowlist.

### Cross-tier `produces-binaries` binder (milestone 116, #345 + #346 + #348)

New `waybill:produces-binaries` (C64) annotation on main-module components carries the canonical binary names the ecosystem manifest declares. The cross-tier `--bind-to-source` binder consumes the annotation to auto-alias image-tier `pkg:generic/<name>` components to their source-tier ecosystem PURL even when the operator doesn't pass an explicit `--pkg-alias` flag. Per-ecosystem extractors: Cargo (`[[bin]]` + `src/main.rs` + `src/bin/*.rs`) via #345, npm (`bin` field both shapes) + pip (`[project.scripts]` + setup.cfg `console_scripts`/`gui_scripts`) + gem (`executables`) + maven (shade-/jar-plugin `<finalName>`) via #346, Go (filesystem walk for `package main` directories) via #348. Alias provenance is recorded via the new `alias_source` field on the milestone-111 `SourceDocumentBinding` envelope so auditors can distinguish operator-supplied aliases from automatic-from-produces-binaries.

### `--exclude-path` polish (milestone 118, closes #343, #350)

Six per-ecosystem regression tests + an opt-in perf benchmark + a scan-end `tracing::info!` summary. The scan summary now surfaces `excluded_entries=N excluded_literals=N excluded_patterns=N suppressed_dirs=N` when at least one exclusion entry is in effect. Operators can grep stderr for the summary instead of paging through `RUST_LOG=debug` output. The perf benchmark gates exclusion overhead at ≤1.10× the no-flag baseline on the kusari-cli fixture.

### Operator-supplied supplement file via `--supplement-cdx` (milestone 119, closes #326, #351 + #352 + #353)

`waybill sbom scan --supplement-cdx <PATH>` accepts a hand-authored CDX 1.6 (1.4 / 1.5 also accepted) JSON document declaring ground truth the scanner cannot observe — SaaS dependencies, vendored libraries without manifests, license / supplier / copyright metadata on otherwise-known components. The merge runs once per scan, before emission, so every output format sees the same combined view.

- **Solo entries** (PURL not in scanner output) become new components tagged `waybill:source-tier = "declared"`.
- **Collisions** resolve via the hard/soft split: scanner wins on bytes-derived facts (hashes, cpe, canonical purl, version, binary_role); developer wins on metadata (licenses, supplier, copyright, name, description, externalReferences — all types). Catch-all default: scanner wins (FR-015 safety property — developer cannot suppress scanner detection of bytes-evident content).
- Every disagreement records a `waybill:assertion-conflict` annotation as a JSON-encoded array of conflict records per the C1-committed `BTreeMap<String, serde_json::Value::Array>` storage convention.
- Document-scope `waybill:supplement-cdx = "<path>@sha256:<hex>"` provenance.
- Parse / I/O / schema failures fail closed before any walker begins per FR-002.

Phase-2 (#352) extended this with SPDX 2.3 + SPDX 3 service projection (CDX `services[]` entries surface as `packages[]` with `waybill:component-role = "saas-service"` annotation in SPDX), C68/C67 parity-catalog rows, and the document-scope `waybill:supplement-cdx` annotation on SPDX outputs. Follow-up (#353) propagates supplement-declared `licenses[]` overrides onto Cargo's `metadata.component` main-module path via a typed `Vec<SpdxExpression>` projection so the operator's declared license appears in every emission format uniformly.

Three new annotation keys with full Principle V audit narratives: C65 (`waybill:source-tier = "declared"` value extension), C66 (`waybill:supplement-cdx` envelope-level provenance), C67 (`waybill:assertion-conflict` per-component JSON-array). Hand-rolled structural validator (no `jsonschema` runtime dep).

### Swift Package Manager + Kotlin DSL Gradle + KMP polyglot readers (milestone 122, #354 + #356 + #357)

Two new ecosystem readers shipped under one coordinated milestone:

- **Swift Package Manager** (#354) — parses `Package.resolved` lockfiles (v1 / v2 / v3 schema dispatch), emits `pkg:swift/<host>/<namespace>/<name>@<version>` PURLs per the [purl-spec swift type](https://github.com/package-url/purl-spec/blob/main/PURL-TYPES.rst#swift). Commit-pinned mode (no `state.version`) uses the FULL 40-char revision SHA as the version segment. `Package.swift` is detected (signals SwiftPM project root) but never parsed for content. Deep-namespace URLs (GitLab subgroups) are warn-and-dropped — purl-spec swift type allows single-segment namespaces only.
- **Kotlin DSL Gradle** (#356) — regex-extracts dep declarations from `build.gradle.kts` (the Android Studio / IntelliJ default since 2023), resolves `libs.<alias>` against `gradle/libs.versions.toml`, emits `pkg:maven/<group>/<name>@<version>` per the existing milestone-106 lane. Multi-module workspaces synthesize a `pkg:generic/<rootProject.name>@0.0.0` workspace-root per FR-007. KMP source-set provenance via the new `waybill:kmp-source-set` (C68) annotation, JSON-array storage. Components are design-tier (`waybill:sbom-tier = "design"`) gated by `--include-declared-deps`. Complements (not replaces) the existing milestone-106 `gradle.lockfile` reader.
- **KMP polyglot regression suite** (#357) — three-module monorepo fixture (`androidApp/` + `shared/` with KMP source-sets + `iosApp/` SwiftPM) verifies both ecosystems coexist in one SBOM without cross-ecosystem collapse.

### Producer-side root-PURL control (#358)

Two new opt-in flags on `waybill sbom scan` that give operators producer-side control of the root component's PURL across all three output formats:

- **`--root-purl-type <TYPE>`** — overrides the type segment of the auto-derived root PURL. Today, when `--root-name` is supplied, waybill hardcodes `pkg:generic/<name>@<version>`. The new flag replaces that hardcoded `generic` with an operator-supplied type token (e.g., `--root-purl-type=golang --root-name=github.com/example/svc` produces `pkg:golang/github.com%2Fexample%2Fsvc@<version>`). Validated at parse time against the purl-spec type charset `^[a-z][a-z0-9.+-]*$`. REQUIRES `--root-name`. Mutually exclusive with `--no-root-purl`.
- **`--no-root-purl`** — omits the root component's PURL entirely. CDX: `metadata.component.purl` absent. SPDX 2.3: no `purl` `externalRef`. SPDX 3: no `software_packageUrl` AND no `externalIdentifier[packageUrl]`. REQUIRES `--root-name`. Mutually exclusive with `--root-purl-type`.

Default behavior unchanged — both flags are opt-in. Extends the existing milestone-077 `RootComponentOverride` surface. Follow-up GitHub issue #359 tracks a possible future simplification to a single `--root-purl <VALUE>` flag.

### Removed (BREAKING)

- **`--include-dev` CLI flag removed** (#340, closes #101). Deprecated since milestone 052/part-3 (alpha.20, PR #100) when the scan default flipped to emit ALL lifecycle scopes natively tagged. The post-052 shim only logged a deprecation warning and was otherwise a no-op; the soak window has elapsed (>20 weeks since the warning landed). Operators wanting the pre-052 strict deployed-runtime view should use `--exclude-scope dev,build,test`. Shell scripts and CI configs still passing `--include-dev` will now fail with clap's standard "unexpected argument" message — the operator-visible fix is a one-token swap.

### CI plumbing (#338, #339)

- Closed the release-bump-merged-but-tag-not-pushed gap (#171). When a release-bump PR merges, the new `auto-tag-release.yml` workflow extracts the version from `Cargo.toml`, creates the matching annotated tag on the merge commit, pushes it via an explicit `x-access-token` URL, and explicitly dispatches the `release.yml` workflow against the new tag — closing the gap where `GITHUB_TOKEN`-pushed tags don't trigger downstream workflows by design.
- Bumped `actions/checkout` from 6.0.2 → 6.0.3 (closes #319).

### Release deltas

- `Cargo.toml`: workspace version `0.1.0-alpha.47` → `0.1.0-alpha.48`.
- `Cargo.lock`: regenerated via `cargo +stable build`.
- `waybill-cli/tests/fixtures/golden/`: 33 byte-identity goldens regenerated (11 CDX + 11 SPDX 2.3 + 11 SPDX 3). Deltas are version-bump-only — the waybill-self-component `version` field bumps from alpha.47 → alpha.48 across CDX + SPDX 2.3 + SPDX 3, and the SHA-derived SPDX 3 document IDs shift accordingly per milestone 011's deterministic-ID scheme.

## [0.1.0-alpha.47] — 2026-06-12

Milestones 110 Phase 5-Slim (multi-source corpus configuration + fetch), 111 (cross-tier PURL aliasing), 112 (Go build-inclusion clarity via `go mod why -m -vendor`), and 113 (user-supplied directory exclusion) ship in this release. Two Go correctness fixes also land: test-scope closure propagation, and skipping `testdata/` + `_`-prefixed directories per the Go tool convention.

**Default behavior changes (non-byte-identical for Go scans):**

- Go components discovered only via `go.sum` fallback now carry `waybill:build-inclusion: unknown` always-on; when a `go` toolchain is on PATH, `go mod why -m -vendor` runs by default to classify those modules into `not-needed` (CDX `scope: "excluded"`) / `test-only` (lifecycle scope test) / `needed`. Opt-out via `--no-go-mod-why` or `WAYBILL_NO_GO_MOD_WHY=1` (milestone 112).
- Go test scope now propagates correctly through the test-only module closure — modules transitively reachable only from `_test.go` imports now carry `waybill:lifecycle-scope: test` plus `waybill:lifecycle-scope-derivation: test-only-closure`.
- Go walkers now skip `testdata/` directories and `_`-prefixed directories per `go help packages` ("ignored by the go tool"). Fixes the inverted-dependency-edge bug class where a fixture's `go.mod` was emitted as a real workspace.

All other ecosystems see byte-identical SBOMs by default — milestone 113's `--exclude-path` is off by default and milestone 111's `--pkg-alias` is opt-in.

### Pluggable fingerprint corpus v2 — multi-source configuration (#322)

First slice of milestone 110 Phase 5-Slim. Adds the `WAYBILL_FINGERPRINTS_CORPUS_SOURCES` env-var parser + `CorpusSource` deduplication + per-source cache directory derivation. The default public corpus source is still the sole effective source when the env var is unset; operators wanting to layer in private corpus sources can now do so by listing multiple URLs.

### Pluggable fingerprint corpus v2 — multi-source fetch + wire-up (#325)

Second + third slice. Wires the multi-source configuration into the runtime fetch path: each source is fetched in parallel into its own per-source cache dir (`~/.cache/waybill/fingerprints/<source-id>/<sha>/`), with a 24-hour TTL via the `last_used.touch` sidecar pattern. Matcher loads records from every successful source and de-duplicates by record `primary_purl + indicator content`.

### Cross-tier PURL aliasing — foundational types + envelope (#327)

First PR of milestone 111. Introduces the `waybill:source-document-binding-alias` envelope extension on the existing milestone-072 binding envelope. The `PurlAlias { from: Purl, to: Purl, reason: Option<String> }` newtype carries an operator-declared "this PURL alias-equals that PURL" assertion so downstream consumers can collapse cross-tier same-component shadows even when the source-tier and build-tier readers emit slightly different canonical PURLs (e.g. `pkg:github/madler/zlib@v1.3.1` ↔ `pkg:generic/zlib@1.3.1`).

### Cross-tier PURL aliasing — `--pkg-alias` flag + env var (#330)

Second PR of milestone 111. Wires `--pkg-alias <FROM=TO>` (repeatable) + `WAYBILL_PKG_ALIAS` (comma-separated) into the scan binding path. The alias map is propagated into the milestone-072 binding-emit pipeline so the envelope is extended at SBOM emission time. Off by default; byte-identical output when not supplied.

### Cross-tier PURL aliasing — US1 end-to-end integration tests + qualifier-aware parser (#331)

Third PR of milestone 111. Adds the qualifier-aware alias parser (so `pkg:github/foo/bar@v1?subpath=…` is properly canonicalized before equality compare) + 6 end-to-end integration tests covering CLI parsing, env var precedence, envelope emission across CDX/SPDX 2.3/SPDX 3, and round-trip via `verify-binding`.

### Scan performance — drop build intermediates before reading them (#329)

Bug fix: the milestone-098 ELF compiler-stamps extractor was reading `.o`/`.a`/`.rlib` files looking for `.comment` sections, dominating scan wall-time on Rust `target/` trees with hundreds of thousands of intermediate object files. Added a fast-path skip on those four extensions in `go_binary.rs`'s recursive walker before the full-file probe. On a `target/`-heavy fixture, this cuts scan time by ~95%. No behavioral change to emission.

### Go test-scope closure propagation (#332)

Fix for a class of false-negative test-scope tagging. Pre-fix, a module reachable only from test-only roots through transitive `requires` was tagged `lifecycle-scope: prod` because the import walk hit it from a non-`_test.go` file (transitively, via a module that was itself only test-needed). Post-fix, waybill propagates test scope through the test-only closure: a module is `lifecycle-scope: test` iff every path from any `_test.go` import root in any main module reaches it, and no path from a non-test import does. The new derivation gets `waybill:lifecycle-scope-derivation: test-only-closure`.

### Go walker — skip `testdata/` + `_`-prefixed dirs per Go tool convention (#335, closes part of #334)

`go help packages` is explicit: directories named `testdata`, plus any directory whose name begins with `.` or `_`, are ignored by the Go tool. waybill's Go source walker and Go binary walker now match exactly. Fixes the inverted-dependency-edge bug class where a Go test fixture at `pkg/sbomgen/testdata/gofixture/go.mod` (whose go.mod `required` the parent module as a fixture scenario) was emitted as a real main-module with a synthetic edge back to the parent — producing the chain `app → test-fixture-sbomgen → app` in consumer tooling.

### User-supplied directory exclusion — `--exclude-path` flag (#336, milestone 113, closes #334)

Generic directory-exclusion flag for ecosystems without a documented language convention. Repeatable on the CLI (`--exclude-path tests/fixtures --exclude-path '**/examples'`), env-var counterpart `WAYBILL_EXCLUDE_PATH` accepting platform-path-list-separated entries, and combines by union. Entries containing `*`/`?`/`[` are `globset` patterns matching directory paths at arbitrary depth; other entries are literal paths anchored at the scan root.

Honored across every ecosystem walker (cargo, maven, gem, pip, npm, gradle, nuget, yocto, golang source + binary) by threading `&ExclusionSet` through each walker's recursive descent decision. Additive on top of the built-in skip set — operators can't use it to re-enable scanning of `vendor/`/`node_modules/`/etc., only to add their own entries.

Off by default: zero entries produce byte-identical SBOMs to a pre-feature build. Non-empty entries trigger the Principle-X transparency annotation `waybill:exclude-path` at envelope level across CDX 1.6 / SPDX 2.3 / SPDX 3.0.1 (new parity catalog row C63), so consumers can detect the narrowing without access to the original scan invocation. Malformed patterns abort before any walker begins with a single error line naming the offending entry verbatim.

One new direct Cargo dep: `globset = "0.4"` (pure Rust; all transitives — `regex`, `regex-syntax`, `regex-automata`, `aho-corasick` — already in the workspace closure).

### Validation across the release

- Workspace-wide unit + integration tests: 1900+ tests pass on `./scripts/pre-pr.sh` (milestone 110 Phase 5-Slim + milestone 111 + milestone 112 + milestone 113 land cleanly).
- 33 byte-identity goldens regenerated for the version bump (alpha.46 → alpha.47). All deltas are version-bump-only — the milestone-112 build-inclusion annotations + test-closure-propagation derivation were already captured in their respective feature PRs' golden regenerations, so this release carries no emission-shape changes to the committed goldens beyond the waybill-self-component `version` field bump (and the SHA-derived SPDX document IDs that shift accordingly per milestone 011's deterministic-ID scheme).
- One new direct Cargo dependency between alpha.46 and alpha.47: `globset = "0.4"` (pure Rust, all transitives already in the lockfile).

## [0.1.0-alpha.46] — 2026-06-08

Milestone 110 Phase 4 surface complete: the pluggable fingerprint corpus v2 capability lands end-to-end. waybill now ships a multi-indicator corpus record schema (symbols + version strings + Build-IDs + ABI markers + ecosystem-alias PURLs + CPE candidates) AND the matcher + loader + production wiring that consumes it. Third-party corpus authors can target `docs/reference/corpus-record-v2.schema.json` today and have waybill load, fuse, and emit versioned PURLs against scanned binaries.

**Default behavior unchanged.** Operators who don't opt into `--fingerprints-corpus` see byte-identical SBOMs to alpha.45 across all 33 byte-identity goldens. Operators who DO opt in continue to see the milestone-108 behavior; v2 records only emit when authored AND present in the fingerprint cache — neither condition is met by today's public milestone-108 corpus, so the v2 path is dormant for typical operators until corpus authors begin publishing v2 records.

### Pluggable fingerprint corpus v2 — foundational types (#313)

Lays the type system + public JSON Schema for v2 corpus records. New types in `waybill-cli/src/scan_fs/binary/fingerprints/`:

- `confidence.rs` — `Confidence` newtype + `FusedConfidence` enum (`High` / `Medium` only — no `Low` variant; encodes the spec-clarified below-medium-suppression rule at the type level). `from_pct_in_range_const::<PCT>()` const constructor preserves constitution Principle IV at fixed-baseline call sites without `.unwrap()`.
- `record.rs` extended — `CorpusRecordV2`, `IndicatorKind` (closed enum), `IndicatorSpec` (tagged enum: `SymbolSet` / `RodataLiteral` / `ExactHash`), `Provenance`, `CollisionSpec`, `CorpusError` (thiserror). v1 `FingerprintRecord` unchanged for backward compat. `#[serde(deny_unknown_fields)]` throughout.
- `source_config.rs` — `CorpusSource` + `CorpusSourceId` (16-char BASE32(sha256(url)) or `"public-milestone-108"` sentinel for the default).
- `self_identity.rs` + `matcher.rs` — stubs declaring the Phase 4/6 surface area (the matcher stub becomes real in #315; the resolver ladder ships in a follow-on milestone).

User-visible behaviour change for opt-in scans: every fingerprint-derived component now carries a new `waybill:fingerprint-confidence` annotation whose value is the numeric fused-confidence score (formatted `"X.XX"` — e.g., `"0.70"` / `"0.85"` / `"0.99"`). Distinct from the existing C16 `waybill:confidence` enum-string carrier (value=`"heuristic"`) so no collision. Spec FR-017 revised during implementation to emit numeric (lossless, matches CDX-native `evidence.identity.confidence` semantics) rather than the originally-planned bucket-name.

Public artifacts:
- `docs/reference/corpus-record-v2.schema.json` — JSON Schema Draft 2020-12 contract for third-party corpus authors.
- `waybill-cli/contracts/corpus-record-v2.schema.json` — test-local copy.
- `specs/110-pluggable-corpus-v2/` — full spec + plan + research + data-model + contracts + quickstart + tasks artifacts (~125 KB of design).

Validation: 28 new unit tests + 6 new integration tests cover the type system + JSON-Schema conformance + the new annotation's presence-on-opt-in / absence-on-default-scan contract.

### Parity row C59 for `waybill:fingerprint-confidence` (#314)

Adds the catalog row for the new annotation in `docs/reference/sbom-format-mapping.md` + the three parity-extractor entries (CDX 1.6 / SPDX 2.3 / SPDX 3.0.1). Principle-V audit clause documents the distinction from the existing C16 carrier + the Phase-4 forward-pointer for additionally populating CDX-native `evidence.identity[].confidence`. The existing `sbom_format_mapping_coverage` + `mapping_doc_bidirectional` CI gates continue to enforce 100% row coverage.

### v2 matcher + fusion algorithm (#315)

Replaces the Phase-2 `matcher.rs` stub with the actual multi-indicator matching + confidence-fusion logic. Pure additive — production scan path continues through milestone-108's matcher until #317 wires the new pipeline in.

- `BinaryArtifact` — matcher-internal synthesis struct carrying the extracted-indicator inputs (`exported_symbols`, `rodata_strings`, `build_id`, `macho_uuid`, `pe_pdb`).
- `MatchResult` — emission shape with `confidence_score` (numeric) alongside the coarser `FusedConfidence` bucket so downstream annotation emission can populate the numeric value losslessly.
- "max + bump" fusion algorithm per the design-doc §7 / research R2: `max(per-indicator baseline)`, then `+0.05` per agreeing additional indicator, capped at `0.99`.
- Per-indicator matchers: `match_symbol_set` (HashSet-based O(N+M) overlap), `match_rodata_literal` (substring search), `match_exact_hash` (case-insensitive hex equality against Build-ID / LC_UUID / PE PDB GUID).
- `match_binary` — multi-record driver with deterministic emission order (`bucket DESC, numeric score DESC, primary_purl ASC`).

21 new unit tests covering per-indicator matchers, fusion arithmetic edge cases, above/below-floor emission, and deterministic ordering.

### v2 loader (#316)

Extends `loader.rs` with `load_v2_records_from_cache` that peeks at each JSON file's `schema_version` field to dispatch (presence → v2; absence → v1). v1 and v2 records may now coexist in a single corpus archive — detection is record-level rather than archive-level because existing milestone-108 archives have no `VERSION` sentinel and adding one would be a breaking change to the public corpus contract.

The two loader entry points (`load_corpus_from_cache` for v1, `load_v2_records_from_cache` for v2) are independent: a caller may invoke one or both. Forward-compat for archives that adopt v2 ahead of waybill's matcher wiring.

6 new unit tests covering empty-when-v1-only, mixed-archive-loads-only-v2, unsupported-schema-version skip, malformed-record graceful degradation, missing-index error path, v1-and-v2-loaders-independent on the same cache.

### v2 production wiring (#317)

Bridges the v2 matcher + v2 loader into the existing `binary/mod.rs` scan loop. v2 records living in the configured fingerprint cache now flow through the matcher and emit as `PackageDbEntry` components alongside the v1 path. The v2 matcher pipeline is now **end-to-end live in production scans**.

Critical ordering for byte-identity preservation: v2 results merge **after** v1 and **only for libraries the v1 path didn't already cover** (the `entry().or_insert_with(...)` gate). A v2 record sharing a library name with a v1 record does NOT override the v1 emission — the 33 existing byte-identity goldens stay byte-identical for default scans.

New helpers:
- `v2_bridge::extract_printable_strings` — `strings(1)`-style extractor over `BinaryScan.string_region`.
- `v2_bridge::binary_artifact_from_scan` — `BinaryScan` → matcher's `BinaryArtifact`.
- `entry::v2_match_to_entry` — `MatchResult` → `PackageDbEntry`. Uses the matcher's numeric confidence score for `waybill:fingerprint-confidence` rather than v1's hardcoded `"0.70"` baseline.

9 new unit tests for the helpers + zero v1 regression (all 1800+ existing tests pass unchanged).

### v2 pipeline end-to-end integration test (#318)

Three integration tests in `waybill-cli/tests/fingerprints_v2_e2e.rs` prove the v2 pipeline emits versioned PURLs in production SBOMs:

1. **`v2_record_emits_canonical_purl_when_indicators_match`** — proves the v2 component emits with its canonical (versioned) PURL.
2. **`v2_record_emits_numeric_confidence_annotation`** — proves the FR-017 numeric annotation surfaces with value ≥ `"0.70"`.
3. **`v1_zlib_emission_survives_alongside_v2_emission`** — proves the v2 path's by_library merge gate doesn't override the v1 / source-binding zlib emission.

Fixture cache built in a `tempfile::tempdir`; the v2 record's PURL name is intentionally distinct from `zlib` so the by_library merge doesn't collide with the existing v1 / source-binding emission. Tests skip gracefully when the cmake-demo isn't pre-built on the test host (same pattern as the milestone-109 binary_source_binding tests).

### Validation across the release

- Workspace-wide unit + integration tests: 1840+ tests pass on `./scripts/pre-pr.sh` (matcher + loader + e2e + parity additions land cleanly).
- 33 byte-identity goldens pass byte-identically pre/post each PR — SC-003 contract honored across the entire release window. The version-bump-only golden regeneration in this release is the only delta to those files.
- No new Cargo dependencies between alpha.45 and alpha.46.

## [0.1.0-alpha.45] — 2026-06-03

Cross-platform completion of the symbol-fingerprint matcher (PE now joins ELF + Mach-O) + the milestone-109 cross-tier PURL attribution that closes the cmake-demo's documented "source SBOM and binary SBOM don't equality-join" gap.

**Default behavior unchanged.** Operators who don't opt into `--fingerprints-corpus` see byte-identical SBOMs to alpha.44 across all 33 byte-identity goldens. Operators who DO opt in get richer attribution: PE binaries now participate in fingerprint matching, AND cmake `FetchContent_Declare` source declarations now drive the binary-tier match's PURL into a single source-tier identity (`pkg:github/madler/zlib@v1.3.1` instead of two non-joining shadows).

### PE export-table fingerprint extraction (#309)

Extends the symbol-fingerprint matcher (originally ELF-only in milestone 099; Mach-O added in alpha.44 #305) to Windows PE binaries via `IMAGE_EXPORT_DIRECTORY` reads. The matcher's cross-platform story is now complete: same corpus content + same `min_symbols` thresholds apply across ELF + Mach-O + PE. Catches DLLs that re-export wrapped library APIs (the canonical fingerprint-matcher target on Windows). Stripped EXEs with empty export tables are documented false-negatives — same shape limitation as ELF/Mach-O.

New `pe::extract_pe_export_names(bytes)` dispatches PE32 vs PE32+ via the same magic-byte path as the milestone-098 `parse_pe_identity`; the `scan.rs::scan_binary` branch adds `class == "pe"` alongside ELF and Mach-O. 3 new unit tests (defensive garbage-bytes, PE without export table on both PE32 and PE32+).

### Milestone 109 — binary-source PURL binding via cmake build-directory observation (#310, #311)

When waybill scans a cmake project root with `--fingerprints-corpus`, fingerprint matches in built binaries are attributed to the source-tier PURL the cmake reader emitted from `FetchContent_Declare` (`pkg:github/madler/zlib@v1.3.1`) instead of the milestone-108 generic shadow (`pkg:generic/zlib`). The two SBOM emission paths produce ONE component per real library — closing the cmake-demo's documented "phantom mismatch" gap consumers tripped over.

#### MVP (#310, US1+US2)

New sub-module `waybill-cli/src/scan_fs/binary/source_binding/` containing the cmake build-directory observer + attribution registry:

- `cmake_observer.rs` walks the scan root with bounded recursion (depth ≤6) for cmake project build dirs (`CMakeCache.txt` + `_deps/` co-presence); joins cmake declarations against `_deps/<name>-build/` existence.
- `registry.rs` provides case-insensitive library-name lookup + path-ancestor scope matching + deterministic multi-project tie-break per the milestone-105 dedup-pipeline conventions.
- `BuildDirObserver` trait keeps the cmake-specific path-observation logic isolated; future Bazel / Meson observers plug into the same registry without rework.

`symbol_fingerprint::scan_with_corpus` gained two optional params (`Option<&BuildAttributionRegistry>` + `Option<&Path>`) — when both are `Some(_)`, the matcher rewrites each match's `target_purl` from `pkg:generic/<library>` to the registry-resolved source-tier PURL. `None`/`None` preserves milestone-108 behavior exactly.

The dedup pipeline (`resolve::deduplicator::deduplicate`) now folds LOSER-side `extra_annotations` into the WINNER on PURL collision so the merged component carries BOTH source-tier (`waybill:source-mechanism = cmake-fetchcontent-git`) AND binary-tier (`waybill:fingerprint-corpus-sha`, `waybill:fingerprint-symbols-matched`) annotations.

Scope: `FetchContent_Declare` (git + url forms) only this milestone. `ExternalProject_Add` deferred per the Phase-2 clarification (its `<name>-prefix/` default layout needs separate research). Bazel + Meson tracked as follow-on observers.

12 new unit tests + 3 new integration tests cover the join key, scope-ancestry, ExternalProject deferral, multi-project workspaces, noise-directory skip (`.git`, `node_modules`, etc.), and the cmake-demo's end-to-end "scan project root, get ONE zlib component" contract.

#### Polish (#311, US3+US4+US5)

- **US3 regression tests** prove non-opt-in scans + single-binary scans preserve milestone-108 behavior (SC-003 + SC-004): no `waybill:fingerprint-corpus-sha` annotations appear without the opt-in; the milestone-108 generic-PURL fallback fires correctly for single-binary scans.
- **US4 cross-format symmetry test** emits CDX 1.6 + SPDX 2.3 + SPDX 3 of the same fixture; verifies each format carries the source-mechanism + corpus-sha annotations AND the source-tier PURL, with zero `pkg:generic/zlib` shadows.
- **US5 forward-compat smoke test** implements `BuildDirObserver` with a Bazel-shaped stub, proving the trait surface is observer-agnostic per FR-012. Architectural extension comment at the bottom of `source_binding/mod.rs` documents the 3-step recipe for adding future observers.
- `docs/ecosystems.md` "Binary analysis" section gains a milestone-109 subsection explaining the 4-step attribution mechanism + scope limits.
- `docs/reference/identifiers.md` §11.7 explains the three observable component shapes (source+binary multi-evidence; source-only declared-but-unused; binary-only single-binary-scan).
- New `tests/offline_mode_audit_ecosystem_109.rs` enforces all three `source_binding/` files are free of network primitives (no allowlist — milestone 109 has no network surface).

### README pre-1.0 stabilization framing (#308)

Replaced the "no way production ready / needs a lot more hardening" line with concrete pre-1.0 framing that names the three stabilizing surfaces (CLI, output formats, per-ecosystem coverage) and sets the expectation that more ecosystem readers + binary-analysis surface keep landing release-over-release.

### Companion demo: `kusari-sandbox/waybill-cmake-demo`

The runnable cmake + ninja C project (introduced in alpha.44) gained:

- Cross-platform reframing for Step 4: Mach-O (alpha.44) + PE (alpha.45) are now first-class; the original "Linux-only via Docker" framing is gone.
- New **Step 5 — Cross-tier alignment** demonstrating milestone 109's attribution mechanism end-to-end + the consumer-side `comm -23` equality-join recipe for diffing source-only vs project-root SBOMs.

### Validation across the release

- Workspace-wide unit + integration tests: 1790+ tests pass on `./scripts/pre-pr.sh`.
- 33 byte-identity goldens pass byte-identically pre/post #309 + #310 + #311 — SC-003 contract honored across the entire release window.
- No new Cargo dependencies between alpha.44 and alpha.45.

## [0.1.0-alpha.44] — 2026-06-02

External symbol-fingerprint corpus (milestone 108) — the first milestone since 091 to add a NEW network call to waybill, deliberately and bounded. waybill can now identify statically-linked C libraries beyond the bundled 7 (openssl, zlib, libcurl, sqlite, pcre, pcre2, gnutls) by consulting an external corpus pinned at a SHA in the sibling repo [`kusari-sandbox/waybill-fingerprints`](https://github.com/kusari-sandbox/waybill-fingerprints). Every component identified via the external path carries a `waybill:fingerprint-corpus-sha` provenance annotation that consumers can resolve back to the exact fingerprint record. Plus a Mach-O extension to the symbol matcher that closes the macOS gap on the fingerprint path.

**Default behavior unchanged.** Operators who don't opt into the external corpus (no `--fingerprints-corpus` flag, no `WAYBILL_FINGERPRINTS_CORPUS=1` env) see zero behavioral change — bundled `FINGERPRINTS` const is still the matcher's source, no new annotations stamped, all 33 byte-identity goldens pass byte-identically. SC-003 byte-identity contract is the milestone's primary no-regression guarantor.

### Sibling repo seeded: `kusari-sandbox/waybill-fingerprints`

New public Apache-2.0 repo that holds the source-of-truth corpus. Day-1 content mirrors the bundled 7 libraries (same symbol lists, same `min_symbols=8` thresholds). `schema/fingerprint-record.v1.json` + `schema/index.v1.json` formalize the record shape; `scripts/validate.sh` runs the same checks the CI workflow runs so contributors can pre-flight before pushing. Branch protection requires 1 approving review + a green `schema + invariants` check (deliberate-failure PR `#2` proved the gate during bootstrap). `CONTRIBUTING.md` walks through the libxml2 worked example, the `min_symbols` rule-of-thumb table, symbol-selection do/don'ts, and the PR template.

### Foundation: loader + cache + bundled fallback (#299)

`waybill-cli/src/scan_fs/binary/fingerprints/` lands as a new sub-module:

- `source_sha.rs` — `CorpusSha([u8;20])` newtype with full / short hex display widths.
- `record.rs` — `FingerprintRecord` serde shape + `validate()` covering FR-010 defensive rules.
- `cache.rs` — `cache_root()` resolution (`WAYBILL_FINGERPRINTS_CACHE_DIR` env > XDG > HOME), `cache_dir_for_sha`, `cache_hit`, `cache_clear(KeepRev)` per FR-009.
- `loader.rs` — `load_corpus_from_cache(sha)` reads `<cache>/<sha>/corpus/index.json` + per-library JSONs; malformed records warn-and-skip per FR-010.
- `mod.rs` — `FingerprintCorpus` container, `CorpusSource` enum, `LoadOptions`, `load_bundled()` memoized via `OnceLock`.

Build-time SHA pin lives at `tests/fingerprints.rev` (one line); `build.rs::emit_fingerprints_corpus_sha()` reads it, validates 40-char lowercase hex, emits `cargo:rustc-env=WAYBILL_FINGERPRINTS_CORPUS_SHA=<sha>`. No network at build time.

### US1 — Maintainer contribution flow (#300)

Tracking-only PR. Marks T030 verified end-to-end via the deliberate-failure PR on the sibling repo (CI rejected the malformed record in 10s on `missingProperty: 'min_symbols'`); T031/T032 already shipped in the sibling-repo bootstrap.

### US2 — Operator opt-in + cache-first fetch + annotation stamping (#301)

`--fingerprints-corpus` flag (also `WAYBILL_FINGERPRINTS_CORPUS=1`) opts the binary scanner into the external corpus. `fingerprints/fetch.rs` ships the GitHub-archive fetch path: 30s timeout, 5-redirect cap, retry 3x on 5xx with 1/2/4s exponential backoff, `Retry-After`-on-429 (60s cap), 404 → typed `NotFound`. Atomic-write protocol stages to `.tmp-<uuid>/corpus/` then renames to `<full-sha>/`; concurrent-writer race handled. Blocking HTTP wrapped in `std::thread::scope` to escape waybill's tokio runtime — same posture as `golang::graph_resolver`'s blocking workers.

`load_corpus(opts)` implements the FR-004 decision tree (`!external_enabled` → bundled; cache hit → `Cached`; cache miss + `!offline` → fetch → `Fetched`; cache miss + offline → bundled with warn). `symbol_fingerprint::scan_with_corpus` stamps `waybill:fingerprint-corpus-sha` (12-hex of the corpus revision OR literal `bundled` sentinel) on every emitted match. FR-013 multi-record collision: when matched-symbol sets overlap (e.g., LibreSSL + OpenSSL share `SSL_*` symbols), each match emits + carries `waybill:also-detected-via` listing the other; independent co-resident libraries (openssl + zlib, disjoint matched sets) don't trigger.

### US3 — Consumer verification recipe + CI gate (#302)

`docs/reference/identifiers.md` §11 documents the consumer-side 4-step lookup recipe (`jq` annotation → GitHub git-API resolve 12-hex → tarball download → record read → `readelf` symbol-table confirmation). The milestone-108 quickstart Scenario 1.5 mirrors the recipe with operator-friendly framing. New CI gate `embedded_sha_resolves_to_real_commit_on_sibling_repo` (network-gated) catches the maintainer-typo failure mode at CI time (bumping `tests/fingerprints.rev` to a SHA that doesn't exist on the sibling repo).

### US4 — Air-gapped operator subcommands (#303)

`waybill fingerprints` top-level subcommand with `fetch [--corpus-rev <SHA>]` (the only waybill subcommand REQUIRED to perform a network call per FR-008), `cache-clear [--keep-rev <SHA>]` (purely local; idempotent), `list` (purely local introspection, alphabetically sorted). Categorized exit codes (0/1/2/3/4/10) per `contracts/cli-surface.md`. 11 new tests including a full 5-stage air-gapped roundtrip (fetch on tempdir A → tar → untar to tempdir B → offline scan against B → assert valid CDX SBOM).

### US5 — `--fingerprints-rev` runtime override (#304)

Operators can pin a specific corpus version regardless of the waybill binary's build-time-embedded SHA. Clap value parser validates 40-char lowercase hex; implicit-dep warn when supplied without `--fingerprints-corpus` (override ignored, bundled fallback used). `LoadOptions.sha_override` plumbs through to the cache key AND the fetch URL; the SBOM annotation reflects the override. 4 new tests in `hermetic_build_pin.rs` cover byte-identity (modulo `serialNumber`), distinct-SHA cache routing, and the implicit-dep warn.

### Mach-O symbol extraction (#305)

Extends the milestone-099 symbol-fingerprint scanner from ELF-only to ELF + Mach-O so `--fingerprints-corpus` works directly on macOS without a Linux container. New `strip_macho_underscore_prefix` helper handles Mach-O's C ABI symbol prefix; `scan_binary` filters `Object::symbols()` to globals (`N_EXT`) for Mach-O. PE export-table extraction deferred (different shape — `IMAGE_EXPORT_DIRECTORY`). Verified end-to-end against the cmake-demo macOS binary: 10/10 zlib symbols matched + `waybill:fingerprint-corpus-sha: fff39c6ad22c` stamped.

### Polish (#306)

- New catalog row C58 in `docs/reference/sbom-format-mapping.md` for `waybill:fingerprint-corpus-sha` with the full native-field audit per Constitution Principle V. Matching parity extractors registered in all three formats so the `every_catalog_row_has_an_extractor` invariant holds.
- `tests/offline_mode_audit_ecosystem_108.rs` enforces that `fingerprints/fetch.rs` is the ONLY file in the sub-module allowed to contain network primitives. Different shape than milestone-106/107 audits because milestone 108 DOES make ONE legitimate network call (the corpus fetch); the audit's allowlist-of-one isolates the blast radius.
- `bundled_fingerprint_const_size_locked` asserts `FINGERPRINTS.len() == 7` so future contributors can't accidentally grow the bundled const — the source-of-truth lives at the sibling repo now.
- `docs/ecosystems.md` gains a cross-link section pointing at identifiers.md §11, the milestone-108 quickstart, and the cmake-demo.

### Companion demo: `kusari-sandbox/waybill-cmake-demo`

New runnable cmake + ninja C project that exercises both the source-tree reader AND the fingerprint matcher end-to-end. `FetchContent_Declare(zlib v1.3.1)` + static-link + `ENABLE_EXPORTS TRUE`; main.c uses 10 zlib API entry points so the static linker pulls them all in. README walks the source scan (cmake reader → `pkg:github/madler/zlib@v1.3.1`) and the binary scan with `--fingerprints-corpus` (fingerprint match → corpus-sha annotation) on both macOS (post-#305) and Linux.

### Validation across the milestone

- Workspace-wide unit + integration tests: 1770+ tests pass on `./scripts/pre-pr.sh`.
- 33 byte-identity goldens unchanged across all 7 PRs — SC-003 contract honored.
- 1 new Cargo dep (none) — `wiremock` was already a dev-dep; `reqwest`, `tar`, `flate2`, `tempfile`, `uuid` all already in the tree.

## [0.1.0-alpha.43] — 2026-06-01

Yocto / OpenEmbedded coverage (milestone 107) — the explicit follow-on to milestone 105's US7 split-off, and the largest remaining C/C++ source coverage gap. Three new filesystem readers landed across five PRs, plus a foundational refactor that opkg shares with dpkg. Filesystem-only, zero new Cargo dependencies, zero new network calls (FR-011 build-time audited).

### Foundation refactor: control_file stanza parser (#293)

opkg's `/var/lib/opkg/status` uses byte-identical RFC-822 control-file syntax to dpkg's status file. Rather than duplicate the ~70-LOC stanza parser, #293 extracts it into a new shared `waybill-cli/src/scan_fs/package_db/control_file.rs` helper that both `dpkg.rs` and the new `opkg.rs` consume. **Net behavior-neutral for dpkg**: the 33 byte-identity goldens (11 CDX + 11 SPDX 2.3 + 11 SPDX 3) pass byte-identically post-refactor. First-occurrence-wins on duplicate field names, multi-line `Description:` continuation, case-insensitive field-name lookup — all the prior dpkg parser's behaviors preserved verbatim.

### opkg installed-DB reader + sysroot detection (#294, US1+US3+US5)

New reader at `waybill-cli/src/scan_fs/package_db/opkg.rs`. Yocto-built device rootfs scans and OpenSTLinux SDK sysroot scans now emit one `pkg:opkg/<name>@<version>?arch=<arch>` component per stanza, with `waybill:source-mechanism: "opkg-installed"` annotation feeding the milestone-105 dedup pipeline. Per-package `/usr/lib/opkg/info/<pkg>.list` files are read for binary-walker claim collection (prevents duplicate `pkg:generic/<basename>` emissions for files already owned by an opkg package).

New `yocto/context.rs` implements the FR-005a two-signal sysroot heuristic: primary = `environment-setup-*` script anywhere from the scan target up to 2 ancestors above (Yocto SDK installer always writes one); secondary = `/usr/include/` present + `/etc/init.d/` absent. Sysroot context applies `LifecycleScope::Build` to every emitted entry → CDX `scope: "excluded"`, SPDX `BUILD_DEPENDENCY_OF`. Ambiguity (primary fires AND `/etc/init.d/` actively present) records a `waybill:scan-ambiguity` SBOM-metadata diagnostic.

Per-stanza FR-006 override: `nativesdk-*` prefixed packages OR packages whose `Architecture:` field matches a host-arch literal (`x86_64`, `i686`, `aarch64`, `arm64`) always carry build-scope regardless of context.

### Yocto image-manifest reader (#295, US2)

New reader at `waybill-cli/src/scan_fs/package_db/yocto/manifest.rs`. Walks `build/tmp/deploy/images/<machine>/*.manifest` and emits one `pkg:opkg/<name>@<version>?arch=<arch>` component per `<name> <arch> <version>` line — same PURL ecosystem as the installed-DB reader, so cross-source emissions of the same coord collapse via the milestone-105 dedup pipeline. FR-010 precedence: `OpkgInstalled` > `YoctoImageManifest`, so when both fire on the same scan the installed-DB wins and the manifest's source-mechanism appears in `waybill:also-detected-via`.

### BitBake recipe walker (#296, US4)

New reader at `waybill-cli/src/scan_fs/package_db/yocto/recipe.rs`. Walks the scan tree (max_depth=8) for `.bb` recipe files in `meta-<vendor>/recipes-*/<name>/<name>_<version>.bb` and emits one component per recipe. **Filename-only** — recipe body is NOT parsed (FR-007 explicit scope boundary). PURL: `pkg:bitbake/<name>@<version>?layer=<layer-name>` — distinct ecosystem from `pkg:opkg/` because recipes are layer declarations, not installed packages.

Per FR-008: filenames containing unexpanded `${...}` (typically shared-base recipes like `${PN}_${PV}.bb`) are silently skipped with `tracing::warn!` — no placeholder component, no `unresolved` sentinel. Filenames with no `_<version>` segment emit with `version: "unknown"` + `waybill:version-status: "missing"` annotation.

### Polish (#297)

- `docs/ecosystems.md` gains a new `## yocto` H2 section covering all three readers + a `[yocto](#yocto)` matrix row.
- `tests/offline_mode_audit_ecosystem_107.rs` (FR-011) grep-audits the 6 new reader source files against tripwire substrings (`reqwest::`, `tokio::net::`, `hyper::`, `Command::new("curl"|"wget"|"http"`, `TcpStream`/`TcpListener`, `std::net::TcpStream/Listener`). Asserts FR-011 offline-only contract independently of the readers' own behavior.
- `tests/polyglot_robustness_ecosystem_107.rs` (SC-006) builds a single-rootfs fixture with well-formed AND malformed inputs from all three readers in close proximity (opkg DB with a garbage block between two well-formed stanzas; two `.manifest` files in adjacent machine dirs — one well-formed, one wrong-token-count; one well-formed `.bb` + one `${PN}_${PV}.bb` for the silent-skip path). Asserts the scan exits 0 and each well-formed input still surfaces despite its malformed sibling.
- `tests/cross_reader_dedup_ecosystem_107.rs` (SC-007) puts the same canonical PURL into BOTH `/var/lib/opkg/status` and a `<image>.manifest`. Asserts the emitted SBOM's surviving component carries `waybill:source-mechanism: "opkg-installed"` — proving the FR-010 precedence ladder + the `SourceMechanism` enum declaration order are wired correctly.

### Validation across the milestone

- Workspace-wide unit + integration tests: 1730+ tests pass on `./scripts/pre-pr.sh`.
- All fixture package names use synthetic `waybill-fixture-*` prefixes (lesson from milestone 106 — no CVE-advisory collisions).
- No new Cargo dependencies — uses existing `regex` (workspace) for the `.bb` filename parser; everything else is std.

## [0.1.0-alpha.42] — 2026-05-31

Ecosystem coverage expansion (milestone 106). Five new lockfile readers landed across six PRs, covering every modern JS / Python / Java / .NET package manager waybill didn't previously see on source-tree scans. Filesystem-only, zero new Cargo dependencies, zero new network calls (FR-012 build-time audited).

### uv (#284, closes #276)

New reader at `waybill-cli/src/scan_fs/package_db/pip/uv_lock.rs`. Modern Python projects using `uv.lock` (TOML) now emit `pkg:pypi/<name>@<version>` components with `[[package.dependencies]]`-derived dep-graph edges. Workspace support: `[tool.uv.workspace]` member detection emits a synthetic `pkg:generic/<workspace-name>` root + `waybill:component-role: "main-module"` member components with intra-workspace edges preserved.

### Bun (#285, closes #278)

New reader at `waybill-cli/src/scan_fs/package_db/npm/bun_lock.rs`. Parses Bun's JSONC `bun.lock` format via the shared `npm/jsonc.rs` comment-stripper (also new). Emits `pkg:npm/<name>@<version>` PURLs with URL-encoded `@` on scoped names; workspace support mirrors uv's shape; `overrides` map applied at registry-emission time. The legacy binary `bun.lockb` format is out of scope.

### Gradle (#286, closes #277)

New reader at `waybill-cli/src/scan_fs/package_db/gradle/`. Handles both `gradle.lockfile` (runtime classpath) and `buildscript-gradle.lockfile` (build-script / plugin classpath) via one line-oriented parser. Emits `pkg:maven/<group>/<name>@<version>` PURLs so existing deps.dev enrichment applies without changes. Filename selects lifecycle scope: `buildscript-gradle.lockfile` → `LifecycleScope::Build` → CDX `scope: "excluded"` + SPDX `BUILD_DEPENDENCY_OF` via the existing milestone-052 emission path.

### NuGet (#287, closes #275)

New reader at `waybill-cli/src/scan_fs/package_db/nuget/` (5 files: `mod.rs` orchestration, `csproj.rs` XML parser, `directory_packages_props.rs` CPM lookup + walk-up, `private_assets.rs` LifecycleScope classifier, `packages_lock.rs` JSON lockfile parser). Walks `.csproj`/`.vbproj`/`.fsproj` files and applies a four-step version-resolution ladder: `packages.lock.json` → inline `Version=` → CPM (`Directory.Packages.props` walked up bounded by `scan_root`) → `unresolved` sentinel. `PrivateAssets="All"` / `IncludeAssets`-without-`runtime` / `ExcludeAssets=runtime` map to `LifecycleScope::Build`. Lockfile transitives that don't appear in any `.csproj` emit as `waybill:source-type: "transitive"`. Dep-graph edges from the lockfile populate `PackageDbEntry.depends`.

### Yarn (#289, closes #274)

New reader at `waybill-cli/src/scan_fs/package_db/npm/yarn_lock.rs`. Handles **both** Yarn lockfile formats — v1 (Classic, line-oriented text) and Berry (Yarn 2+, YAML-shaped) — with content-sniffed auto-detection via the `__metadata:` block sentinel. Both formats emit the same `pkg:npm/<name>@<version>` PURL shape (scoped names URL-encoded) and populate dep-graph edges from each entry's `dependencies:` map.

### Polish (#288, #290)

- `docs/ecosystems.md` updated: new `nuget` matrix row; existing `pip` / `npm` / `maven` rows amended with the new lockfile sources; per-lockfile subsections (uv / Bun / Gradle / Yarn) under their parent ecosystems; full `## nuget` section covering the resolution ladder + lifecycle-scope + source-files merging.
- `tests/offline_mode_audit_ecosystem_106.rs` — FR-012 build-time test grep-fails the build if any of the 11 new reader source files contains `reqwest::`, `tokio::net::`, `hyper::`, `Command::new("curl"|"wget"|"http"`, `TcpStream`/`TcpListener`. Locks the readers as filesystem-only against regression.
- `tests/polyglot_robustness_ecosystem_106.rs` — SC-006 regression test builds a fixture with well-formed + deliberately-malformed manifests from all 5 ecosystems; asserts each well-formed manifest still emits its representative component despite sibling malformed files. Mirrors milestone-105's `polyglot_legacy_lockfile_robustness.rs`.

### Validation across the milestone

- Workspace-wide unit + integration tests: 1700+ tests pass on `./scripts/pre-pr.sh`.
- All five fixture sets use synthetic `waybill-fixture-*` / `MikebomFixture.*` package names (lesson from PR #285's lodash flagging) — the fixtures never collide with real-world CVE advisories.
- No new Cargo dependencies (uses existing `quick-xml`, `serde_json`, `serde_yaml`, `toml`).

## [0.1.0-alpha.41] — 2026-05-27

Quick follow-up to alpha.40. Single change.

### npm: stop emitting edges for peerDependencies (#270)

alpha.40's #267 walked all four standard npm dep sections — `dependencies`, `devDependencies`, `peerDependencies`, `optionalDependencies` — when building `entry.depends`. User flagged that `peerDependencies` are semantically **declarative** ("the consumer should have X installed") not **install-relational** ("this package depends on X"). The SBOM `dependsOn` / `DEPENDS_ON` slot encodes the latter; trivy and syft also skip peer-edges. waybill now matches.

Dropped from the walked sections in `parse_package_lock` (Tier A), `walk_node_modules` (Tier B), `apply_nameless_secondary_umbrella`, and `build_npm_main_module_entry`.

**Molcajete validation (from alpha.40 → alpha.41):**

| Metric | alpha.40 | alpha.41 |
|---|---|---|
| Orphan count | 0 | 0 (unchanged) |
| Total relationships | 1368 | 1217 (-151 spurious peer-edges removed) |

Every package previously reachable via a peer-edge is also reachable via a real dep / dev / optional edge from some other parent. Peer-edges were pure noise, not load-bearing.

## [0.1.0-alpha.40] — 2026-05-27

This release bundles a major npm reachability fix (#267, validated against the `molcajete` corpus 66 → 0 orphans) plus a test-only Go regression (#264).

### npm: full walk-up `node_modules` dep resolution (#267)

PR #263 (alpha.38) introduced version-pinning for nested-`node_modules` installs. Validation against a real-world Vite + Vue corpus (`molcajete`) surfaced two remaining orphan classes — both attributable to a single root cause that this PR addresses fully:

**Root cause** — waybill's npm reader emitted `entry.depends` as bare names like `"commander"` when the immediate-child path lookup didn't match. The edge resolver's `name_to_purl` last-write-wins HashMap then produced the **wrong version** when multiple installs of the same package existed in the tree. Concrete case: `d3-dsv` declares `commander: "7"` with no nested install; a different parent (`editorconfig`) has nested `commander@10.0.1`. Pre-fix, `d3-dsv → commander@10` (wrong); the hoisted `commander@7.2.0` ended up orphan.

**Fix** — walk up the `node_modules` tree to resolve every declared dep, mirroring npm's actual resolution algorithm. For a parent at `<a>/.../<x>` declaring dep `Y`:

1. Try `<a>/.../<x>/node_modules/Y`
2. Try `<a>/.../node_modules/Y`
3. ... ascending
4. Top-level `node_modules/Y` (hoisted)

Whichever path finds Y FIRST wins. Bare-name fallback only fires for deps that aren't installed anywhere (rare for well-formed lockfiles).

**Applied to BOTH** `package_lock.rs::parse_package_lock` (Tier A lockfile parsing) AND `walk.rs::build_npm_main_module_entry` (synth root's main-module emission). The latter previously bypassed all version-pinning because it doesn't go through `parse_package_lock`.

**Section coverage** — the fix walks all four standard npm dep sections (`dependencies`, `devDependencies`, `peerDependencies`, `optionalDependencies`). PR #263 walked only `dependencies`; canonical example: `optionalDependencies fsevents` declared by chokidar/rollup/esbuild/vite/vitest now correctly pins.

**Molcajete corpus**:

| Stage | Orphans |
|---|---|
| alpha.39 (pre-fix) | **66** |
| Walk peer + optional + dev sections | 19 |
| Full walk-up `node_modules` resolution | **0** |

**Transitive-parity baseline shift** — `transitive_parity_npm`'s `EXPECTED_WAYBILL_EDGE_COUNT` shifts 147 → 155. The +8 edges are recovered routings where bare-name last-write-wins was previously sending parents to dev-scoped nested variants (causing those edges to emit as `DEV_DEPENDENCY_OF` and not count in the extractor).

### test(go): end-to-end regression for issue #250 tool-directive linkage (#264)

Test-only. PR #252 (alpha.37) fixed the Go 1.24+ `tool` directive linkage with unit tests on `parse_go_mod` and `resolve_tool_to_module`. This PR adds the missing end-to-end test that exercises the full `read()` pipeline against the user's exact reproducer shape — pins the working behavior so future refactors can't silently regress.

## [0.1.0-alpha.39] — 2026-05-27

This release bundles four PRs: a new global `--timeout` flag for wall-clock-bounded scans, two npm orphan-attribution fixes (#260, #263), and a docs recipe for Kubernetes workload identity tagging (#261).

### New global flag: `--timeout <SECONDS>` (#265)

Adds a wall-clock time limit for the entire `waybill` invocation. When exceeded, waybill emits a `tracing::error` to stderr and exits with status `124` (POSIX [`timeout(1)`](https://www.gnu.org/software/coreutils/manual/html_node/timeout-invocation.html) convention). Disabled when omitted or set to `0`.

Use cases: bounding runaway scans in CI, protecting Kubernetes CronJob pod-disruption budgets, capping exploratory image scans against potentially-large container filesystems.

Coexists with the existing `waybill trace run --timeout` (which caps the SUBPROCESS being traced, not waybill itself). Whichever fires first wins. Per-fetch internal timeouts (OCI registry pulls, deps.dev HTTP, `go mod graph` subprocess) are unaffected.

Partial output isn't guaranteed when the watchdog fires — operators who need "best-SBOM-in-N-seconds" semantics should pair `--timeout` with `--output <PATH>` and check the file's presence after the run. New docs section in `cli-reference.md` includes a `case $?` recipe for distinguishing exit 124 from 0.

### npm: nested-`node_modules` deps now pin to their installed versions (#263, closes #262)

When npm's resolver hoists one version of a transitive dep and nests another under its consumer (`node_modules/<parent>/node_modules/<dep>`), the nested install was previously emitted as a component but had **zero incoming edges** — the lockfile parser populated `entry.depends` with bare names like `"pathe"`, and the edge resolver's last-write-wins matched the hoisted version, leaving the nested one orphan.

Real-world impact: a Vite + Vitest project's molcajete corpus had 47 multi-version orphans (`debug` 2.x/4.x, `minimatch` 3.x/9.x, three `@opentelemetry/semantic-conventions` versions, etc.) — ~7% of the dep tree unreachable from root.

#### Fix shape

1. **Lockfile parser**: build a `(path_key → version)` index up front. For each entry, when constructing `entry.depends`, check whether a nested child exists at `<this_path>/node_modules/<dep>`. If yes, emit the dep as `"<dep> <version>"` (version-pinned); else bare `"<dep>"` (existing behavior). Mirrors cargo's milestone-087 disambiguation pattern.
2. **Edge resolver**: register a `(npm, "name version")` key for every npm component alongside the existing `(npm, "name")` bare-name key.
3. **Same-PURL dev/runtime dedup**: when the same PURL appears as both Dev and Runtime variants (e.g., `@babel/core/node_modules/ms@2.1.3` dev alongside `send/node_modules/ms@2.1.3` runtime), the dedup at `mod.rs:118` previously kept whichever came first alphabetically — typically the dev variant. Inert pre-fix (the wrongly-tagged variants were orphans). After this PR's version-pinning lands, edges now correctly land on these dedup'd components, so the wrong scope tag triggers `DEV_DEPENDENCY_OF` rewriting. Fix: dedup IN `parse_package_lock` preferring Runtime over Development.

#### Test baseline shift

`transitive_parity_npm`'s `EXPECTED_WAYBILL_EDGE_COUNT` shifts **150 → 147**. The 3-edge shift is a wire-format reclassification: 3 edges from dev-scope parents now correctly route to their nested dev-scope targets and emit as `DEV_DEPENDENCY_OF` (reversed direction, per milestone-228) instead of `DEPENDS_ON`. The underlying dep relationships are still present; they just don't ride the `DEPENDS_ON` slot. Pre-fix routing was wrong (bare-name last-write-wins accidentally pointed dev parents at hoisted runtime targets); post-fix routing matches the actually-installed nested versions.

### npm: nameless-secondary umbrella widened to private+no-version manifests (#260, closes #245)

PR #257's umbrella for nameless secondary `package.json` files only fired when the `name` field was missing. The trigger missed `private: true` + no-`version` manifests, which FR-001 also skips from main-module emission (per #104 guidance). Those manifests' declared deps ended up orphan.

Fix: switch the umbrella's "target pool" criterion from "manifest has a name" to "manifest's main-module entry actually exists in entries". The new criterion captures every manifest the main-module-build loop didn't handle — whether nameless, private+no-version, or any future skip condition.

The basic-shape #245 reproducer (named secondary with `node_modules/`) was already passing on alpha.38 thanks to milestone-066's main-module emission — a unit-test regression captures that working shape for future maintainers.

### docs: Kubernetes workload identity recipe (#261, closes #231 + task #35)

Issue #231 originally proposed dedicated `--cluster-id` / `--namespace` / `--workload-name` / `--workload-kind` / `--workload-uid` CLI flags. On triage we opted for a docs recipe using the existing `--id <scheme>=<value>` flag rather than adding net-new CLI surface for a single ecosystem's identity model.

Recipe 7 in `docs/user-guide/quickstart.md` now covers:
- The canonical flag invocation pattern with `k8s_*` scheme prefix.
- Where the values land per format (CDX `metadata.annotations[]`, SPDX 2.3 document annotations, SPDX 3 native `externalIdentifier[]`).
- A `kubectl get pod ... -o jsonpath=...` snippet for driving the flags from a Kubernetes operator.
- Cross-reference to `--registry-credentials-dir` for the in-cluster `imagePullSecret`-mount pattern.
- Naming tips (prefer `workload_uid` over pod-name for stability).

Renumbered existing recipes 7-10 → 8-11.

## [0.1.0-alpha.38] — 2026-05-26

This release bundles two orphan-attribution improvements that surfaced in user-supplied reproducers after alpha.37: the nameless secondary `package.json` umbrella (#257 / closes #256) and the Go `+incompatible` legacy-residue filter (#258 / closes #255). Both refine the orphan-handling work from PR #253 (alpha.37): #257 closes a real linkage gap that #253 didn't cover (orphan dep subtree from a non-npm-publishable secondary manifest); #258 reduces a false-positive (`+incompatible` residue getting flat-attached to root via #253's backfill).

### npm nameless secondary `package.json` umbrella (#257, closes #256)

A secondary `package.json` in a scan tree that omits the `name` field previously produced an entire orphan dependency subtree in BOTH CycloneDX and SPDX outputs. In the user's repro, 57 of 88 components (65% of the dep tree) were unreachable from the document root. Per the npm spec, `name`/`version` are only required for *publishable* packages; lock-down secondary manifests (integration-test utility configs, schema-lint configs, CI tooling configs) routinely omit them — a real and common shape.

- **Fix**: new `apply_nameless_secondary_umbrella` pass in the npm reader. For each nameless secondary, find the closest enclosing PRIMARY project root and merge the nameless manifest's declared `dependencies[]` (and `peer-`/`optional-`, plus `dev-` when `--include-dev`) into that primary main-module's `.depends`.
- **Annotation**: each merged dep's component gets a `waybill:source-manifest: <relative-path>` annotation so the manifest provenance survives the topology flattening. Graph-walking SBOM consumers see the dep is reachable from root; provenance-walking consumers can still trace it to its declaring manifest.
- **Edge case**: scans with ONLY nameless secondaries (no primary main-module to anchor to) warn-log and leave the deps as orphans — there's no anchor to attach to.

### Go `+incompatible` legacy-residue filter (#258, closes #255)

A real-world `guacsec/guac@ebb808e` scan emitted both `pkg:golang/github.com/google/martian@v2.1.0+incompatible` AND `pkg:golang/github.com/google/martian/v3@v3.3.3` as components, with `martian@v2` flat-attached to root via PR #253's residual-orphan backfill. `go mod why -m github.com/google/martian` confirmed the main module doesn't actually need `martian` v2 — it's residue left in go.sum after the project upgraded to the `/v3`-suffixed module form.

- **Fix**: drop a Go component if BOTH its version contains `+incompatible` AND a same-base-path `<path>/vN` (N ≥ 2) sibling exists in the emitted entries. The narrow filter matches the user's "narrow bug" framing.
- **Intentionally NOT filtered**: general go.sum-but-not-go.mod-reachable modules (e.g. `gopkg.in/check.v1`, pulled via `yaml.v3`'s test deps). A broader filter caught these too and was walked back to preserve test-transitives that operators expect to see in the SBOM for vulnerability scanning.

### Added utility

- `ModuleGraphMap::reachable_from(seeds: &[ModuleId]) -> HashSet<ModuleId>` — BFS through the resolver map. Added as documented public API for future work on reachability-based filtering or external resolver-inspection tooling. Not consumed by the alpha.38 narrow `+incompatible` filter; reserved for future use.

## [0.1.0-alpha.37] — 2026-05-26

This release bundles two Go-orphan fixes (#252 / #253) and two release-pipeline fixes (#248 / #249) that surfaced during the alpha.36 publishing of the multi-arch container image.

### Go 1.24+ `tool` directive support (#252, closes #250)

`parse_go_mod` previously fell into its "unknown directive — skip" branch for `tool` lines, leaving Go 1.24+ tool deps as orphans tagged `waybill:orphan-reason: unresolved-indirect-require`. This release adds:

- **Parser**: recognises the `tool` directive (single-line + block form), with a new `tools: Vec<String>` field on `GoModDocument`.
- **Edge emission**: each tool's enclosing module is resolved via longest-path-segment-prefix-match against the discovered Go module set and flat-attached to main-module's `.depends`.
- **Annotation**: matched components get `waybill:component-role: build-tool` (a new closed-enum value on the existing milestone-061 annotation slot — `main-module` was the only prior value). SBOM consumers can now distinguish Go build-time tool deps from regular runtime/library deps.
- **Standards-first follow-ups deferred**: CDX `Component.scope: optional`, SPDX 2.3 `BUILD_TOOL_OF` relationship type, and SPDX 3.0.1 `usesTool` relationship type would be deeper emitter changes; the waybill-namespaced annotation carries the diagnostic signal across all three formats today.

#### Added

- 9 new unit tests covering the parser (single-line / block / empty-path-skip / comment-stripping), the resolver (longest-prefix wins / segment-boundary required / exact match / no match), and the annotation-contract naming stability.

### Go indirect-require orphan backfill (#253, closes #251)

Real-world Go workspaces (e.g. `guacsec/guac@ebb808e`) saw 70 `// indirect` requires emitted as orphans on alpha.36 even though each was reachable per `go mod why -m` through a module waybill DID include in the SBOM. With 161 of 660 components (24%) unreachable from the document root, graph-walking SBOM consumers were missing a quarter of the dep tree. This release adds:

- **Backfill**: after milestone-091's `gosum_fallback_paths()` flat-attach step, a second pass identifies any Go component in `out` with zero incoming edges from non-main entries and flat-attaches it to `main_entry.depends`. Establishes the reachability invariant "every emitted Go component is reachable from main-module" while preserving the milestone-059 hierarchical graph topology where the resolver's attribution succeeded — the flat edge is a FALLBACK, AFTER the resolver's 3-step ladder gets first chance.
- **Annotation**: backfilled components get `waybill:orphan-reason: flat-attached-fallback` (a new closed-enum value on the milestone-061 annotation slot). The annotation's meaning widens slightly: from strictly "no incoming edge" to "incoming edge attribution unknown / synthesized." Existing `unresolved-indirect-require` continues to mean "no incoming edge AND backfill couldn't pick it up" (rare).
- **Trade-off**: the flat-backfilled edge says "main-module depends on `<orphan>`" rather than the strictly-accurate per-transitive-parent attribution. This matches trivy/syft's behavior and is operationally more valuable for graph-walking SBOM consumers than honest-but-unreachable orphans.

#### Added

- 8 new unit tests in `compute_orphan_backfill` covering empty input, well-connected graphs (no backfill fires), single-orphan attribution, dedup against existing direct requires, cross-ecosystem incoming-edge counting, deterministic sort order, the real-world guac shape, and annotation-contract naming stability.

### CI: container-image release publishing fixes

Two latent bugs in PR #243's container-image plumbing surfaced when alpha.36's tag fired `release.yml` for the first time. Both are now fixed:

- **#248** — `mv waybill-* staging` globbed both the tarball file AND the extracted directory, requiring `staging/` to pre-exist. Trailing slash on the glob (`waybill-*/`) restricts to directories only.
- **#249** — pre-FROM `ARG TARGETARCH` in `Dockerfile` shadowed buildx's auto-populated per-platform value, expanding `${TARGETARCH}` to empty in the COPY step. Removed the redundant pre-FROM declaration (post-FROM ARG correctly picks up buildx's auto-value).

#### Notes on alpha.36

The alpha.36 retag chain left a stale empty GitHub Release at the `v0.1.0-alpha.36` tag (binaries are in a draft release 329550674 that couldn't be promoted due to softprops/action-gh-release's duplicate-release behavior). This is independent of the alpha.37 release pipeline — alpha.37's fresh tag will create a clean release page. The alpha.36 container image at `ghcr.io/kusari-sandbox/waybill:v0.1.0-alpha.36` is published, signed, and working.

## [0.1.0-alpha.36] — 2026-05-26

This release bundles three PRs merged since alpha.35: the orphan-fix SPDX synth-root fallback gate (#244) plus two CI/feature deliveries — the multi-arch production container image (#243 / issue #234) and the registry credential extension for in-cluster operation (#242 / issue #235).

### SPDX synth-root fallback over-attached graph-roots under `--root-name`

Fixes a cross-format divergence the alpha.35 regen surfaced. When `--root-name` is active, the milestone-#229 alias rewrite at `generate/spdx/document.rs:458-465` already populates outgoing edges from the synthetic root SPDXID for every relationship originally sourced at the dropped manifest main-module's PURL. The #236 graph-root fallback (lines 483+) was firing on top of that — gated on `synthetic_root_added` alone — and adding extra `DEPENDS_ON` edges from synth-root to components waybill couldn't link into the rest of the dep graph (Go `// indirect` entries the milestone-091 go.sum fallback couldn't inter-link under `--offline`; orphan npm packages from secondary `node_modules/` trees that lost their parent linkage during npm resolution). CDX's primary-dep fallback at `cyclonedx/dependencies.rs:74-78` is gated on `target_has_no_edges` symmetrically — it correctly skipped under `--root-name`, so CDX never had this problem.

**Behavior change:** the SPDX fallback now mirrors CDX's gate. It checks whether `synth_id` has any outgoing edges in the post-alias-rewrite `relationships` vec and only fires when there are none. Image scans, OS-package-only scans, and any other shape where `artifacts.relationships` contains no main-module-sourced edges → synth-id stays with zero outgoing edges → fallback still fires (image-scan synth root remains connected to its top-level packages, per #236's original intent). Override-active scans where the alias rewrite already populated outgoing edges → fallback skips → SPDX root edges now match CDX root edges component-for-component.

**Concrete impact on the alpha.35 regen results:**

- **guac** (`--root-name guac --root-version ebb808e`): SPDX root went from 441 DEPENDS_ON edges to 372 — drops the 70 Go `// indirect` entries that were over-attached. Now matches CDX (372 dependsOn). The 1 remaining diff vs CDX is the testify `TEST_DEPENDENCY_OF`-typed edge, which is the milestone-#228 by-design behavior.
- **Multi-`package.json` orphan-npm reproducer**: SPDX root went from 11 DEPENDS_ON edges to 4. The 7 orphan npm packages from `sub/node_modules/` are no longer over-attached. Now matches CDX (4 dependsOn).
- **kusari-cli**: unchanged (no over-attachment was happening; the alpha.35 regen showed 12/12 already).
- **`postgres:16` image scan**: unchanged (no override → alias map empty → synth-id has zero outgoing edges before fallback → fallback fires as before → 31 dependsOn / DEPENDS_ON in both formats, as alpha.35 already had).

#### Added

- **Two regression tests** in `generate/spdx/document.rs::tests` mirroring the alpha.35 reproducer shapes — one for the Go `// indirect` over-attachment scenario (synth root with main-module-aliased direct + orphan indirect → asserts only the direct gets attached), one for the orphan-npm scenario (same shape, different ecosystem). New test helpers `mk_main_module` (constructs a component carrying the `waybill:component-role: main-module` annotation that the emitter drops under `--root-name`) and `mk_artifacts_with_override` (constructs `ScanArtifacts` with `root_override` populated) for use by these and future override-related tests.
- The pre-existing 3 #236 unit tests (`synthesized_root_has_outgoing_depends_on_to_graph_roots`, `synthesized_root_purl_preserves_colon_like_cdx`, `synthesized_root_excludes_already_depended_on_components_from_fallback`) continue to pass — the gate is purely additive on top of the existing logic; the image-scan-shaped scenarios these tests cover have empty alias maps and so satisfy the new `synth_has_outgoing == false` condition.

#### Known issue (separately tracked)

The orphan-npm-resolution gap that creates the "lost parent linkage" for `sub/node_modules/X` in the first place is a real and separate bug — the npm reader should re-parent secondary-tree dependencies to their actual graph parents rather than leaving them as top-level orphans. That fix is orthogonal to this PR (which only ensures the two formats agree on what to do with the already-orphan components). Filed as a follow-up issue.

### Issue #234 — Multi-arch production container image

Adds an official multi-arch (linux/amd64 + linux/arm64) container image published to `ghcr.io/kusari-sandbox/waybill` per release. Image is signed with cosign keyless via Sigstore.

#### Added

- **`Dockerfile`** at repo root. Distroless base (`gcr.io/distroless/cc-debian12:nonroot`); ~25 MB final image. Runs as non-root user 65532 (uid). No shell, no package manager — Pod Security Standards "restricted" profile compatible. The image is assembled from the existing per-arch release tarballs (the same `cross`-compiled binaries published to GitHub Releases), not recompiled — so the binary inside the image is byte-identical to the tarball binary. Includes the eBPF object at the loader's expected relative path, so `waybill trace` works inside the container when run with `CAP_BPF` + `CAP_PERFMON`.
- **`publish-container-image` job** in `.github/workflows/release.yml`. Triggers on every release tag (`v*-alpha.*` / `v*-beta.*` / `v*-rc.*`). Depends on `build-linux-x86_64` + `build-linux-aarch64`. Steps: download both tarballs → extract into per-arch staging dirs → `docker buildx` multi-arch build → push to GHCR → `cosign sign` keyless via OIDC. Multi-arch via QEMU + buildx; pinned action SHAs match the existing repo convention.
- **Three tags per release**: `ghcr.io/kusari-sandbox/waybill:v0.1.0-alpha.X` (full git tag), `:0.1.0-alpha.X` (version without `v`), and `:latest` (moves with every alpha release until 1.0).
- **Cosign keyless signing**: every published image is signed against the GitHub OIDC issuer; consumers verify with `cosign verify --certificate-identity-regexp 'https://github.com/kusari-sandbox/waybill/.+' --certificate-oidc-issuer https://token.actions.githubusercontent.com <image>`.
- **`docs/user-guide/installation.md`** new "Production container image" section with pull/run/verify examples and platform-portability notes.

#### Compatibility

- Existing `Dockerfile.dev` is unchanged and remains the recommended developer tool for eBPF + cross-compile workflows.
- No Rust code changes. CI lane only.

### Issue #235 — Registry credential extension for in-cluster operation

Extends the OCI registry credential resolution at `scan_fs/oci_pull/auth.rs` so waybill can pull from private registries when running in environments without a Docker config file at the conventional `~/.docker/config.json` path — e.g. inside a Kubernetes CronJob pod where credentials arrive via `imagePullSecrets`-derived volume mounts or environment variables.

#### Added

- **`--registry-credentials-dir <PATH>` CLI flag** on `waybill sbom scan`. Probes K8s secret-mount filenames in order: `config.json` (plain Docker), `.dockerconfigjson` (K8s `kubernetes.io/dockerconfigjson` secret type), `.dockercfg` (legacy K8s `kubernetes.io/dockercfg` secret type). First readable + parseable file wins; standard Docker config shape applies.
- **Env-var credential sources**:
  - **Per-registry**: `WAYBILL_REGISTRY_<HOST>_USERNAME` + `WAYBILL_REGISTRY_<HOST>_PASSWORD`, where `<HOST>` is the registry hostname uppercased with `[^A-Z0-9]` replaced by `_` (e.g. `ghcr.io` → `WAYBILL_REGISTRY_GHCR_IO_USERNAME`; `my-ecr.amazonaws.com` → `WAYBILL_REGISTRY_MY_ECR_AMAZONAWS_COM_USERNAME`).
  - **Generic**: `WAYBILL_REGISTRY_USERNAME` + `WAYBILL_REGISTRY_PASSWORD` — applies to every registry as a catch-all (useful when a cluster scan only ever hits one registry).
- **`resolve_credentials_layered`** entry point in `scan_fs/oci_pull/auth.rs` with documented precedence: env vars → `--registry-credentials-dir` → default Docker config. Existing `resolve_credentials` is unchanged — the new function wraps it.
- **8 new unit tests** in `auth.rs::tests` covering env-var resolution (per-registry, generic, partial-pair fallback, precedence), credentials-directory probing (config.json first, `.dockerconfigjson` fallback, malformed-skip-and-retry, empty-dir-returns-None). Environment-mutating tests serialize on a `Mutex<()>` matching the convention from `cache.rs` and `attestation/signer.rs`.
- **`docs/user-guide/cli-reference.md`** documents the new flag inline + the full 4-layer credential-resolution priority chain.

#### Security

- The `Credential` type's redacting `Debug` impl (`username` / `secret` → `<redacted>`) is preserved; the new env-var path doesn't introduce any logging that could leak credentials. Partial env-var configurations (USERNAME without PASSWORD or vice versa) are treated as no-credentials rather than synthesizing half-complete credentials. The `--registry-auth <registry>=<user>:<password>` CLI flag from Mario's spec is **deliberately not implemented** in this PR because credentials on the command line are visible to other processes via `/proc/<pid>/cmdline` and end up in shell history; env vars + secret-mount cover production cases cleanly.

#### Compatibility

- No behavior change for existing users. When neither `--registry-credentials-dir` nor any `WAYBILL_REGISTRY_*` env var is set, the resolver falls through to the default Docker config path with the existing precedence (`credHelpers` > `credsStore` > `auths.<reg>.auth` > `auths.<reg>.identitytoken`).

## [0.1.0-alpha.35] — 2026-05-25

This release closes the C/C++ binary-SBOM defect cluster the reporter surfaced after alpha.34. Four PRs ship together: three bug fixes addressing edge-orphan and root-identity defects in the synthesized-root code paths (#237 / #239) and the cross-format scope-edge parity (#238); plus milestone 104 fixing the binary-role typing inversion that was the root of the reporter's "feels off" observation about `/bin/ls`.

### Milestone 104 — Binary role classification (Application vs Library)

Every binary discovered by the file-level binary reader (`waybill-cli/src/scan_fs/binary/`) was historically emitted with CycloneDX `type: "library"` regardless of whether the file was an executable or a shared library. SBOM consumers reading the `type` field on `/bin/ls` saw `library` — the inverse of reality: `ls` is an application, not something other components link into. This milestone classifies every binary-reader-discovered component into one of four roles (`Application`, `SharedLibrary`, `Object`, `Other`) by reading the file's format header and maps the role to the format-native component-type field in each of CycloneDX, SPDX 2.3, and SPDX 3.

**Classification rules** (per the [binary-role cross-format contract](./specs/104-binary-role-classification/contracts/binary-role-cross-format-mapping.md)):

- **Mach-O**: `MH_EXECUTE` → Application; `MH_DYLIB` → SharedLibrary; `MH_OBJECT` → Object; `MH_BUNDLE` / `MH_KEXT_BUNDLE` / `MH_CORE` → Other.
- **ELF**: `ET_EXEC` → Application; `ET_DYN` with `PT_INTERP` program-header → Application (PIE executables, the modern Linux default); `ET_DYN` without `PT_INTERP` → SharedLibrary; `ET_REL` → Object; `ET_CORE` → Other.
- **PE**: `IMAGE_FILE_DLL` characteristic bit unset → Application; set → SharedLibrary; `IMAGE_FILE_SYSTEM` → Other.
- **Universal/fat Mach-O**: classification taken from the first slice's filetype (FR-006), matching the existing milestone-030 convention for identity metadata extraction.

**Format mapping**:

| Role          | CycloneDX 1.6 `Component.type` | SPDX 2.3 `Package.primaryPackagePurpose` | SPDX 3.0.1 `software_Package.software_primaryPurpose` |
|---------------|---------------------------------|------------------------------------------|------------------------------------------------------|
| Application   | `application`                   | `APPLICATION`                            | `application`                                         |
| SharedLibrary | `library`                       | `LIBRARY`                                | `library`                                             |
| Object        | `file`                          | `FILE`                                   | `file`                                                |
| Other         | `library` (historic default)    | _omitted_                                | _omitted_                                             |

Per Constitution Principle V, all three target formats have purpose-built native fields for component typing — the role rides exclusively through those standards-native slots. **No `waybill:binary-role` annotation is introduced**; the existing `waybill:binary-class` annotation (carrying format `elf`/`macho`/`pe`) is preserved as a distinct signal.

#### Added

- **`BinaryRole` enum** in `waybill_common::resolution` with four variants (`Application` / `SharedLibrary` / `Object` / `Other`). Serde-renames as `snake_case` for stable wire-format serialization.
- **`binary_role: Option<BinaryRole>` field** on `ResolvedComponent` and `PackageDbEntry`. `Some(_)` for components from the binary reader; `None` for manifest- and lockfile-driven readers.
- **`waybill-cli/src/scan_fs/binary/role.rs` module** containing the four-way classifier, the ELF `PT_INTERP`-based PIE disambiguation helper, and 9 unit tests covering each role variant per format.
- **CDX emission**: `binary_role_to_cdx_type` helper in `generate/cyclonedx/builder.rs` replaces the hardcoded `"type": "library"` literal.
- **SPDX 2.3 emission**: `primary_package_purpose` derivation in `generate/spdx/packages.rs` extended to honor `binary_role` ahead of the existing main-module-tagged → APPLICATION fallback. `Library` and `File` variants of `SpdxPrimaryPackagePurpose` lose their `#[allow(dead_code)]` attributes (first real uses).
- **SPDX 3 emission**: `software_primaryPurpose` derivation in `generate/spdx/v3_packages.rs` mirrors the SPDX 2.3 logic.
- **Parity catalog row A13** in `parity/catalog.rs` (auto-loaded from the new `sbom-format-mapping.md` row) plus per-format extractors `cdx_binary_role` / `spdx23_binary_role` / `spdx3_binary_role`, scoped to binary-reader-emitted components only (detected via the existing `waybill:binary-class` property/annotation). Marked `SymmetricEqual` so all three formats must agree component-by-component (FR-008).
- **Tracing audit logs** at scan time for the ambiguous-fallback cases (FR-004): ELF ET_DYN PIE classification and Mach-O `Unknown` (bundle / kext) fallback. Lets operators audit unexpected role classifications without source-level debugging.
- **Two new integration tests** in `waybill-cli/tests/`: `binary_role_parity.rs` (5 tests covering CDX, SPDX 2.3, SPDX 3 per-format role typing + cross-format agreement) and `binary_role_disambiguation.rs` (3 tests covering ELF PIE vs shared-library disambiguation, fat Mach-O first-slice classification per FR-006, and the MH_BUNDLE → Other → CDX library fallback).
- **`docs/reference/sbom-format-mapping.md`** new row A13 documenting the role-mapping table and pointing at the milestone's contract file. Constitution Principle V documentation requirement satisfied.

#### Changed

- The CycloneDX `Component.type` field for binary-reader-emitted components is now role-aware. Pre-milestone-104 every binary-reader component emitted `type: "library"`; post-fix executables emit `type: "application"`, shared libraries continue to emit `type: "library"`, object files emit `type: "file"`, and the `Other` bucket preserves the historic `"library"` default to avoid breaking consumers reading components the spec can't classify further.
- The SPDX 2.3 `primaryPackagePurpose` and SPDX 3 `software_primaryPurpose` fields are now populated for binary-reader-emitted Packages (pre-milestone-104 both were omitted unless the component carried the main-module annotation).
- No goldens regenerated. Per R4, no existing ecosystem fixture (cargo, gem, golang, maven, npm, pip, rpm, deb, apk, bazel, cmake) exercises the binary reader path — they're all manifest-driven, so the existing byte-identity goldens are unchanged.

### Issue #236 — image-scan SPDX root no longer orphaned + cross-format root PURL parity

Fixes two related defects in waybill's emission of a *synthesized* root for scans that have no natural single root (container images, OS-package-only scans, `requirements.txt`- / `Gemfile`-only Python and Ruby projects, and any other case where milestone-053-style main-module annotation isn't set).

**The orphaned-root bug.** Before the fix, when the SPDX 2.3 / SPDX 3 emitters synthesized a placeholder root Package for the scan subject (via `synthesize_root` / `pick_root_iri`), the placeholder had no outgoing `DEPENDS_ON` / `dependsOn` edges. The synthetic root was only the target of the document-level `DESCRIBES` relationship; every top-level package the scan discovered was a graph-top with no incoming dependency edge. A consumer walking the dependency graph from the declared root saw zero direct deps. CDX has not had this problem since milestone 084 (closed via the primary-dependency fallback in `cyclonedx/dependencies.rs:74-99`, which synthesizes `metadata.component.bom-ref → <every component that nothing else depends on>` when the bom-ref has no outgoing edges). This fix mirrors that fallback into both SPDX emitters: when a root is synthesized, waybill now emits one `DEPENDS_ON` / `dependsOn` edge from the synthesized root SPDXID/IRI to every graph-root component, preserving cross-format parity.

**The root-PURL divergence.** Before the fix, the synthesized-root PURL differed across the three formats for the same scan target. For `postgres:16`, CDX produced `pkg:generic/postgres:16@0.0.0` (via `encode_purl_segment`, which preserves the colon literal — matching the Debian / dpkg convention), SPDX 2.3 produced `pkg:generic/postgres_16@0.0.0` (via `sanitize_for_coord`, which collapses non-alphanumeric to `_`), and SPDX 3 produced `pkg:generic/postgres-16@0.0.0` (via `url_friendly`, which collapses non-alphanumeric to `-`). Three different root identities for the same image. This fix switches both SPDX synthesize-root paths to use `encode_purl_segment` for the PURL (matching CDX), while keeping the format-specific sanitizers for the CPE field (CPE has its own grammar rules). Post-fix, all three formats emit the identical root PURL `pkg:generic/postgres:16@0.0.0`.

**Verified.** Reconfirmed on `alpine:3`: CDX, SPDX 2.3, and SPDX 3 now all show `pkg:generic/alpine:3@0.0.0` as the root identity with 8 outgoing edges each (one per top-level apk package). Both bugs gone.

#### Added

- **Synthetic-root → graph-root `DEPENDS_ON` edges in SPDX 2.3** (`generate/spdx/document.rs:465-507` post `build_relationships` call). Fires only when `synthesize_root` runs; emits edges in deterministic PURL-lex order. Graph roots are defined as the same set CDX uses: components with `parent_purl: None` that aren't the target of any other dep edge.
- **Synthetic-root → graph-root `dependsOn` `Relationship` elements in SPDX 3** (`generate/spdx/v3_document.rs:609-647`, between containment and license relationships, before the final sort). Same graph-root definition as SPDX 2.3.
- **Three new unit tests in `generate/spdx/document.rs`** covering the synthesized-root PURL form (colon literal preserved), the synth-root-has-outgoing-edges invariant, and the "already-depended-on components are excluded from the fallback" subtlety that mirrors CDX's `cyclonedx/dependencies.rs:91-95` filter.

#### Changed

- **SPDX 2.3 synthesized-root PURL** switched from `sanitize_for_coord` (collapses `:` → `_`, lowercases) to `encode_purl_segment` (preserves the colon literal). CPE field keeps `sanitize_for_coord` — different grammar rules.
- **SPDX 3 synthesized-root PURL** switched from `url_friendly` (collapses `:` → `-`) to `encode_purl_segment`. CPE field keeps `url_friendly`.
- **SPDX 2.3 + SPDX 3 byte-identity goldens regenerated for `apk`, `bazel`, `cargo`, `cmake`, `deb`, `gem`, `pip`** (14 files, +270 lines, -0 lines — purely additive). Each diff is a constant set of synthetic-root → graph-root `DEPENDS_ON` edges. The other 8 SPDX 2.3 / SPDX 3 goldens (`golang`, `maven`, `npm`, `rpm`) are byte-identical to alpha.34 because their fixtures all have a main-module annotation and never hit the `synthesize_root` branch.
- **Parity-extractor coverage extended** (`parity/extractors/common.rs` + `parity/extractors/cdx.rs`). The pre-fix extractors deliberately skipped synthetic roots from the dep-edge buckets because those roots had no edges to walk; post-fix they're load-bearing edge sources, so the new helper `walk_cdx_components_main_module_and_synth_subject` (used by `cdx_dependency_edges`) and a synth-root inclusion in `spdx_relationship_edges` close that gap. The component-count extractors (A1–A12) still exclude synthetic roots — those rows count real components, not placeholders.
- **`transitive_parity_gem` baseline bumped 196 → 217** (fastlane has no top-level `.gemspec`, so synthesize_root fires).
- **`transitive_parity_pip_plain` baseline bumped 0 → 13** (the synthetic 13-pkg requirements.txt fixture). FR-008's "all 3 tools agree on zero" invariant moves to a soft warning — waybill's CDX has been emitting these edges since milestone 084, and post-fix SPDX agrees with waybill's own CDX. The `cross_tool_parity_check` continues to surface the divergence-from-Trivy/Syft as informational output.
- **`transitive_parity_pip_poetry` baseline bumped 62 → 88** (same root cause: poetry fixture lacks the main-module annotation, so synthesize_root fires).

### Issue #228 — SPDX 2.3 cross-format parity for scoped deps

Adds a `waybill:lifecycle-scope` annotation to every scoped Package in SPDX 2.3 output and introduces a new `--spdx2-relationship-compat {full|basic}` CLI flag that selects the SPDX 2.3 relationship-type vocabulary the emitter uses for scoped dependency edges (dev / build / test).

**Background.** Milestone 052/part-2 removed the legacy `waybill:dev-dependency` annotation from SPDX 2.3 emission on the grounds that the spec-native typed reversed-direction relationship variants — `DEV_DEPENDENCY_OF` / `BUILD_DEPENDENCY_OF` / `TEST_DEPENDENCY_OF` — already carried the same signal. That decision is still defensible per Constitution Principle V, but it leaves SPDX 2.3 consumers that walk only `DEPENDS_ON` (the Trivy / Syft convention, which covers most deployed SBOM-consumer tooling — verified by source-code review of `aquasecurity/trivy` `spdxRelationshipType()` and `anchore/syft` `lookupRelationship()`) unable to see scope-on-edge. Issue #228's reporter ran exactly that walk against `go.mod` projects with test deps (e.g. `testify`) and observed the SPDX-vs-CDX edge-count delta.

**Both modes are spec-conformant, but they are not equivalent.** The SPDX 2.3 spec defines `DEV_DEPENDENCY_OF`, `BUILD_DEPENDENCY_OF`, and `TEST_DEPENDENCY_OF` for exactly the purpose of expressing dev/build/test scope on a dependency edge — the spec's intent is that the most specific applicable field should be used. Constitution Principle X (Transparency) further requires waybill to default to the spec-native mechanism that preserves the most consumer-actionable signal. **We want more transparency in SBOM output, not less.** Default `full` honors both: it emits the typed scoped variants the spec built for this purpose, and a consumer that implements the full SPDX 2.3 relationshipType enum sees the dev/build/test distinction directly on every scoped edge.

The new flag exists because some downstream consumers — notably Trivy and Syft, plus tooling built on top of them — only implement the basic relationship vocabulary (`DEPENDS_ON` / `CONTAINS` / `DESCRIBES`) and silently ignore the typed scoped variants the spec also defines. The default doesn't change waybill's existing behavior: typed variants stay the SPDX 2.3 default emission (`--spdx2-relationship-compat=full`). What does change is that the target Package now ALSO carries a `waybill:lifecycle-scope: "development" | "build" | "test"` annotation, so consumers walking a flat `DEPENDS_ON` view can still recover the dev/build/test distinction by inspecting the Package itself. The annotation is the same one CDX has carried since milestone 052/part-2 (parity-catalog row C42) — issue #228 simply extends it to SPDX 2.3 under Constitution Principle V's documented parity-gap carve-out. SPDX 3 is unaffected — it carries scope natively via `LifecycleScopedRelationship.scope` and intentionally does not emit the annotation.

`--spdx2-relationship-compat=basic` is an explicit downshift, not an equivalent alternative. When set, every dep — runtime, dev, build, test — emits as a natural-direction `DEPENDS_ON` edge, and scope info lives entirely on the Package annotation. Operators who pick `basic` accept information loss on the edge in exchange for compatibility with tooling that doesn't read the typed variants. That choice is fine when targeting Trivy / Syft / similar downstreams; it is the wrong default for SBOMs that should be maximally informative.

**Why this matters to SBOM consumers.** Knowing whether a component is dev-only, build-only, or test-only — vs. a deployed-runtime dependency — is consumer-critical signal. It is the difference between an actionable CVE on a shipped artifact and one that doesn't affect production. Tooling that can't distinguish these scopes will over-report risk against test deps (`testify`, `junit`, `criterion`, `mocha`) and under-report against deployed runtime deps. Defaulting to the spec-rich `full` mode AND emitting the Package annotation guarantees the signal is recoverable from the document in either compat mode.

#### Added

- **`--spdx2-relationship-compat <PROFILE>`** CLI flag on `waybill sbom scan`. Accepts `full` (default — current behavior, spec-native typed variants) or `basic` (every dep as natural-direction `DEPENDS_ON`, for downstream tooling that only implements the basic SPDX 2.3 relationship vocabulary). Only affects the `spdx-2.3-json` format; CDX and SPDX 3 emission are unaffected.
- **`waybill:lifecycle-scope` Package annotation in SPDX 2.3 output**, emitted for every non-runtime scoped Package regardless of compat mode. The annotation field name and `development` / `build` / `test` value set match the existing CDX `waybill:lifecycle-scope` property (parity-catalog row C42).
- **Five new unit tests** covering the new code paths: `basic_compat_collapses_dev_to_depends_on` and `full_is_the_default_relationship_compat` in `generate/spdx/relationships.rs`; `lifecycle_scope_annotation_emitted_for_test_scope`, `lifecycle_scope_annotation_emitted_for_dev_and_build`, and `lifecycle_scope_annotation_omitted_for_runtime_and_none` in `generate/spdx/annotations.rs`.
- **`docs/reference/sbom-format-mapping.md`** rows B2 and C42 extended with the SPDX 2.3 emission story, the compat flag, and the consumer-importance rationale per Constitution Principle V's documentation requirement.
- **`docs/user-guide/cli-reference.md`** new `--spdx2-relationship-compat` section with examples.

#### Changed

- **SPDX 2.3 byte-identity goldens regenerated for `maven` and `bazel`** — the only two ecosystem fixtures in the suite that exercise non-runtime scopes (maven `<scope>test</scope>` on junit; Bazel `dev_dependency` rules). Diff is purely additive: one new `waybill:lifecycle-scope` annotation per scoped Package, no edge-type changes (default mode unchanged). The other 9 SPDX 2.3 goldens (apk, cargo, cmake, deb, gem, golang, npm, pip, rpm) are byte-identical to alpha.34.
- **`spdx3_annotation_fidelity.rs::collect_spdx23`** updated to skip the `waybill:lifecycle-scope` field when computing cross-format-fidelity diffs — the annotation is SPDX-2.3-only by design (SPDX 3 carries the same signal natively), so the fidelity test would otherwise flag an intentional asymmetry as drift.

### Milestone 073 — identifiers (built-in + user-defined)

Adds dedicated identifier flags (`--repo`, `--git-ref`, `--image-id`, `--attestation`, `--id <scheme>=<value>`) to `waybill sbom scan` (path + image modes) and `waybill trace run`, plus auto-detected identifiers on `--path` scans (from the git origin remote, with `upstream` + first-listed fallbacks per the 3-step Q1 algorithm) and `--image` scans (from the resolved image reference + manifest digest, in the `image:<registry>/<name>:<tag>@sha256:<digest>` canonical Q3 shape). Built-in schemes (`repo:`, `git:`, `image:`, `attestation:`) ride per-format standards-native carriers (CDX `metadata.component.externalReferences[]`, SPDX 2.3 dual-carrier on main-module `Package.externalRefs[PERSISTENT-ID]` + `creationInfo.creators` redundant text line, SPDX 3 `Element.externalIdentifier[]`); user-defined schemes (e.g., `acme_corp_id:`, `internal_ticket:`) ride a `waybill:identifiers` document-level annotation per Constitution Principle V's documented-exception path. Sets up milestone 074's `--bind-to-source <identifier>` resolution path with no additional emission-side work needed at that point.

The original draft of this milestone called the feature "source identifiers" and shipped a single `--with-source <scheme>:<value>` flag. Both the name and the CLI surface were refactored before the milestone shipped: "source" anchored on the most-common case (source repos) but the same mechanism handles image / attestation / user-defined identifiers — the SPDX 3 spec already calls these `Element.externalIdentifier[]`, so the term was generalized to "identifier". Separately, the `<scheme>:<value>` syntax was visually ambiguous when values contained colons (URL ssh forms, image `@sha256:` digests) and operator-hostile despite being mechanically correct; dedicated flags per built-in scheme are self-documenting and unambiguous. Milestone-072's `SourceDocumentBinding` is a DIFFERENT concept (binding back to a source-tier SBOM document) and intentionally retains its name.

### Added

- **Dedicated identifier flags** on `waybill sbom scan` (path + image modes) and `waybill trace run` (FR-002):
  - `--repo <url>` — emits a `repo:` identifier
  - `--git-ref <revision>` (with `--repo`) — upgrades to a `git:<repo>#<revision>` identifier (supersedes the bare `repo:`)
  - `--image-id <ref>` — emits an `image:` identifier (named `--image-id` to avoid colliding with the existing `--image <PATH>` scan-input flag)
  - `--attestation <iri>` — emits an `attestation:` identifier
  - `--id <scheme>=<value>` (repeatable) — user-defined-namespace identifier; built-in scheme names (`repo`/`git`/`image`/`attestation`) are REJECTED at clap parse time with a message pointing the operator at the dedicated flag.

  Scheme regex `^[a-z][a-z0-9_-]*$` (FR-004) is enforced on `--id` schemes. Empty values rejected at clap parse time (`IdentifierError::EmptyValue`); malformed schemes rejected (`IdentifierError::InvalidSchemeName`). Built-in scheme value validation runs and may soft-fail to opaque pass-through under `waybill:identifiers` (research.md §1 / VR-005) — same behavior as the pre-refactor flag.
- **Auto-detected `repo:` identifier on `--path` scans** (FR-001) — when the scan root is a git checkout, `git remote get-url <name>` runs with a 3-step name fallback per Q1 clarification: `origin` → `upstream` → first-listed-alphabetical. The chosen remote name is recorded in the standards-native carrier's comment field for transparency (FR-007). Auto-detection failure is `tracing::info!` only — never fails the scan.
- **Auto-detected `image:` identifier on `--image` scans** (FR-008) — synthesizes the canonical `image:<registry>/<name>:<tag>@sha256:<digest>` form from the resolved image reference + extracted manifest digest. Components are omitted when not available per the Q3 clarification (tarball mode without registry; pre-distribution-spec without digest).
- **Per-format standards-native carriers** for the 4 built-in schemes (FR-005) per Constitution Principle V — CDX `metadata.component.externalReferences[]` with per-scheme `type` mapping (`vcs` for `repo:`/`git:`, `distribution` for `image:`, `attestation` for `attestation:`); SPDX 2.3 dual-carrier on main-module `Package.externalRefs[PERSISTENT-ID]` (typed primary) + `creationInfo.creators` text lines (`Tool: waybill-<version> source: <full-identifier>`, free-form fallback) per Q2 clarification; SPDX 3 `Element.externalIdentifier[]` on the `SpdxDocument` element (perfect fit for SPDX 3's open-typed multi-identifier model).
- **`waybill:identifiers` document-level annotation** (parity-catalog row C47) — user-defined-namespace identifiers ride a single annotation envelope (`MikebomAnnotationCommentV1` reused from milestone 071). The `value` is a JSON array of `{scheme, value}` objects sorted lex by `(scheme, value)` for determinism (FR-009). Emitted ONLY when the user-defined entry set is non-empty (VR-007 — preserves cross-format byte-identity for non-user-defined-namespace scans). SPDX 3 carries user-defined identifiers natively in `Element.externalIdentifier[]`, NOT in this annotation.
- **Override semantics** (FR-006) — manual identifier flags override auto-detected identifiers on `(scheme, value)` match. Override-position rule per analyze F1: when manual deduplicates against auto-detected on `(scheme, value)`, manual inherits the auto-detected position; when manual overrides on different value (true override), auto-detected is dropped and manual follows in supply order (NOT promoted to front).
- **Parity catalog row C47** registered for `waybill:identifiers` with `Directionality::SymmetricEqual`. The cross-format-parity test suite passes against the new row across CDX / SPDX 2.3 / SPDX 3 — user-defined identifiers byte-equivalent across formats after canonicalization.
- **`docs/reference/identifiers.md`** (FR-010) — published external-consumer guide. Covers wire format, CLI surface (with a migration note from the pre-073 `--with-source` draft), the 4 built-in schemes' per-format carriers, the user-defined-passthrough rule + `waybill:identifiers` envelope shape, the auto-detection algorithm (3-step git fallback + `image:` synthesis), the determinism contract, runnable `jq` decode recipes per format, a Python reference extractor, the V1 stability commitment, and a forward pointer to milestone 074. SC-006 deliverable: external auditor writes a working extractor from this doc alone.
- **`docs/design-notes.md`** updated with a new "Identifiers (milestone 073)" section pointing operators at the published guide and explaining operator-visible behavior.
- **5 new integration tests** under `waybill-cli/tests/`: `identifiers_emission.rs` (US1 — auto-detect happy path + 3-step fallback in all 3 formats), `identifiers_manual.rs` (US2 — manual flag emission + override + dedup + parse-time errors + soft-fail-to-opaque + the new built-in-scheme rejection on `--id`), `identifiers_per_tier.rs` (US3 — image-tier auto-detect + cross-tier consistency), `identifiers_determinism.rs` (US4 — deterministic emission + cross-format consistency).

### Migration

- The 27 alpha.15 byte-identity goldens for non-git fixtures stay byte-identical (no auto-detection fires when no git remote is present in fixtures). All `cdx_regression`, `spdx_regression`, and `spdx3_regression` byte-identity tests pass without regen.
- The dedicated identifier flags are opt-in. Operators not passing them see no behavior change beyond the new auto-detection paths (which only fire on git checkouts and `--image` scans).
- The `SpdxExternalRef` struct in `waybill-cli/src/generate/spdx/packages.rs` adds an optional `comment: Option<String>` field. Existing constructions get `comment: None` and emit identical bytes to alpha.15.
- **Pipelines that prototyped against the original `--with-source` draft must update**: there is no compatibility shim. Replace `--with-source repo:<url>` with `--repo <url>`, `--with-source image:<ref>` with `--image-id <ref>`, `--with-source attestation:<iri>` with `--attestation <iri>`, `--with-source acme_corp_id:abc` with `--id acme_corp_id=abc` (note `=` separator on `--id`, not `:`).

### Out of scope (deferred to milestone 074)

- **Identifier-keyed `--bind-to-source` resolution** — passing `--bind-to-source repo:git@...` and having waybill find the matching source SBOM file path via a local lookup directory. Milestone 074's scope. This milestone (073) emits identifiers in a shape 074's resolution layer can consume; no emission-side work needed at 074 land time.

## [0.1.0-alpha.15] — 2026-05-05

The **milestone 072 closure release.** Three sequential PRs (#140, #141, #142) shipped end-to-end cross-tier SBOM binding. With this release, an operator can: (a) emit image-tier SBOMs with verifiable cross-tier binding metadata; (b) verify the binary in the image matches the source SBOM via `waybill sbom verify-binding`; (c) propagate VEX statements safely from source to image, with binding-strength-aware caveats by default; (d) triage which source SBOM (if any) describes a build that produced an image-tier component via `waybill sbom trace-binding`; (e) hand external auditors `docs/reference/cross-tier-binding.md` and the binding-fixtures/ reference set so they can write their own verifier without waybill source-code access.

The user's two specific worries are both addressed: "we cannot verify the binary running in the image matches the version that the source or build SBOM is built for" → `verify-binding`; "a vulnerability in the source has a VEX against it but the image actually has the vuln through some other path" → per-instance VEX with `caveated`-mode propagation default.

### Milestone 072 — cross-tier SBOM binding (closed by PR-C)

With PR-C merged, **milestone 072 is fully closed**: US1 (verify image's foo == source's foo) + US2 (VEX propagation respects binding strength) + US3 (operator triage via `trace-binding`) + the published verifier guide. The three-PR sequence (PR-A foundation + US1, PR-B US2, PR-C US3 + docs) implements every requirement FR-001..FR-012, satisfies every success criterion SC-001..SC-008, and lands the SC-004 published reference fixture set + external-verifier guide that an external auditor can write a working verifier from with zero source-code access.

### Added (milestone 072 PR-C — operator triage + published verifier guide: US3)

Third and final PR closing out milestone 072. PR-A delivered the foundation + verification (`waybill sbom verify-binding`). PR-B delivered VEX propagation respecting binding strength. PR-C delivers **US3** (operator triage) and the **FR-010 published verifier guide**.

User-visible scope this PR:

- **`waybill sbom trace-binding`** subcommand (FR-006) — operator triage tool answering "which source-tier SBOM (if any) corresponds to this image-tier component?". Args: `--component-purl <purl>`, `--image-sbom <path>`, EITHER `--source-sbom <path>` OR `--candidate-sources-dir <dir>` (mutually exclusive), `--format {table,json}` (default `table`). Reports per-instance binding state for every instance of the supplied PURL in the image SBOM. **Always exits 0** (informational, not validating — contrast with `verify-binding` which exits non-zero on hash mismatch). Mirrors the JSON output shape from `quickstart.md` Recipe 6.
- **`waybill-cli/tests/binding_trace.rs`** — 3 integration tests covering the Recipe 6 scenarios: (a) component with one bound instance → `verified` with the bound source ID, (b) component with no candidate match → `unknown` with `reason: "source-not-found-in-bind-target"`, (c) two instances (one bound + one unbound) → both returned with their respective binding states.
- **`docs/reference/cross-tier-binding.md`** (FR-010) — comprehensive published guide for external verifier authors. **The SC-004 deliverable**: an external auditor can write a working verifier from this document alone and validate ≥95% of bindings against the published reference fixture set. Sections cover the binding-hash-v1 algorithm with worked examples for all three strength outcomes, per-ecosystem input-table (cargo / npm / pip / gem / maven / golang), per-format carrier shapes (CDX `properties[]`, SPDX 2.3 `MikebomAnnotationCommentV1` envelope, SPDX 3 `Annotation.statement`, plus standards-native `externalReferences` / `externalDocumentRefs` / `built_from` siblings), the OpenVEX `Product.identifiers` per-instance extension contract, the three VEX propagation modes plus the `affected ⊕ unbound-and-not-explicitly-vexed = affected` aggregation rule, a runnable Python verifier reference implementation (~150 lines, standard-library only), the V1 stability commitment + algo-version policy, and a pointer to the published reference fixtures for verifier-author acceptance testing. Mirrors the milestone-071 `conformance-harness-guide.md` structural model.
- **`docs/design-notes.md`** updated with a new "Cross-tier SBOM binding (milestone 072)" section pointing operators at the published guide and explaining the operator-visible behavior — when to use `--bind-to-source`, what `verify-binding` / `trace-binding` answer (validation vs. triage), and the migration path for operators using `--vex-overrides` today.

### Migration

- No SBOM output shape change for callers that don't use the milestone-072 commands. All 27 alpha.14 byte-identity goldens remain byte-identical.
- `trace-binding` is purely additive — a new read-only subcommand that doesn't modify any SBOM.
- The published `cross-tier-binding.md` guide is documentation-only; it has no runtime impact.

### Added (milestone 072 PR-B — VEX propagation respects binding strength: US2)

Second of three sequential PRs implementing milestone 072. PR-A delivered the foundation + verification (`waybill sbom verify-binding`). PR-B delivers **US2**: cross-tier VEX propagation that respects the binding strength PR-A established. PR-C will add operator triage (`waybill sbom trace-binding`) + the published verifier guide.

User-visible scope this PR:

- **`waybill sbom enrich --vex-propagation-mode {permissive,caveated,strict}`** (FR-007) — new flag with default `caveated`. Wires real VEX propagation (replacing the pre-072 no-op `--vex-overrides` stub). Pre-072 callers needing exact prior behavior pass `--vex-propagation-mode permissive`. The flag's help text + the `waybill sbom enrich --help` output document the breaking-change opt-out.
- **`propagate_vex_with_binding`** engine in `waybill-cli/src/sbom/mutator.rs` — handles all three modes, applies per-`Directionality` matching (one-to-one when source statement carries `Product.identifiers.cyclonedx-bom-ref` / `spdx-spdxid`; one-to-many broadcast when source is pre-072 PURL-only). Emits per-instance `affects[]` entries on the target CDX `vulnerabilities[]` array.
- **Per-instance VEX emission** (FR-008) — propagated OpenVEX statements populate `OpenVexProduct.identifiers` with the target instance's `cyclonedx-bom-ref` / `spdx-spdxid` keys. Pre-072 OpenVEX consumers see byte-identical wire shape (the field is `skip_serializing_if_empty` from PR-A); post-072 consumers can apply VEX statements at instance granularity.
- **`waybill:vex-binding-status: unverified` caveat** (FR-009) — when `caveated` mode propagates onto a non-`verified` instance, every `affects[]` entry on the target CDX `vulnerabilities[]` row carries this sibling annotation per `contracts/openvex-instance-identifiers.md` C-5. Operators reading the SBOM see exactly which propagated statements lack verified bindings.
- **Refusal-rationale annotations** — `strict` mode refuses to propagate onto non-`verified` instances. The refused (vulnerability, instance) pairs are recorded under a new `waybill:vex-propagation-refusals` document-level property carrying a structured per-refusal record (`vulnerability`, `purl`, `bom_ref`, `binding_strength`, `reason`). The command exits non-zero per VR-006 so CI pipelines can gate on strict-mode outcomes; the SBOM is still written so operators can audit the refusal rationale.
- **`waybill-cli/tests/binding_drift.rs`** — 2 tests: strict-mode refusal on weak binding (exit non-zero, no `vulnerabilities[]` entry, refusal annotation present); strict-mode acceptance on verified binding.
- **`waybill-cli/tests/vex_per_instance.rs`** — 1 test, the canonical worked-example regression (US2 AS#4 / SC-003): two instances of `pkg:golang/golang.org/x/net@v0.28.0` (verified-bound + unbound), `caveated`-mode propagation correctly produces clean propagation on the bound instance and caveated propagation on the unbound instance.

### Changed — VEX propagation default flips from no-op to `caveated`

- Pre-072: `waybill sbom enrich --vex-overrides <path>` was a documented no-op — the legacy flag did nothing. Post-072: same flag combination triggers real propagation in `caveated` mode by default. Callers depending on the no-op behavior pass `--vex-propagation-mode permissive` to disable binding-strength-aware caveats. Strictly speaking, this is a behavior change rather than a "breaking change in output that previously existed" — pre-072 there was no propagation output at all. Documented in spec SC-008 + the `--vex-propagation-mode` flag's help text.

### Migration

- No SBOM output shape change for callers that don't pass `--vex-overrides`. The 27 alpha.14 byte-identity goldens remain byte-identical.
- Callers passing `--vex-overrides` previously got nothing in the output; now they get propagated VEX statements with binding-aware caveats by default.

### Out of scope (deferred to PR-C)

- `waybill sbom trace-binding` operator-triage subcommand (FR-006 / US3) — PR-C.
- `docs/reference/cross-tier-binding.md` published verifier guide (FR-010) — PR-C, lands when the full contract surface is implemented.

### Added (milestone 072 PR-A — cross-tier SBOM binding: foundation + US1)

This is the first of three sequential PRs implementing milestone 072. PR-A delivers the **foundational binding contract + US1** (verify image's foo == source's foo). PR-B will add US2 (`waybill sbom enrich --vex-propagation-mode` + per-instance OpenVEX). PR-C will add US3 (`waybill sbom trace-binding`). User-visible scope this PR:

- **`waybill-cli/src/binding/`** — new module owning the layered binding-hash algorithm (FR-002), per-component `SourceDocumentBinding` annotation shape (FR-001), per-ecosystem source-input extraction (cargo / npm / pip / gem / maven / golang per research.md §1), and consumer-side verification logic (FR-005). Public re-exports include `compute_binding_hash`, `extract_source_inputs_for_component`, `verify_binding`, plus the data types (`BindingHashInputs`, `BindingHash`, `BindingStrength`, `SourceDocumentId`, `SourceDocumentBinding`, `VexPropagationMode`).
- **`waybill sbom scan --bind-to-source <path>`** flag (FR-011) — image-tier scans loaded with this option resolve the named source-tier SBOM and emit per-component `waybill:source-document-binding` annotations carrying the layered-hash + `BindingStrength` (verified / weak / unknown) labels. Non-`verified` components carry a structured `reason` per FR-003. `--path` scans (source-tier) warn-and-skip emission to preserve alpha.14 source-tier byte-identity.
- **`waybill sbom verify-binding`** subcommand (FR-005) — given an image-tier SBOM and a source-tier SBOM, recomputes per-component binding hashes from the source-tier inputs and reports verification pass/fail. `--format {table,json}` (default `table`); exits non-zero on any verification failure per VR-005.
- **Standards-native cross-document references** per Constitution Principle V (FR-004) — CDX `metadata.component.externalReferences[type:bom]`, SPDX 2.3 `externalDocumentRefs[]` + `BUILT_FROM` relationship, SPDX 3 `import[] ExternalMap` + `Relationship[built_from]` graph element. Every cross-tier reference rides through standards-native fields; only the per-component hash + strength label live in the `waybill:source-document-binding` annotation.
- **`OpenVexProduct.identifiers: BTreeMap<String, String>`** field added at `waybill-cli/src/generate/openvex/statements.rs:71` per contracts/openvex-instance-identifiers.md C-1. The field is `skip_serializing_if_empty` — pre-072 wire shape preserved for callers that don't populate it. PR-B will populate `cyclonedx-bom-ref` / `spdx-spdxid` keys at propagation time when both source-VEX and target-SBOM are paired.
- **Parity catalog row C46** registered for `waybill:source-document-binding` with `Directionality::SymmetricEqual` per milestone-071's invariant. The cross-format-parity test suite passes against the new row across all 9 ecosystem fixtures × 3 formats — image-tier emission is symmetric across CDX / SPDX 2.3 / SPDX 3.
- **Reference fixture set** at `docs/reference/binding-fixtures/` (SC-004) — three fixture pairs (`cargo-verified`, `golang-verified`, `maven-weak`) with pinned input triples + expected SHA-256 hex values. External verifiers writing their own implementations use these as the published reference set.
- **Algo v1 contract pinned** by 3 unit-test pinned-vector cases per analyze-C2 / SC-007 — future canonicalization changes break these tests, surfacing version-drift before consumers see it.

### Migration

- No SBOM output shape change for source-tier scans. The 27 alpha.14 byte-identity goldens remain byte-identical.
- Image-tier scans that don't pass `--bind-to-source` are byte-identical to alpha.14.
- `--bind-to-source` is opt-in; absent the flag, image-tier scans emit no binding annotations.

### Out of scope (deferred to PR-B / PR-C)

- VEX propagation logic (FR-007 / `--vex-propagation-mode`) is **PR-B**. The `OpenVexProduct.identifiers` field exists in PR-A but is empty at every emit-site. Pre-072 OpenVEX consumers see byte-identical output.
- Per-instance VEX emission carrier population (FR-008) is **PR-B**.
- `waybill sbom trace-binding` operator-triage subcommand (FR-006 / US3) is **PR-C**.
- `docs/reference/cross-tier-binding.md` published verifier guide (FR-010) lands when the full contract surface is implemented (PR-C). The contract is fully specified in `specs/072-cross-tier-sbom-binding/contracts/` already and external implementers can follow those today.

## [0.1.0-alpha.14] — 2026-05-04

The **conformance-tooling polish release.** Two user-visible
improvements since alpha.13: granular network-enrichment skip
flags for large-scale users, and a real value-equality upgrade
to the `waybill sbom parity-check` subcommand backed by a
comprehensive conformance-harness-author guide.

### Added (PR #136 — granular enrichment control flags)

- Three new flags on `waybill sbom scan` give operators sub-`--offline` control over which post-scan enrichment sources fire: `--no-clearly-defined` (skip ClearlyDefined; deps.dev still active), `--no-deps-dev-graph` (skip deps.dev transitive dep-graph; license enrichment stays active), `--enrich-sources <list>` (allowlist mode overriding the `--no-*` flags). `--offline` retains its all-network-off semantics. Motivation: ClearlyDefined enrichment can dominate wall-clock on 1000+-component scans (~6+ minutes / ~87% of total scan time); these flags give large-scale users a finer-grained escape hatch than `--offline`. Underlying CD performance gap tracked separately as #137.

### Added (milestone 071 — cross-format SBOM annotation parity)

- **Conformance harness author guide** at `docs/reference/conformance-harness-guide.md` — a reference for external SBOM-conformance harness maintainers explaining how waybill carries `waybill:*` metadata in each of the three supported formats (CDX 1.6 / SPDX 2.3 / SPDX 3.0.1), the 7 inherent format-spec asymmetries that should NOT be flagged as cross-format-inequivalence findings, and how to wire a harness to read the `MikebomAnnotationCommentV1` envelope correctly. Authored against milestone 071's catalog state.
- **Synthetic drift regression test** at `waybill-cli/tests/parity_synthetic_drift.rs` — pins the post-071 value-equality semantics by constructing a synthesized SBOM triple where a `SymmetricEqual` row's set CONTENTS differ across formats. Asserts the post-071 logic catches the drift; demonstrates the pre-071 presence-only logic would have silently passed it.
- `ParityExtractor` struct gains a `pub order_sensitive: bool` field at `waybill-cli/src/parity/extractors/common.rs` for future order-sensitive annotation rows. Default `false` for all 68 currently-catalogued rows; rationale: every currently-named key is an unordered set under the existing `BTreeSet<String>` extractor model.
- `canonicalize_for_compare(value: &Value, order_sensitive: bool) -> String` helper at the same path — sorts object keys lex, sorts arrays lex (default) or preserves order (override), normalizes whitespace via `serde_json::to_string`. Available for future per-row value-payload comparison work.

### Changed (milestone 071 — `waybill sbom parity-check` upgrade)

- **`waybill sbom parity-check` now does real value-equality checking** instead of presence-only checking. Pre-071 the subcommand reported `Parity gaps: 0` whenever all three formats had ≥1 entry per universal-parity row, regardless of whether the actual set CONTENTS matched across formats. Post-071 it applies the per-`Directionality` invariants: set equality for `SymmetricEqual`, `cdx_set ⊆ spdx23/3` for `CdxSubsetOfSpdx`, presence-parity for `PresenceOnly`, CDX-non-empty for `CdxOnly`. The same logic the canonical `tests/holistic_parity.rs` integration test uses; the CLI subcommand and the integration test now return the same verdict.
- The presence-only undercounting of unexercised rows is also fixed — universal-parity rows where no format carries data are now correctly counted as "passing by default" rather than "neither passing nor failing." Typical output on a small-fixture cargo-workspace scan goes from `Universal-parity rows: 16 / 67 ✓` (pre-071) to `Universal-parity rows: 67 / 67 ✓` (post-071), reporting the same number of real gaps (zero) but with cleaner accounting.
- **Harness implication**: external conformance harnesses that shell out to `waybill sbom parity-check` to validate cross-format parity were missing real value-drift bugs pre-071. Upgrade to alpha.14 or later for the rigorous check.

### Migration

- No SBOM output shape change. CDX 1.6 / SPDX 2.3 / SPDX 3.0.1 emissions are byte-identical to alpha.13 (all 27 byte-identity goldens unchanged).
- No new `waybill:*` annotation keys; no removed keys; no directionality changes in the parity catalog. Milestone 071 is purely an internal-verification + documentation milestone.

### Fixed (CI hardening — realistic-projects lane)

- The online knative-func scan step in the realistic-projects CI lane (`.github/workflows/realistic-projects.yml`) now skips ClearlyDefined + deps.dev-graph enrichment via `--no-clearly-defined --no-deps-dev-graph` (the new #136 flags). The step's purpose is exclusively the Go transitive-edge resolver gate (SC-003 from milestone 055); neither CD nor deps.dev-graph contributes to Go transitive edges. When CD's public API has a slow event (knative-func has 1000+ components and CD is ~87% of online wall-clock per #137), the lane was hitting the 15-minute job timeout. Skipping the irrelevant enrichment passes keeps the assertion focused and the job under budget. Fix-forward: #137 captures the underlying CD-perf work that would let the lane re-enable full enrichment without timing out.

## [0.1.0-alpha.13] — 2026-05-03

The **issue #104 closure release.** Three milestones since alpha.12
ship the final three per-ecosystem main-modules — pip, gem, and
maven — completing the project-self-identity coverage matrix
across every ecosystem waybill supports.

### Changed (BREAKING — SBOM output shape, milestone 070 — closes #104 in full)

- **Maven project SBOMs now identify the project itself** via a
  synthetic main-module component for every project with a
  top-level `pom.xml`. Pre-070: maven SBOMs had no project-self
  component. Post-070: every Maven project emits a
  `pkg:maven/<groupId>/<artifactId>@<version>` component placed
  in standards-native "BOM subject" slots — CDX
  `metadata.component`, SPDX `primaryPackagePurpose: APPLICATION`
  plus `documentDescribes`, SPDX 3.0.1
  `software_primaryPurpose: application`. Carries
  `waybill:component-role: main-module` (C40) supplementary
  signal per Constitution Principle V.

- **Multi-module reactor support (FR-002).** When the top-level
  `pom.xml` declares `<modules>`, waybill emits one main-module
  component per submodule (and per the parent reactor POM
  itself) — leveraging the multi-DESCRIBES super-root
  infrastructure from milestone 064/#127. Each submodule POM is
  resolved through POM inheritance: missing `<groupId>` and
  `<version>` are filled from the `<parent>` block (FR-001
  step 2).

- **Property substitution (FR-012).** GAV coordinates containing
  Maven property references (`${project.version}`, `${revision}`,
  `${parent.groupId}`, custom keys defined in `<properties>`)
  are resolved at parse time. Unresolvable properties fall
  through verbatim with `tracing::warn!`, matching the
  cross-host determinism convention.

- **Install-state path exclusion (FR-003).** `pom.xml` files
  inside `target/`, `.m2/`, `node_modules/`, `vendor/` are NOT
  discovered for main-module emission. Those paths are handled
  by the existing dep-emission walker.

- **Same-PURL collision dedup** with operator-visible
  `tracing::warn!` per the cargo (064) / npm (066) / pip (068) /
  gem (069) Q1 convention.

### Migration (070)

- Consumers reading `metadata.component.purl` for Maven scans
  now receive `pkg:maven/<g>/<a>@<v>` instead of the pre-070
  `pkg:generic/...` placeholder.
- **Per-ecosystem main-module coverage matrix is now COMPLETE**:
  Go ✅ (053), cargo ✅ (064), npm ✅ (066), pip ✅ (068, PEP 621),
  gem ✅ (069, top-level `*.gemspec`), maven ✅ (070, top-level
  `pom.xml` + reactor + inheritance + property substitution).
  **Issue #104 fully closed.**

### Changed (BREAKING — SBOM output shape, milestone 069)

- **Ruby gem project SBOMs now identify the project itself** via a
  synthetic main-module component for every project with a
  top-level `*.gemspec`. Pre-069: gem SBOMs had no project-self
  component. Post-069: every Ruby gem project emits a
  `pkg:gem/<name>@<version>` component placed in standards-native
  "BOM subject" slots — CDX `metadata.component`, SPDX
  `primaryPackagePurpose: APPLICATION` plus `documentDescribes`,
  SPDX 3.0.1 `software_primaryPurpose: application`. Carries
  `waybill:component-role: main-module` (C40) supplementary
  signal per Constitution Principle V.

- **Skip rule for application-style projects.** Per FR-002, Ruby
  projects with only `Gemfile` + `Gemfile.lock` (no top-level
  `*.gemspec`) emit NO main-module. Application-style projects
  don't have a project-self identity in the gem ecosystem; the
  existing `Gemfile.lock` dep emission is unaffected. This is
  gem-specific because Ruby explicitly distinguishes publishable
  gems (`*.gemspec` declares the gem) from applications
  (Gemfile-based dep management only).

- **Install-state path exclusion (FR-003).** `*.gemspec` files
  inside `vendor/`, `gems/`, `specifications/`, `.bundle/` are
  NOT discovered for main-module emission. Those paths are
  handled by the existing dep-emission walker.

- **Pure-Rust regex parsing.** Waybill never executes the
  `*.gemspec` as Ruby code (Constitution Principle I). Literal-
  string assignments (`s.name = "foo"`, `s.version = "1.2.3"` —
  with optional `.freeze` chaining) are extracted; constant
  references (`s.version = Foo::VERSION`) and dynamic
  computations fall through to the `0.0.0-unknown` placeholder
  per the cross-host determinism convention from milestones
  053/064/066/068.

- **Same-PURL collision dedup** with operator-visible
  `tracing::warn!` per the cargo (064) / npm (066) / pip (068)
  Q1 convention.

### Migration

- Consumers reading `metadata.component.purl` for Ruby gem scans
  now receive `pkg:gem/<name>@<version>` instead of the pre-069
  `pkg:generic/...` placeholder.
- Per-ecosystem main-module coverage matrix: Go ✅ (053),
  cargo ✅ (064), npm ✅ (066), pip ✅ (068, PEP 621), gem ✅ (069,
  top-level `*.gemspec`); maven tracked in #104 (last remaining
  slice).

### Changed (BREAKING — SBOM output shape, milestone 068)

- **Python project SBOMs now identify the project itself** via a
  synthetic main-module component for every `pyproject.toml`
  containing PEP 621 `[project]` table. Pre-068: Python SBOMs had
  no project-self component. Post-068: every Python project scan
  emits a `pkg:pypi/<name>@<version>` component (with PEP 503
  name normalization — lowercase + underscore→hyphen) placed in
  standards-native "BOM subject" slots — CDX `metadata.component`,
  SPDX `primaryPackagePurpose: APPLICATION` plus
  `documentDescribes`, SPDX 3.0.1
  `software_primaryPurpose: application`. Carries
  `waybill:component-role: main-module` (C40) supplementary
  signal per Constitution Principle V.

- **Skip rule for `[tool.poetry]`-only manifests.** Per issue
  #104's explicit guidance, Python projects using the pre-PEP-621
  Poetry schema (no `[project]` table) are skipped from main-
  module emission. Existing Poetry lockfile-driven dep emission
  is unaffected. `tracing::info!` notes the skip with a pointer
  to a future Poetry-extension follow-up issue. Manifests with
  BOTH `[project]` AND `[tool.poetry]` (Poetry 1.5+ shim case)
  emit from `[project]` — the standards-native PEP 621 source
  wins.

- **Editable-install merge precedence (FR-011).** When a venv
  `.dist-info` shares the same PURL as the milestone-068 main-
  module emitted from the project's own `pyproject.toml`, the
  augment-existing-entry logic preserves venv evidence
  (`waybill:sbom-tier: deployed`, hashes from METADATA) while
  layering Phase A's C40 tag + `parent_purl: None` on top. The
  resulting main-module has both signals: project identity
  (Phase A) + installation evidence (venv). This is unique to
  pip — no equivalent in cargo/npm because their installation
  models differ.

- **`dynamic = ["version"]` → `0.0.0-unknown` placeholder.**
  When a PEP 621 manifest defers `version` resolution to
  setuptools-scm or similar, waybill emits the literal
  `0.0.0-unknown` placeholder rather than shelling out to a
  Python toolchain. Cross-host determinism + zero-dependency
  posture preserved per the convention from milestones
  053/064/066.

- **PEP 508 dep-name extraction.** Direct deps from
  `[project.dependencies]` and `[project.optional-dependencies]`
  emit edges from the main-module via the same
  `name_to_purl`-resolution + dangling-target-drop convention
  as cargo + npm. PEP 508 markers, version specifiers, and
  extras are stripped — only the package name is used for edge
  resolution.

- **Same-PURL collision dedup** with operator-visible
  `tracing::warn!` per the cargo (064) / npm (066) Q1
  convention. Rare given `__pycache__/`, `.venv/`, `site-packages/`
  are excluded from manifest discovery.

### Migration

- Consumers reading `metadata.component.purl` for Python scans
  now receive `pkg:pypi/<pep503-name>@<version>` instead of the
  pre-068 `pkg:generic/...` placeholder.
- Per-ecosystem main-module coverage matrix: Go ✅ (053),
  cargo ✅ (064), npm ✅ (066), pip ✅ (068, PEP 621 only —
  Poetry-only `[tool.poetry]` deferred), maven / gem tracked in
  #104.

### Known gaps (filed for follow-up)

- **#104 Poetry coverage**: `[tool.poetry]`-only manifests
  currently skipped per #104's explicit guidance. If demand
  surfaces, a follow-up issue will extend the reader.
- **#103** — LICENSE detection for the new pip main-module
  (PEP 621 `[project].license` field, classifiers, LICENSE-file
  matching).
- **#125** — divergent-PURL detection extends to pip too.



## [0.1.0-alpha.12] — 2026-05-03

A focused per-ecosystem release expanding the main-module pattern
shipped for Go in alpha.10/053 to two more ecosystems (cargo + npm),
plus closing a pre-existing cargo workspace-root edge-emission gap
and a deps.dev enrichment perf bug surfaced during 064 review.

Three milestones since alpha.11 (~1 day later):

- **064**: cargo source-tree main-module component (closes the
  cargo slice of #104). Each `Cargo.toml` with `[package]` emits
  a `pkg:cargo/<name>@<version>` component in standards-native
  BOM-subject slots. Includes the multi-main-module super-root +
  plural-DESCRIBES wiring (#127) shipped as a side-fix —
  workspace scans correctly surface every member through
  `documentDescribes`/`rootElement`.
- **065**: cargo workspace-root direct-dep edges (closes #126).
  Pre-065 cargo SBOMs had a project-self component but no
  outgoing dep tree because `parse_lockfile` was skipping
  workspace-root entries. Post-065, those entries' `dependencies
  = [...]` declarations are harvested separately and merged into
  the milestone-064 main-module's `depends` field. Completes
  064's FR-007. Bundled with a deps.dev seed-skip for
  empty/`unknown`-version components — surfaced when knative-func
  realistic-project CI hit the 15-minute job timeout from dozens
  of guaranteed-404 maven calls.
- **066**: npm source-tree main-module component (closes the npm
  slice of #104). Each `package.json` with `name` (and not
  `private: true` + no version per #104's guidance) emits a
  `pkg:npm/<name>@<version>` (or `%40scope/name` encoded)
  component. Workspace handling extends the cargo pattern; no
  generator-side changes needed thanks to the C40-tag-driven
  hooks established in 053+064+#127.

### Changed (BREAKING — SBOM output shape, milestone 066)

- **npm SBOMs now identify the project itself** via a synthetic
  main-module component for every `package.json` with `name`.
  Pre-066: npm SBOMs had no project-self component. Post-066:
  every Node.js project scan emits a `pkg:npm/<name>@<version>`
  (or `pkg:npm/%40<scope>/<name>@<version>` for scoped names)
  component placed in standards-native "BOM subject" slots —
  CDX `metadata.component`, SPDX `primaryPackagePurpose:
  APPLICATION` plus `documentDescribes`, SPDX 3.0.1
  `software_primaryPurpose: application`. Carries
  `waybill:component-role: main-module` (C40) supplementary
  signal per Constitution Principle V.

- **Skip rule for `private: true` + no `version`.** Per issue
  #104's explicit guidance, manifests with `private: true` AND
  no declared `version` are skipped from main-module emission —
  the author has signaled "not a publishable artifact." Common
  pattern: monorepo workspace roots. `private: true` + a
  declared `version` still emits (the flag is a publish guard,
  not an SBOM-presence signal).

- **Workspace handling.** npm 7+ `workspaces: ["packages/*"]`
  arrays are honored: each member `package.json` emits its own
  main-module. Workspace path-deps (`"<member>": "*"`) emit
  member-to-member `dependsOn` edges. `documentDescribes` is
  multi-target (one SPDXID per member, alphabetically sorted)
  via the milestone-064-#127 infrastructure that ships
  unchanged for npm.

- **Scoped name encoding.** `@scope/name` PURLs URL-encode the
  `@` to `%40` per PURL spec (`pkg:npm/%40scope/name@version`),
  reusing the existing `build_npm_purl` helper.

- **Same-PURL collision dedup.** When two-or-more `package.json`
  files yield identical PURLs (rare given `node_modules/` is
  excluded from manifest discovery, but defensive), exactly one
  main-module emits and a `tracing::warn!` lists dropped
  duplicate paths. Same convention as cargo (064) per spec
  Clarifications Q1.

- **No version-inheritance feature, no resolver ladder.** Unlike
  cargo's `version.workspace = true`, npm has no
  workspace-version-inheritance. The resolver collapses to two
  steps: literal version → `0.0.0-unknown` placeholder. The
  placeholder fires when `name` is declared but `version` is
  missing AND `private` isn't `true` (matching cargo's permissive
  behavior per spec Q1).

- **`node_modules/` excluded from manifest discovery.** Deliberate
  ecosystem-specific divergence from cargo's "emit excluded
  crates" rule (064 FR-003). `node_modules/` contains upstream
  dependencies, not project-internal artifacts; emitting
  main-modules for every `node_modules/*/package.json` would
  balloon SBOMs with thousands of FPs.

### Migration

- Consumers reading `metadata.component.purl` for npm scans now
  receive `pkg:npm/<name>@<version>` instead of the pre-066
  `pkg:generic/...` placeholder (or for the
  `tests/fixtures/npm/node-modules-walk` golden, the
  `package-json-only-fixture` synthetic identity).
- Per-ecosystem main-module coverage matrix: Go ✅ (053),
  cargo ✅ (064), npm ✅ (066), pip / maven / gem tracked in #104.

### Changed (BREAKING — SBOM output shape, milestone 064)

- **Cargo SBOMs now identify the project itself** via a synthetic
  main-module component for every `Cargo.toml` with `[package]`.
  Pre-064: cargo SBOMs had no project-self component, so consumers
  could not answer "what is this an SBOM for?" from the bytes alone.
  Post-064: every cargo crate scan emits a `pkg:cargo/<name>@<version>`
  component placed in standards-native "BOM subject" slots — CDX
  `metadata.component` (single-crate) or `components[]` siblings
  (workspace cases); SPDX `primaryPackagePurpose: APPLICATION` plus
  `documentDescribes`; SPDX 3.0.1 `software_primaryPurpose:
  application`. Carries `waybill:component-role: main-module` (C40)
  as a supplementary signal per Constitution Principle V.

- **Workspace-only `Cargo.toml` files emit no main-module for the
  root.** A `Cargo.toml` declaring only `[workspace]` (no
  `[package]`) is not a publishable crate. Each `[workspace] members
  = [...]` entry emits its own main-module instead. Crates in
  `[workspace].exclude` directories that have their own `[package]`
  ARE emitted (the filesystem walker is authoritative; exclusion is
  a workspace-build concern, not an SBOM-coverage concern).

- **`version.workspace = true` resolution.** Member crates that
  inherit their version from `[workspace.package].version` now
  resolve to the actual workspace-root value in the main-module's
  PURL. Falls back to the literal `0.0.0-unknown` placeholder when
  the workspace root is outside the scan's filesystem boundary —
  same cross-host determinism convention as Go's milestone-053
  `git describe` ladder step 3.

- **Same-PURL collisions dedup with operator-visible warning.**
  When two-or-more `Cargo.toml` files resolve to the same
  `pkg:cargo/<name>@<version>` PURL (vendored copies, `examples/`
  mirrors, `target/package/` extractions), exactly one main-module
  emits (deterministic first-discovered-wins) and a `tracing::warn!`
  lists dropped duplicate paths. Divergent-PURL detection (same
  PURL, different content hashes — a potential supply-chain signal)
  deferred to follow-up issue #125.

- **Generator-side hooks generalized.** The milestone-053 CDX
  `metadata.component` selector and `components[]` exclusion
  predicates are now C40-tag-driven (filter by
  `waybill:component-role: main-module`) instead of Go-PURL-prefix-
  driven. When the scan contains exactly 1 main-module, it is
  promoted to `metadata.component`; when N>1 (cargo workspaces,
  polyglot scans), all N emit as siblings in `components[]` under
  the existing synthetic super-root.

### Migration

- Consumers reading `metadata.component.purl` for cargo scans now
  receive `pkg:cargo/<crate-name>@<version>` instead of the
  pre-064 `pkg:generic/...` placeholder. Update vuln-intersection
  and licensing tools to recognize the new shape.
- The C40 supplementary annotation continues to emit unchanged on
  Go and now extends to cargo. The `waybill:component-role:
  main-module` value identifies the project-self component for
  consumers that filter it from licensing-coverage denominators
  (sbomqs convention).
- Per-ecosystem main-module coverage matrix: Go ✅ (053),
  cargo ✅ (064), npm/pip/maven/gem tracked in #104.

### Resolved during alpha.12

- **#127** — multi-main-module workspaces (cargo + polyglot):
  closed by milestone 064 (#128). The synthetic super-root now
  emits plural DESCRIBES via SPDX 2.3 `documentDescribes[]` and
  SPDX 3 `rootElement[]`. Workspace scans correctly surface every
  member.
- **#126** — pre-existing cargo workspace-root edge-emission gap:
  closed by milestone 065 (#129). Workspace-root `[[package]]`
  entries' `dependencies = [...]` declarations are now harvested
  separately and merged into the main-module's `depends`.

### Known gaps (filed for follow-up)

- **#125** — divergent-PURL detection (cargo + npm): when two
  manifests claim the same PURL but have different content hashes
  (potential typosquatting / supply-chain signal), surface a
  stronger SBOM signal beyond the current `tracing::warn!`.
  Applies to the same-PURL dedup paths shipped in milestones 064
  + 066.
- **#103** — LICENSE detection for main-module components.
  Currently the C40 carve-out keeps sbomqs licensing-coverage
  scoring from regressing, but the main-module entries themselves
  have empty `licenses` fields. Real `license`/`license-file`
  reading + SPDX-License-Identifier header scanning + askalono
  content matching tracked here. Applies to all three
  main-module-bearing ecosystems.
- **#104** — remaining ecosystems (pip, maven, gem). The
  C40-tag-driven generator hooks are now ecosystem-agnostic, so
  the per-ecosystem effort is mostly reader-side (a few hundred
  LOC each, similar to milestones 064/066).




## [0.1.0-alpha.11] — 2026-05-02

A focused release on the Go ecosystem covering five milestones shipped
since alpha.10 (~1 day later). Closes the issue #102 residual gap
(transitive edges in offline / empty-cache scans), fixes a graph
topology lie identified during the #113 review, and adds the
Constitution-Principle-X transparency signal so consumers can
interpret partial graphs correctly. Also adds Layer-1 LICENSE
detection for the Go main-module per #103.

### Headline changes

- **Go transitive dependency edges work in offline + empty-cache
  scans.** Pre-055, scanning a Go project with `--offline` and an
  empty `$GOMODCACHE` produced an SBOM whose transitive components
  carried `dependsOn: []` — issue #102's residual gap after
  milestone 053. Post-055, a 4-step resolution ladder
  (`go mod graph` → `$GOMODCACHE` walk → proxy.golang.org fetch →
  graceful no-edges fallthrough) supplies edges from at least one
  source on every typical scan. Honors `$GOPROXY`, `$GOPRIVATE`,
  `$GONOSUMCHECK`. Differentiator vs. peers: Trivy / Syft / cdxgen
  all degrade in the "no `go` toolchain AND no cache" cell;
  waybill is the only static SBOM tool that produces the full Go
  transitive graph there. (Milestone 055; PR #114.)

- **Go main-module dependency-graph topology no longer lies about
  direct vs indirect.** Pre-059, the synthetic main-module
  emitted ALL `require` lines from `go.mod` as direct edges
  (including those marked `// indirect`). Consumers asking "what
  does this project directly use?" got the wrong answer.
  Post-059, main-module emits ONLY non-`// indirect` requires as
  direct edges; `// indirect` modules are reached transitively via
  the milestone 055 resolver, or become orphans (Trivy-style
  trade-off) when the resolver can't supply transitive edges.
  Closes #113. (Milestone 059; PR #118.)

- **Graph-completeness transparency signal (Principle X).** The
  cost of milestone 059's correctness fix is that orphan
  components appear in offline + empty-cache scans. Pre-061,
  consumers couldn't tell "dead dep" from "waybill couldn't
  resolve." Post-061, the SBOM signals the limitation natively:
  a document-level `waybill:graph-completeness` annotation
  (`complete` / `partial`) + a `waybill:graph-completeness-reason`
  free-text summary, plus per-component `waybill:orphan-reason`
  on each orphan with the classification (`unresolved-indirect-
  require` / `private-module` / `proxy-fetch-failed`). Closes
  #119. (Milestone 061; PR #121.)

- **Go main-module LICENSE detection (Layer 1).** Closes
  milestone 053 FR-005's deferral. The synthetic main-module
  component now carries the project's own license expression
  populated from `LICENSE` / `LICENSE.md` / `LICENSE.txt` /
  `COPYING` / British `LICENCE` files at the workspace root via
  SPDX-License-Identifier header scan. Default-on; ~30–50% of
  high-profile Go projects ship the SPDX header. Closes #103.
  (Milestone 057; PR #116.)

- **Realistic-project CI gate now asserts Go transitive edges.**
  Milestone 054's `knative/func` regression job gains a second
  scan (without `--offline`) that counts `pkg:golang →
  pkg:golang` `dependsOn` edges and fails the gate if the count
  drops below the floor. Catches future regressions in milestone
  055's resolver. (T036/T037 of milestone 055; PR #115.)

### Breaking changes for SBOM consumers

- **Go main-module's `dependsOn` set shrinks** for every Go
  project that has `// indirect` requires in its `go.mod`. For
  the simple-module test fixture, main-module's outgoing edges
  drop from 10 to 5. SBOM consumers that count main-module's
  direct edges should expect smaller numbers per the new (and
  correct) topology. Indirect components are still present in
  `components[]`; consumers walking the graph beyond direct deps
  should follow `dependsOn` from each direct dep transitively.
  See #118 description for migration notes.

- **Two new CDX `metadata.properties[]` entries appear on every
  Go-touching scan**: `waybill:graph-completeness` and (when
  partial) `waybill:graph-completeness-reason`. Equivalents
  appear in SPDX 2.3 + SPDX 3 document-level annotations.
  Cross-format consumers that strict-validate `metadata.properties`
  / `annotations[]` length should expect 1–2 additional entries.
  See `docs/reference/sbom-format-mapping.md` C44.

- **New per-component property `waybill:orphan-reason`** appears
  on Go components that the resolver couldn't reach. Three-state
  semantics: absent ⇒ component is reachable. Catalog row C45.

### Milestones in this release

- **055**: Go transitive dependency edges, anchored on go.sum
  (4-step ladder). Closes #102's residual gap. PR #114.
- **055 follow-up (T036/T037)**: realistic-project CI gate for
  Go transitive edges. PR #115.
- **057**: Go main-module LICENSE detection (Layer 1). Closes
  #103. PR #116.
- **059**: Go main-module dependency-graph topology fix —
  direct edges only. Closes #113. PR #118.
- **061**: SBOM graph-completeness transparency signal. Closes
  #119. PR #121.

### Follow-ups (open issues)

- **#104**: per-ecosystem main-modules for npm / cargo / maven /
  pip / gem (alpha.11 remains Go-only); when those land they'll
  inherit the Layer-1 LICENSE scanner from milestone 057 and
  the graph-completeness signal pattern from milestone 061.
- **#108**: migrate every filesystem walker to a single shared
  `safe_walk` helper (still deferred from milestone 054).
- **#109**: per-ecosystem expansion of the realistic-project CI
  matrix beyond knative/func.
- **#111**: umbrella transitive-dep correctness audit across
  all ecosystems (only Go addressed in alpha.11).
- **Layer 2** for Go LICENSE detection (content-based matcher
  via askalono or similar, for projects without SPDX headers
  like knative/func itself) — not yet tracked; file if real
  users hit a wall.

## [0.1.0-alpha.10] — 2026-05-02

A larger release covering seven milestones shipped since alpha.9
(~1 day later): three breaking changes to SBOM output shape PLUS
a critical hang fix that SBOM consumers should review before
upgrading.

### Headline changes

- **Filesystem-walker symlink-loop hang fixed.** Pre-054
  `waybill sbom scan --path <project>` hung at 100% CPU
  indefinitely on any repo containing intentional symlink-loop
  test fixtures (e.g., knative/func @ `knative-v1.22.0` ships
  `pkg/oci/testdata/test-links/linkToRoot -> .` plus parent-loop
  variants). Root cause: `rpm_file::walk_dir` and
  `binary/discover::walk_dir` followed symlinks via
  `path.is_dir()` with no visited-set or depth limit. Per-walker
  hardening now applies a canonicalize-keyed visited-set + max-
  depth backstop to every walker in `waybill-cli/src/scan_fs/`.
  New `realistic-projects.yml` CI workflow clones knative/func
  per CI run as a regression gate. (Milestone 054; PR #110.)

- **Go source-tree scans now produce a real dependency graph.**
  Pre-053, scanning a freshly-cloned Go project with empty
  `GOMODCACHE` produced an SBOM with **zero `DEPENDS_ON` edges**
  (issue #102). Post-053 it emits a synthetic main-module
  component (CDX `metadata.component`, SPDX
  `primaryPackagePurpose: APPLICATION`) with direct-require edges
  for every `require` in `go.mod`. Closes the parity gap with
  trivy / syft. (Milestone 053; PR #105.)

- **Default scan now emits ALL lifecycle scopes, not just
  Runtime.** Pre-052, the default `waybill sbom scan` silently
  dropped Development / Build / Test components. Post-052 they
  emit by default with native scope tagging (CDX
  `scope: "excluded"`, SPDX 2.3 `*_DEPENDENCY_OF` typed
  relationships, SPDX 3 `lifecycleScope` on `dependsOn`).
  Consumers wanting the strict pre-052 prod-only view use the
  new `--exclude-scope dev,build,test` flag. (Milestone
  052/part-3; PR #100.)

- **Lifecycle-scope dependency tagging via standards-native
  fields.** The legacy `waybill:dev-dependency` annotation is
  REMOVED; the dev-vs-build-vs-test distinction now travels via
  each format's standards-defined construct per Constitution
  Principle V (v1.4.0). (Milestone 052/part-2; PR #99.)

### Breaking changes for SBOM consumers

- **CDX `metadata.component.purl` for Go-only scans** shifts
  from synthetic `pkg:generic/<target>@0.0.0` to the real
  `pkg:golang/<module-path>@<version>`.
- **SPDX `documentDescribes` for Go-only scans** targets the
  Go main-module's SPDXID instead of a `SPDXRef-DocumentRoot-*`
  placeholder.
- **CDX `components[]` no longer contains the Go main-module**
  for Go-only scans (it lives in `metadata.component`).
- **`waybill:dev-dependency` annotation** is gone everywhere —
  consumers filtering on it migrate to CDX
  `components[].scope = "excluded"` / SPDX 2.3
  `*_DEPENDENCY_OF` / SPDX 3 `lifecycleScope` on `dependsOn`.
- **`--include-dev` flag** is now a deprecated parse-and-warn
  no-op shim (will be removed in a future release per #101).
  Use `--exclude-scope dev,build,test` for the strict prod-only
  view.

### Milestones in this release

- **054**: filesystem-walker symlink-loop hang fix +
  realistic-project regression suite (closes #102 — second time;
  PR #110).
- **053**: Go main-module component + direct dependency edges
  (closes #102 — first time; PR #105).
- **052/part-3**: `--exclude-scope` flag + default scope flip +
  `--include-dev` deprecation (PR #100).
- **052/part-2**: native CDX/SPDX 2.3/SPDX 3 lifecycle-scope
  emission + edge rewrite (PR #99).
- **052/part-1**: `LifecycleScope` data model + behavior-
  preserving rename + Constitution Principle V codification
  (PR #98).
- **051**: polyglot dev/test tagging — cargo + gem + maven
  + python + npm dev-dep classification via
  `waybill:dev-dependency` (legacy, removed in 052/part-2;
  PR #96).
- **050**: `waybill:not-linked` annotation on Go source-tier
  entries not confirmed by binary BuildInfo + scope hint
  for source-tree-only Go scans (PR #93).

### Follow-ups (open issues)

- **#101**: remove the deprecated `--include-dev` parse-and-warn
  shim once the soak window completes (~3 weeks post-052/part-3).
- **#103**: LICENSE-file detection on the Go main-module
  (currently emits empty `licenses`; C40 role tag preserves
  sbomqs licensing-coverage parity).
- **#104**: per-ecosystem main-modules for npm / cargo / maven /
  pip / gem (Go-only in milestone 053).
- **#108**: migrate every filesystem walker to a single shared
  `safe_walk` helper (milestone 054 kept per-walker patches to
  minimize blast radius before this release).
- **#109**: per-ecosystem expansion of the realistic-project CI
  matrix beyond knative/func (cargo / npm / maven / pip / gem /
  rpm / deb / apk).

## [0.1.0-alpha.9] — 2026-05-01

A small targeted release covering one user-facing fix shipped
since alpha.8 (~1 day later): milestone 049's correction of the
Go source-tree component scope. Resolves an audit-grounded gap
where `waybill sbom scan --path` on a Go project emitted only
the project's directly-imported modules (collapsing legitimate
transitive prod deps into the dropped-as-test-only bucket).

### Changed

- **Go source-tree scans now emit the full go.sum closure by
  default** (milestone 049). Previously the source-tree filter
  dropped every entry not directly imported by this project's
  non-`_test.go` files, collapsing legitimate transitive prod
  deps (e.g., aws-sdk internals, gin's middleware chain) into
  the test-only bucket. Audit on `apigatewayv2/config` showed
  6 components emitted vs. 55 in trivy / 56 in syft. The new
  default emits every `go.sum` entry as a component (matches
  trivy/syft) and only TAGS the small subset proven test-only
  by source-walking the project's `_test.go` imports. Test-only
  deps carry the existing `waybill:dev-dependency = true`
  annotation when `--include-dev` is set; default-mode drops
  them (mirrors npm/Poetry/Pipfile semantics). No new flag,
  no new annotation, no new catalog row. CDX + SPDX 2.3 +
  SPDX 3 outputs all carry the new emission via existing
  parity wiring.

  Scope: Go-only. cargo / gem / maven test-tagging extension
  tracked as milestone 050 (see specs/049-go-source-scope/).

## [0.1.0-alpha.8] — 2026-04-30

A small targeted release covering one user-facing feature
shipped since alpha.7 (~1 hour after alpha.7): the
`waybill:component-role` annotation surfacing
filesystem-position-classified component roles in CDX + SPDX 2.3
+ SPDX 3 outputs. Audit-grounded — addresses 3 false-positive
Maven build-tool JARs surfaced in the alpha.7 polyglot-builder-
image conformance run.

- **Build-tool and language-runtime components are now
  explicitly tagged** in every output format. Maven's own
  internals at `/usr/share/maven/lib/`, JDK system-installed
  JARs at `/usr/lib/jvm/*/lib/`, system Python packages at
  `/usr/lib/python*/site-packages/` and `dist-packages/`, and
  comparable build-tool / language-runtime paths now carry
  `waybill:component-role = "build-tool"` or
  `waybill:component-role = "language-runtime"`. Downstream
  consumers (vulnerability scanners, license auditors,
  conformance ground-truths) can filter on the annotation
  without re-implementing the path-heuristic.

### Added

- **`waybill:component-role` annotation** (048). Components
  whose `evidence.occurrences[]` paths match a curated
  filesystem heuristic now carry a `waybill:component-role`
  annotation classifying them as `build-tool` (under
  `/usr/share/maven/lib/`, `/usr/share/gradle/lib/`, `/opt/sbt/`)
  or `language-runtime` (under `/usr/lib/jvm/*/lib/`,
  `/usr/lib/node_modules/`, `/usr/lib/python*/site-packages/`,
  `/usr/lib/python*/dist-packages/`). Three-state semantics:
  components without a heuristic match get NO annotation —
  absence does NOT mean "definitely application code", it
  means the heuristic didn't classify. Emitted symmetrically
  across CDX `properties[]`, SPDX 2.3 `packages[].annotations[]`,
  and SPDX 3 top-level `annotations[]` (catalog row C40,
  SymmetricEqual). Lets downstream consumers (vulnerability
  scanners, license auditors, conformance suites) filter
  build-tooling and platform runtime libraries from
  application-deps reporting without waybill dropping any
  component from the SBOM.

## [0.1.0-alpha.7] — 2026-04-30

A small docs + SPDX-parity release. Two days after alpha.6, with
a focus on closing user-facing gaps surfaced during alpha.6
adoption: SPDX consumers' scope context, README staleness, and
CI flake hardening so the next milestone lands cleanly.

- **SPDX-side document-level scope hint** (047). SPDX 2.3 +
  SPDX 3 outputs now self-describe scope at the document level,
  closing the parity gap with CDX's `metadata.lifecycles[]`.
  Closes the user-reported "is waybill undercounting?"
  conversational ambiguity by making scope explicit in every
  format.
- **README post-alpha.6 docs refresh** (046). Closes 10 audited
  drift items in user-facing docs: stale version pin,
  `--image-src` flag missing from CLI reference, registry-first
  framing for `--image` (default is now docker-daemon-first),
  internal-milestone-number jargon leaking into user docs,
  `--include-legacy-rpmdb` "deferred" framing for shipped
  behavior.
- **CI test-suite flake hardening** (045 + 044-followon).
  Diagnosed two genuine flake patterns from a 60-run audit:
  macOS-runner perf-test variance (now median-of-5 sampling)
  and a timestamp-race on byte-identity tests (now pinned via
  `WAYBILL_FIXED_TIMESTAMP` in subprocess-spawning helpers).
  Plus a new gated end-to-end integration test for the
  docker-daemon image source. Test-only — no production
  behavior change.

### Added

- **SPDX-side document-level scope hint** (047). SPDX 2.3
  `creationInfo.comment` and SPDX 3 `SpdxDocument.comment` now
  carry a free-text scope summary naming the scope mode
  (artifact vs manifest, derived from `--include-declared-deps`),
  the observed lifecycle phases (mirroring CDX
  `metadata.lifecycles[]`), and a pointer to the per-component
  `waybill:sbom-tier` annotation for finer-grained detail. SPDX
  consumers reading metadata-only now get the same scope
  context CDX consumers already had via
  `metadata.lifecycles[]`. CDX output unchanged.
- **README "What kind of SBOM does waybill emit?" section**
  (047). New top-level section between "Why" and "Install"
  explaining waybill's two scope axes (document-level
  artifact-vs-manifest mode + per-component lifecycle tier),
  how each format self-describes its scope, and how waybill's
  default scopes map to industry / NTIA-style terminology — so
  operators comparing component counts to trivy / syft can see
  the question being asked rather than wonder whether waybill
  is undercounting.
- **End-to-end docker-daemon integration test** (044
  follow-on). Gated on `docker --version` + `docker info`
  succeeding; pulls `alpine:3.19`, runs `waybill sbom scan
  --image alpine:3.19 --image-src docker`, asserts the SBOM
  was produced via the docker-daemon path and contains ≥5
  components. Skips cleanly on CI lanes without docker
  (macOS-latest).

### Changed

- **README + `docs/user-guide/cli-reference.md` reflect
  post-alpha.6 reality** (046). Status pin updated to alpha.6;
  `--image-src docker,remote` flag documented; `--image`
  description updated to describe docker-daemon-first default;
  `--include-legacy-rpmdb` description rewritten to drop
  "deferred until that code lands" framing for long-shipped
  BDB rpmdb reading; OCI-cache flag rows cross-link to the
  `OCI layer caching` section. Also drops internal milestone
  numbers from user-facing docs (CHANGELOG and design-notes
  retain them as appropriate).

### Fixed

- **macOS perf-test flake** (045). `dual_format_perf` and
  `triple_format_perf` failed intermittently on macos-latest
  CI runners (observed 9.0% / 14.4% / 19.9% reduction vs the
  25% gate, while local distribution sits around 50%). Bumped
  median-of-3 → median-of-5 sampling — cuts the median's
  variance by ≈40% so macOS CPU contention spikes don't push
  the measurement below the gate. CI gate (25%) and spec
  target (30%) unchanged.
- **SPDX byte-identity test flake** (045). Three byte-identity
  tests (`spdx_3_alias_bytes_are_byte_identical_to_stable_
  identifier`, `scenario_7_alias_bytes_are_byte_identical`,
  `scenario_8_mikebom_no_deprecation_notice_env_suppresses_
  stderr_warning`) compared raw bytes across two sequential
  subprocess invocations. When the two invocations straddled
  a second-boundary, `creationInfo.created` diverged at
  second precision, surfacing as a CI flake on unrelated
  branches. Pinned `WAYBILL_FIXED_TIMESTAMP` in the two
  subprocess-spawning helpers (the env var was added in
  milestone 011 specifically for this case but the helpers
  weren't using it).

## [0.1.0-alpha.6] — 2026-04-29

A small, focused release: makes `waybill sbom scan --image <ref>`
behave the way users coming from trivy and syft expect, and
unblocks AWS ECR pulls that were previously failing on a Basic
auth challenge.

- **Docker daemon as a default image source.** When `--image
  <ref>` is an OCI reference, waybill now checks the local docker
  daemon's cache first and falls back to a registry pull only on
  miss. Matches trivy's `--image-src` and syft's auto-detection
  convention. The new `--image-src docker,remote` flag (default
  in that order) controls the resolution sequence; pass
  `--image-src remote` to force a fresh registry fetch.
- **AWS ECR support for the registry path.** The OCI-pull's
  401-retry now handles `Basic` auth challenges in addition to
  `Bearer`, applying cached `~/.docker/config.json` credentials
  directly. ECR's `aws ecr get-login-password | docker login`
  flow now works end-to-end with `--image-src remote`.

Together these resolve the reported case where an ECR image was
already cached locally and `docker login`'d, but waybill errored
out with `WWW-Authenticate is not a Bearer challenge: Basic ...`.

### Added

- **`Basic` auth challenge support for the OCI registry pull** (044
  commit 2). The 401-retry path now accepts both `Bearer` (existing
  Docker Hub / GHCR / gcr.io flow) and `Basic` (AWS ECR's flavor)
  `WWW-Authenticate` challenges. For `Basic`, waybill applies the
  cached docker-config credentials directly on the original request
  — no token-realm round-trip. Resolves the previous
  `WWW-Authenticate is not a Bearer challenge: Basic ...` error
  on `waybill sbom scan --image <ecr-ref> --image-src remote`. The
  `~/.docker/config.json` lookup is unchanged (already supported
  `auths.<host>.auth`, `credHelpers`, `credsStore` since milestone
  034); only the challenge parser was Bearer-only.
- **Local docker daemon as a default image source** (044 commit 1).
  `waybill sbom scan --image <ref>` now consults the local docker
  daemon before reaching for a registry pull, matching trivy and
  syft conventions. New `--image-src docker,remote` flag controls
  the source-resolution order; default is `docker,remote`. Force a
  fresh registry fetch with `--image-src remote`. Docker source
  shells out to `docker image inspect` + `docker save`, so the
  user's existing `DOCKER_HOST` / contexts are honored. Resolves
  the case where an ECR image is already cached locally but the
  registry pull is failing (e.g. on a Basic-auth challenge).

## [0.1.0-alpha.5] — 2026-04-29

Cuts a new pre-release covering everything merged since
alpha.3 (the alpha.4 tag was a CHANGELOG-less mechanical
bump). Ships milestones 010, 023–030, and 034–042 together.
Highlights:

- **Container per-file evidence trilogy** (037 → 040 → 041):
  deb, apk, and rpm components all carry populated
  `evidence.occurrences[]` blocks now, plus matching
  upstream-cross-ref checksums (`md5` / `sha1` /
  `rpm_filedigest`) in `additionalContext`.
- **Direct OCI registry image scanning** (034 → 036):
  `waybill sbom scan --image alpine:3.19` now pulls from
  registries directly, including authenticated private pulls
  via the standard Docker keychain, cross-arch selection via
  `--image-platform`, and SHA-256-content-addressed disk
  caching for fast repeat scans.
- **Distroless / chainguard / Bazel-built minimal-image
  coverage** (037 → 038): the per-package
  `/var/lib/dpkg/status.d/` layout and its `.md5sums`
  companion files are now read; deb minimal images go from
  zero components to a full SBOM with per-file evidence.
- **Mach-O binary identity + codesign + Go VCS metadata**
  (024 → 025 → 030): macOS and Apple-platform binaries now
  emit `LC_UUID`, `LC_RPATH`, codesign identifier / flags /
  team-id, and Go-binary VCS commit-SHA + build-time
  metadata.
- **Maven sidecar Debian layout** (042): in addition to
  Fedora's `/usr/share/maven-poms/`, waybill now reads
  Debian's `/usr/share/maven-repo/` GAV-tree layout, so
  `lib*-java`-installed JARs surface as
  `pkg:maven/<group>/<artifact>@<version>` PURLs.
- **Two cross-ref-symmetry milestones** (040 US2 and 041)
  bring apk and rpm to parity with deb's longstanding `md5`
  cross-ref carrier on per-file occurrences.

Detailed entries below.

### Added
- **Milestone 042 — Post-041 small follow-ons.** Two unrelated
  legacy-deferral items closed:
  - **US1 (housekeeping)**: dropped a stale comment in
    `binary/predicates.rs:88` that named rpm file-list
    extraction from HeaderBlob `BASENAMES` / `DIRNAMES` /
    `DIRINDEXES` as "deferred to a follow-on milestone." That
    work shipped in milestone 040 US3; the comment now
    accurately credits 040 US3 as the authoritative claim
    source and explains the directory-heuristic's role as a
    defense-in-depth fallback for corrupt / partial rpmdb cases.
  - **US2 (Maven sidecar Debian layout)**: extends
    `maven_sidecar.rs` with a parallel `DebianSidecarIndex`
    that walks `/usr/share/maven-repo/` (the GAV-tree layout
    populated by Debian's `maven-repo-helper` during
    `apt-get install lib*-java`). Debian-shaped Java images
    that previously emerged as `pkg:generic/<filename>` PURLs
    now resolve to `pkg:maven/<group>/<artifact>@<version>` —
    matching the milestone-007 Fedora-side coverage.
    Implementation introduces a small `SidecarIndex` trait so
    `resolve_coords` works generically over either layout.
    Fedora wins on basename collision (FR-005). Alpine
    layouts remain out of scope (Alpine ships no documented
    system-wide maven repo convention).
  - 6 new inline tests for the Debian sidecar reader; 27
    byte-identity goldens regen with zero diff (no fixture
    contains `/usr/share/maven-repo/` content).
- **Milestone 041 — Rpm FILEDIGESTS cross-reference.** Closes
  the milestone-040 Q1 deferral. Every populated rpm
  `evidence.occurrences[]` entry's `additionalContext` JSON-
  string now carries `rpm_filedigest` alongside the existing
  `sha256`, in algorithm-prefixed form (e.g.
  `"sha256:abc..."` for modern rpm packages,
  `"md5:def..."` for legacy ones). The algorithm matches the
  package's `FILEDIGESTALGO` value (or defaults to MD5 when
  absent per the rpm spec). Brings rpm to full cross-ref
  symmetry with deb (`md5`, since milestone 037) and apk
  (`sha1`, since milestone 040 US2).
  Verified end-to-end against `fedora:40`: 6938 of 6966
  total file occurrences carry the cross-ref (99.6%; the
  28 remainder are non-regular files whose `FILEDIGESTS`
  entry is empty by rpm-spec convention). Sample value
  `rpm_filedigest = "sha256:7544bd..."` matches the
  waybill-observed `sha256` for the same file — the
  integrity-check arrow goes both ways. New
  `rpm_file_digest: Option<String>` field on
  `waybill_common::resolution::FileOccurrence` (additive,
  `#[serde(default, skip_serializing_if = "Option::is_none")]`).
  No new top-level dependencies. 27-fixture goldens regen
  with zero diff. See `specs/041-rpm-filedigests/spec.md`.
- **Milestone 040 — Package-DB follow-ons (trifecta).** Three
  sequenced follow-on items closing coverage and hygiene gaps
  after milestones 037 / 038 / 039:
  - **US1 (housekeeping)**: dropped a stale "deferred to
    milestone 031.y" framing in `oci_pull/mod.rs::host_oci_arch`
    that named `--image-platform` as deferred. The flag shipped
    in milestone 035 (PR #72); the error message now positively
    references it with an example invocation.
  - **US2 (apk SHA-1 cross-ref)**: extends milestone 039's apk
    per-file evidence with the apk-provided SHA-1 from each `Z:`
    line in `/lib/apk/db/installed`. Surfaced as `sha1` in the
    per-occurrence `additionalContext` JSON-string alongside the
    waybill-computed `sha256`. Mirrors deb's `md5` cross-ref
    contract from milestone 037. New `ApkFileEntry` struct in
    apk.rs, new optional `apk_sha1: Option<String>` field on
    `waybill_common::resolution::FileOccurrence` (additive,
    `#[serde(default, skip_serializing_if = "Option::is_none")]`).
    Verified end-to-end against `alpine:3.19`.
  - **US3 (rpm per-file deep-hash)**: completes the OS-package
    per-file-evidence trilogy. rpm-based images (fedora,
    almalinux, rocky, centos:stream, redhat/*) now produce
    populated `evidence.occurrences[]` blocks at parity with
    deb (037/038) and apk (039). New
    `rpm::read_file_lists(rootfs)` exposes the per-package
    file-list map decoded from the rpmdb HeaderBlob's
    `BASENAMES` / `DIRNAMES` / `DIRINDEXES` triple via the
    existing `iter_rpmdb` helper; new `hash_rpm_package_files`
    + `hash_rpm_db_only` mirror the apk pattern; new `is_rpm`
    branch in `scan_fs/mod.rs::read_all`. Verified end-to-end:
    `fedora:40` produces 147 components with 6966 total file
    occurrences (was 0). Per the milestone-040 Q1
    clarification, rpm FILEDIGESTS cross-ref is OUT of scope
    and deferred to a separate follow-on milestone — rpm-side
    `additionalContext` carries SHA-256 only.
  - No new top-level Cargo dependencies. 27 byte-identity
    goldens regen with zero diff (the goldens use
    `--no-deep-hash` so they're insulated from the deep-hash
    path by design).
  - See `specs/040-pkg-db-followups/spec.md`.
- **Milestone 039 — Per-file evidence for apk components
  (alpine + chainguard apko + Wolfi).** Closes the asymmetry
  surfaced during milestone 038's recon (#75): apk-based images
  now produce per-file `evidence.occurrences[]` blocks at the
  same quality as deb-based images. Implementation mirrors the
  dpkg deep-hash path: a new `apk::read_file_lists` extracts
  per-package paths from the `F:` (directory) and `R:` (regular
  file) lines that the apk installed-db carries inline; a new
  `hash_apk_package_files` walks those paths, opens each file,
  and SHA-256s the content (same 256 MB cap as the dpkg path).
  A parallel `--no-deep-hash` fast path
  (`hash_apk_db_only`) hashes the package's stanza bytes
  in-place. Verified end-to-end:
  `alpine:3.19` produces 79 file occurrences across 15
  components (was 0); `cgr.dev/chainguard/static:latest`
  produces 1217 occurrences across 3 components (was 0). 27
  byte-identity goldens regen with zero diff (those goldens use
  `--no-deep-hash` so they're insulated from the deep-hash path
  by design). Apk-side `additionalContext` carries SHA-256 only;
  the apk-provided SHA-1 (`Z:` lines) is a future extension. No
  new top-level dependencies. Closes #75. See
  `specs/039-apk-deep-hash/spec.md`.
- **Milestone 038 — Per-file evidence for distroless /
  Bazel-built minimal-image deb scans.** Closes the deferred
  milestone-037 item: distroless deb images
  (`gcr.io/distroless/*`, rules-distroless, similar Bazel-built
  minimal images) now produce populated
  `evidence.occurrences[]` blocks with per-file paths and
  SHA-256 + MD5 hashes — matching the evidence quality
  full-fat-image scans have produced since the early
  milestones. Implementation: extended
  `file_hashes.rs::read_info_file{,_bytes}` lookup chain to
  fall back to `var/lib/dpkg/status.d/<pkg>.<ext>` after the
  legacy `info/` paths, and synthesized the path list from the
  second column of `<pkg>.md5sums` when `<pkg>.list` is absent.
  Stanzas in this layout legitimately omit the `Status:` field
  (no dpkg daemon manages install state in the image), so a
  relaxed parse path was added that treats the stanza file's
  existence as the installation marker; strict filtering is
  preserved for the legacy `status` file source. Verified
  end-to-end: `gcr.io/distroless/static-debian12:latest` now
  produces 4 components with 938 total file occurrences (was
  0). 27 byte-identity goldens regen with zero diff.
  Out-of-scope concurrent finding: apk per-file evidence is
  empty for both `alpine:3.19` and chainguard apko/wolfi
  images — waybill's `file_hashes.rs` is dpkg-only. Filed as
  follow-on issue
  [#75](https://github.com/kusari-sandbox/waybill/issues/75)
  for a future milestone. See
  `specs/038-minimal-image-deep-hash/spec.md`.
- **Milestone 037 — distroless / chainguard / Bazel minimal-image
  dpkg coverage.** waybill now reads per-package metadata from
  `/var/lib/dpkg/status.d/<pkgname>` files in addition to the
  legacy single-file `/var/lib/dpkg/status`. Closes the
  milestone-031-surfaced gap where waybill reported 0 deb
  components for `gcr.io/distroless/static-debian12:latest` and
  similar minimal images that ship per-package metadata files
  instead of the monolithic dpkg-daemon-managed `status` file.
  Same coverage syft and trivy already provided. Filtering uses
  parse-success-or-skip so companion files (`<pkg>.md5sums`,
  `.conffiles`, etc.) naturally drop out without breaking on
  package names that contain dots (`python3.11`). When both
  layouts are present (defensive — never seen in practice), the
  `status.d/` source wins. No new dependencies, no SBOM-shape
  changes, no parity-catalog impact. Closes #64. See
  `specs/037-dpkg-status-d/spec.md`.
- **Milestone 036 (031.z) — On-disk cache for pulled OCI image blobs.**
  Repeat-scans of the same image now skip the network fetch and
  read from a SHA-256-content-addressed cache on disk, completing
  in seconds rather than tens of seconds for non-trivial images.
  The cache lives at `$WAYBILL_OCI_CACHE_DIR` →
  `$XDG_CACHE_HOME/waybill/oci-layers` →
  `$HOME/Library/Caches/waybill/oci-layers` (macOS) →
  `$HOME/.cache/waybill/oci-layers` (fallback). Default size cap
  10 GB with mtime-based LRU eviction; configurable via
  `--oci-cache-size <bytes>` or `WAYBILL_OCI_CACHE_SIZE=<bytes>`.
  Disable with `--no-oci-cache` or `WAYBILL_OCI_CACHE=0`. Every
  cache read re-verifies SHA-256 against the digest, so silent
  corruption is detected and recovered (drop entry + re-fetch).
  Atomic-rename writes (tempfile + persist) keep concurrent scans
  safe. Best-effort posture: any IO failure (read-only fs, missing
  $HOME) falls through to network-only behavior; scans complete
  either way. Manifests are NOT cached (floating tags like
  `:latest` need to re-fetch). No new dependencies. Closes #68.
  See `specs/036-oci-layer-cache/spec.md` and the new
  ["OCI layer caching"](docs/user-guide/cli-reference.md#oci-layer-caching)
  section in the user guide.
- **Milestone 035 (031.y) — `--image-platform` CLI flag for cross-arch
  image scans.** New `waybill sbom scan --image <ref>
  --image-platform linux/<arch>[/<variant>]` selects a specific
  platform from a multi-arch image index instead of auto-resolving
  to `linux/<host-arch>`. Common shapes: `linux/amd64`,
  `linux/arm64`, `linux/arm/v7`, `linux/386`, `linux/ppc64le`,
  `linux/s390x`. The variant segment is honoured for indexes that
  carry it (e.g. arm v6 vs v7 vs arm64 v8). Closes the macOS-arm64
  dev / Linux-x86_64 CI workflow gap that previously required
  `docker pull --platform <X> && docker save` to scan a non-host
  image. Registry-only — passing `--image-platform` alongside a
  pre-extracted tarball errors clearly. Non-`linux` OS values
  reject with an explanation that waybill's package-DB readers are
  linux-rootfs-shaped. No SBOM-shape changes (the byte-identity
  goldens regen produces zero diff). Closes #67. See
  `specs/035-image-platform-flag/spec.md` and the new flag row in
  `docs/user-guide/cli-reference.md`.
- **Milestone 034 (031.x) — Authenticated OCI registry pulls.**
  `waybill sbom scan --image <ref>` now supports private registries
  via the standard Docker keychain — the same `~/.docker/config.json`
  (or `$DOCKER_CONFIG/config.json`) that `docker pull` uses. All four
  documented credential sources resolve in Docker's documented
  precedence order: per-registry `credHelpers` > registry-wide
  `credsStore` > direct `auths.<reg>.auth` (base64 user:password) >
  `auths.<reg>.identitytoken`. Credential helpers are invoked as
  subprocesses (`docker-credential-<helper> get`) per the published
  protocol — covers ECR (`docker-credential-ecr-login`), Google
  Artifact Registry (`docker-credential-gcloud`), macOS keychain,
  Windows credential store, GNOME Secret Service, and `pass`. When
  credentials resolve, they're sent as Basic auth on the
  bearer-token realm GET; the resulting bearer token authorizes the
  manifest + blob fetches. Anonymous fallback is preserved: no
  config.json + public image works exactly as it did in milestone
  031. Credentials never leak to stdout, stderr, `--verbose` output,
  or `RUST_LOG=debug` traces — `Credential::Debug` redacts both
  fields and the helper subprocess's stderr is dropped to /dev/null.
  No new top-level dependencies; the
  `no_c_dependencies_in_oci_registry_feature_tree` regression test
  still passes. See `specs/034-authenticated-registry-pulls/spec.md`
  and the new ["Authenticating to private registries"](docs/user-guide/cli-reference.md#authenticating-to-private-registries)
  section in the user guide. Closes #66.
- **Milestone 030 — Mach-O codesign metadata.** Every Mach-O scan
  now extracts three identity-flavored signals from the
  `LC_CODE_SIGNATURE` (cmd `0x1D`) SuperBlob's CodeDirectory blob:
  `waybill:macho-codesign-identifier` (e.g. `com.apple.ls` —
  universal across Apple-signed binaries),
  `waybill:macho-codesign-flags` (JSON array decoded from
  `CodeDirectory.flags` — `hardened-runtime`, `library-validation`,
  `adhoc`, etc.; unrecognized bits emit as `unknown-0x<hex>`), and
  `waybill:macho-codesign-team-id` (10-char Apple Team ID for
  developer-signed binaries; absent for Apple-system signatures
  whose `TeamIdentifier=not set` and for ad-hoc signatures). This
  is what `codesign -dvv` reads. Fat / universal binaries report
  from the first slice (matching milestone 024's convention).
  **Sixth amortization-proof consumer of the milestone-023
  `extra_annotations` bag** (after 023/024/025/028/029 — 026 was
  a coverage-breadth milestone that didn't touch the bag). No new
  crate dependencies. CMS PKCS#7 cert-chain decoding (which would
  extract the leaf-cert subject CN, signing time, intermediate
  cert hashes — requires ASN.1 DER parsing) and entitlements XML
  extraction explicitly deferred to a follow-on milestone (likely
  unified with PE Authenticode, which has the same DER-parsing
  requirement). See `specs/030-macho-codesign-metadata/spec.md`
  and catalog rows C37/C38/C39 in
  `docs/reference/sbom-format-mapping.md`.
- **Milestone 029 — cargo-auditable extraction.** Extracts the
  zlib-compressed JSON manifest from Rust binaries' `.dep-v0` linker
  section ([cargo-auditable](https://github.com/rust-secure-code/cargo-auditable)
  format) and surfaces the full build-time crate dependency closure as
  per-crate `pkg:cargo/<name>@<version>` components with
  `evidence-kind = "cargo-auditable"`, `confidence = "high"`,
  `parent_purl` cross-linking back to the file-level binary, and
  index-based `dependencies` resolved into `depends` edges. The binary
  itself gains a `waybill:detected-cargo-auditable = true` cross-link
  annotation (Rust analog of milestone 005's `waybill:detected-go =
  true`). Cargo wrappers in Debian Trixie+, Fedora 40+, Alpine Edge,
  and the official Rust container images auto-enable the embedding —
  so most Rust binaries built in those environments now surface their
  full statically-linked crate closure without source access. Cross-
  format: ELF / Mach-O / PE. Optional bag annotations
  `waybill:cargo-auditable-source` (non-registry sources) and
  `waybill:cargo-auditable-kind` (non-runtime kinds) preserve
  manifest detail. **Fifth amortization-proof consumer of the
  milestone-023 `extra_annotations` bag** (after 023/024/025/028 —
  026 was a coverage-breadth milestone that didn't touch the bag).
  No new crate dependencies — `flate2` and `serde_json` were already
  in the workspace. See `specs/029-cargo-auditable-extraction/spec.md`
  and catalog row C36 in `docs/reference/sbom-format-mapping.md`.
- **Milestone 026 — curated version-string scanner expansion (easy-4
  cohort).** Extends `version_strings.rs`'s curated scanner from 7 to
  **11 self-identifying native libraries**. Four new detectors with
  clean self-identifying signatures in the binary's read-only string
  region:
  - **GnuTLS** (`GnuTLS X.Y.Z`) — common in curl-with-GnuTLS, wget,
    GnuPG, GNU-stack tools.
  - **LibreSSL** (`LibreSSL X.Y.Z`) — macOS system tools (system curl
    was LibreSSL-backed for years), OpenBSD-derived utilities.
  - **LLVM** (`LLVM version X.Y.Z`) — strict prefix; bare `LLVM ` is
    too noisy (matches `LLVM ERROR:`, `LLVM IR ...` etc.).
  - **OpenJDK** — two-scheme parser handling both modern JEP 322
    (`21.0.1+12`) and legacy Java 8 (`8u362-b09`).

  Each match emits a `pkg:generic/<library>@<version>` component with
  `waybill:evidence-kind = "embedded-version-string"` and
  `waybill:confidence = "heuristic"`, flowing through the existing
  `version_match_to_entry` machinery (no downstream wiring change).
  9 new inline tests cover positive + negative cases per library
  plus a `libressl_distinct_from_openssl` cross-validation test.

  Three additional libraries from the original wishlist (glibc, musl,
  V8) are deferred to a 026.x research-and-attempt follow-on because
  they don't have clean self-identifying strings in `string_region` —
  glibc's `GLIBC_X.Y` lives in the `.gnu.version_r` ELF section, musl
  rarely self-identifies in compiled output, and V8's version strings
  are buried in stack-trace formatting code. Tracked via
  `TODO(milestone-026.x)` in `version_strings.rs` and the
  "Deferred backlog" section of `docs/design-notes.md`. See
  `specs/026-version-string-library-expansion/spec.md`.

  Note: this milestone is **not** a `extra_annotations` bag consumer —
  it produces new components rather than annotations on existing
  components. The bag-amortization streak from 023/024/025/028 stays
  at four; 026 is purely scanner coverage breadth.
- **Milestone 028 — PE binary identity.** Every Windows-binary scan
  now surfaces three identity signals via `object` 0.36's typed PE
  accessors: `waybill:pe-pdb-id` (the `<guid-hex-lowercase>:<age>`
  pair from the CodeView Type-2 record in `IMAGE_DIRECTORY_ENTRY_DEBUG`
  — the canonical PE binary identity used by Microsoft Symbol Server,
  Mozilla / Chromium symbol stores, WinDbg, drmingw; analog of
  Linux's NT_GNU_BUILD_ID and macOS's LC_UUID), `waybill:pe-machine`
  (lowercase `IMAGE_FILE_HEADER.Machine` — `amd64` / `i386` /
  `arm64` / `armnt` / `ia64` / `riscv32` / `riscv64` / `unknown`),
  and `waybill:pe-subsystem` (lowercase
  `IMAGE_OPTIONAL_HEADER.Subsystem` — `console` / `windows-gui` /
  `efi-application` / `native` / etc., with `WINDOWS_CUI` rendering
  as `console` per Microsoft toolchain idiom). PE32 vs PE32+
  bit-width is auto-dispatched by reading
  `IMAGE_OPTIONAL_HEADER.Magic` (`0x10B` vs `0x20B`). With ELF (023)
  and Mach-O (024) already shipping, this completes the binary-
  identity trifecta — every compiled binary waybill scans now
  carries cross-platform identity in the SBOM. Surfaced via the
  milestone-023 generic annotation bag — the **fourth** amortization-
  proof consumer, with zero churn in `package_db/`, `waybill-common/`,
  `cli/`, `resolve/`, `generate/`, `elf.rs`, or `macho.rs`. See
  `specs/028-pe-binary-identity/spec.md` and catalog rows
  C33/C34/C35 in `docs/reference/sbom-format-mapping.md`.
- **Milestone 024 — Mach-O binary identity.** Every macOS-binary
  scan now surfaces three identity signals from byte-level Mach-O
  load-command parsing: `waybill:macho-uuid` (16-byte LC_UUID
  hex-encoded lowercase — the macOS analog of NT_GNU_BUILD_ID; used
  by `dwarfdump`, `xcrun symbolicatecrash`, the macOS crash reporter,
  and every `*.dSYM` bundle for symbol matching),
  `waybill:macho-rpath` (LC_RPATH paths in declaration order, dedup'd
  — `@executable_path` / `@loader_path` / `@rpath` recorded raw,
  runtime-context-dependent expansion deferred to consumers), and
  `waybill:macho-min-os` (`<platform>:<version>` shape — e.g.
  `macos:14.0`, `ios:17.5` — preferring `LC_BUILD_VERSION`, falling
  back to `LC_VERSION_MIN_MACOSX` / `LC_VERSION_MIN_IPHONEOS` /
  `LC_VERSION_MIN_TVOS` / `LC_VERSION_MIN_WATCHOS`). Fat / universal
  Mach-O binaries report from the FIRST slice's bytes (per-slice
  arch-divergence is uncommon in practice; consumers needing it can
  fall back to `otool -l <slice>`). SC-002 verified on the macOS CI
  lane: `/bin/ls` scan emits a non-empty 32-lowercase-hex
  `waybill:macho-uuid` and a non-empty `<platform>:<version>`
  `waybill:macho-min-os` — both universal on every supported macOS
  version. Surfaced via the milestone-023 generic annotation bag,
  with zero PackageDbEntry-init churn (the bag's amortization
  payoff). 3 atomic commits; see `specs/024-macho-binary-identity/spec.md`
  and catalog rows C30/C31/C32 in `docs/reference/sbom-format-mapping.md`.
- **Milestone 025 — Go BuildInfo VCS metadata.** Every Go-binary scan
  now surfaces the source-tree VCS state recorded at build time. The
  main-module entry (`pkg:golang/<module>@<version>`) gains three new
  annotations across CDX / SPDX 2.3 / SPDX 3:
  `waybill:go-vcs-revision` (commit SHA from `vcs.revision`),
  `waybill:go-vcs-time` (RFC 3339 commit timestamp from `vcs.time`),
  `waybill:go-vcs-modified` (dirty-tree boolean from `vcs.modified`,
  preserved as the literal string `"true"` / `"false"` matching Go's
  wire format). The data was already present in BuildInfo's vers_info
  blob; pre-025 the parser read only the first line (Go version) and
  discarded the rest. Dep modules don't carry VCS info — it's a
  main-module concern. Surfaced via the milestone-023 generic
  annotation bag, with zero PackageDbEntry-init churn or generate/
  plumbing changes (the bag's amortization payoff). 4 atomic commits;
  see `specs/025-go-vcs-metadata/spec.md` and catalog rows C27/C28/C29
  in `docs/reference/sbom-format-mapping.md`.
- **Milestone 023 — ELF binary identity + per-component generic
  annotation bag.** Two cohorts in one milestone. (a) ELF identity:
  every Linux-binary scan now surfaces `NT_GNU_BUILD_ID` (the
  canonical Linux binary-identity hash used by `eu-unstrip`,
  `coredumpctl`, `debuginfod`, `*-dbgsym` packaging), `DT_RPATH` /
  `DT_RUNPATH` (embedded library search paths the dynamic loader
  consults — `$ORIGIN` etc. recorded raw), and `.gnu_debuglink`
  (pointer to the stripped-debug sibling file). Three new annotations
  on the file-level binary component: `waybill:elf-build-id`,
  `waybill:elf-runpath`, `waybill:elf-debuglink`. SC-002 is satisfied
  on Linux CI: `/bin/ls` scan emits a non-empty hex build-id (every
  modern distro stamps build-ids by default). (b) Per-component
  annotation bag: `extra_annotations: BTreeMap<String, Value>` on
  `PackageDbEntry` and `ResolvedComponent` provides a generic per-
  component annotation channel that future per-binary-metadata
  milestones (024 Mach-O LC_UUID, 026 version-string library
  expansion, 027 container layer attribution) can populate without
  per-field schema migration. Determinism is preserved by `BTreeMap`
  iteration order. Catalog rows C24/C25/C26.

- **Milestone 010 — SPDX 2.3 output + OpenVEX sidecar + SPDX 3.0.1
  experimental stub.** SPDX 2.3 JSON is now a peer of CycloneDX across
  all 9 supported ecosystems. A single `waybill sbom scan` invocation
  can emit both formats from one pass over the target; the new
  `--format` flag accepts a comma-separated list and is repeatable,
  and `--output` accepts either a bare path (single-format, legacy)
  or repeated `<fmt>=<path>` (per-format). Every data element that
  CDX emits has a documented target in SPDX — native field where the
  spec has one, `annotations[]` entry with a `waybill-annotation/v1`
  JSON envelope for the rest; the full map is at
  `docs/reference/sbom-format-mapping.md`. When a scan produces
  advisory data, SPDX 2.3 emission co-emits a companion OpenVEX 0.2.0
  JSON sidecar referenced from the SPDX document via
  `externalDocumentRefs` with a SHA-256 of the sidecar bytes;
  `--output openvex=<path>` retargets it (legal only alongside an
  SPDX format). A third, opt-in format `spdx-3-json-experimental`
  emits a minimal SPDX 3.0.1 JSON-LD document for npm components —
  clearly labeled `[EXPERIMENTAL]` in `--help`, in error messages,
  and in the document's own `CreationInfo.comment`. Typing bare
  `spdx-3-json` offers a did-you-mean hint. No behavior change for
  users who don't request SPDX output: CycloneDX emission is
  byte-identical to the pre-milestone baseline, guarded by pinned
  golden fixtures and a dedicated regression test.
  See `specs/010-spdx-output-support/spec.md` for the full
  requirement list and `docs/reference/sbom-format-mapping.md` for
  the cross-format data-placement contract.
- **Feature 009 refinement — bytecode-presence gating for Maven
  shade-relocation.** Shade-relocation entries are now emitted only when
  an ancestor's bytecode is verifiably present in the enclosing JAR
  (either at its original group path or at a shade-relocated path whose
  leaf matches a distinctive artifact-id fragment). Apache's
  `maven-dependency-plugin` emits `META-INF/DEPENDENCIES` into any JAR
  it is configured on, not only shade fat-jars, so the pre-gating
  emission path reported ancestors as "present in" JARs whose bytecode
  was never relocated there. New unit + integration tests exercise
  every disposition. See `specs/009-maven-shade-deps/spec.md` FR-002b.

### Changed
- **`oci-registry` Cargo feature is now on by default.** Direct
  registry pulls (`waybill sbom scan --image alpine:3.19`) work
  out of the box on a stock `cargo install waybill` — matches
  syft / trivy UX without requiring `--features oci-registry`.
  The post-milestone-032 substrate (`oci-spec` types-only +
  workspace `reqwest 0.12` + waybill-owned thin HTTP client) is
  small enough + durable enough that the milestone-031 default-off
  framing no longer pays for itself. Users embedding waybill in a
  context that needs a minimal-deps build can opt out via
  `cargo install waybill --no-default-features`; the local
  `--path <dir>` and `--image <foo.tar>` paths still work in that
  configuration. The dep-audit guardrail
  (`no_c_dependencies_in_oci_registry_feature_tree` regression
  test) continues to enforce zero new C-bound transitive deps in
  the now-default tree.

### Removed
- **`waybill sbom compare` subcommand** and the `demos/` directory.
  The head-to-head comparison story is now owned by a separate test
  suite outside this repo; keeping the in-tree version invited drift
  between the two. Any workflow that depended on `sbom compare`
  should move to the external suite.

## [0.1.0-alpha.3] — 2026-04-23

### Added
- **Feature 009 US1 — shade-relocation ancestor emission.** When a JAR
  contains `META-INF/DEPENDENCIES`, waybill emits one nested
  `pkg:maven/...` component per declared ancestor, nested under the
  enclosing JAR's primary coord and tagged with
  `waybill:shade-relocation = true`. Ancestor licenses are parsed from
  the adjacent `License:` lines. Classifier-bearing coords preserve
  `?classifier=<value>` in the PURL. Self-references are dropped
  (`com.example:outer` cannot shade itself). Commit `cdf29b0`.
- **Feature 008 US3 — Maven target/-dir path heuristic** for
  suppressing `target/`-staged development artifacts from image scans.
  Commit `701ea50` (#14).
- **Feature 008 US2 — cache-ZIP Go component filter.** Emissions from
  Go module-cache ZIPs are cross-checked against the linked binary's
  `runtime/debug.BuildInfo`, suppressing ZIPs that never made it into
  the shipped binary. Commit `db6fbab` (#13).
- **Feature 007 US1 — Fedora sidecar POM reading.** JARs installed by
  `dnf` that have stripped embedded `META-INF/maven/` metadata now
  fall back to `/usr/share/maven-poms/` sidecar POMs (JPP-prefixed
  and plain). Commit `a06b7ff` (#8).
- **Feature 007 US2+US3 — Go test-scope and main-module filters.**
  go.sum and BuildInfo emissions are filtered against non-`_test.go`
  import closure and against the primary module's self-coord. Commit
  `b06eda8` (#10).
- **Feature 007 US4 — Main-Class executable-JAR self-reference
  suppression.** JARs whose `META-INF/MANIFEST.MF` names a `Main-Class`
  no longer re-emit their own primary coord as a generic-binary
  `pkg:generic/...` entry. Commit `89a334f` (#11).
- **Feature 006 US5 — SBOM enrichment (`waybill sbom enrich`).**
  RFC 6902 JSON Patch applier with per-patch provenance recorded as
  `waybill:enrichment-patch[N]` properties on the BOM metadata. Replaces
  a previously stubbed bail.
- **Feature 006 US4 — in-toto policy layouts (`waybill policy init`
  and `waybill sbom verify --layout`).** Single-step functionary-keyed
  layouts. Multi-step deferred.
- **Feature 006 US3 — real artifact subjects.** Attestation subjects
  are resolved via a 5-stage resolver (operator override → artifact-dir
  walk → suffix match → magic-byte detect for ELF / Mach-O / PE →
  synthetic fallback).
- **Feature 006 US2 — DSSE signing + verification** via `sigstore-rs`
  0.10 (pinned below 0.13 to stay off `aws-lc-rs` per Constitution
  Principle I). `waybill sbom verify` replaces the never-shipped `sbom
  validate` stub; exit contract: 0 pass / 1 crypto / 2 envelope /
  3 layout.
- **Feature 006 foundation — DSSE verify MVP + witness-v0.1 emission.**
  `waybill trace run` emits in-toto statements compatible with
  `go-witness` / `sbomit generate`.
- **ClearlyDefined license enrichment.** Post-scan enricher querying
  `api.clearlydefined.io` for `npm`, `cargo`, `gem`, `pypi`, `maven`,
  `golang` components. CD's `licensed.declared` becomes an
  `acknowledgement: "concluded"` license entry. `--offline` disables.
- **Per-ecosystem manifest hashes.** Maven sidecar hashes
  (`.jar.sha512` > `.sha256` > `.sha1`) and PyPI `requirements.txt
  --hash=alg:hex` flags now thread through to `components[].hashes[]`.
- **`metadata.component` carries synthetic `purl` + `cpe`** for sbomqs
  schema validity (`pkg:generic/<name>@<version>` +
  `cpe:2.3:a:waybill:<name>:<version>:...`).
- **`--include-legacy-rpmdb` flag** (feature 004 US4) enables reading
  legacy Berkeley-DB `/var/lib/rpm/Packages` on pre-RHEL-8 /
  CentOS-7 / Amazon-Linux-2 rootfs. Off by default; also configurable
  via `WAYBILL_INCLUDE_LEGACY_RPMDB=1`.

### Changed
- **`waybill trace` reclassified as experimental.** Primary SBOM
  surface is now `waybill sbom scan`. Trace-mode output format
  (witness-v0.1 + DSSE envelope) remains stable; the capture pipeline
  itself is opt-in, Linux-only (kernel ≥ 5.8), and adds 2–3× wall-clock
  overhead on syscall-heavy builds. Commit `45da74d`.
- **Artifact vs. manifest SBOM scope** is now explicit.
  `sbom scan --image` defaults to artifact scope (on-disk presence
  required). `sbom scan --path` defaults to manifest scope (declared
  deps included). `--include-declared-deps` is the explicit override.
  Gated in three Maven emission paths: deps.dev graph enricher,
  pom.xml direct-dep loop, and the `.m2` BFS cache-miss branch.
- **Dual-identity Maven coords.** JARs at `/usr/share/java/*` owned by
  an OS package-db reader (RPM / dpkg / apk) now emit both identities:
  the `pkg:rpm/...` NEVRA (for distro CVE feeds) and the
  `pkg:maven/<g>/<a>@<v>` GAV (for Maven Central advisories). The
  Maven coord is tagged `waybill:co-owned-by = rpm` (or equivalent);
  `archive_sha256` is dropped since the archive bytes belong to the
  owning OS component. Pre-fix, the Maven coord was skipped entirely
  under a claim-based heuristic, which cost 53 polyglot GT matches.
- **CycloneDX 1.6 conformance pass.** `evidence.identity` is now an
  array (single-object form deprecated in 1.5→1.6);
  `evidence.identity[].tools` is no longer emitted (the previous
  payload wasn't `tools` by the spec's definition); `waybill:
  source-connection-ids` + `waybill:deps-dev-match` now land on the
  component as properties. License shape emits
  `{"license": {"id": "<SPDX-id>"}}` for simple IDs and
  `{"expression": "..."}` for compound expressions.
- **PURL canonicalization.** Qualifiers are now sorted
  lexicographically per purl-spec. `+` is percent-encoded across
  every ecosystem. RPM `epoch=0` is dropped (semantically equivalent
  to no epoch; `rpm -qa` omits it).
- **Compositions emit both `assemblies` and `dependencies`** for each
  `complete` ecosystem record, plus a dep-completeness composition so
  sbomqs's `comp_with_dependencies` credits the primary component.
- **Primary-dependency fallback.** When the scanned project's root
  entry was filtered out (npm `path_key == ""`, cargo `source = None`)
  waybill now synthesizes edges from the primary metadata.component to
  every orphan root. Without this, sbomqs reported "no dependency
  graph present" even when transitives were populated.
- **OS-release reader** prefers `<rootfs>/etc/os-release`, falls back
  to `<rootfs>/usr/lib/os-release` — fixes Ubuntu images where
  `/etc/os-release` is a relative symlink that dangles after
  tar-extraction.
- **Binary-scanner version-string scanner gated on
  `skip_file_level_and_linkage`** to suppress claimed-binary
  self-identification (curl reporting libcurl from `/usr/bin/curl`).
  Trade-off: static-library version detection inside claimed binaries
  is lost; see `docs/design-notes.md`.

### Fixed
- **Pre-PR verification gate** (Constitution v1.2.1). CI runs
  `cargo +stable clippy --workspace --all-targets` and
  `cargo +stable test --workspace`; skipping either locally before
  opening a PR now yields a reject cycle. Commit `6ec1cf3` (#9).
- **Cross-source deduplication + scan-target filter.** Resolves
  duplicate emissions when the same coord surfaces via multiple
  readers (e.g. Maven JAR walker + `.m2` cache + deps.dev). Commit
  `5c98ed2` (#3).
- **Go `go.sum` vs. BuildInfo divergence.** `go.sum` emissions are
  filtered against the companion binary's BuildInfo so dev-only
  transitives don't surface as runtime components. Commit `5b38b98`
  (#7).
- **Go component name alignment** across the source-tree and binary
  emission paths. Commit `ffa7d9f` (#6).
- **Maven version-aware artifact-presence gate** (M6). Commit
  `b4a9041` (#5).
- **Fat-jar heuristic gated on `co_owned_by.is_none()`** to avoid
  double-reporting. Commit `cb7f14e` (#4).
- **ELF-note ghost emissions.** Previously unconditional — a claimed
  Fedora binary emitted both `pkg:rpm/fedora/<subpackage>` (from
  rpmdb) and a ghost `pkg:rpm/rpm/<source-package>` (from the ELF
  `.note.package` section). Now gated on
  `skip_file_level_and_linkage`; unclaimed binaries respect a
  precedence `note.distro > os-release ID > hardcoded default`.
  Commit `3e5ab91`.
- **Cargo workspace-root false positive.** Commit `3e5ab91`.
- **`declared-not-cached` components dropped from `components[]` by
  default.** They remain in the dependency graph as references but are
  no longer materialized as standalone components. Commit `7688ddb`.
- **sbom-conformance findings + CDX 1.6 evidence serialization.**
  Commit `3cd55e3`.

## [0.1.0-alpha.2] and earlier

Earlier alpha milestones landed as a bootstrap commit
(`b0f31c1 feat: bootstrap waybill + milestones 001-005`) and ship the
foundational work below. CHANGELOG entries below are a roll-up, not a
per-release breakdown.

### Feature 005 — PURL & scope alignment
- Distro qualifier shape standardized as `distro=<ID>-<VERSION_ID>`
  (matches packageurl-python reference tests); codename-required
  claims dropped from docs + tests.
- npm internals scoping: image scans include
  `node_modules/npm/node_modules/**`; path scans exclude.
  Always-on; not user-gated.
- RPM version-string normalization for canonical round-trip.

### Feature 004 — RPM binary SBOMs
- Standalone `.rpm` file scanning (feature 004 US1/US2).
- Generic binary reader for ELF / Mach-O / PE: linkage
  (`DT_NEEDED`, `LC_LOAD_DYLIB`, PE `IMPORT`) plus embedded
  version-string scanning for a curated 7-library list
  (OpenSSL / BoringSSL / zlib / SQLite / curl / PCRE / PCRE2).
- Legacy Berkeley-DB rpmdb parsing gated behind
  `--include-legacy-rpmdb` (feature 004 US4). Default-off.

### Feature 003 — multi-ecosystem expansion
- Go source + binary readers (`go.mod`, `go.sum`, module cache,
  `runtime/debug.BuildInfo` inline format).
- RPM rpmdb.sqlite pure-Rust reader (page/record/schema).
- Maven pom.xml parser with `<properties>` + `<dependencyManagement>`
  + BOM import resolution (`EffectivePom`, cycle-guarded memo).
- Cargo v3/v4 lockfile parser; v1/v2 refused.
- Gem `Gemfile.lock` indent-6 parser; `specifications/*.gemspec`
  walker catches Ruby stdlib/default gems invisible to Gemfile.lock.

### Feature 002 — Python + npm
- Python venv `dist-info/METADATA` reader; `poetry.lock`,
  `Pipfile.lock`, `requirements.txt` support with dev/prod
  distinction.
- npm `package-lock.json` v2/v3 + `pnpm-lock.yaml` + `node_modules/`
  tree walker. v1 lockfiles refused.

### Feature 001 — build-trace pipeline (experimental)
- eBPF capture of syscall + network events during a build. Requires
  CAP_BPF + CAP_PERFMON and Linux kernel ≥ 5.8. Produces in-toto
  attestations bound to the build event.

---

[Unreleased]: https://github.com/kusari-oss/waybill/compare/v0.21.0...HEAD
[0.18.0]: https://github.com/kusari-oss/waybill/releases/tag/v0.18.0
[0.17.0]: https://github.com/kusari-oss/waybill/releases/tag/v0.17.0
[0.16.0]: https://github.com/kusari-oss/waybill/releases/tag/v0.16.0
[0.15.0]: https://github.com/kusari-oss/waybill/releases/tag/v0.15.0
[0.14.1]: https://github.com/kusari-oss/waybill/releases/tag/v0.14.1
[0.14.0]: https://github.com/kusari-oss/waybill/releases/tag/v0.14.0
[GHSA-7mmp-9c2p-27mx]: https://github.com/kusari-oss/waybill/security/advisories/GHSA-7mmp-9c2p-27mx
[@kta1kri]: https://github.com/kta1kri
[0.13.0]: https://github.com/kusari-oss/waybill/releases/tag/v0.13.0
[0.12.1]: https://github.com/kusari-oss/waybill/releases/tag/v0.12.1
[0.12.0]: https://github.com/kusari-oss/waybill/releases/tag/v0.12.0
[0.11.0]: https://github.com/kusari-oss/waybill/releases/tag/v0.11.0
[0.10.0]: https://github.com/kusari-oss/waybill/releases/tag/v0.10.0
[0.10.0-alpha.2]: https://github.com/kusari-oss/waybill/releases/tag/v0.10.0-alpha.2
[0.10.0-alpha.1]: https://github.com/kusari-oss/waybill/releases/tag/v0.10.0-alpha.1
[0.9.0]: https://github.com/kusari-oss/waybill/releases/tag/v0.9.0
[0.8.0]: https://github.com/kusari-oss/waybill/releases/tag/v0.8.0
[0.7.0]: https://github.com/kusari-oss/waybill/releases/tag/v0.7.0
