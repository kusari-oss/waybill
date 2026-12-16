# The identity corpus

The **identity corpus** is the data waybill identifies curated libraries
by: each library's names, the banner it embeds in a binary (or the anchor
that makes a bare version string meaningful), and the evidence for both.
Spec 1962 (#1667) moved the 18 curated libraries of
[embedded-version-string detection](binary-identity.md#embedded-version-string-detection)
out of waybill's code and into this data. Spec 1965 (#1999) did the same
for symbol fingerprints: each library's own **symbol sets**, which identify
it in a binary that carries no banner, are corpus data too
([Symbol sets](#symbol-sets)). Teaching waybill a new library, a new name
for one, or a new set of its symbols is a data change.

It is distinct from the **public corpus**, the repositories waybill's own
test harness scans. Milestone 108's separate fingerprint corpus
(`--fingerprints-corpus`) is retired: its flags are deprecated no-ops for
one release.

## Where it lives

The canonical home is the public repository
[`kusari-sandbox/waybill-fingerprints`](https://github.com/kusari-sandbox/waybill-fingerprints),
in `libraries/`:
- `index.json` lists the entries;
- `<slug>.json` holds one library.

Two JSON Schemas describe them, `schema/library-entry.v1.json` and
`schema/library-index.v1.json`. Beside it, `symbols/` holds the symbol sets
(`index.json` and `<slug>.json`; `schema/symbol-index.v1.json` and
`schema/symbol-sets.v1.json`), and `cpe/` the curated CPE pairs
(`index.json` and `<slug>.json`; spec 1967, [below](#cpe-pairs)).

Each waybill release embeds a **snapshot**: a copy of `libraries/`,
`symbols/` and `cpe/` at one pinned commit of that repository, stored so waybill's own
binary does not carry the data as text. A release's CI checks the copy
against the commit byte for byte (`scripts/check-identity-snapshot.sh`).
The repository's `observations/` and `measurements/` are review data and
never part of it.

## Which data a scan uses

Exactly one corpus commit is in use, chosen in this order:

1. **`--corpus-rev <commit>`** (or `WAYBILL_CORPUS_REV`): that commit, for
   this scan only.
2. **What `waybill corpus update` last took**, from the cache.
3. **The embedded snapshot**, which is the default on a fresh install.

Local sources (`--corpus-source`) are layered on top of it.

No scan fetches the corpus by itself. A scan with no network access, or
with `--offline`, always works; it uses the cache or the snapshot. If the
cache cannot be read, the scan uses the snapshot and logs a WARN:

```
identity corpus cache at <dir> is unusable (<reason>); using the embedded snapshot <commit>
```

### Updating

```
waybill corpus update            # the repository's newest commit
waybill corpus update --rev <commit>
```

Before anything is stored, the update checks the fetched commit: its format
version, every entry, and every entry's samples. On success it prints the
old and new commits, `identity corpus: <old> → <new> (<date>)`, and every
later scan on the machine uses the new data. If the commit is already in
use, it prints `identity corpus: <commit> is current (<date>)` and writes
nothing.

The update is refused under `--offline`, on a network failure, for an
unknown commit, and for a format version this waybill cannot read. When it
is refused, the data in use is unchanged.

Updates are never automatic. The data mostly grows, so an old corpus fails
gently: a library added since goes unidentified, as it did before the
library was added.

A scan notes once, at INFO, when the data in use is older than 90 days:

```
identity corpus <commit> is <n> days old; `waybill corpus update` fetches newer data
```

`WAYBILL_CORPUS_STALE_DAYS=<n>` changes the threshold, and `0` turns the
note off.

### Status

```
waybill corpus status [--json]
```

Prints the commit in use, its date, its origin (`embedded` or `cache`),
its age in days, and the cache directory. It never uses the network.

### The cache

The cache is `~/.cache/waybill/identity/`. `$XDG_CACHE_HOME/waybill/identity`
takes precedence when set, and `WAYBILL_IDENTITY_CACHE_DIR` overrides both.

| Path | Contents |
|---|---|
| `<commit>/libraries/` | one commit's entries |
| `<commit>/symbols/` | its symbol sets; empty when the commit has none |
| `<commit>/cpe/` | its CPE pairs |
| `<commit>/meta.json` | that commit's date |
| `current.json` | the commit `update` took |

A commit's directory is written whole, then renamed into place, and is
never rewritten. A directory with no `cpe/` (or no `symbols/`) was written
by an older waybill, and is never read as a commit without that data: a
scan using it falls back to the embedded snapshot with a warning,
`--corpus-rev` at it fetches it again (refused under `--offline`), and
`update` replaces it. Only `update` writes `current.json`; `--corpus-rev` adds
commit directories without changing it.

`WAYBILL_IDENTITY_CORPUS_URL` points both the commit lookup and the
archive download at one base URL, for a mirror. The defaults are GitHub's
API and archive URLs.

## Reproducing a scan

Every document names the corpus commit it used (below). To repeat a past
scan's identifications exactly, scan with that commit:

```
waybill sbom scan --path . --corpus-rev <commit>
```

An uncached commit is fetched once, on this request, and kept in the cache.
Under `--offline`, an uncached commit ends the scan before anything is read
and names `waybill corpus update --rev <commit>`.

A commit from before the CPE data (one with no `cpe/`) is refused by
`--corpus-rev` and by `waybill corpus update --rev`, naming the embedded
snapshot's commit, which has it: waybill holds no CPE pairs of its own, so such a scan could not
reproduce a past document's CPEs, and it is never run without them. To
reproduce a scan made before the CPE data moved, use the waybill release
that made it.

## Local and private sources

```
waybill sbom scan --path . --corpus-source ./my-entries --corpus-source ./team-entries
```

A source is a directory with the layout of the repository's `libraries/`:
an `index.json` and one file per entry. It may also hold `symbols/` and
`cpe/` subdirectories with the layout of the repository's; their sets and
pairs layer like entries (a slug's pairs are replaced whole, never merged),
and count in the source's digest. `WAYBILL_CORPUS_SOURCES` adds more
sources after the flags; it is a path list, separated by `:`, or `;` on
Windows.

Sources are layered over the corpus in use, in order:
- an entry with a **new slug adds** a library;
- an entry with an **existing slug overrides** it, built-in libraries
  included.

The document records every addition and override, naming each source by a
digest of its files, never by its path. A private corpus needs no
credentials from waybill: fetch it however you like, then point
`--corpus-source` at the directory.

A source is data, never code. Every source is checked before the scan reads
anything, and any of these ends the scan (exit 1, no document written),
naming the source and the entry:
- a file that is not valid JSON, or a field the format does not have;
- a format version newer than this waybill reads;
- a slug twice in one source;
- two banner prefixes where one equals or begins the other;
- two libraries' symbol sets sharing a symbol;
- a CPE pair that is not a valid CPE 2.3 name, a `dictionary_entries` of 0,
  a date that is not `YYYY-MM-DD`, an empty evidence path, or a pair twice
  in one slug;
- a sample that does not identify its own entry at its stated version, or
  that identifies another entry.

An entry with a grammar or anchor kind this waybill does not know is
**skipped and recorded**, and the rest of its source is used. That is how a
newer corpus degrades on an older waybill.

## The entry format

```json
{
  "slug": "zlib",
  "names": ["zlib"],
  "banner": {"prefix": "deflate ", "grammar": "zlib", "boundary": "anchored", "leading_space": true},
  "evidence": {
    "provenance": ["milestone 004 research R6", "#1525", "spec 1643"],
    "samples": [{"text": " deflate 1.3.1 Copyright 1995-2024 Jean-loup Gailly and Mark Adler ", "version": "1.3.1"}]
  }
}
```

| Field | Meaning |
|---|---|
| `slug` | The library's key, `^[a-z0-9][a-z0-9.+-]*$`: the component name, and the CPE table's key. |
| `names` | Every name upstream's build gives the library, slug first. An installed-library record (pkg-config, CMake) joins a banner's component only under one of these names. Each name but the slug needs a source in `evidence.alias_sources`. |
| `banner` | For a library that names itself: `prefix` and `grammar` (the version form after the prefix). `boundary` is `nul-only` (only a NUL may precede the prefix) or `anchored` (any byte but a letter, digit or `_`). Optional: `leading_space` (the boundary applies before one leading space) and `terminator: "nul"` (a NUL must follow the version). |
| `anchor` | For a bare version string. `kind` is `text` (a substring of the binary) or `symbols` (symbols it defines), with `candidate`, the whole-string version form. Optional: `census_without_anchor`. |
| `evidence` | `provenance` (where the pattern was established), `samples` (`{text, version}`: each must identify this entry at `version`, and nothing else), and, where recorded, `observed` builds and `alias_sources`. |

Exactly one of `banner` and `anchor`. The grammars are part of waybill's
engine, and an entry can only choose among them:

| Grammars | Values |
|---|---|
| Banner | `dotted-triple`, `zlib`, `ncurses`, `openssl`, `git-sha`, `sqlite`, `pcre`, `llvm`, `openjdk` |
| Anchor candidate | `bzip2-date`, `whole-triple`, `triple-prerelease` |

## Symbol sets

```json
{
  "slug": "libblkid",
  "names": ["blkid"],
  "symbols": [
    {"file": "libblkid", "defined": ["blkid_do_probe", "…"], "min_share": 0.5, "builds": [], "curated": {"…": "…"}}
  ]
}
```

| Field | Meaning |
|---|---|
| `slug` | The library: its component is `pkg:generic/<slug>`. Joins the `libraries/` entry of the same slug, when there is one. |
| `names` | Optional: the names installed-library records give it, joined with the entry's `names`. A fingerprint match on a file a record lists merges with the record named one of them (spec 1685), unless another library lists that name too. |
| `symbols` | One set per library file: `file` (informative), `defined` (sorted, unique), `min_share` (in (0, 1], four places), `builds` (the builds the set was derived from) or `curated` (the waybill record it was carried over from). |
| `versions` | Optional: release series by the symbols each added and removed (OpenSSL's `libcrypto` at `9aa3669`). Since spec 1966 they give a versionless identification a version range, `waybill:version-range` (C335): the series consistent with the file (it defines no known symbol the series lacks, and at least one the series added), from the lowest's `X.Y.0` to the next series in the data; the first series is open below and the last open above. |

**Matching.**
- **What counts:** a file's own definitions: ELF `.dynsym` definitions and `.symtab` global and weak definitions, Mach-O defined externals, and PE exports. Imports never count: a program that calls a library does not contain it.
- **Reaching a set:** a set is reached when the file defines at least `min_share` of it, compared exactly.
- **Identifying a library:** a library is identified when any of its sets is reached. `waybill:fingerprint-symbols-matched` gives the best set's count.
- **Several libraries in one file:** no two libraries' sets share a symbol (refused when the data loads), so a file reaching two libraries' sets contains both, and each is identified.

## CPE pairs

```json
{
  "slug": "curl",
  "pairs": [
    {"vendor": "haxx", "product": "curl", "dictionary_entries": 228, "observed": "2026-11-13",
     "dictionary_evidence": "measurements/cpe/…/nvd-vendor-cves-2026-11-13.tsv",
     "title_evidence": "measurements/cpe/…/nvd-titles-existing.txt"}
  ]
}
```

The NVD vendor and product pairs a CPE matcher keys on, for a
`pkg:generic/<slug>` component, primary first; the CPE's version is the
component's own. Every field is required: the pair's NVD dictionary entry
count, the date it was observed, and the corpus files recording the count
and the title query that shows the pair names this software. A pair is added
only once it has been probed against NVD's dictionary and its titles read.
A wrong vendor matches nothing, which looks the same as a clean component.

**Which slug a component's CPE comes from** (spec 1967):
1. its own name, when `cpe/` has that slug;
2. otherwise the one library whose names list its name, from `libraries/`
   and `symbols/`. So `pkg:generic/sqlite3@3.54.1`, a pkg-config record,
   gets SQLite's CPE.

A name two libraries list (`libcrypto`: OpenSSL and LibreSSL) gives none,
because the name does not say which. Names match exactly. ncurses' patch
date goes in the CPE's update field and OpenJDK's build suffix is dropped,
whichever of the library's names the component has. An operator's
`--cpe-map` file still replaces the corpus's pairs for the components it
names.

## What documents record

| Format | The corpus in use | A local source's identification |
|---|---|---|
| CycloneDX | a `metadata.tools.components[]` entry `{"type": "data", "name": "waybill-fingerprints", "version": <commit>}`, plus `waybill:identity-corpus` (C332) in `metadata.properties` | a `data` tool component per source (`bom-ref` `identity-source-<digest>`), listed in the component's `evidence.identity[].tools` |
| SPDX 2.3, SPDX 3 | C332, a document annotation | `waybill:identity-source` (C333), `local:<digest>` |

C332 holds:
- `commit`, `date` and `origin` (`embedded`, `cache` or `rev`);
- `sources`: each local source's digest, with the slugs it added and
  overrode;
- `skipped`: any entry this waybill could not use.

See the [format mapping](sbom-format-mapping.md).

## Contributing a library

Open a pull request on the corpus repository adding `libraries/<slug>.json`
and its line in `index.json`, with:
- samples taken from real builds;
- the builds each banner was observed in;
- a source for every extra name.

Its CI validates the schemas and the invariants: unique slugs, an index
equal to the files present, and no prefix that equals or begins another.

waybill's next snapshot refresh picks the entry up, and
`waybill corpus update` gives it to anyone before that. A library whose
version needs a new grammar needs a waybill change too.
