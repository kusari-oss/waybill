# Research: spec 1970, package archives are packages

Every figure here is from `measurements/measurements.md` unless a line says otherwise.

## R1: where the archive is read

**Decision:** two new catalogers, `gem_file` and `crate_file`, one per format. They follow `rpm_file` and `ipk_file`, which read package files found in the tree.

**Rationale:**
- **Selection:** `--catalogers=-gem` removes every cataloger tagged `gem`, so it should remove gem archive reading and nothing else. One cataloger per format keeps `-gem` and `-cargo` independent.
- **Not inside the gem and cargo readers:** a deselected `gem_file` then means exactly "cached gems are opened as trees again", recorded in C255 and C256 like any deselection.

**Alternatives rejected:**
- **Read in binary discovery, where archives are hashed today** (`binary/mod.rs`, the loop over `discovered.archives`). This gives discovery's exact reach for free. But the binary tier would then emit `pkg:gem` and `pkg:cargo` and need `gem` and `cargo` tags, so `--catalogers=-gem` would switch off binary scanning altogether.
- **One cataloger for both formats:** `-gem` would also stop crate reading.

## R2: what the catalogers reach

Binary discovery opens archives. Its walk skips `.git`, `target`, `node_modules`, `.cargo`, `__pycache__` and `.venv`, to depth 16 (`binary/discover.rs`).

The shared walker skips more by default (`project_roots::should_skip_default_descent`): every dot-directory, plus `node_modules`, `bower_components`, `vendor`, `target`, `dist`, `build`, `out`, `coverage`, `__pycache__` and `venv`.

A cataloger on the default walk would miss gems that discovery opens today:
- `vendor/bundle/ruby/<v>/cache/` and `vendor/cache/` (Bundler);
- `~/.gem/ruby/<v>/cache/`, and Ruby version managers' trees (`.rbenv`, `.rvm`, `.local`).

There they would go on being opened.

**Decision:** both catalogers set `descend_into` to the names the walker skips but discovery visits:
- `bower_components`, `vendor`, `dist`, `build`, `out`, `coverage`, `venv`;
- of the dot-directories, Ruby's gem homes only: `.gem`, `.local`, `.rbenv`, `.rvm`, `.asdf`, `.bundle` (R12: all of them measured 5% slower). A cached gem under any other dot-directory is opened as before.

One test pins the rule over a list of names: a name is widened exactly when the walker skips it, discovery does not, and it is not a dot-directory other than a gem home. Discovery's six names become one constant, used by its own walk and by the test.

**Accepted differences** (recorded, not mirrored):
- **Test-input directories:** discovery skips archives under `test`, `tests`, `unittests` and `Inputs` in a source tree that is not OS-managed. Those archives are counted, never reported. The catalogers read package archives there as `rpm_file` and `ipk_file` read their files. Mirroring discovery's rule would need its installed-tree and installed-prefix inputs.
- **Depth:** not a difference. The scan runs the shared walker with depth 16 too (`package_db/mod.rs`, `with_max_depth(16)`); measured at depths 12–18, main opens gems at 12–15 and the catalogers read them at 12–15.

In test-input directories a package archive was previously not reported at all and is now reported as its package. No fixture, corpus target or census document has a `.gem` or `.crate` there (R10). Spec FR-010 states it.

**Symbolic links:** discovery skips a link to an archive ("a link is not a second archive"). The catalogers skip links too, so a link and its target are not read twice.

## R3: how a read archive stays unopened

**Decision:** each cataloger declares `ClaimKind::Other` and claims every archive it read:
- the path as the walker gave it (canonical);
- its (device, inode) on Unix.

