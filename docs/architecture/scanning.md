# Scanning

The scan layer turns a filesystem tree (or an extracted container image) into
a set of candidate components. It is the left-hand entry point of the
pipeline for `sbom scan`; for `trace run` / `sbom generate`, the equivalent
role is played by the [resolution pipeline](resolution.md) reading attestation
events.

**Key files:**

- `waybill-scan/src/scan_fs/mod.rs` — scan entry point (`scan_path`), ecosystem
  orchestration, relationship resolution, generation-context selection.
- `waybill-scan/src/scan_fs/walker.rs` — generic directory walker, per-file
  streaming SHA-256, artifact-suffix filtering, size cap.
- `waybill-scan/src/scan_fs/docker_image.rs` — `docker save` tarball extractor:
  layer merging, OCI whiteout handling, os-release reader.
- `waybill-catalog/src/os_release.rs` — `/etc/os-release` + fallback
  `/usr/lib/os-release` parser. Reads `ID` + `VERSION_ID` and populates the
  `distro=<namespace>-<VERSION_ID>` PURL qualifier shared by deb, rpm, and
  apk (e.g., `distro=debian-12`, `distro=ubuntu-24.04`, `distro=alpine-3.19`).
- `waybill-scan/src/scan_fs/package_db/*.rs` — one module per ecosystem.

## The three evidence sources

Per-component evidence falls into one of three categories, ordered by trust:

| Source | Technique | Confidence | Who knows it |
|---|---|---|---|
| **Installed-package DB** | `PackageDatabase` | 0.85 | dpkg, apk, rpm sqlite, npm lockfile, Cargo.lock, go.sum, Gemfile.lock, Poetry/Pipfile — the OS or package manager's authoritative record of what *is* installed (or should be per the lock). |
| **Artifact file** | `FilePathPattern` / `filename` | 0.70 | waybill, via directory walk + SHA-256. The file physically exists on disk with matching bytes. |
| **External lookup** | `HashMatch` (deps.dev) | 0.90 | deps.dev, consulted with a content hash pulled from an attestation's TLS response. Only active in `sbom generate` / trace mode. |

The walker stream-hashes every file whose extension matches one of the
recognised artifact suffixes (`.deb`, `.crate`, `.whl`, `.jar`, `.gem`,
`.apk`, `.rpm`, `.tar.gz`, …); these flow to `FilePathPattern` resolution. The
package-DB modules do not stream-hash — their authority is the package
manager's bookkeeping, not the bytes.

## Container-image scanning (`--image`)

`scan_fs::docker_image::extract` handles both formats `docker save` can
produce:

- Legacy `layer/layer.tar` format (pre-buildkit images).
- Modern `blobs/sha256/<digest>` OCI form.

Layers are extracted in manifest order into a tempdir; OCI whiteout files
(`.wh.<name>`) and opaque directories (`.wh..wh..opq`) suppress files and
directories from lower layers. The result is a rootfs-shaped tempdir that the
scanner processes as if `--path <tempdir>` had been passed. `/etc/os-release`
(with fallback to `/usr/lib/os-release`) is read to auto-detect the distro
identity — `ID` + `VERSION_ID` become the `distro=<namespace>-<VERSION_ID>`
PURL qualifier (e.g., `distro=debian-12`). See
[PURL canonicalization](purls-and-cpes.md) for the full rule — the same
shape applies across deb, rpm, and apk so downstream consumers don't need
per-ecosystem branching.

## Per-ecosystem detection

Each `package_db/*.rs` module knows how to find packages in its ecosystem's
idiom. The coverage matrix:

