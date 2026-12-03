# Data model: spec 1681

All of this is in-process for one scan. Nothing persists.

## Discovered binaries (`scan_fs/binary/discover.rs`)

Today `discover_binaries` returns `Vec<PathBuf>`: every walked path that leads to a supported binary, links included, each at its resolved location (#1056: the parent is canonicalized, the file name kept).

It now returns:

| Field | Type | Meaning |
|---|---|---|
| `paths` | `Vec<PathBuf>` | Binaries to analyse, as today, minus links folded into `aliases`. |
| `aliases` | `BTreeMap<PathBuf, BTreeSet<PathBuf>>` | Reported target path → reported link paths that lead to it. |

**Link classification.** For a walked path `p` whose `symlink_metadata` is a symlink:
- `canonicalize(p)` is a regular file under the canonical root, as target `t`:
  - `t` is claimed by a package-db reader: as today, `p` is analysed as its own path (FR-008);
  - otherwise `p` goes into `aliases[t]` and is not analysed. If discovery does not return `t` (a test input, excluded), its aliases are dropped there.
- The target is outside the root: as today, `p` is analysed (FR-003).
- Dangling or a loop: `is_file()` is false, so there is no component, as today (FR-004).

`BTreeMap`/`BTreeSet` keep the order independent of `read_dir` (FR-005).

## File-level component (`scan_fs/binary/entry.rs`)

Unchanged except that `extra_source_paths` gains the aliases of its path. A link's path goes wherever its target's goes:
- **Target analysed normally:** into the target's file-level component, as here.
- **Target collapsed into a CPython/OpenJDK runtime component:** handed to the collapser with the target, so the runtime component's paths include the link as they do today.
- **Target dropped in `binary::read`** (size bounds, build intermediate, a parse failure, claimed by inode): no component holds it, so the link produces nothing.

Emitted paths are sorted lexicographically by `canonicalize_source_files_by_purl` (spec 148). These are emitted like `source_path` (#1060): as CycloneDX `evidence.occurrences`, and in C18 `waybill:source-files` in all three formats.

## Soname resolution (`scan_fs/binary/linkage.rs`, `binary/mod.rs`)

A new per-scan index, built from `paths` and `aliases` before the per-file loop:

| Index | Meaning |
|---|---|
| `in_tree: BTreeMap<PathBuf, PathBuf>` | Root-relative path of each discovered binary, and of each alias → its target's reported path. |

For each needing binary `b` and each `DT_NEEDED` soname `s` that is not a host system path, the candidates are tried in order:
1. `<root>/<d>/<s>` for each of today's `STANDARD_LIBRARY_DIRS`;
2. each entry of `b`'s `RUNPATH`/`RPATH`, with `$ORIGIN` as `b`'s directory and only under the root. This route is in or out per research R2.

The first candidate in `in_tree` resolves `s` for `b` to a target `t`, recorded as the pair `(b, t)`. No linkage observation is added for `(b, s)`.

**After the loop**, every pair maps `t` to its file-level component's PURL:
- **Found:** that PURL joins `b`'s file-level `depends`, so `resolve_exact_purl_dep` makes it a runtime `DependsOn` edge. For an owned binary (spec 1536) it also replaces the soname PURL in `OwnedBinary.links`.
- **Not found** (`t` was skipped during analysis): today's linkage observation is added for `(b, s)`, so nothing is lost (FR-007).

A soname resolving nowhere is unchanged (FR-007), and so is a claimed candidate (FR-008, `soname_resolves_to_claimed`, checked first as today).

## Counts (Principle X)

The binary tier's existing INFO summary gains `aliases_folded`, `sonames_resolved_standard`, `sonames_resolved_runpath` and `sonames_unresolved`. There is no new document row: the effect is visible in the document itself, as occurrences and edges.
