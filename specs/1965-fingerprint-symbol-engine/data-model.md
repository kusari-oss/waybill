# Data model: spec 1965

## Symbol set (`identity::symbols::SymbolSet`)

| Field | Type | Rule |
|---|---|---|
| `file` | string | the library file the set is for (`libcrypto`, `libssl`); informative, never matched against a path |
| `defined` | sorted unique strings, ≥ 1 | the symbols; matched against a file's defined symbols |
| `min_share` | number in (0, 1], four places | reached when `count × 10000 ≥ ⌈min_share × 10000⌉ × len(defined)` |
| `builds` | list of `{version, package, sha256, format, identity}` | decoded, not used for matching; required non-empty unless `curated` |
| `curated` | `{record, waybill_file, waybill_file_sha256, required, upstream?}` | decoded, not used for matching |

## Library symbols (`identity::symbols::LibrarySymbols`), one per `symbols/<slug>.json`

| Field | Rule |
|---|---|
| `slug` | equals the index line and the file name |
| `names` | optional; joined with the `libraries/` entry's `names` |
| `symbols` | ≥ 1 set |
| `versions` | optional; slice 3's data (`file`, `series[]` of `{series, tag, ledger_sha256, added, removed}`). Decoded and checked with `deny_unknown_fields`, never used for matching in this slice (FR-018) |

## Layer (extends spec 1962's `Layer`)

- Gains `symbols: Vec<LibrarySymbols>`.
- **Corpus layer:** from `symbols/` in the snapshot, the cache or a fetched commit.
- **Local layer:** from an optional `symbols/` subdirectory.
- **Layering:** a later layer's `LibrarySymbols` for a slug replaces an earlier one's, and is recorded as an override, as entries are.

## Identity catalog (extends `IdentityCatalog`)

- **Per slug:** the library's names (entry ∪ symbols), its sets, and its origin (`corpus` or `local:<digest>`, for C333).
- **Build refuses:** two slugs whose sets share a symbol (`IdentityError::SymbolOverlap { from, slug, other, symbol }`).
- **Purl:** a slug with sets and no entry is a library of its own, `pkg:generic/<slug>`.

## Symbol match (replaces `SymbolFingerprintMatch`; same fields the entry builder reads)

| Field | Meaning |
|---|---|
| `library` | slug |
| `matched_count`, `total_count` | of the reached set with the highest share (C283) |
| `target_purl` | `pkg:generic/<slug>` |
| `origin` | the layer that supplied the set (C333 when local) |

## Defined symbols of a file (`BinaryScan`)

`symbol_names` keeps its meaning (ELF dynamic definitions, Mach-O defined externals, PE exports), and the matcher's input adds ELF `.symtab` global and weak definitions (R5). `defined_symbols` (ELF-only) goes; the bundled sets read the same input as every other set.

## Cache entry (`<cache>/<commit>/`)

| Path | Written by this slice |
|---|---|
| `meta.json` | unchanged |
| `libraries/` | unchanged |
| `symbols/` | always created, empty when the commit has none. Its absence marks an entry written before this slice (R3). |
