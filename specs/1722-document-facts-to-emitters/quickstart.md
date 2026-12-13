# Spec 1722 quickstart: checking the change

**The fact set and its rules:** `cargo nextest run -p waybill --bin waybill -E 'test(/catalog::facts::/)'`. It covers:
- insert, get and edit;
- edit refused once the set is shared;
- each `Across` rule and what it counts;
- C222's typed sum against `sum_counts` over the wire form;
- `read_all` inserting each fact exactly when today's field would be set.

**Byte identity:**
- **The new cases:** `cargo nextest run -p waybill --test document_facts`. Its baselines (archive members, `--split`, anchors with a supplement) were saved at `ef567b5b`, the documents and the archives INFO line with `summaries_not_merged`.
- **Single scans of every moved row** are pinned by committed baselines: C222, C229, Gradle, C162, C200, Pants and `purl-collisions-detected` (`research.md` R10).
- **The full gate:**

  ```sh
  ./scripts/gate.sh \
    --expect '>>> all pre-PR checks passed\.' \
    --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
    prepr -- ./scripts/pre-pr.sh
  ```
- **The corpus:** dispatch `public-corpus.yml` on the branch. If a target's own `nix build` times out (`corpus-infra`, `nix-realise`), dispatch again rather than read it as a result.

**The fields are gone:**

```sh
grep -nE '\b(git_submodule_coverage|declared_downloads|cmake_declared_downloads|gradle_scan_summary|haskell_parse_summary|pants_resolve_summary|divergence_records)\b' \
  waybill-cli/src/scan_fs/package_db/mod.rs waybill-cli/src/scan_fs/mod.rs waybill-cli/src/generate/mod.rs
```

Expected: no struct field (`measurements/fields.md` records the counts before and after).
