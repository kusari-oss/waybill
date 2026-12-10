# Data model (spec 1714)

## Existing, reused

- **`ResolvedComponent.parent_purl` / `PackageDbEntry.parent_purl`**: containment. Set on a listed binary to its lister (FR-002), and on a vendored-tree build to its vendoring project's record (FR-008). Emitted as CycloneDX nesting and SPDX `CONTAINS`/`contains`; reachability follows it (spec 1541).
- **C227 `waybill:embedded-path-binaries`**: a lister's evidence, `[{"path": "<root-relative>"}]`. Unchanged.

- **Spec 1705's file → package selection** (`add_file_package_edges`): kept, but its output changes. It returns `FilePackageOwners` (file PURL and source path → owner PURLs) for containment, and adds no `dependsOn` edge (R10). C225's `file-package-edges` becomes `file-package-containment`.

## New and extended

### `EmbeddedPathFinding.sole_tree: Option<Vec<String>>` (binary tier)

- **When it is set:** when every compiled, non-toolchain source path in the binary's read-only data lies in a vendored tree, and all paths share one chain.
- **The chain:** the vendoring project segment (the directory before the outermost marker), then each tree name, outermost first. All lowercase, before spec 1687's aliases.
- **Examples:**
  - `…/rocprofiler-systems/external/dyninst/…` gives `["rocprofiler-systems", "dyninst"]`;
  - `…/rocprofiler-systems/external/timemory/external/gotcha/…` gives `["rocprofiler-systems", "timemory", "gotcha"]`;
  - `…/proj/_deps/zlib-src/…` gives `["proj", "zlib"]`, because the segment before `_deps` is the project.
- **`None` when:** any compiled non-toolchain path lies outside every tree, two paths give different chains, or there are no compiled paths. A path through a tree spec 1534 excludes (`BUNDLED_EXCLUSIONS`: TheRock's `sysdeps`) has no chain, so TheRock's renamed system libraries are left to US4.
- **Header paths:** neither count nor disqualify. A header from another tree is common, so only compiled sources decide.

### Pkg-config link names (`installed_lib::pkgconfig::PkgConfig`)

- **New field `libs: Vec<LinkName>`** with `LinkName { dirs: Vec<PathBuf>, name: String }`: each `-l<name>` on the `Libs:` line, with the `-L` directories that precede it on that line. The directories are expanded and resolved against `${pcfiledir}`.
- **`pcfiledir`:** defined before expansion as the `.pc` file's directory.
- **`Libs.private`:** not read.
- **`Live`:** gains `link_names: Vec<(PathBuf, String)>`.
- **`match_binaries` second match:** a candidate path `<dir>/lib<name>.so`, `lib<name>.so.<digits>` or `lib<name>.a`, for any `(dir, name)` of a record, whatever the binary role.

### Vendored-tree build containment (clarification, T018)

- **No component is created.** The vendoring project's record contains the build (`parent_purl`), found from `sole_tree`'s first element: the installed versioned records whose lowercase name equals it (spec 1534's `STOPLIST` excluded), when they state one PURL.
- **The build keeps spec 1534's nested tree identity** (`pkg:generic/<tree>` children). A tree component of its own would share that PURL, and CycloneDX nesting and SPDX both key containers by PURL.
- **No project record:** the build carries the internal annotation `waybill:vendoring-project` (the project segment), filtered from output by `is_internal_emission_key`. `orphan_reason.rs` gives an unreachable, uncontained build with it `unrecorded-vendoring-project`.
- **Which builds:** binary file components (`?file-sha256=`) with `sole_tree`, uncontained after pip ownership, listed in no C227, with no owner under FR-018's selection, and whose `binary_role` is a shared or static library (clarification, T025).

### C45 `waybill:orphan-reason` new values

| Value | When |
|---|---|
| `contained-in-orphan` | The component's container is unreachable. Decided before the binary-derived fallback; `test-data-binary` keeps precedence for files under test data. |
| `unrecorded-vendoring-project` | An uncontained vendored-tree build whose vendoring project has no installed record (internal `waybill:vendoring-project`). |

### Sysdeps upstream (`therock::join::name_sysdeps`)

- **Upstream name:** the table first (`SYSDEPS_NAMES`, unchanged). For a stem without a row, the binary's finding gives the unique `third-party/sysdeps/linux/<name>/` directory among its compiled paths: a new finding field `sysdeps_dir: Option<String>`, set when exactly one such directory appears.
- **The stem** is read from whichever source path is a `librocm_sysdeps_*` file, not only the first (FR-012, if measurement shows rows dropped).

## State and order

There is no persistent state. The passes run in `scan_path` in the order of research R8. Each is a pure transformation of the entry list, so the same input gives byte-identical output.
