# A released waybill against the corpus commit with `cpe/` (T026, SC-005)

**Binary:** `waybill-v0.21.1-nightly.20261216-aarch64-apple-darwin` (release `v0.21.1-nightly.20261216`, built from main 2026-12-16T06:11Z). Its embedded snapshot is `8dad4d6c` and it caches `libraries/` only, so it predates spec 1965's `symbols/` as well as this spec.

**Commits:** `9aa3669` (before `cpe/`) and `6e18c19c` (kusari-sandbox/waybill-fingerprints#11, which adds `cpe/`). Their `libraries/` and `symbols/` are identical: `git diff --name-only 9aa3669 6e18c19c -- libraries symbols` lists nothing.

**Run** (an isolated `WAYBILL_IDENTITY_CACHE_DIR` and `HOME`; a tree holding `lib/pkgconfig/zlib.pc` 1.3.2 and `lib/pkgconfig/sqlite3.pc` 3.54.1):

```
waybill corpus update --rev 6e18c19c1a7ff4d1703421ac80464cf26bdc13ce
#   identity corpus: 8dad4d6c0653 → 6e18c19c1a7f (2026-12-16T14:28:41Z)   exit 0; cached: libraries/, meta.json
waybill --offline sbom scan --path <tree> --no-deep-hash --format cyclonedx-json ...     exit 0
waybill corpus update --rev 9aa3669a21f8b2420a6a8f0751637796009dc90d
#   identity corpus: 6e18c19c1a7f → 9aa3669a21f8 (2026-12-16T08:51:05Z)   exit 0
waybill --offline sbom scan ... (same tree)                                exit 0
```

**Result:**
- The released waybill updates to and scans with the commit holding `cpe/` without error: `cpe/` is invisible to it.
- With C332, the `waybill-fingerprints` data tool component and the serial number removed, the two documents are identical (`jq -S` and `diff`).
- **The nightly's CPEs:** `zlib@1.3.2` carries `cpe:2.3:a:zlib:zlib:1.3.2`, from its compiled table. `sqlite3@3.54.1` carries none, which is what this spec changes.
