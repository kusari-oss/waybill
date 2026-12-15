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
    "observed": [{"build": "<distribution or upstream build>", "version": "1.3.1", "date": "2026-…"}],
    "samples": [" deflate 1.3.1 Copyright 1995-2024 Jean-loup Gailly and Mark Adler "],
    "alias_sources": {}
  }
}
```

An anchored entry (`libraries/liblzma.json`):

```json
{
  "slug": "liblzma",
  "names": ["liblzma"],
  "anchor": {"symbols": ["lzma_version_string", "lzma_version_number"], "candidate": "triple-prerelease"},
  "evidence": {"observed": [ … ], "samples": ["5.4.5"], "alias_sources": {}}
}
```

A sample for an anchored entry is tested with its anchor present.

- **Versioning:** `libraries/index.json`'s `version` is the format version. A waybill reading a higher version refuses it (`update` refuses; a `--corpus-source` is refused). Within one version, an unknown grammar or anchor kind skips that entry only (FR-018).
- **Validation in the repository:** ajv against the schemas (the existing CI job, extended), plus an invariant script: slugs unique, `index.json` equal to the files present, no prefix that equals or begins another.
- **The generated tests that run every sample live in waybill:** the repository cannot run waybill's grammars.
