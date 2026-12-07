# What each cataloger emits (FR-001)

## Method

- **Declarations** (id, phase, list, `covers()`, claims, inputs): printed by a throwaway test over the four lists, then reverted (`cp`, `cmp`).
- **Emissions**: a throwaway build logged, for every output `finalize_all` keeps, each entry's and component's cataloger, PURL type, `sbom_tier`, `evidence_kind` and source file name. Reverted (`cp`, `cmp`).
- **Trees**: 141, scanned offline with default flags: every directory under `waybill-cli/tests/fixtures/` (98), every fixture-cache directory (25), and every cached corpus checkout (18). All exited 0. 48 trees attributed nothing; each was checked to be a directory of saved documents, or a tree whose catalogers need a flag.
- **Not reached by any tree** (14): `apk`, `alpm`, `brew`, `yocto_manifest`, `scala`, `cocoapods`, `dart`, `git-submodule`, `installed-lib`, `pants_go`, `rpm_file`, `rpm`, `helm`, `nix_closure`. Their fixtures are built inside unit tests or images, or they need a flag (`--nix-closure`). Their tags are **read** from the PURL types and tiers their code sets, and marked so in `tags.tsv`.

## Declarations

| id | phase | list | covers() | claims | reads claims | inputs |
|---|---|---|---|---|---|---|
| `dpkg` | Tree | scan | deb | Os | false |  |
| `apk` | Tree | scan | apk | Os | false |  |
| `alpm` | Tree | scan | alpm | Os | false |  |
| `brew` | Tree | scan | brew | None | false |  |
| `opkg` | Tree | scan | opkg | Os | false |  |
| `yocto_manifest` | Tree | scan | opkg | None | false |  |
| `haskell` | Tree | scan | hackage | None | false |  |
| `erlang` | Tree | scan | hex | None | false |  |
| `scala` | Tree | scan | maven | None | false |  |
| `cargo` | Tree | scan | cargo | None | false |  |
| `kotlin_dsl` | Tree | scan | maven | None | false |  |
| `gradle` | Tree | scan | maven | None | false |  |
| `gem` | Tree | scan | gem | None | false |  |
| `npm` | Tree | scan | npm | None | false |  |
| `nuget` | Tree | scan | nuget | None | false |  |
| `pants` | Tree | scan | pypi | None | false |  |
| `pants_jvm` | Tree | scan | maven | None | false |  |
| `pants_shell` | Tree | scan | generic | None | false |  |
| `cocoapods` | Tree | scan | cocoapods | None | false |  |
| `composer` | Tree | scan | composer | None | false |  |
| `dart` | Tree | scan | pub | None | false |  |
| `nix` | Tree | scan | github,gitlab,sourcehut,generic | None | false |  |
| `elixir` | Tree | scan | hex | None | false |  |
| `swift` | Tree | scan | swift | None | false |  |
| `vcpkg` | Tree | scan | vcpkg | None | false |  |
| `conan` | Tree | scan | conan | None | false |  |
| `bazel` | Tree | scan | bazel | None | false |  |
| `pip` | Tree | scan | pypi | None | false |  |
| `git-submodule` | Tree | scan | bitbucket,codeberg,generic,github,gitlab | None | false |  |
| `installed-lib` | Tree | scan | generic | None | false |  |
| `cmake` | Tree | scan | generic,github | None | false | git-submodule:git-submodule-dirs |
| `yocto_layers` | Tree | scan | generic | None | false |  |
| `pants_go` | Tree | scan | generic | None | false |  |
| `golang` | Tree | scan | golang | None | false |  |
| `rpm_file` | Tree | scan | rpm | None | false |  |
| `ipk_file` | Tree | scan | opkg | Other | false |  |
| `rpm` | Tree | scan | rpm | Os | false |  |
| `go_binary` | Tree | scan | golang | None | true | pip:pip-record-owners |
| `helm` | Tree | scan | helm,docker,oci | None | false |  |
| `maven` | Tree | scan | maven | None | true |  |
| `binary` | Tree | scan | (none) | None | true | pip:pip-record-owners,installed-lib:installed-lib-records |
| `file` | Resolved | resolved | (none) | None | false |  |
| `nix_closure` | Tree | scan-wide | (none) | None | false |  |

## Measured emissions

`n` is the number of entries or components attributed; `trees` the number of trees it emitted on. The six most common values are shown per column.