| Ecosystem | Module | Primary source | Dep-graph source | Notes |
|---|---|---|---|---|
| apk | `apk.rs` | `/lib/apk/db/installed` stanzas (P/V/A/D keys) | DB (direct `D:` only) | Alpine apk |
| cargo | `cargo.rs` | `Cargo.lock` v1-v4 | Lockfile | Includes legacy roots and metadata checksums |
| deb | `dpkg.rs` + `copyright.rs` + `file_hashes.rs` | `/var/lib/dpkg/status` + per-file `.list` manifests | DB (`Depends:`) | Optional deep per-file SHA-256 |
| gem | `gem.rs` | `Gemfile.lock` indent structure + `specifications/*.gemspec` | Lockfile indent-6 | Gemspec walker catches stdlib gems |
| golang | `golang.rs` + `go_binary.rs` | `go.mod` / `go.sum` / `$GOMODCACHE/cache/download/<escaped>/@v/<v>.mod` walker; `runtime/debug.BuildInfo` for Go 1.18+ binaries | Cache walker (source); **none** for binaries | Pre-1.18 binaries: `buildinfo-status=unsupported` |
| maven | `maven.rs` | Project `pom.xml`, JAR `META-INF/maven/.../pom.properties,pom.xml`, `~/.m2/repository/.../*.pom`, `/usr/share/maven-poms/` sidecar | Layered: project → JAR-embedded → M2 BFS → parent POM chain → deps.dev → empty | Most complex ecosystem — see [Dep-graph resolution strategy (Maven)](../ecosystems.md#dep-graph-resolution-strategy-maven). Shade-plugin fat-jars also parsed via `META-INF/DEPENDENCIES` with bytecode-presence gating (feature 009); see [`ecosystems.md#maven`](../ecosystems.md#maven). |
| npm | `npm.rs` | `package-lock.json` v2/v3, `pnpm-lock.yaml`, `node_modules/` | Lockfile | v1 rejected |
| pip | `pip.rs` | venv `dist-info/METADATA`, Poetry/Pipfile locks, `requirements.txt --hash=` | Poetry/Pipfile (full), venv flat | `requirements.txt --hash=alg:hex` flags captured for per-component integrity |
| rpm | `rpm.rs` + `rpmdb_sqlite/` | `/var/lib/rpm/rpmdb.sqlite` (pure-Rust reader) | DB (`REQUIRES`) | BDB `Packages` format detected but not read: a warning, zero components, and a known-gap record in C255 (`--include-legacy-rpmdb` has no effect, #1863) |

See [`ecosystems.md`](../ecosystems.md) for per-ecosystem detail including
PURL format notes, hash sources, and known limitations.

## Relationship resolution

Package DBs emit dependency edges alongside components. `scan_fs::mod.rs` runs
a post-pass over the combined relationship list to:

1. Drop relationships whose source or target isn't in the deduplicated
   component set (dangling-target filter). Dangling edges typically come from
   `Depends:` lines referencing virtual packages or packages outside the
   install set.
2. Normalize names for cross-package equality (see the `normalize_dep_name`
   function and the [same-artifactId-different-groupId note in
   the maven section](../ecosystems.md#maven)).

### Installed libraries, their files and TheRock (spec 1705)

After the binary scan, `scan_path` joins what the installed-library reader
found (pkg-config and CMake version records) to the binaries, in this order:

1. **File owners** (`installed_lib::resolve::file_package_owners`, #1894,
   spec 1714). The packages that attribute a file component (an exported
   target, a record matching the file's name or link name, or a `.pc`
   file's `-l` name) own it when they all state one version. `hip` and
   `hip-lang` both export `libamdhip64` at one version, so both own it.
   Packages that state different versions contradict each other, so the
   file has no owner (C225 `file-package-containment.ambiguous`). It runs
   after spec 1645's and 1685's reconciliations, which can rewrite a
   record's PURL. Until spec 1714 the file got a `dependsOn` edge to each
   owner; the owners now contain it (step 4).
2. **Bundled trees** (`join_bundled`, #1820). A bundled tree (spec 1534) beside
   an installed record of the same name joins it only when the record lists
   the binary the tree is compiled into. The tree is then the package's own
   source: the nested copy goes, and the record's C227 lists the binary
   with `"bundled": true`. Otherwise the tree records C259
   `waybill:bundled-candidate` with the reason.
3. **TheRock** (`package_db::therock::join`, #1541), only in a tree with
   `share/therock/therock_manifest.json`. The `therock` cataloger gives TheRock
   (`pkg:github/rocm/therock@<commit>`, carrying C258 the ROCm release) and
   each submodule (the git-submodule reader's identity at its pin, C257) a
   component. Its submodule paths are a fact the binary tier matches
   compiled-source paths against (`embedded_paths::Lookup`).
   - **One record:** a submodule whose binaries all belong to one installed
     record is that record. The record keeps its PURL and version and gains
     `git+<url>@<pin>` as a native `vcs` reference
     (`therock::join::SOURCE_VCS_KEY`, internal).
   - **A monorepo:** a submodule whose binaries belong to several records
     keeps its component. Its records gain it as their source, and the
     binaries no record lists are attributed to it (C225
     `embedded-paths.submodule`).
   - **Renamed libraries:** a renamed `librocm_sysdeps_<x>` no record lists
     is owned by its upstream, named from TheRock's own records
     (`SYSDEPS_NAMES`, 23 rows measured in the pinned SDK), or, for a stem
     with no row, from the file's own `third-party/sysdeps/linux/<name>/`
     build directory (spec 1714). The upstream is the records of that name
     in one version, else a versionless component.
4. **Containment** (`installed_lib::contain::contain_listed`, spec 1714), after
   pip ownership (`binary::owned::attach`, spec 1536). Each binary its owners
   name is contained in them (`parent_purl`): the components that list it in
   C227, and the owners step 1 chose. CycloneDX nests it, SPDX says
   `CONTAINS`/`contains`, and reachability follows (spec 1541), so an owned
   binary is not `unowned-binary`. With several owners it is copied under
   each (spec 1536's rule). A binary already contained keeps its container.
   Before this, `installed_lib::vendored::vendored_owners` adds an owner for
   a library nothing else owns whose compiled-source paths all lie in one
   vendored tree: the installed record named like the project that vendors
   it, or, with none, an internal marker that gives the library C45
   `unrecorded-vendoring-project`.

The scope passes then run in `scan_cmd`: the CI and test-scope passes, then
`scope_propagation::inherit_nested_scope` (#1893). A component nested in a
binary takes its container's non-runtime scope (C62 `inherited`) when every
copy of its PURL sits in a container of that scope. Copies of one bundled
tree share a PURL and are one package in SPDX, so copies that disagree stay
unscoped in every format.

### Shipped binaries: present, linked and listed once (spec 1709)

Three rules in the binary tier (`waybill-scan/src/binary/`), each recognised by content, never by name:

- **Static libraries** (#1916). A file beginning `!<arch>\n` or `!<thin>\n` that holds no `debian-binary` member (`static_lib.rs`; a `.deb` or `.ipk` is an `ar` holding one, and keeps its reader's handling) is a file component:
  - its SHA-256 and path;
  - role `StaticLibrary`: CycloneDX `library`, SPDX 2.3 `LIBRARY`, SPDX 3 `library`;
  - C10 `ar`.

  It is never opened (#1534), and its members are not read past their headers. A record that lists it gives it spec 1705's file-to-package edge. Discovery's exclusions apply as to any binary. v4 Fix 3 is unchanged: a *binary* named `.o` or `.a` is still dropped as a build intermediate, and a real `ar` file never reaches that check.
- **Copies** (#1917). Binary file components with identical bytes in one directory are one component, as links are (spec 1681). Candidates are processed in path order, and the lexically smallest path names the component. A later copy, and the links to it, are that component's other paths, and the copy adds no evidence of its own. Owned binaries (spec 1536) are not folded. Same-named copies in different directories already share a package URL, so they were one component before this spec.
- **Links by `DT_SONAME`** (#1915). A `DT_NEEDED` entry that the standard directories and RUNPATH miss is resolved after the walk, against every emitted ELF file's own `DT_SONAME` (`linkage::SonameIndex`):
  - **One content declares it** (identical copies count as one): an edge to that file.
  - **None:** the soname component, as before.
  - **Several:** the soname component, with C260 `waybill:soname-resolution` naming the candidates.

  A RUNPATH outside the root is still never followed.

The binary tier's INFO line counts `sonames_resolved_soname`, `sonames_ambiguous`, `static_libraries` and `copies_folded`. Measured on the ROCm SDK in `specs/1709-shipped-binaries-complete/measurements/`.

### LLVM's runtimes, owned by what ships them (spec 1710)

Two rules in the installed-library reader (`waybill-scan/src/installed_lib/`), and one in the binary tier:

- **Versionless CMake packages** (#1807). Some CMake package directories have an export set or package config that names shipped files, but no version record. These get a versionless package (`resolve.rs::Versionless`):
  - **What it is:** `pkg:generic/<directory name, lowercased>`, C197 `not-declared`, C55 `cmake-package-config`, `RecordKind::CmakeConfig`.
  - **Its files depend on it.** A versioned owner of the same file wins (`add_file_package_edges`), and two versionless owners give no edge (`ambiguous`).
  - **Guard 1:** no versionless package when a `*version.cmake` file sits beside it. A version is declared there, unrecognised (#1919) or computed. Counted `version-file-present`.
  - **Guard 2:** none when a versioned record of the same name exists anywhere in the scan. Counted `named-by-versioned-record`.
  - **Guard 3:** none when every file it names is already a versioned record's.
  - **Existing rules reach it:** search pairing, test-package scope and link attachment include `cmake-package-config`. Library-identity reconciliation and the TheRock join do not.
- **Hand-written package configs** (`<Pkg>Config.cmake`, `<pkg>-config.cmake`). A config that derives its own prefix variable from `${CMAKE_CURRENT_LIST_FILE}` is read like an exported-targets file (`targets::parse` records the variable; `import_location` takes it). A config deriving nothing, as every generated one, is filtered before anything counts. Counts are in C225 `package-config`.
- **Static libraries' paths** (#1914). The worker that hashes a static library also reads its ELF members' `.rodata*` and `.data.rel.ro*` sections in place (`static_lib::string_region`, through `object`'s `ReadCache`, capped at 16 MB):
  - **Why those sections:** they are what a linked library's string region is made of. Debug sections are never read, and no member becomes a component.
  - **The finding** goes through spec 1534's and 1705's rules unchanged: bundled trees nest under the library, and records and TheRock submodules attribute it.

Measured on the ROCm SDK in `specs/1710-llvm-runtime-ownership/measurements/`.

### Test and benchmark programs, by what is inside them (spec 1706)

Spec 1533's test-scope pass (`waybill-scan/src/test_scope.rs`) scopes declared test payload. Spec 1706 adds one rule there, from evidence inside the file, so it applies to any project's programs, wherever they sit (not only in a recognised installed tree):

- **The binary tier** (`binary/scan.rs`) keeps the runner symbols an ELF file imports or defines, from the table in `binary/test_runner.rs` (googletest, Google Benchmark, Catch2, doctest, Boost.Test, cmocka, Unity, GLib's test framework, Check, CppUnit). `.symtab` is walked only when its string table holds a runner's name.
- **`test_runner::Evidence`** adds the framework's own strings (googletest's flag help, Benchmark's `benchmark_list_tests`, Catch2's banner) and googletest's `main` string, from the read-only strings. These survive stripping. The result travels to the pass as an internal annotation.
- **The rule:** a **program** carrying a framework's runner, string or own `main` is test payload (C62 `test-runner`; `benchmark-runner` when only a benchmark framework's evidence is present). A **library** is never scoped by it, a file an OS package owns is never read, and a component another rule scoped keeps its derivation. An init function alone (GTK's `gtk4-encode-symbolic-svg` imports `g_test_init`) is not evidence. Names and paths never are; a test fails if `test_runner.rs` reads one.
- **C226** lists the two rules and per-framework `runner-evidence` counts only when some file carried evidence.

Measured, with its gaps, in `specs/1706-test-runner-evidence/measurements/rule.md`.

### Package notes and Python pins: what counts as an identity (spec 1707)

**ELF package notes.** A binary's `.note.package` (UAPI.8, "Package Metadata for Executable Files") names the package it came from. Its namespace is the OS taken from, in order:
1. the note's `os`;
2. its non-standard `distro`, which some producers write and UAPI.8 does not define;
3. the scan's `os-release` `ID`;
4. the per-type default (`debian`, `rpm`, `alpine`).

The `distro=<os>-<version>` qualifier depends on where the OS came from:
- **The note named its OS:** the version is the note's `osVersion`. Without one, it is the scan's `VERSION_ID`, but only when the scan's `ID` names the same OS, compared after the same normalisation (`rhel` is `redhat`). Otherwise there is no qualifier: a version is never paired with another OS's name.
- **The note named no OS:** as before, the scan's `os-release` decides both the namespace and the version.

**Python exact pins.** `requirements_txt::pinned_version_from` is the one rule for `requirements.txt` and `pyproject.toml`. A `==` operand containing `*` (PEP 440's prefix match, `==3.13.*`) or starting with `=` (from `===`) names no version, so the component is versionless with its declared range, like any other range.

### Cached `.gem` and `.crate` files (spec 1970)

Both are tar files, so the archive descent (spec 1683) used to open them and scan their contents as a project: a cached gem's own gemspec became a versionless main module, sometimes the document's root, and a cached crate's own `Cargo.lock` added its development dependencies. The catalogers `gem_file` and `crate_file` (`package_db/package_archive/`) read each one's metadata instead (`metadata.gz`; `<name>-<version>/Cargo.toml`) and report one package with the file's SHA-256 and SHA-512, tier `analyzed`, evidence kind `gem-file` or `crate-file`. They claim each archive they read, so discovery does not open it; one whose metadata cannot be read is opened as before.

- **Reach:** binary discovery's (the shared walker's default plus `vendor`, `bower_components`, `dist`, `build`, `out`, `coverage`, `venv` and Ruby's gem homes `.gem`, `.local`, `.rbenv`, `.rvm`, `.asdf`, `.bundle`). Other dot-directories are not entered: all of them measured 5% slower on a tree with 20,000 files in one. Test-input directories are read, where discovery skips archives.
- **Merge:** the installed or locked copy, read earlier, wins on equal confidence and keeps its fields; the archive adds its path and hashes, and its declared licences when the copy has none (the deduplicator's one rule keyed on these two evidence kinds).
- **No edges** come from an archive's declared dependencies: a cached archive is not installed, and its requirements are ranges.
- **Orphan reason:** a cached package nothing reaches is `unowned-archive`, as an unopened archive is.

## Container- vs. path-mode differences

`scan_cmd.rs` tracks a `ScanMode` enum (`Image` vs. `Path`) that flows down
through the pipeline. The only feature currently gated on it is feature 005's
npm internals filtering: inside an extracted image, `node_modules/npm/node_modules/**`
entries are marked `waybill:npm-role = internal`; in path mode they are
filtered out before resolution. Future scan-mode-aware logic (e.g. treating
`node_modules/` as authoritative vs. derivable) hooks onto the same enum.

## Generation context

Scan mode stamps one of three `GenerationContext` values on the output:

- `FilesystemScan` — `--path <dir>` where the dir is not a rootfs-shaped tree.
  Most filesystem scans (cache directories, source trees).
- `ContainerImageScan` — `--image <tar>`. The scanner extracts the tarball
  and stamps this context.
- `BuildTimeTrace` — never stamped by `sbom scan`; see
  [generation.md](generation.md) for where this value comes from.

This value lands at the top of the CycloneDX BOM under
`metadata.component.properties.waybill:generation-context` so downstream
consumers know what kind of evidence produced the SBOM.

## Trace-mode compiler-pipeline enrichment (milestone 210)

When the trace captures compiler invocations, the SBOM projection gains a
per-component source attribution layer independent of the ecosystem-
reader path above:

1. **In-kernel capture** — three eBPF tracepoints on
   `sched_process_{exec,fork,exit}` recognize whitelisted compilers,
   assign monotonic `invocation_id`s via `bpf_ktime_get_ns`, and
   propagate PID ancestry through the `COMPILER_INVOCATIONS` HashMap so
   `rustc` invocations spawned by `cargo` inherit the cargo parent's
   invocation id.
2. **User-space aggregation** — `waybill-cli/src/trace/compiler_pipeline.rs`
   drains the ring buffer, buckets file-open events per invocation into
   `read_set` + `write_set` bags, applies FR-016 trace-noise filters
   (system dirs, user cache, ephemeral tmp, secrets-adjacent paths), and
   assembles the finalized `CompilerPipelineData` at scan-end.
3. **Attestation injection** — the aggregated data lands as an additive
   `Option<CompilerPipelineData>` field on `BuildTracePredicate`; the
   `Option` shape guarantees byte-identity for pre-m210 attestation
   goldens when the field is absent (scan-mode + traces without any
   compiler exec).
4. **Per-component annotation** — at SBOM emission time,
   `waybill-sbom/src/generate/compiler_pipeline_annotation.rs::map_component_to_source_read_set`
   walks each `ResolvedComponent`'s known file paths (m133 evidence +
   `occurrences[].location`) and intersects them against every
   invocation's write-set. Matches produce C130
   `waybill:source-read-set` (transitive-closed union of the matched +
   ancestor read-sets, deterministically sorted) + C131
   `waybill:read-set-source = "traced"`. Non-matching components get
   C131 = `"unknown"` only.
5. **Document-scope transparency** — three companion annotations ride
   along per contracts/annotations.md: C132
   `waybill:compiler-pipeline-completeness` (always emitted; carries the
   `CompletenessState` shape), C133 `waybill:secrets-read-filtered`
   (emitted when non-zero), and C134 `waybill:trace-attach-late` (per-
   component when the doc-scope state is `Partial(AttachLate)`).

The end-to-end data flow: eBPF program → `COMPILER_INVOCATIONS` map →
ring buffer → user-space aggregator → `CompilerPipelineAggregator` →
`BuildTracePredicate.compiler_pipeline` → per-component + doc-scope
annotations on all three SBOM formats. Complete details live in
[attestations.md](attestations.md#compiler_pipeline-compilerpipelinedata-milestone-210).

## Shared-walker reader registry (milestone 664)

Milestone 664 introduced a single-pass filesystem walker + reader-registry that consolidates ~28 ecosystem-reader `safe_walk` calls into ONE tree traversal per scan. The perf motivation: prior to m664, scanning a mongo/pytorch/ansible checkout walked the source tree 20+ times (once per ecosystem reader). Post-m664, the shared walker traverses once and dispatches per-file matches to every interested reader's callback in registration order.

### What the shared walker is

- `waybill-catalog/src/walk_registry/` — the module, in the cataloger interface crate since spec 2025 (re-exported as `scan_fs::walk_registry`).
  - `walker.rs::SharedWalker` — the single-pass tree walker. Inherits `safe_walk`-equivalent semantics: canonicalize-keyed visited-set (m054 loop guard), m113 `ExclusionSet`, m114 permissive canonicalize/read_dir errors.
  - `registry.rs::ReaderRegistry` — the dispatch table. Each `ReaderRegistration` carries a `globset::GlobSet` of filename patterns plus optional `on_file` + `on_dir` callbacks and opaque per-scan `state` (an `Arc<dyn Any>` slot).
  - `dispatch.rs` — the per-file/per-dir dispatch loop. Iterates registrations in insertion order (contract C1); every callback runs inside `catch_unwind` for panic isolation (contract C4).
  - `dir_index.rs::DirIndex` — the in-memory (directory → sorted-filenames) map that reader callbacks consult for sibling-lookup (FR-003 / Clarify Q1 zero-extra-syscalls contract).
  - `walk_context.rs::SharedWalkerContext` — the reader-facing handle exposing `dir_index()`, `exclude_set()`, `push(reader_id, entry)`, and typed state retrieval via `state::<T>(reader_id)`.

### How a reader migrates

Full walkthrough at `specs/664-single-pass-walker/quickstart.md`. Short form:

1. **Add a `ReaderId::YOUR_READER` const** in `walk_registry/mod.rs` plus append it to `ALL_READER_IDS` (contract C9 uniqueness).
2. **Add a `YourReaderDiscoveredPaths` state struct** in `<reader>.rs` — usually one `Vec<PathBuf>` per legacy walker site.
3. **Write the `on_file` (or `on_dir`) callback** that filters + pushes into state.
4. **Write `registration()` + `extract_paths()` + `finalize(paths, ...)` helpers**.
5. **Refactor `pub fn read()` → `#[allow(dead_code)]` shim** that calls `pants_common::discover_build_files`-style safe_walk then delegates to `finalize` (retained per FR-004 coexistence for test paths).
6. **Wire into `SharedPilotOutput` + `run_shared_walker_pilot`** in `waybill-scan/src/scan_fs/package_db/mod.rs`.
7. **Swap `read_all`** — `<reader>::read(...)` becomes `std::mem::take(&mut shared_pilot.<reader>)`.
8. **Verify FR-006 byte-identity**: 5017/0 test suite + walker-audit diff empty + goldens byte-identical.

For readers whose skip set is a strict subset of the shared walker default (e.g., dart, elixir), no filter is needed in the callback. Readers with legacy-only skip additions (`_`-prefix, `testdata`, `Pods/`, `DerivedData/`, `deps/`, `go/pkg/mod`) use ancestor-path filtering inside the callback to preserve byte-identity.

### Catalogers (spec 1689)

A *cataloger* is anything that contributes components to a scan. The interface is `scan_fs/catalog/` (`Cataloger`, `CatalogContext`, `CatalogOutput`); its contract is `specs/1689-cataloger-trait/contracts/cataloger.md`, with the error rules in `specs/1692-cataloger-errors/contracts/errors.md`, the rules for inputs in `specs/1693-cataloger-inputs/contracts/inputs.md` and the rule for entries produced during the walk in `specs/1694-five-readers-on-trait/contracts/walk-entries.md`. It is internal and may change.

**What runs through it today:** 29 shared-walker readers. 20 return only package entries (erlang, scala, kotlin_dsl, gem, npm, nuget, pants_shell, cocoapods, composer, dart, the nix flake.lock reader, elixir, swift, vcpkg, conan, bazel, pip, yocto, rpm_file, ipk_file); 9 also return a fact (haskell, pants_jvm, gradle; spec 1690; cargo; spec 1692; git_submodule, installed_lib, cmake; spec 1693; pants_go, golang; spec 1694). Two shared-walker readers are still registered by hand, maven and go_binary: both take the set of paths the installed-package readers claimed, and those readers are not on the interface yet. Since spec 1700 no part of a scan that finds things is called by name: the binary tier is a cataloger (spec 1699), the file tier is a resolved-phase cataloger, and the archive descent is part of the scan's entry point (below). Since spec 1701 the Nix closure's read is a cataloger too (below). What the scan command still does is passes and joins (`specs/1701-nix-tiers-catalogers/measurements/execute-steps.md`).

**Adding a reader that discovers files through the shared walker and returns entries:**

1. Write steps 1 to 4 above (identifier, state, callback, `registration` / `extract_paths` / `finalize`), with the three functions private to the module.
2. Add a zero-sized `pub(crate) struct YourCataloger;` and `impl Cataloger` for it: `registration` returns the registration, `finalize` returns `Ok(CatalogOutput::from_entries(..))`, and `covers` returns the PURL types the reader inventories.
3. Add `&your_reader::YourCataloger` to `BUILTIN_CATALOGERS` in `scan_fs/catalog/builtin.rs`.

Steps 6 and 7 above do not apply: there is no edit to `run_shared_walker_pilot`, `SharedPilotOutput` or `read_all`. The new reader is registered after the existing ones, and its entries are appended after theirs.

**Rules a cataloger follows:**

- **Inputs come from the context.** `read_all` takes one `CatalogContext` (root, `include_dev`, scan mode, exclusion set and so on). A cataloger does not read an environment variable the scan command set from a flag.
- **It names only what it produces.** `CatalogOutput`'s fields are private; a cataloger builds one with `from_entries`, `with_components` and `with_claims`. Adding a kind of result later changes no existing cataloger.
- **It does not set its own identifier in the output.** The dispatcher stamps each output with the cataloger that produced it.
- **An error has a kind and a reason (spec 1692).** `CatalogError::recoverable(reason, message)`: the scan continues, the dispatcher logs one warning and keeps nothing from that cataloger, and the document records it in C255 `waybill:cataloger-failures` (the cataloger, the reason, and the file given with `.at(path)`, made relative to the scan root; never the message). The reason decides what the document then says. A reason that is a known gap (`Reason::is_known_gap`: input waybill explicitly does not support, such as a lockfile format version) makes graph completeness `partial` and each ecosystem in the cataloger's `covers()` `incomplete`. Any other reason is a failure, where what was lost is not known: graph completeness and those ecosystems are `unknown`. Either way the root's dependency list is stated as not complete. A new reason must be classified as one or the other in `is_known_gap`, which matches exhaustively. `CatalogError::fatal(reason, &source)`: the scan stops with the source's message and writes no document; use it only where a document without the reader's results would break an existing contract (cargo's unsupported `Cargo.lock` version). A reason is a variant of the closed `Reason` enum, listed in the C255 row. An error is for losing the reader's whole result: one unreadable file among many is still logged and skipped inside `finalize`.

**Pinned positions.** The migrated readers interleave with readers that have not moved, and dedup keeps the first of two equal-confidence duplicates, so their entries must reach the output where they always did. `PINNED_CATALOGERS` (`package_db/mod.rs`) lists them: the pilot registers each at its old position and `read_all` takes its entries at its old line. The pins disappear as the neighbouring readers migrate.

**Document facts (spec 1690).** A cataloger that learns something about the whole scan (a parse summary, which resolution tier it used) returns it as a fact: `output.with_fact(&DECL, value)`. The contract is `specs/1690-catalog-document-facts/contracts/facts.md`.

- **Declaring a fact:** a `static` `FactDecl<T>` in the module that owns `T`, with an identifier, a combining rule (`KeepFirst`, `Combine(fn)`, `KeepAll`) and a `to_json` function, plus one line in `DECLARED_FACTS` (`scan_fs/catalog/facts.rs`). The declaration's type parameter ties the identifier to the value's type.
- **An undeclared fact** costs the cataloger its whole output (one warning), as a recoverable error does, and is recorded in C255 with the reason `undeclared-fact`. A test fails if a built-in declaration is missing from the list.
- **Where a fact goes:** to `read_all`'s result. `read_all` takes each built-in fact by its declaration and resolves it by its combining rule.
- **To the emitters (spec 1722, #1834):** a fact that reaches a document is also declared as a `DocumentFact<T>` beside its type (`scan_fs/catalog/facts.rs`). That declaration holds:
  - **its keys (spec 1723):** every key its rows can use. `rows` checks each row against them (a debug assertion), and a unit test checks each against the catalog: it must have a row there with scope `document`.
  - **its rows:** keys and JSON values, one declaration for all three formats. SPDX 2.3 and 3 write a value as it is; CycloneDX writes a string as itself and anything else in compact form. An emitter that writes one fact's rows at more than one place selects them by key (`rows_keyed`, spec 1723: cache warming's C119 and C118).
  - **its rule across archive members:** `ParentOnly` (the member's dropped and counted in `summaries_not_merged`), `Sum` (`None` keeps the parent's and counts), `Union`, or `Drop` (the member's dropped and not counted, spec 1723: the os-release fields, which a scan reads at its root only).
  - **its `rebase` (spec 1723),** for a value holding paths an archive member could produce: it moves a member's paths under the archive's mount before the rule applies (the Go toolchains).

  `read_all` inserts the value into one `DocumentFacts` set, which travels on `DbScanResult`, `ScanResult`, both command states and `ScanArtifacts` to the emitters, in place of a field per fact. Each emitter writes a fact's rows where they were written before, so documents are unchanged. The archive merge combines a member's set by each fact's rule. A pass can insert, edit or remove a fact before emission, through the set it carries:
  - `pass:project-discovery` amends C200;
  - `pass:go-mod-why` inserts its status;
  - the owner-edge pass edits C246, and the pairing pass edits C237;
  - `pass:scan-target-coord` removes the Maven coordinate.

  Adding a row from a reader is therefore:
  - a channel fact (if the reader does not return one already);
  - a `DocumentFact` with its keys, rows and rule, listed in `DECLARED_DOCUMENT_FACTS`;
  - a catalog row for each key, with scope `document`;
  - one insert in `read_all`, or in the pass that produces it;
  - one rows call per format.

  No struct field and no merge rule. A test fails if the declaration is not listed, or if a key has no document-scope catalog row. The contracts are `specs/1722-document-facts-to-emitters/contracts/document-facts.md` and `specs/1723-declared-document-rows/contracts/document-facts.md`.
- **What travels this way:** every reader-origin document fact (19).
  - **Spec 1722's seven:**
    - C222 and C229;
    - the Gradle, Haskell and Pants summaries;
    - cargo's divergences, which have no row: the scan command builds `waybill:purl-collisions-detected` from them;
    - the reader root anchors (spec 1530), which were a thread-local cell. Their five readers take them as a value: each format's dependency anchoring, graph completeness, and the orphan classifier.
  - **Spec 1723's twelve:**
    - the CMake fetch, build-tree and find coverages (C231, C246, C237);
    - `go mod why`'s status (C195, C196);
    - the Go transitive coverage (C110, C111), fallback count (C117), cache warming (C119, C118), workspace mode (C112) and toolchains (C136);
    - the os-release fields (C22);
    - Helm's mode (C123);
    - the Maven scan-target coordinate, which has no row: root selection and the orphan classifier read it.

  Facts computed by passes that are not catalogers (graph completeness, compositions, C225, C228) still have per-field paths.
- **The catalog's scope (spec 1723):** each row of `docs/reference/sbom-format-mapping.md` states in its last column whether its value lives on a component, the document or an edge, and its parity extractor declares the same (`ParityExtractor.scope`). Tests check the two agree, and that each extractor of a `waybill:` property reads it only at that scope.
- **An internal fact (spec 1693)** is declared with `to_json: None`. It is working state another cataloger or a later phase of the scan reads (the submodule directories, the install records, cmake's fetch accounting). It is never serialised, and one that nobody takes is dropped, so it cannot reach a document. Use it for anything holding an absolute path.

**Inputs between catalogers (spec 1693).** A cataloger that needs another's result declares it: `fn inputs(&self) -> &'static [InputDecl]`, each a producer's identifier and a fact's identifier. At `finalize` it reads `ctx.inputs.get(&DECL)`, which is one of three states:

| State | Meaning |
|---|---|
| `Input::Present(&value)` | the producer returned the fact (an empty value is still present) |
| `Input::NotProduced` | the producer ran and returned no such fact, or this cataloger did not declare the input |
| `Input::Unavailable` | the producer's results are not in the document: it failed, or was never run |

- **List order is run order.** A cataloger must be listed in `BUILTIN_CATALOGERS` after every producer it names. The dispatcher never reorders. One listed before its producer, or naming a producer that is not registered, is not run and is recorded in C255 as `registration-failed`; a test fails if a built-in is.
- **A lost producer does not stop its consumer.** The consumer runs with the input `Unavailable` and its output is kept. The dispatcher records it in C255 with the reason `input-unavailable` and the producer's name in `input`, graph completeness is `unknown` with the reason `cataloger-input-unavailable: <catalogers>`, and each ecosystem in the consumer's `covers()` is `unknown`. A consumer of a cataloger that itself ran that way gets the value and the same record. A consumer that cannot work without the input returns its own error.
- **A producer always returns a fact that is someone's input**, even when empty, so that "nothing found" is `Present` and not `NotProduced`.
- **Known limit.** A pass that runs after the dispatcher and reads a carried value (vendored marking, search pairing, declared-requirements ownership and install-record resolution all read the submodule directories or the install records) is not a cataloger and is not recorded as having run without it. No built-in can reach that today.
- The one edge today: cmake reads `git_submodule::DIRS`.

**The binary tier (spec 1699).** What compiled files say about themselves is found by one more cataloger, `binary::BinaryTierCataloger`, finalized after every package reader. It is not in `BUILTIN_CATALOGERS`: a scan runs `builtin::SCAN_CATALOGERS` (the package readers, then the binary tier) through `package_db::read_all_for_scan`, while `read_all` alone runs the package readers, which is what `repo report` uses.

- **It reads what the readers found**, through declared channels: both claim sets (a cataloger that declares `reads_claims` is handed `ctx.claims`, every claim before it, and `ctx.os_claims`, the OS-package subset), and two facts as inputs (`pip::RECORD_OWNERS`, `installed_lib::RECORDS`). From those it computes what the tree is (an installed system or not), which test-input binaries to skip, and the library names to match embedded source paths against.
- **Its entries come back apart** from the package readers' entries (`DbScanResult::binary_tier`), so no pass over the readers' entries sees them, and `scan_path` joins them where it always has. Its other results are four internal facts: the `RECORD`-owned binaries, the archives its walk found, the embedded-path findings, and the skipped test inputs.
- **The joins stay in `scan_path`**: installed-library resolution, identity reconciliation and attaching owned binaries each edit entries other readers produced, which a cataloger cannot do. `specs/1699-binary-tier-cataloger/measurements/scan-path-steps.md` lists what `scan_path` still does.
- **Under `--no-binary-scan=all` it is deselected** (spec 1956), as go_binary is under `go` and `all`: it does not run, and C255 records it as `deselected` and its consumer `pass:binary-join` as `input-deselected`.
- **When a reader that claims files is lost**, the tier is recorded in C255 as having run without its claims (`input-unavailable`), as maven and go_binary are. It covers no ecosystem of its own.

**The resolved phase and the scan's entry point (spec 1700).** The contract is `specs/1700-file-tier-archive-catalogers/contracts/file-tier-and-descent.md`.

- **A cataloger in the resolved phase** (`Cataloger::phase()` returns `Phase::Resolved`) reports what the scan has not accounted for, so it runs after the components it depends on exist. Those components are in `ctx.resolved` (`ResolvedSet`: the components in hand, and the paths accounted for without one, today the binary tier's skipped test inputs).
- **Where it runs.** `dispatch::run_resolved` runs `builtin::RESOLVED_CATALOGERS` at two points:
  - in the scan command, after the propagation of non-runtime scope and before the CI- and test-scope passes;
  - in `scan_fs::scan_member`, after each opened archive's own scan, against that archive's components, because the archive's scratch directory is gone before the first point.
- **What it may return.** Its catalogers register `no_walk` and walk themselves, and return components and facts only. An output with package entries or a main module is discarded and recorded as `undeclared-fact`, which is why a lost resolved-phase cataloger cannot change which component is the root (it runs after `mark_uncontained`, spec 1695).
- **Wrong-phase listings.** A cataloger listed for the other phase is rejected by `admit_in` as `registration-failed`.
- **The file tier** (`file_tier::FileTierCataloger`, wire id `file`) is the one resolved-phase cataloger. Its options (`--file-inventory`, `--file-inventory-source-shapes`, `--file-inventory-size-limit`, and whether the scan is an image) are `FileTierOptions`, built and validated once before the scan and read from `ctx.file_tier`. Its counters (C93 to C95, C168) are the internal fact `file_tier::WALKER_STATS`: the scan command keeps the scan's; an opened archive's are dropped, as they always were.
- **The scan's entry point.** `scan_fs::scan(&ScanRequest)` runs the tree phase (`scan_path`, which runs every package reader and the binary tier) and then the archive descent (spec 1683) over the archives the binary tier found. Each archive member is scanned by `scan_member` with `ScanRequest::for_member` (no scan-target name; the `--exclude-path` patterns but not its root-relative literals, spec 2003), through the same tree and resolved phases. The scan command calls `scan_fs::scan` once and `run_resolved` once, and names neither `scan_path`, `walk_file_tier` nor `archive::descend` (`tests/cataloger_reachability.rs`).

**The Nix closure read (spec 1701).** The contract is `specs/1701-nix-tiers-catalogers/contracts/closure-read.md`.
- **What moved.** `nix::closure::ClosureCataloger` runs the closure's read: admission, the host system, the pre-flight, the `nix` subprocess that resolves the closure, and its licences. It returns the result as the internal fact `nix::closure::READ`, which `scan_path` hands out in `ScanResult::nix_closure`.
- **Where it runs.** It is the one entry of `builtin::SCAN_WIDE_CATALOGERS`. `scan_path` runs that list with `dispatch::run_unwalked` after its readers, whether or not they ran, because the closure has always been read under `--no-package-db`.
- **Its options.** `ClosureOptions` in `ctx.nix_closure` and `ScanRequest` carry the flags and the root as the operator gave it, which is the spelling `nix` has always been handed. An archive member's scan reads no closure (`ScanRequest::for_member`).
- **What stays in the scan command.** Everything that turns the closure into components: emission and merge, identity, twin merge, store contents, the graph. This is the closure's **join**, and it edits components other readers produced at a fixed point after the Haskell passes. The `--nix-eval` evaluation is a **pass**: it asks `nix` about the Haskell components in hand and replaces their versions, so it stays inside the Haskell pass.
- **Degradation.** A closure that cannot be read is recorded in C190 only. The cataloger returns the reason inside its result and never a `CatalogError`, so C255 does not record the loss twice.

**Entries produced during the walk (spec 1694).** A cataloger may push entries from its walk callbacks (`ctx.push(<its id>, entry)`), as rpm_file and ipk_file do for each file they match. The dispatcher puts those in front of what the cataloger's `finalize` returns, so they are its output like any other: stamped, taken at its pinned position, and discarded with the rest if it fails. Such a cataloger's `finalize` returns only what it produces after the walk (for those two, nothing). `repo report` counts pushed entries at the walk's sink, which is why they are still pushed and not kept in reader state.

**Options come from the context, not the environment.** The scan command still exports some flags as environment variables. `scan_fs/catalog/context.rs` reads them once, where the context is built, and is the only place outside the scan command that names them. The gradle reader takes `ctx.gradle` and `ctx.offline`, the cmake reader `ctx.include_vendored`, the rpm-file reader `ctx.rpm` (the size cap and the distribution override) and `ctx.distro_version`, and the Go reader `ctx.go` (three options). `ctx.distro_version` is the one field callers leave empty: `read_all` reads it from the scanned tree's `os-release` and runs the catalogers with a copy of the context that holds it. Go's own variables (`GOPROXY`, `GOWORK` and the like) and tuning knobs no flag sets are still read where they are used; `WAYBILL_OFFLINE` is still read inside the Go graph resolver and the cargo reader as a safety net (`specs/1694-five-readers-on-trait/measurements/environment.md`); `tests/cataloger_reachability.rs` fails if a file of that reader names one of the variables. (A `WAYBILL_GRADLE_*` variable set by hand has no effect on a scan: the scan command writes all five on every run.)

**Path claims (spec 1696).** A cataloger that knows which files its packages own returns them as claims, and declares the kind in `claims()`: `Os` for an installed operating-system package's files (`with_os_claims`; dpkg, apk, pacman, opkg, rpm), `Other` for anything else (`with_claims`; the `.ipk` archive reader, and since spec 1970 `gem_file` and `crate_file`, which claim each `.gem` and `.crate` they read so binary discovery neither lists nor opens it). A scan ends with two sets, which later passes read (the binary tier, installed-library records, test scope, the archive merge): OS claims are in both, other claims in the shared one only. An output with claims of a kind its cataloger did not declare is discarded whole and recorded as `undeclared-fact`.

A cataloger that declares `reads_claims()` (maven, go_binary) finds in `ctx.claims` the claims of every cataloger that finalized before it; any other cataloger finds none. Claims are not a fact input: they come from many producers, so they are declared by kind on each side and no reader names its producers. The rules are those of inputs:

- **Every cataloger that claims is listed before every reader of claims.** A reader with a claiming cataloger listed after it is not run and is recorded as `registration-failed`. A new reader that claims files goes before `GoBinaryCataloger` in `BUILTIN_CATALOGERS`.
- **A lost claiming cataloger does not stop a reader of claims.** The reader runs as if nothing was claimed, keeps its output, and is recorded with `input-unavailable` naming that cataloger. Both readers of claims run on every scan, so this happens whenever a claiming cataloger is lost, whatever the tree holds.

What the two readers do with a claim: maven still reports a jar on a claimed path, tags it `waybill:co-owned-by`, and does not take it for the scan's own build output; go_binary still reads a claimed Go binary and withholds only the diagnostic entry for unreadable build information. Removing the package-less file component of an owned file is the later passes' work.

**A package database that cannot be read (spec 1696).** An absent database is no error: every OS-package reader returns nothing for one. A database that is there and cannot be read is recorded in C255 as `unreadable-input` with its path (a failure: completeness `unknown`); a Berkeley DB rpm database as `unsupported-database-format` (a known gap). Before spec 1696 these were a log line, at DEBUG for dpkg, apk and pacman, and a document that said `complete`. The same holds for a walker registry that cannot be built, which loses every cataloger: each is recorded as `registration-failed`.

**No reader is called by name (spec 1697).** The scan's central function, `read_all`, runs the dispatcher, takes each cataloger's entries by identifier at the place they always joined the result, copies facts into the fields that carry them, and runs the passes that need several readers' output at once (the Go filters, the installed-over-archive de-duplication, the CMake fetch merge). `specs/1697-last-four-readers/measurements/read-all-steps.md` lists every step.

**Helm (spec 1697).** The Helm reader looks only at `Chart.yaml` in the scan root. Its options, whether to render templates (`--helm-render`) and the render timeout (`WAYBILL_HELM_RENDER_TIMEOUT_SECS`), are read once in `catalog/context.rs` and reach it as `ctx.helm`. How the chart's image references were extracted comes back as an internal fact. A root `Chart.yaml` that cannot be read or parsed is recorded in C255 as `unreadable-input`. A `Chart.lock` or packaged subchart that cannot be read, and a render that fails, cost only that part and are a warning (#1864).

**`--include-legacy-rpmdb`.** No reader for a Berkeley DB rpm database exists, and the flag was removed (spec 1994, #1863): giving it is an error naming the removal, and a set `WAYBILL_INCLUDE_LEGACY_RPMDB` logs one warning that it is ignored. Such a database is recorded as a known gap.

**A partial loss.** A reader that returns its output and loses part of an input says so with `CatalogOutput::with_partial_loss` (spec 1994, #1864): a C255 record per file under `unreadable-entry`, `iteration-incomplete`, `wal-unread` or `render-failed`, C104 `partial` and C105 `cataloger-input-partial`. rpm, Homebrew, pacman and Helm report one; the output is kept, as for a known gap.

**Readers that take nothing from the walk.** The OS-package readers read fixed paths under the root. They register with `ReaderRegistration::no_walk` (an empty pattern set), do their work in `finalize`, and have no pinned place among the walker registrations; their entries are still taken by identifier where `read_all` always appended them.

**Carried but not consumed yet.** A cataloger may return resolved components with relationships. Components and relationships are returned on `DbScanResult` and `scan_path` does not use them yet (it asserts they are empty in debug builds); no built-in produces them.

**Operator selection (spec 1703).** `sbom scan --catalogers` chooses which catalogers run; the contract is `specs/1703-cataloger-selection/contracts/cli.md`.

- **Tags.** `Cataloger::tags()` is required: ecosystem, tier and evidence, written from what each cataloger was measured to emit (`specs/1703-cataloger-selection/measurements/emissions.md`, `tags.tsv`). `scan_fs/catalog/tag_consistency.rs` checks every emission on 15 trees against them. A reader's ecosystem tags are its `covers()`; a package whose identity falls back to a source PURL (`generic`, a forge) is not a separate ecosystem. A new cataloger states its tags.
- **The default set and the selection** are `scan_fs/catalog/selection.rs`: the default set is every cataloger in `builtin::ALL_CATALOGERS` (the four lists) that no flag keeps out (`FlagState::kept_out_by`: `--no-package-db`, `--file-inventory=off`, the absence of `--nix-closure`), and `Selection::parse` resolves the terms against it, refusing unknown, empty, mixed and contradicting terms before the scan starts.
- **`--no-binary-scan` is a deselection (spec 1956).** It keeps nothing out. `FlagState::removes` names the catalogers its mode removes (`go`: `go_binary`; `all`: `go_binary` and `binary`), and `Selection` takes them out after the operator's terms, so they are recorded exactly as `--catalogers=-go_binary` or `-binary,-go_binary` records them. A term adding one back is refused, and a tag skips them. Under `--no-package-db`, which keeps both out first, the flag records nothing but C153.
- **A deselected cataloger is not registered** (`build_pilot_registry`, `finalize_unwalked`), and is carried in `CatalogContext.deselected` and `ScanRequest` (an archive member inherits it). `finalize_all` records it in C255 as `deselected`, and a consumer of it as `input-deselected` where a lost producer would give `input-unavailable`.
- **A choice is not a loss.** `failures::Loss` has two more classes, `Chosen` and `InputChosen`, matched exhaustively: graph completeness gains `cataloger-deselected` (a known gap: `partial`); compositions mark the deselected catalogers' ecosystems (their ecosystem tags) that are present `incomplete`; root containment, `--fail-on-lost-reader` and the root's own claim treat `InputChosen` as nothing and `Chosen` as a known gap with no place. A failure outranks a choice in a chain of inputs.
- **The record**: C256 `waybill:catalogers-selected`, from `Selection::record()`, only when the set differs from the default.
- **#1484's second part** (spec 1956) made `--no-binary-scan` a selection. Defaults per scan target were dropped: the default set is the same for directory and image scans, because scan mode changes how readers behave, never which run.

**Cross-reader passes (spec 1704).** A pass edits what several catalogers produced; it finds nothing and cannot be selected. The interface is `scan_fs/catalog/passes.rs`, and its contract is `specs/1704-cataloger-pass-hooks/contracts/pass.md`.

- **A place, its state, its list.** Each place where passes run owns a state struct its passes read and write: `Place::Entries` is the central reader function (`package_db::entry_passes::EntryPassState`). A pass declares its `reads` and `writes` as `Resource`s of that state, plus `after` and `before` anchors (another pass, or a `FixedPoint`).
- **Order comes from the declarations.** `admit` sorts the list stably and topologically, with ties broken by list position. A pass follows every earlier-listed pass that writes what it reads. So the list is where passes run, and an anchor can move a pass only across passes it shares no resource with; one that contradicts the data flow is a cycle. `admit` refuses cycles, a read that neither the start nor an earlier writer provides, unknown passes, fixed points of another place, and repeated ids. A test checks that the built-in list sorts to its own order.
- **Failure has two kinds** (spec 1719), as a cataloger's error has (spec 1692):
  - **Recoverable:** only a pass that declares `may_fail` may return one. Only its writes are saved; on the error they are restored, one WARN is logged, and C255 records `pass:<name>` with `pass-failed` (a failure, so completeness is `unknown`). No built-in pass returns one.
  - **Fatal** (`PassError::fatal`): `run_passes` stops at that pass and returns the error. No later pass runs, and nothing is restored or recorded. The scan ends with the message and writes no document. Every place propagates it. Three built-in passes after the closure join return one: the closure root-contents verdict, `--root-cpe` without a named subject, and a fatal resolved-phase cataloger error.
  - **Fatal, with its cause** (spec 1720, `PassError::fatal_from`): the pass keeps the error the step returned before it was a pass, and `into_anyhow` hands it back unchanged. The scan ends with the same top line and the same `Caused by:` chain. Five passes before the closure join use it: `--pkg-alias`, `--bind-to-source`, the user metadata, `--supplement-cdx` and `--nix-eval-system`.
- **Async passes** (spec 1720). A pass that awaits a service declares `is_async` and implements `run_async`; its `run` is never called. Only a state with `PassState::ASYNC` may hold one (`admit` refuses it elsewhere), and such a list runs through `run_passes_async`, which awaits each pass in the caller's future, in list order, with `run_passes`' bookkeeping. The scan command's future is awaited directly, never spawned, so each await resumes on the thread that installed the emitters' thread-local state. Today's async passes are the four deps.dev and ClearlyDefined enrichments, and the closure join's two deps.dev confirmations (spec 1721). A network pass that blocks rather than awaits (the closure join's Hackage lookup) is a network pass that is not async: its runner is `Blocking`, and it runs through `run`. Each network pass declares the operator switches that change what it does, with their effect:
  - on the four enrichments, `--offline` stops requests and the others skip the pass;
  - on the closure join's three, every switch only stops requests: the pass still runs and records why it asked nothing.
- **Missing input** (spec 1717). A pass declares the catalogers whose output it reads (`inputs()`); it may declare only those its state carries. If one is lost, degraded or deselected, `run_passes` records it in C255 (`input-unavailable` or `input-deselected`) before the pass runs, by the rule catalogers follow (`inputs::input_state`), and the pass runs on an empty value. A cataloger an operator flag keeps out reads as not produced, with nothing recorded (spec 1718). A cataloger's output enters at one pass, which alone declares it.
- **Where things are.** Four places and five lists:
  - **`Place::Entries`** (part 1, spec 1704), the central reader function: eight passes (`package_db::entry_passes`).
  - **`Place::JoinedEntries`** (part 2b, spec 1718), the outer function's entries stage: 13 passes after `FixedPoint::BinaryJoin` (`scan_fs::joined_entry_passes`).
  - **`Place::Components`** (part 2a, spec 1717), the outer function's components: 14 passes (`scan_fs::component_passes`).
  - **`Place::Command`**, the scan command, holds two lists:
    - before the closure join, and the join itself (parts 3b-1 and 3b-2, specs 1720 and 1721): 32 passes in `cli::pre_join_passes`, whose state is async.
      - **Spec 1720's 24:** the enrichments, operator input (aliases, the source SBOM, identifiers, metadata, the supplement, `--conclude-licenses`), and the Nix and Haskell passes. The supplement and reader-anchor passes return their thread-local guards through the state, and `execute` holds them until it returns.
      - **The closure join's 8 (spec 1721):** the closure's emission and merge, identity (Hackage), twin merge, ecosystem identity and contents (deps.dev), backport identities and graph edges, and the root-heuristic warning deferred for a closure scan. One anchor holds the merge after the Haskell passes (milestone 1035's measured order; `specs/1721-closure-join-passes/measurements/order.md`). Elsewhere the list is the data flow.
      - **The closure read is declared once,** at its first reader, `pass:closure-compilers`. A deselected or lost read is recorded there (`input-deselected`, `input-unavailable`); the later readers read what that pass writes. For this, the dispatcher gives a deselected scan-wide cataloger the status `Deselected`, and the scan carries the read's status out (`ScanResult.nix_closure_status`).

      The list ends at `FixedPoint::ClosureJoin`;
    - after the closure join (part 3a, spec 1719): 24 passes in `cli::command_passes`. The list starts at `FixedPoint::ClosureJoin`, and `FixedPoint::ResolvedPhase` stands before `pass:resolved-phase`, which runs the file tier. The operator filters (the second `--tier`, `--exclude-scope`) are passes. Summaries of the final state are computed after the list.

  Pass ids are unique across all five lists, because C255 names a pass by id alone.

  **#1483 item 5 is complete (spec 1721).** Nothing in a scan calls a cross-reader step by name: `execute` runs the two lists and takes their values back between them (`tests/cataloger_reachability.rs`).

### A component's closed values (spec 1954)

Eight values a component carries have a fixed vocabulary, and each is a type in `waybill-common/src/types/vocab.rs`:

| Value | Type | Catalog row |
|---|---|---|
| `evidence_kind` | `EvidenceKind` | C4 |
| `sbom_tier` | `SbomTier` | C5 |
| `binary_class` | `BinaryClass` | C10 |
| `linkage_kind` | `LinkageKind` | C12 |
| `buildinfo_status` | `BuildinfoStatus` | C13 |
| `binary_packed` | `BinaryPacked` | C15 |
| `confidence` | `Confidence` | C16 |
| `waybill:source-mechanism` (an annotation) | `SourceMechanism` | C55 |

- **One text per value.** A macro, `vocabulary!`, writes each value's text once; serialisation, display and parsing go through it. Emitters write `as_str()`, so documents read as they always did.
- **The boundary.** Deserialising a `ResolvedComponent`, which is how a plugin's components would arrive ([Trust](../reference/cataloger-documents.md#trust)), refuses an unknown value in every build profile. The error names the value's catalog key and the value. An annotation key outside the `waybill:` namespace passes with its value (`"acme_corp_owner": "Bill"` is kept); spec 1955 closes the namespace itself.
- **The source mechanism is an annotation, not a field.** Readers write it through `vocab::set_source_mechanism` and passes read it through `vocab::source_mechanism`. The open map hides a raw write from the compiler, so `scan_fs/source_mechanism_guard.rs` fails when production code writes the key any other way. `waybill:also-detected-via` copies other readers' mechanisms as text.
- **Categories live on the type.** `EvidenceKind::is_binary` and `is_archive_file`, and `SbomTier::cdx_phase` and `spdx3_sbom_type`, are exhaustive matches, so a new value cannot be added without a decision.
- **Adding a value** means a variant in `vocab.rs` and the value in its catalog row's `**Values:**` clause. `parity::catalog`'s `s1954_each_vocabulary_equals_its_catalog_row` fails until both agree.

### Annotation keys (spec 1955)

`waybill:` is waybill's namespace. A key in a component's annotation map is one of two kinds, listed in `waybill-common/src/types/annotation_keys.rs`:
- **catalogued:** `docs/reference/sbom-format-mapping.md` lists it with component scope, and every format emits it;
- **internal:** waybill's own passes read it, and the emitters withhold it (`root_selector::is_internal_emission_key` reads the list).

The rules:
- **The boundary.** Deserialising a component refuses any other `waybill:` key, and an internal one, naming it. A key outside the namespace passes with its value.
- **Adding a key** means its catalog row, with its three parity extractors, and a line on the list. `parity::catalog`'s `s1955_the_component_keys_equal_the_catalog` fails until both agree. An internal key goes on the list only.
- **Two audits** (`waybill-cli/src/annotation_key_audit.rs`):
  - the source scan fails on a production `"waybill:…"` literal, in any `waybill-*` workspace crate, that is neither listed nor catalogued with document scope;
  - the document check fails on a key in a committed SBOM that is not catalogued at the scope where it sits, or is internal.
- **Four keys live outside the component map,** in CycloneDX only: `sbom enrich`'s `waybill:enrichment-patch[N]`, `waybill:vex-binding-status` and `waybill:vex-propagation-refusals`, and the VEX output's `waybill:vex-subcomponent`. The audits name each with the place it may sit.
- **Plugin keys** (spec 1958, `--import-catalogers`): a plugin's own keys live in its namespace, its cataloger id, and a plugin may not write `waybill:` keys; both are checked when a document is imported. A plugin is arbitrary code: see [Trust](../reference/cataloger-documents.md#trust).

### Root selection when a reader was lost (spec 1695)

The document's root is chosen by a ladder of rules (`waybill-scan/src/root_selector.rs::select_root`). Some are told the subject: an operator override, an explicitly named image, the evaluated Nix package, a workspace root at the scan root. The others infer it from which projects (main modules) the scan found, and so assume the scan saw every project.

A scan that records a lost cataloger (C255) did not. Each record stands for a project the scan did not see:

| Record | The unseen project is |
|---|---|
| a known gap (`unsupported-lockfile-version`) naming a file | at that file's directory |
| a known gap naming no file, or any failure | anywhere in the scanned tree |
| `input-unavailable` | nothing: the cataloger's results are present |

`mark_uncontained` runs once in the scan command, after the archive merge (the last step that adds records) and before the first selection. It marks every main module whose own directory does not contain all the unseen projects, with an annotation that is never emitted. The ladder then runs exactly as before; if the project it chose is marked, the choice is withdrawn and the root is the fallback (the placeholder, or the scan's Maven coordinate), with the projects listed as not chosen and `lost-catalogers` added to the root-selection record. Because the mark travels on the components, the eleven places that consult the ladder take no new argument and reach the same answer.

- A project at the scan root contains everything, so it is never refused. So is a project with what was lost beneath it.
- A project's own directory comes from what its reader recorded (`own_directory`, through `scan_fs/workspace_root.rs`). A cargo crate records its workspace's shared `Cargo.lock`, so the cargo reader also records the crate's own directory in a second annotation that is never emitted. A project whose directory cannot be derived contains nothing.
- A split document's root (`--split`) is its subproject, whatever the scan lost: the projection drops the mark.
- Anything that decides "this main module is the root" without asking the ladder must honour the mark. The CycloneDX builder does (`is_uncontained`); it decides by count whether a lone main module was promoted, and without the check it dropped a refused project from the document.

### FR-005 escape-hatch conditions

A walker CANNOT migrate to the shared registry when it's one of:

- **Per-project-anchored** (bounded to a subtree already discovered by the outer walker; e.g., npm's `walk_node_modules`, pants_shell's per-target glob resolver, golang's per-project `package main` enumeration).
- **Non-scan-tree** (walks a cache like `~/.m2/`, `~/.cache/go-build/`, or an archive-internal structure via the `zip` crate).
- **Descend-into-required** (needs to enter dirs the shared walker skips by default: `vendor/`, `target/`, `build/`, `dist/`, `venv/`). The per-registration `descend_into` API extension (contract C10) landed 2026-08-23 and same-day unblocked **T039 maven** (target/ descent via `descend_into: [target]` + ancestor-path filter in `finalize` for the top-level-pom semantic) plus **T057 go_binary** (build-output dirs via `descend_into: [build, dist, out, coverage, venv]` + a two-phase candidate-collection pilot pattern for `claimed_paths` availability from OS-package readers). **All three originally-deferred m664 readers (T029/T039/T057) are now resolved** — every production-path scan-tree walker uses the shared walker.

The `descend_into` API (contract C10 in `contracts/registry-api.md`) adds a `Option<globset::GlobSet>` field to `ReaderRegistration`. When set, the walker descends into normally-skipped dirs whose basename matches. **Byte-identity guarantee**: dispatch under a descended-only subtree is scoped to the reader(s) whose `descend_into` opened the door — non-requesting readers never see files under that subtree. This preserves the 21 already-migrated readers' skip semantics without any code change on their side.

Every escape-hatch site carries an inline `// FR-005 permanent escape hatch — <reason>` annotation citing its milestone number. The CI walker-audit gate (T065) points contributors to the T064 rationale doc at `waybill-scan/src/scan_fs/walk.audit-allowlist.rationale.md` which classifies every retained allowlist entry into (A) FR-005 escape hatch / (B) deferred reader / (C) non-scan-tree walker / (D) shared-walker infrastructure.

### Reference

- Spec: `specs/664-single-pass-walker/spec.md`
- Migration guide: `specs/664-single-pass-walker/quickstart.md`
- API contracts (C1–C9): `specs/664-single-pass-walker/contracts/registry-api.md`
- Data model: `specs/664-single-pass-walker/data-model.md`
- Rationale for retained walker-audit entries: `waybill-scan/src/scan_fs/walk.audit-allowlist.rationale.md`
- SC-005 microbenchmark: `waybill-cli/tests/perf_walk_dispatch.rs::sc005_synthetic_10k_file_tree_p95_dispatch_overhead`

### Operator-controlled reader gating (milestone 665)

The registration site inside `run_shared_walker_pilot` is also an operator-visible gate. Milestone 665 (`--no-binary-scan=<MODE>` / `WAYBILL_NO_BINARY_SCAN=<MODE>`) uses this seam to elide `go_binary::registration()` at pilot time when the operator opts out of statically-linked-Go BuildInfo probing — trading module attribution for wall-time on large trees (mongo 3.04s → ~0.7s). Since spec 1956 the flag deselects go_binary (and, under `all`, the binary tier) through `Selection`, and the registration site skips it as it skips any deselected cataloger; the document records the deselection in C255 and C256 and says `partial`. Setting the flag also emits a document-scope `waybill:binary-scan-suppressed=<mode>` annotation (C153) across CDX / SPDX 2.3 / SPDX 3 so downstream consumers can detect the opt-out without inspecting waybill invocation state. See `specs/665-no-binary-scan-flag/`.

The design intent: `run_shared_walker_pilot` becomes the natural place to gate reader participation by operator preference (or, future, by scan-tier / trust-level policy). The m665 pattern is extensible — the `BinaryScanMode` enum reserves `all` / `elf` / `symbols` variants for future opt-outs of m096 ELF section reader, m099 symbol fingerprint, and m104 binary-role classification without new C-rows.

---

*Moved here from `docs/architecture/overview.md` when that document was retired (#827). That document described the walker three times — milestone 054, 114 and 664 — in three separate sections, and the oldest was written in MUST language describing hand-rolled per-walker loop protection that m114 centralised and m664 replaced outright. Only the current design is reproduced here.*
