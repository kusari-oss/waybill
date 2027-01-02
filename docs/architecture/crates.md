# Crates

Constitution Principle VI: the workspace splits by responsibility, never by size, and dependencies point down the layers below, never up. `crate_layers::every_dependency_points_down` reads `cargo metadata` and fails on a crate this table doesn't list, and on a dependency that points up or sideways. Spec 2025 moves code out of `waybill-cli` into the layers below it, one crate per pull request.

## The layers, top to bottom

| Layer | What it owns | Crates today |
|---|---|---|
| 1. cli | The command line only: argument parsing, dispatch, top-level diagnostics. | `waybill` (`waybill-cli/`), which holds every user-space layer below until spec 2025 moves them |
| 2. features | Features usable on their own: enrichment, attestation, tracing, editing. One crate each. | none yet |
| 3. sbom | The document writers: CycloneDX, SPDX, OpenVEX; with the code they use that no lower layer needs, even when a feature above also uses it. | `waybill-sbom` (the document layer: the writers, with the cross-tier document binding, the format-parity catalog and extractors, the operator supplement, the deps.dev outcome annotation and the image source they record) |
| 4. scan | Scan orchestration and the reader registry; binaries, archives and image pulls. | `waybill-scan` (the scanner, filled a step at a time: so far the binary tier, the archives' types, detection and extraction, the installed-library reader, TheRock's submodule join, the test-scope rules, the file tier, CPE synthesis, the conversion of a scanned entry into a component, and resolution: de-duplication, the resolver chain and the scope passes; with the `oci-registry` feature, the OCI registry image pull: image references, registry auth and TLS, the blob cache, referrers and the docker-save tarball the scanner extracts; and the scan itself: the walk, reader dispatch and the built-in reader list, the component passes, image, repository and archive scanning, the readers not yet in a family crate, root selection with the operator's overrides, and cross-ecosystem edges) |
| 5. ecosystems | One crate per family of ecosystems that share code; each ecosystem is a module. A family may be one ecosystem. A crate that grows too large splits along the responsibilities inside it, within the layer. | `waybill-os-packages` (dpkg, opkg, ipk, rpm, apk, alpm, Homebrew, Yocto); `waybill-javascript` (npm, Deno); `waybill-jvm` (Maven, Gradle, Scala's sbt, Bazel); `waybill-go` (Go modules, Go binaries, the crypto they link); `waybill-nix` (Nix, and Haskell, which shares code with Nix's Haskell package set in both directions); `waybill-python` (pip, and the Pants build system's Python, Go, JVM and shell backends, which read Python lockfiles with pip's parsers); `waybill-cmake` (CMake projects, fetches, package searches, configured build trees and declared downloads, and the CMake command tokenizer, which the installed-library reader also uses); `waybill-cargo` (Cargo lockfiles and manifests, the configured-build tier, git checkouts and the host's registry sources); `waybill-dotnet` (NuGet: MSBuild project files, central package management, `packages.lock.json`, `.deps.json`, and .NET assemblies' CLR metadata); `waybill-ruby` (RubyGems: `Gemfile.lock`, `Gemfile`, gemspecs and installed gem specifications); `waybill-beam` (Erlang and Elixir: `rebar.config`, `rebar.lock`, `.app.src`, `mix.exs` and `mix.lock`); `waybill-helm` (Helm: `Chart.yaml`, `Chart.lock`, packaged subcharts and the images chart templates name); `waybill-php` (Composer: `composer.json` and `composer.lock`); `waybill-cocoapods` (CocoaPods: `Podfile` and `Podfile.lock`); `waybill-dart` (Dart: `pubspec.yaml` and `pubspec.lock`); `waybill-swift` (Swift Package Manager: `Package.swift` and `Package.resolved`); `waybill-conan` (Conan: `conanfile.txt`, `conanfile.py` and `conan.lock`); `waybill-vcpkg` (vcpkg: `vcpkg.json` manifests and `vcpkg-configuration.json`) |
| 6. catalog | The cataloger interface every reader implements, and the helpers shared across families. | `waybill-catalog`: the `Cataloger` trait, `CatalogContext`, `CatalogOutput`, facts, losses, documents, inputs, failures, the reader options, `PackageDbEntry`, the walker registry and walker, path exclusion, and the helpers readers share (declared licences, authors, version requirements, workspaces, lockfile scope, archive member names, identity records, Pants resolves, management records, portable relative paths, scope merges, the per-scan scratch directory, the bounded subprocess runner, Debian copyright files and licence texts, Python `RECORD` owners, PyPI package names, package-name validation, the other readers a merged component was also found by, summed coverage counts, the git submodules' directories, the public-registry gate, SBOM path normalization, host-cache facts, a VCS checkout's URL and revision, a git submodule's PURL, the documents an imported component came from, Cargo's configured-root sets, `git describe` with a timeout, a split document's subject slug, forge URLs, a file's SHA-256 and SHA-512, the Mach-O load-command parser, what the binary tier finds compiled into binaries, the keys readers set for the root selector, the keys the scanner sets for the passes and writers above it, the `--no-binary-scan` mode without its command-line parsing, the SHA-256 hasher, the placeholder-version check, the marker files of ecosystems no reader reads, the reader root anchors, the environment guard and fixtures tests share) |
| 7. common | The vocabulary every layer shares, and the kernel's event structs (`no_std`). | `waybill-common`; `waybill-version` (the version a build reports and a document states, decided by its build script) |

Outside the layers:
- `waybill-ebpf`: the kernel programs, `no_std`, outside the workspace (`exclude` in the root `Cargo.toml`).
- `xtask`: build tooling. No crate may depend on it.

## Where to change what

| To change | Look in |
|---|---|
| A command, a flag, or what the binary prints | layer 1, `waybill-cli/src/cli/` |
| How an ecosystem's files are read | `waybill-os-packages/src/<ecosystem>` for the OS package databases; `waybill-javascript/src/{npm,deno}` for npm and Deno; `waybill-jvm/src/` for Maven, Gradle (Groovy and Kotlin DSL), Scala and Bazel; `waybill-go/src/` for Go; `waybill-nix/src/{nix,haskell}` for Nix and Haskell; `waybill-python/src/pip` for pip and `waybill-python/src/pants*` for Pants; `waybill-cmake/src/` for CMake; `waybill-cargo/src/` for Cargo; `waybill-dotnet/src/nuget` for NuGet; `waybill-ruby/src/gem.rs` for RubyGems; `waybill-beam/src/{erlang,elixir}.rs` for Erlang and Elixir; `waybill-helm/src/helm.rs` for Helm; `waybill-php/src/composer.rs` for Composer; `waybill-cocoapods/src/cocoapods.rs` for CocoaPods; `waybill-dart/src/dart.rs` for Dart; `waybill-swift/src/swift/` for Swift Package Manager; `waybill-conan/src/conan.rs` for Conan; `waybill-vcpkg/src/vcpkg.rs` for vcpkg; `waybill-scan/src/scan_fs/package_db/<ecosystem>/` for the rest, until they move (layer 5) |
| How a binary, an archive or an installed library is identified | `waybill-scan/src/{binary,archive,installed_lib}/` (layer 4); opening the archives a scan finds, and scanning each, is in `waybill-scan/src/scan_fs/archive/` |
| How candidates are de-duplicated and resolved | `waybill-scan/src/resolve/` (layer 4) |
| How a scan runs, and which component becomes the document's subject | `waybill-scan/src/scan_fs/` and `waybill-scan/src/root_selector.rs` (layer 4) |
| How an image is pulled from a registry | `waybill-scan/src/oci_pull/` (layer 4); reading the pulled tarball is in `waybill-scan/src/scan_fs/docker_image.rs` |
| The interface a reader implements | `waybill-catalog/src/catalog/` (layer 6); the scanner's side (dispatch, the built-in list) is in `waybill-scan/src/scan_fs/catalog/` |
| A CycloneDX or SPDX field | `waybill-sbom/src/generate/` (layer 3) |
| The cross-tier document binding, or how a format-parity row reads a document | `waybill-sbom/src/binding/` and `waybill-sbom/src/parity/` (layer 3) |
| A type or property key every layer reads | `waybill-common/src/types/` |
| A dependency's version or features, or a workspace crate's path | the root `Cargo.toml`'s `[workspace.dependencies]`, for a dependency more than one member declares; a member names it `<dep>.workspace = true` |

## The table the test reads

One line per crate, `crate<TAB>layer`. A crate may depend only on crates in a lower layer, which has a larger number. `-` marks a crate outside the layers.

<!-- crate-layers -->
```
waybill	1
waybill-beam	5
waybill-cargo	5
waybill-catalog	6
waybill-cmake	5
waybill-cocoapods	5
waybill-common	7
waybill-conan	5
waybill-dart	5
waybill-dotnet	5
waybill-go	5
waybill-helm	5
waybill-javascript	5
waybill-jvm	5
waybill-nix	5
waybill-os-packages	5
waybill-php	5
waybill-python	5
waybill-ruby	5
waybill-sbom	3
waybill-scan	4
waybill-swift	5
waybill-vcpkg	5
waybill-version	7
xtask	-
```
