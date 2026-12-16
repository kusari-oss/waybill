# Data model: spec 1966

## SeriesTable (identity corpus `versions`, kept)

Decoded from `symbols/<slug>.json` `versions` (schema `$defs.versions` at `9aa3669`). Spec 1965 already decodes and checks it with `deny_unknown_fields`; this spec keeps it.

| Field | Type | From |
|---|---|---|
| `file` | string | `versions.file`: the set file the series describe (`libcrypto`) |
| `series` | list of `Series`, data order | `versions.series` |
| `known` | set of symbols | union of every series' exported set |

**Series:**

| Field | Type | From |
|---|---|---|
| `name` | `X.Y` | `series` (pattern `^[0-9]+\.[0-9]+$`) |
| `added` | set | `added` |
| `exported` | set | cumulative: the previous series' exported set, plus `added`, minus `removed` (the first: its `added`) |

`tag` and `ledger_sha256` are review data: checked, not kept.

**Validation (load):** at least two series (schema `minItems: 2`). A library's `SeriesTable` travels with its symbols file. A local source replacing the slug's file replaces it, or removes it if the source's file has none.

## Consistency and range

For a file's definitions `D` (spec 1965: `.dynsym` and `.symtab` global and weak definitions, Mach-O defined externals, PE exports):
- **Consistent with series i** ⇔ `D ∩ known ⊆ exported_i` and `D ∩ added_i ≠ ∅`.
- **Consistent series:** `C = {i}`, in data order.
- **Range** for a non-empty `C`, with `lo = min C` and `hi = max C`:
  - lower bound `>= series[lo].X.Y.0`, absent if `lo` is the first series;
  - upper bound `< series[hi+1].X.Y.0`, absent if `hi` is the last series;
  - both absent: no range.

`VersionRange`:

| Field | Type | Meaning |
|---|---|---|
| `range` | string | `vers:generic/` plus the bounds joined by `\|`, lower first |
| `evidence` | string | per consistent series: how many of its added symbols the file defines, and that it defines none of the known symbols it lacks |

## Annotations

| Key | Kind | Value | Written by | Read by |
|---|---|---|---|---|
| `waybill:symbol-evidence` | internal (`KeyKind::Internal`, never emitted) | `{"library": slug, "file": set file, "matched": n, "total": m}` | `symbol_match_to_entry`; banner corroboration copies it | CycloneDX builder (`append_symbol_evidence`) |
| `waybill:fingerprint-symbols-matched` (C283) | component | `"n/m"` (unchanged) | as today | SPDX 2.3, SPDX 3 emitters; not CycloneDX's properties |
| `waybill:version-range` (C335) | component | `{"range", "evidence"}` | `symbol_match_to_entry` when ranged | all three emitters |

**Merge rules (deduplicator):**
- `waybill:symbol-evidence`, C283: first wins, as today.
- C335: span. The lower bound is the lower of the two, absent if either is absent; the upper bound likewise. If both bounds are then absent, the key is removed. The `evidence` is both evidences, sorted, de-duplicated, joined with `; `.

**Removal:**
- **Banner corroboration** keeps the banner entry and does not copy C335.
- **`reconcile_fingerprints`** removes C335 when the target record has a version. Invariant (SC-003): no component with a non-empty version carries C335.

## Evidence (CycloneDX)

| Component kind | Identity entry `confidence` | Methods | `concludedValue` | `binary-analysis` `value` |
|---|---|---|---|---|
| Symbols only | 0.8 | `binary-analysis` 0.8 | the component's purl (`pkg:generic/<slug>`) | the symbol evidence |
| Joined to a record | 0.85 (the record's) | `manifest-analysis` 0.85, `binary-analysis` 0.8 | the component's purl (the record's) | the symbol evidence, naming `pkg:generic/<slug>` |
| Joined to a record, with a banner too | 0.85 | `manifest-analysis` 0.85, `binary-analysis` 0.85 (the banner's) | the component's purl | the symbol evidence |
| Banner on the same file | 0.85 | `binary-analysis` 0.85 | the component's purl (`pkg:generic/<slug>@<version>`) | the symbol evidence |

SPDX 2.3 and 3.0.1: the D1 evidence annotation carries the same technique and confidence; C283 as today.
