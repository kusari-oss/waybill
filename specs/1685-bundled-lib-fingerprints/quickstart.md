# Quickstart: spec 1685

## 1. Measure first (before any code)

**Pin the API sources (local, network):**

```sh
python3 -I -B specs/1685-bundled-lib-fingerprints/measurements/extract_api.py \
  --out specs/1685-bundled-lib-fingerprints/measurements/api/
```

This writes one `<slug>.txt` per library, plus `api-sources.md` recording each source's URL, tag and sha256, and any library deferred with its reason.

**The SDK and the runner's libraries (CI only, never local):**
- Copy `fingerprints.py` and `api/` to the fixture repository under `census/`. Its sha256 must be identical to the copy in this spec's `measurements/`.
- Add `.github/workflows/census-fingerprints.yml` and dispatch it:

```sh
gh workflow run census-fingerprints.yml -R kusari-sandbox/waybill-fixture-therock-sdk
gh run download <run> -R kusari-sandbox/waybill-fixture-therock-sdk -D scratchpad/fp-census
```

**The public corpus (local):**

```sh
python3 -I -B .../measurements/corpus_census.py   # trees under ~/.cache/waybill/corpus, postgres16 via docker export + readelf in debian
```

**The gap, the selection, the predictions:**

```sh
python3 -I -B .../measurements/join_gap.py scratchpad/fp-census/sdk.json <main measure-full base.cdx.json>
python3 -I -B .../measurements/select.py   # applies research R5's rule; writes selection.md and precision.md
python3 -I -B .../measurements/predict_goldens.py
```

## 2. Build

The work splits across these files:
- **The table:** `binary/bundled_fingerprints.rs` holds `BUNDLED_LIBRARIES`, its matcher, and its guard and table tests.
- **The defined-symbol list:** `binary/scan.rs` and `binary/entry.rs` add `BinaryScan::defined_symbols`.
- **Wiring:** `binary/mod.rs` matches the table after the existing fingerprints, through the same corroboration path, and adds the counters line.
- **Reconciliation:** `scan_fs/library_identity.rs` adds the verdicts for fingerprint entries (research R7).

## 3. Verify

```sh
cargo nextest run -p waybill --color never -E 'test(s1685)'
./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```

**After the change (CI):**

```sh
gh workflow run measure-full.yml -R kusari-sandbox/waybill-fixture-therock-sdk -f waybill_ref=1685-bundled-lib-fingerprints -f base_ref=main
gh workflow run public-corpus.yml -f branch=1685-bundled-lib-fingerprints -f regen_goldens=true
python3 -I -B .../measurements/join_after.py <census sdk.json> <branch.cdx.json>   # SC-001, SC-003
```