The binary tier's `is_path_claimed` matches by raw path, by canonical path and by inode. The canonical layer matches on every platform, including Windows' `\\?\` form, since both sides come from `canonicalize`. A claimed archive is neither a `file` component nor opened (`binary/mod.rs`, the archive loop's `continue`).

An archive whose metadata cannot be read is not claimed. It is found, hashed and opened exactly as today (FR-006).

**Order:** claims reach a reader of claims only from catalogers finalized before it (spec 1696; `inputs::admit` enforces it). The two catalogers sit with `rpm_file` and `ipk_file`, before `go_binary`, `maven` and the binary tier. The test listing claim producers (`builtin.rs`, `declared(ClaimKind::Other)`) gains them.

## R4: reading the metadata

- **`.gem`:** a plain tar.
  - Stream its members until `metadata.gz`.
  - Gunzip it, capped at 1 MiB decompressed (the largest measured is 47 KB, `rubocop-1.75.2`).
  - Parse it with `serde_yaml` into a `Value`. The top value is tagged `!ruby/object:Gem::Specification`; untag it.
  - `name` is a string. `version` is a mapping tagged `!ruby/object:Gem::Version` holding a `version` string, or a plain string.
  - `platform` is ignored: the installed-gem reader ignores it too, so `nokogiri-1.18.8-x86_64-linux-gnu.gem` merges with its installed `pkg:gem/nokogiri@1.18.8`.
  - Measured on six real gems with the workspace's `serde_yaml` 0.9.34 (`yaml_probe.rs`). `serde_yaml` bounds recursion (128) and alias repetition.
- **`.crate`:** a gzip tar.
  - Stream to the first member `<top>/Cargo.toml` one directory deep, capped at 1 MiB (largest of 2,041 measured: 69,072 bytes).
  - Parse it with `toml`; `[package] name` and `version` must be strings.
  - All 2,041 cached crates have exactly this shape.
- **Unread:** any other outcome. A missing member, a size over the cap, a decode or parse error, or an empty or non-string name or version all mean the archive is unread (FR-006), with a DEBUG line naming the reason.
- **No extraction.** Members are read from the stream, as the archive module's own detection does.

**Rejected:** a line scanner for the gem YAML. `serde_yaml` is already a dependency, handles the tags, and is bounded.

## R5: hashes

The archive's SHA-256 is the package's registry checksum:
- `anyhow-1.0.102.crate` equals `Cargo.lock`'s `checksum`;
- `debug-1.11.0.gem` equals rubygems.org's published `sha`.

**Decision:** the component carries the archive's digests, SHA-256 then SHA-512, from `binary::digest_file` (spec 1712: every file waybill hashes gets both).

On merge, hashes are unioned (`deduplicator.rs`). A crate the project's `Cargo.lock` also pins keeps one SHA-256, because the values are equal, and gains the SHA-512.

## R6: merging with an installed copy

`deduplicator::deduplicate` groups by (ecosystem, name, version, …), then orders each group by confidence with a stable sort, so on equal confidence the reader order decides. The archive's entry is read as a manifest (`manifest-analysis`, 0.85), the same as the installed gem and the `Cargo.lock` entry.

`gem` and `cargo` are pinned catalogers, so their entries come first and the new unpinned catalogers' entries land after them. The installed or locked copy therefore wins, and its name, tier, source type, supplier, scope and identity are kept.

The archive adds:
- its path to `waybill:source-files` and to `evidence.occurrences`;
- its hashes (R5);
- its licences when the winner has none (R7).

A test pins that the installed copy wins.

**Rejected:** making the archive win. A `Cargo.lock` component (`source`) would become `analyzed`, and an installed gem would lose its supplier (`Koichi Sasada` → `RubyGems`).

## R7: licences

Today's opened archives carry licences that the fix must not lose:
- `pkg:gem/debug@0.0.0-unknown` declares `Ruby` and `BSD-2-Clause`, read from the gemspec inside the archive.
- The installed `pkg:gem/debug@1.11.0` declares none, because the installed-gem reader reads no licences.
- Each opened crate's main module declares `MIT OR Apache-2.0`.

**Decision:**
- **On the component:** the archive's component carries its declared licences, through spec 1010's `declared_license`. A gem's `licenses` list goes through `resolve_many(…, LicenseJoin::Conjunction, …)`, as the gem reader's own; a crate's `license` through `resolve`, as the cargo reader's own.
- **On merge:** a merge whose winner has no licences takes them from a package-archive loser (evidence kind `gem-file` or `crate-file`).

The merge rule is keyed on those two kinds, like the deduplicator's Go and Maven rules on their ecosystems, so no other merge changes.

**Rejected:**
- **Reading licences in the installed-gem reader:** the right fix for installed gems, but it changes every installed-gem component in every corpus target and census document. A separate issue.
- **A general "fill empty licences from the loser" rule:** it changes merges in every ecosystem.

## R8: the evidence kinds and the orphan reason

**Decision:** new `EvidenceKind::GemFile` (`gem-file`) and `EvidenceKind::CrateFile` (`crate-file`), listed in C4's `**Values:**` clause.

**`is_archive_file` is `false` for both.** Milestone 169's `installed-db-over-archive` pass drops an archive-file entry whose package URL is also installed. Here that would delete the only record of a claimed archive, which is never a `file` component, so the `.gem` would vanish from the document.

**When a lone archive is unreachable:** not in a tree with no project. Measured on main's three-crate probe document: the synthetic placeholder root depends on every top-level component (the three main modules and the three archive `file` components), and no component carries C45. A lone cached package becomes an orphan only beside a project root that does not reach it, such as a `Gemfile.lock` project with an unreferenced gem in `vendor/cache/`.

**Orphan reason:** an unreachable component that no installed copy absorbed keeps `gem-file` or `crate-file`. Its tier is `analyzed`, so `orphan_reason` would call it `unowned-binary`, which is false. The `analyzed` branch gives it `unowned-archive`, as it gives an unopened archive's `file` component, and `test-data-binary` under test data as before. The condition is `binary_role == Archive` or evidence kind `gem-file`/`crate-file`.

## R9: the census Cellar, predicted

**Today**, the root is `pkg:gem/debug@0.0.0-unknown` by `ecosystem-priority` among main modules flagged as at the scan root (`is_workspace_root`). Only the archive members carry that flag, since each sits at the root of its own sub-scan.

**After:**
- **Root:** no remaining main module is at the scan root. `pick_by_lcp` needs one whose manifest path equals the common prefix of all of them, and the 15 left are in separate kegs. So the ladder ends at the synthetic placeholder: C69 `{"heuristic":"synthetic-placeholder"}`, with all 15 main modules as losers.
- **Removed (69 components):**
  - 10 `pkg:gem/<name>@0.0.0-unknown`;
  - `pkg:generic/47@0.0.0-unknown`;
  - 29 `pkg:generic/<file>.gem?file-sha256=`;
  - 29 `pkg:generic/data.tar.gz?file-sha256=`.
- **Changed (29):** each installed `pkg:gem/<name>@<version>` gains:
  - the `cache/<file>.gem` path and occurrence;
  - SHA-256 (equal to the removed file component's `file-sha256`) and SHA-512;
  - its metadata's declared licences.
- **`resolv-replace@0.1.1`** is no longer a main module.
- **No file-tier component** lists a `.gem` path. Today the archive `file` component's hash suppresses it; after the change the package component's occurrence path does (Strict Boundary 5).
- **Graph-derived fields:** T002 derives each expected value from main's document:
  - the placeholder root's `dependsOn`: main's root `dependsOn` minus the removed components, plus the top-level components the placeholder depends on;
  - C104 and its reasons;
  - C45 on every component;
  - each composition.

  The census checker compares them, rather than masking them.

The exact per-gem licences and hashes are predicted before the census runs (task T002). Each of the 29 gems is downloaded from rubygems.org, its SHA-256 checked against the census's `file-sha256`, and its `metadata.gz` read.

## R10: committed documents, corpus and tests

- **No `.gem` or `.crate` anywhere** in `tests/fixtures`, the fixture cache or the corpus cache, so no corpus golden changes.
- **87 committed documents record C256** (29 scans × 3 formats). Their `ran` list gains `crate_file` and `gem_file` in sorted position, and nothing else changes.
- **Lists that enumerate catalogers:**
  - `builtin.rs` (claim producers);
  - `tests/cataloger_reachability.rs` (the reader list);
  - the tag-consistency trees, which gain one tree with a `.gem` and a `.crate`;
  - `docs/ecosystems.md`, `docs/architecture/scanning.md`.
- **`archives.rs::main_module_markers_inside_archives_name_the_archive`** builds one `.gem` with an empty `metadata.gz` and one with none. Both are unread, so both are opened as today and the test keeps passing (FR-006).

## R11: what stays as it is

- Edges from archive metadata (decision 3).
- Other package tarballs; zip-based archives (`.whl`, `.nupkg`, `.jar`), which the descent does not open.
- `.cargo/registry/cache`, which discovery never opened and the catalogers do not reach. The artifact walker (`scan_fs::walker::walk_and_hash` with `resolve::path_resolver`) already reports a `.crate` under any `cargo/registry/cache/<index>/` by its file name (technique `filename`, confidence 0.70); that stays as it is. Where both apply (a non-dot `CARGO_HOME` such as `/usr/local/cargo`), the two entries share a package URL and merge: the `crate-file` entry (0.85) wins and keeps the walker's deployable marker (milestone 109's loser-annotation rule).
- The general root guard for other archives' members (#1829, #1851).

## R12: the wider walk's other effects

Widening the catalogers' reach (R2) makes the shared walker enter directories it skips today. Inside them it dispatches only to `gem_file` and `crate_file`, but two things see the walk itself:
- **`waybill repo report`** (spec 924): its census records every directory entered (`touch_dir`) and every file in it (`record_file`), unclaimed unless a reader takes it (`walker.rs`). A report for a tree with `vendor/`, `build/` or a dot-directory other than `.git`, `.cargo` and `.venv` gains those files. `go_binary`'s `descend_into` (`build`, `dist`, `out`, `coverage`, `venv`) already does this for its names; the new names are `vendor`, `bower_components` and the dot-directories.
- **Time:** the walker reads those directories as well as binary discovery, which already walks them. Measured on the corpus target with the most such directories (cache id `f12f3d8cb55abc01`): 527 more files visited, of 6,479 (about 8%; 487 under `vendor/`, `build/` and similar, 40 under dot-directories). A home directory or image with large `.npm`, `.gradle` or `.cache` trees adds more.

**Decision:** keep the reach, measure both, and predict the report's change (tasks T020, T025). **Measured (T025, `measurements/timing.md`):** with every dot-directory widened, a tree with 20,000 files in `.cache/` scanned about 5% slower and the ranges did not overlap, so the rule below fired. The reach was narrowed to Ruby's gem homes, and re-measured both trees overlap main. The repo report (T020, `measurements/repo_report.md`) changes only by the newly claimed archive.
- If the branch is measurably slower (main's and the branch's ranges over at least three runs do not overlap), narrow the dot-directory part of `widened_dirs` to Ruby's gem homes (`.gem`, `.local`, `.rbenv`, `.rvm`, `.asdf`, `.bundle`), re-measure, and record it here.
- A cached gem in any other dot-directory then stays opened, as on main: no regression, just not fixed there.
