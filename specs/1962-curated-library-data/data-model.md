# Data model: the curated libraries as data (spec 1962)

## LibraryEntry (typed model; decoded from JSON, R13)

| Field | Type | Rule |
|---|---|---|
| `slug` | string | `^[a-z0-9][a-z0-9.+-]*$`, unique across every layered source except an override (same slug, later source) |
| `names` | non-empty list of strings | slug first; each other name has an entry in `evidence.alias_sources` |
| `banner` | Banner, optional | a self-naming library has one; an anchored library has none |
| `anchor` | Anchor, optional | exactly one of `banner` and `anchor` is present |
| `evidence` | Evidence | required |

### Banner

| Field | Type | Rule |
|---|---|---|
| `prefix` | string | non-empty; never equal to or a prefix of another entry's (R4) |
| `grammar` | Grammar | one of R2's banner grammars |
| `boundary` | `nul-only` \| `anchored` | the preceding-byte class (spec 1643) |
| `leading_space` | bool, default false | the boundary applies to the byte before one leading space (zlib) |
| `terminator` | `none` \| `nul`, default `none` | `nul`: the version must be followed by NUL (expat) |

### Anchor

Present exactly when the entry's class is `whole-string` (spec 1644).

| Field | Type | Rule |
|---|---|---|
| `kind` | `text` \| `symbols` | another kind is skipped and recorded (FR-018) |
| `text` | string | with `kind: text`: an anchor substring (bzip2, GMP) |
| `symbols` | non-empty list of strings | with `kind: symbols`: defined anchor symbols (liblzma) |
| `candidate` | Grammar | `bzip2-date`, `whole-triple` or `triple-prerelease` |
| `census_without_anchor` | bool, default false | the census reports this candidate form when the anchor is missing (bzip2) |

### Evidence

| Field | Type | Rule |
|---|---|---|
| `provenance` | non-empty list of strings | where the pattern was established (specs, issues, research) |
| `observed` | list of `{build, version, date?}`, default empty | builds the banner or anchor was recorded in; only recorded observations, none invented |
| `samples` | non-empty list of `{text, version}` | each `text` must yield its entry's identification at `version`, and no other entry's (FR-003) |
| `alias_sources` | map name → source, default empty | one per name other than the slug (spec 1645's rule) |

### Grammar (closed enum, engine)

`dotted-triple`, `zlib`, `ncurses`, `openssl`, `git-sha`, `sqlite`, `pcre`, `llvm`, `openjdk`, `bzip2-date`, `whole-triple`, `triple-prerelease`. Decoding keeps an unknown grammar as text, and the layering step skips that entry and records it (FR-018).

## IdentityCatalog

The entries in use for one scan, after layering.
- Indexed by slug, and by the first byte of each banner prefix.
- Built once per scan, before the package readers' pass. An archive member's scan shares its parent's.
- Carries its CorpusRecord.

## Source (layering, in order)

1. **The corpus in use**, exactly one of:
   - the embedded snapshot;
   - the updated cache (`current.json`);
   - the commit `--corpus-rev` names.
2. **Each `--corpus-source <DIR>`**, in the order given.

A later source's entry with a new slug **adds** a library. One with an existing slug **overrides** it, and the override is recorded. Refusals, before the scan reads anything: a schema error, a duplicate slug within one source, a prefix overlap after layering, or a sample that fails (FR-015).

## CorpusRecord (C332, document)

```json
{
  "commit": "<40-hex>",
  "date": "<RFC 3339>",
  "origin": "embedded" | "cache" | "rev",
  "sources": [{"digest": "<12-hex>", "added": ["<slug>"], "overrides": ["<slug>"]}],
  "skipped": [{"slug": "<slug>", "source": "corpus" | "<12-hex>", "reason": "unknown-grammar" | "unknown-anchor"}]
}
```

`sources`, `skipped`: omitted when empty. A local source is named by the digest of its entries, never by its path.

## Identification provenance (component)

For a component identified by an entry from a local source (absent for the corpus in use):
- **CycloneDX:** its `evidence.identity[].tools` holds the bom-ref of that source's `data` tool component (`identity-source-<12-hex>`).
- **SPDX 2.3 and 3:** C333 `waybill:identity-source`, `local:<12-hex>`.

## Cache state

- **Directory:** `~/.cache/waybill/identity/` (or `WAYBILL_IDENTITY_CACHE_DIR`).
- **`<commit>/libraries/…`:** one commit's entries.
- **`current.json`:** `{commit, date, fetched_at}`, which `update` writes atomically.

State transitions:
- **No `current.json`:** scans use the embedded snapshot.
- **After `update`:** scans use `current.json`'s commit.
- **`--corpus-rev X`:** fetches `X` if it is not cached; `current.json` is unchanged.
- **`current.json` corrupt, or its directory missing:** scans use the embedded snapshot, with a WARN and `origin: embedded`.
