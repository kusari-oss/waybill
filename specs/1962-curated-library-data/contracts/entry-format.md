# Contract: library entries in the corpus repository (spec 1962)

Layout, beside the untouched `corpus/` (research R5):

```
libraries/index.json          {"version": 1, "entries": [{"slug": "zlib", "path": "zlib.json"}, …]}
libraries/<slug>.json         one LibraryEntry
schema/library-entry.v1.json  JSON Schema, additionalProperties false
schema/library-index.v1.json
```

Example (`libraries/zlib.json`):

```json
{
  "slug": "zlib",
  "names": ["zlib"],
  "banner": {"prefix": "deflate ", "grammar": "zlib", "boundary": "anchored", "leading_space": true},
  "evidence": {
    "provenance": ["milestone 004 research R6", "#1525: the literal is \" deflate X.Y.Z Copyright ...\", one leading space", "spec 1643"],
    "samples": [{"text": " deflate 1.3.1 Copyright 1995-2024 Jean-loup Gailly and Mark Adler ", "version": "1.3.1"}]
  }
}
```

`observed` lists only builds an observation was recorded for (`{build, version, date?}`), and is omitted when none was. `alias_sources` is omitted when the only name is the slug.

An anchored entry (`libraries/liblzma.json`):

```json
{
  "slug": "liblzma",
  "names": ["liblzma"],
  "anchor": {"kind": "symbols", "symbols": ["lzma_version_string", "lzma_version_number"], "candidate": "triple-prerelease"},
  "evidence": {"provenance": ["spec 1644", "spec 1647"], "observed": [ … ], "samples": [{"text": "5.8.1", "version": "5.8.1"}]}
}
```

A sample for an anchored entry is tested with its anchor present: a text anchor as a NUL-terminated string before it, symbols as defined symbols. `anchor.kind` is `text` or `symbols`; another kind skips the entry (FR-018).

- **Versioning:** `libraries/index.json`'s `version` is the format version. A waybill reading a higher version refuses it (`update` refuses; a `--corpus-source` is refused). Within one version, an unknown grammar or anchor kind skips that entry only (FR-018).
- **Validation in the repository:** ajv against the schemas (the existing CI job, extended), plus an invariant script: slugs unique, `index.json` equal to the files present, no prefix that equals or begins another.
- **The generated tests that run every sample live in waybill:** the repository cannot run waybill's grammars.