| id | n | trees | PURL types | tiers | evidence_kind | source files |
|---|---|---|---|---|---|---|
| `dpkg` | 88 | 1 | deb 88 | deployed 88 | - 88 | status 88 |
| `apk` | 0 | 0 | | | | |
| `alpm` | 0 | 0 | | | | |
| `brew` | 0 | 0 | | | | |
| `opkg` | 3 | 1 | opkg 3 | deployed 3 | opkg-status-db 3 | status 3 |
| `yocto_manifest` | 0 | 0 | | | | |
| `haskell` | 854 | 16 | hackage 850, generic 4 | design 772, source 82 | cabal-pkg-descriptor 572, hpack-manifest 262, stack-yaml-lock 20 | package.yaml 262, haskell-language-server.cabal 92, ghcide.cabal 67, aeson.cabal 47, hls-plugin-api.cabal 43, hsec-tools.cabal 43 |
| `erlang` | 3 | 1 | hex 3 | source 3 | rebar-lock 3 |  3 |
| `scala` | 0 | 0 | | | | |
| `cargo` | 586 | 13 | cargo 586 | source 586 | - 586 | Cargo.lock 582, library-only 1, multi-source 1, crate-a 1, crate-b 1 |
| `kotlin_dsl` | 72 | 2 | maven 70, generic 2 | design 70, source 2 | - 72 | build.gradle.kts 70, settings.gradle.kts 2 |
| `gradle` | 72 | 2 | maven 72 | source 65, design 7 | - 72 | gradle.lockfile 63, app 2, wrapper_single_subproject 2, buildscript-gradle.lockfile 2, core 1, no_wrapper_warm_cache 1 |
| `gem` | 219 | 9 | gem 214, generic 5 | source 219 | - 219 | Gemfile.lock 210, gem 2, gem-bundler-small 1, gemfile_application 1, gem-source-project 1, library-only 1 |
| `npm` | 1365 | 25 | npm 1364, generic 1 | source 1360, design 5 | - 1365 | package-lock.json 1120, yarn.lock 89, pnpm-lock.yaml 47, bun.lock 34, package.json 6, npm 3 |
| `nuget` | 57 | 2 | nuget 49, generic 8 | source 57 | - 57 | App.csproj 12, WaybillFixtureNugetC.csproj 11, WaybillFixtureNugetA.csproj 10, WaybillFixtureNugetD.csproj 10, WaybillFixtureNugetB.csproj 9, packages.lock.json 5 |
| `pants` | 17 | 4 | pypi 12, generic 5 | source 17 | - 17 | app.lock 6, tools.lock 4, default.lock 4, lint.lock 3 |
| `pants_jvm` | 4 | 2 | generic 2, maven 2 | source 4 | - 4 | default.lock 4 |
| `pants_shell` | 15 | 1 | generic 15 | source 15 | - 15 | waybill-fixture-x.sh 1, waybill-fixture-a.sh 1, waybill-fixture-b.sh 1, waybill-fixture-c.sh 1, waybill-fixture-one.sh 1, waybill-fixture-three.sh 1 |
| `cocoapods` | 0 | 0 | | | | |
| `composer` | 5 | 1 | composer 5 | source 5 | composer-lock 4, composer-json 1 | composer.lock 4, composer.json 1 |
| `dart` | 0 | 0 | | | | |
| `nix` | 43 | 17 | github 42, generic 1 | source 43 | nix-flake-lock 43 | flake.lock 43 |
| `elixir` | 4 | 1 | hex 4 | source 4 | mix-lock 3, mix-exs 1 | mix.lock 3, mix.exs 1 |
| `swift` | 5 | 1 | swift 5 | source 5 | - 5 | Package.resolved 5 |
| `vcpkg` | 74 | 3 | vcpkg 74 | source 74 | - 74 | vcpkg.json 74 |
| `conan` | 43 | 4 | conan 43 | source 43 | - 43 | conanfile.txt 40, conanfile.py 3 |
| `bazel` | 4 | 1 | bazel 4 | source 4 | - 4 | MODULE.bazel 2, WORKSPACE.bazel 2 |
| `pip` | 311 | 20 | pypi 308, generic 3 | source 289, design 22 | - 311 | uv.lock 114, poetry.lock 103, requirements.txt 67, pip-pyproject-pep621 3, backend 2, Pipfile.lock 2 |
| `git-submodule` | 0 | 0 | | | | |
| `installed-lib` | 0 | 0 | | | | |
| `cmake` | 176 | 8 | generic 172, github 4 | design 145, source 31 | - 176 | CMakeLists.txt 165, defs.cmake 5, deps.cmake 3, third_party.cmake 1, FindFoo.cmake 1, FindOpenSSL.cmake 1 |
| `yocto_layers` | 22 | 2 | generic 21, github 1 | design 22 | - 22 | foo_1.0.bb 2, gadget-git_git.bb 1, gadget_0.0.4.AUTOINC+f597fb026637.bb 1, widget_1.0.bb 1, bar_1.0.bb 1, baz_1.0.bb 1 |
| `pants_go` | 0 | 0 | | | | |
| `golang` | 566 | 13 | golang 566 | source 565, deployed 1 | - 566 | go.sum 507, go.mod 58, VERSION 1 |
| `rpm_file` | 0 | 0 | | | | |
| `ipk_file` | 6 | 2 | opkg 6 | analyzed 6 | ipk-file 6 | test_1.0_all.ipk 1, 464xlat_13_x86_64.ipk 1, 6in4_28_all.ipk 1, 6to4_13_all.ipk 1, adb_android.5.0.2_r1-3_x86_64.ipk 1, agetty_2.39-2_x86_64.ipk 1 |
| `rpm` | 0 | 0 | | | | |
| `go_binary` | 11 | 1 | golang 11 | analyzed 11 | - 11 | hello-darwin-arm64 11 |
| `helm` | 0 | 0 | | | | |
| `maven` | 123 | 7 | maven 123 | source 118, analyzed 3, design 2 | - 123 | pom.xml 91, fat-jar-three-vendored.jar 3, with_pom_xml 1, module-a 1, module-b 1, maven-multi-module-reactor 1 |
| `binary` | 53 | 2 | generic 53 | analyzed 53 | - 42, dynamic-linkage 11 | apt 5, chfn 3, cp 3, bash 2, chage 2, [ 2 |
| `file` | 192 | 26 | generic 192 | - 192 | - 192 | - 192 |
| `nix_closure` | 0 | 0 | | | | |

## Findings

- **`generic` under readers is a main module, not inventory.** pip, npm, gem, nuget, pants, kotlin_dsl and haskell each emit a few versionless `pkg:generic` main modules. They are not tagged `ecosystem:generic`.
- **File-tier components have no `sbom_tier`.** They carry `waybill:component-tier: file` in the document, so their tier tag is `tier:file`, the one tier value taken from `component-tier`.
- **The tier vocabulary** is `source`, `design`, `build`, `deployed`, `analyzed`, `image` (nuget), and `file` (above). It is not research R4's list.
- **The binary tier's code builds nine PURL types**: `generic`, `github`, `cargo`, `rpm`, `golang`, `deb`, `alpm`, `pypi`, `apk`. These come from ELF package notes, cargo-auditable data and curated identities. On every measured tree it emitted only `generic`. Its non-generic identifications are evidence found inside a binary, and are not tagged as ecosystems. Otherwise `-ecosystem:cargo` would remove the whole binary tier.
- **The Nix closure read** emits `generic` and `hackage` as its main identities. Read from the five committed closure goldens: 77,841 `generic`, 24,203 `hackage`, 3,317 `cargo` (binary contents), 118 `github` occurrences of `pkg:` strings.

## Tag rule (spec FR-005)

- **Ecosystem tags**: what the cataloger inventories. For the 40 readers this is `covers()`, which the measurement agrees with once main-module placeholders are set aside. For the three catalogers with no `covers()`: `binary` and `file` are `generic`, and `nix_closure` is `generic` and `hackage`.
- **`covers()` is not changed.** It feeds the compositions of every existing C255 failure entry. Changing it for `binary` would change spec 1699's 33 committed documents that record a lost claiming reader against `binary`, against FR-012. A deselection marks `incomplete` the ecosystems in the deselected cataloger's **ecosystem tags** (`Loss::Chosen` only), which leaves every existing failure's compositions as they are.
- **Tier tags**: the union of measured tiers and tier literals the cataloger's own code sets.
- **Evidence tags**: `installed-db`, `lockfile`, `manifest`, `archive`, `binary`, `file`, `build-graph`. Assigned from the source files each cataloger read (measured column) or reads (code).

The table is `tags.tsv`, from which the declarations in code are written.

## Found by the consistency test (T014)

The test (`scan_fs/catalog/tag_consistency.rs`) checks every emission on 15 trees against its cataloger's tags. Five emissions on four readers were outside them:
- kotlin_dsl's `workspace-root` (`pkg:generic/kmp-app@0.0.0`) and pants' resolve-namespace components (`pkg:generic/default?pants-namespace=…`): structural components.
- uv.lock packages from git, path and url sources (`pkg:generic/…`), and a Yocto recipe fetched from GitHub (`pkg:github/…`): packages of the reader's own ecosystem whose identity falls back to their source.

**Rule:** an ecosystem tag is the package ecosystem the cataloger reads. A package whose identity falls back to a source PURL (`generic` or a forge type) is not a separate ecosystem. The test allows those types for every cataloger. Tagging pip `ecosystem:generic` instead would make `-ecosystem:generic` remove pip.
