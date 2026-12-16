# Data model: CPE mappings in the identity corpus

## CPE entry (corpus file `cpe/<slug>.json`)

| Field | Type | Rule |
|---|---|---|
| `slug` | string | The `pkg:generic` name the pairs apply to; equals the index line's slug and the file name's stem. Lowercase ASCII letters, digits, `.`, `+`, `_`, `-`. |
| `pairs` | array, at least 1 | Primary pair first. No `(vendor, product)` repeats within an entry. |

**Pair**

| Field | Type | Rule |
|---|---|---|
| `vendor` | string | Forms a valid CPE 2.3 name with `product`. |
| `product` | string | As above. |
| `dictionary_entries` | integer > 0 | NVD CPE-dictionary entries observed for the pair. |
| `observed` | string | `YYYY-MM-DD`. |
| `dictionary_evidence` | string | Corpus-relative path of the file recording the count. |
| `title_evidence` | string | Corpus-relative path of the file recording the title query. |

Every field is required in corpus data, and unknown fields are refused. waybill checks the shape; the corpus's own checks also verify that the evidence files exist and agree.

## CPE index (`cpe/index.json`)

`{"version": 1, "entries": [{"slug", "path"}]}`, sorted by slug, no repeated slug. Every listed file must exist and hold the listed slug. A version other than 1 is refused, as for `libraries/` and `symbols/`.

## Layer (extended)

A layer (the corpus in use, or one `--corpus-source` directory) gains `cpes: Vec<CpeEntry>`. A slug repeated within a layer is refused (`DuplicateSlug`).

**Layering**: a later layer's entry replaces an earlier layer's whole, and never merges pairs. The slug counts in that layer's `SourceReport` as `added` or `overrides`, as a library or symbol file does.

## Identity catalog (extended)

| Added | Meaning |
|---|---|
| `cpes: HashMap<slug, Vec<(vendor, product)>>` | The pairs in use for each slug, after layering, in order. |
| `by_name: HashMap<name, Vec<slug>>` | Every slug that lists the name, from `libraries/` and `symbols/` names, with each slug counting as its own name. Built once with the catalog. `shares_name` (spec 1965's guard) still reads the names alone, unchanged. |
| `cpe_pairs(slug) -> Option<&[(String, String)]>` | The pairs for a slug. |
| `only_library_named(name) -> Option<&str>` | The one slug that lists `name`; `None` when none or several do. |

## Lookup key (the slug a component's CPE comes from)

The first that gives a slug with CPE data, for a `pkg:generic` component with a non-empty name and version:
1. `component.name`, when `cpes` has it;
2. `only_library_named(component.name)`, when `cpes` has it.

(A step through joined symbol evidence was dropped at implementation; research R2.)

Nothing else: there is no case-folding and no prefix match. The version rules apply after the key is found, unchanged:
- **ncurses:** the patch date goes in the update field;
- **OpenJDK:** the build suffix is dropped;
- **everything else:** only a release-shaped version gets a CPE.

## Cache entry (extended)

`<commit>/{meta.json, libraries/, symbols/, cpe/}`. An entry without `cpe/` was written by an older waybill and is refused as `OLDER_ENTRY`. A commit without `cpe/` is refused before it is stored (FR-013), so a new waybill never writes one.

## State transitions

None. Everything is per scan and in process.
