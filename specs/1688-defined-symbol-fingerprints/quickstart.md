# Quickstart (spec 1688)

## A program that imports sqlite is not identified as sqlite

```sh
cargo nextest run -p waybill --color never -E 'binary(defined_symbol_fingerprints)'
```

**Covered:**
- **Import only:** synthetic ELF and Mach-O files that only import ≥ 8 of a fingerprint's symbols are not identified.
- **Defined:** ELF, Mach-O and PE files that define or export them are identified, as before.
- **Mixed:** a file that defines exactly 8 and imports the rest is identified; one defining 7 is not.
- **Corroboration:** a version-string sqlite component gets `waybill:fingerprint-symbols-matched` with the defined count, and loses it below 8.
- **The corpus path:** the same cases with `--offline --fingerprints-corpus` and a seeded cache, for a v1 record and a v2 record.

Every scan checks `assert_parity`.

## The census and the prediction (fixture CI only)

```sh
gh workflow run census-defined.yml -R kusari-sandbox/waybill-fixture-therock-sdk
python3 -I -B specs/1688-defined-symbol-fingerprints/measurements/join_before.py <census.json> <branch.cdx.json>
```

## After the change

```sh
gh workflow run measure-full.yml -R kusari-sandbox/waybill-fixture-therock-sdk -f waybill_ref=1688-defined-symbol-fingerprints -f base_ref=main
gh workflow run public-corpus.yml -f branch=1688-defined-symbol-fingerprints -f regen_goldens=true
```

**Expected:**
- **SDK:** `lib/librocprof-sys.so.1.7.0` is no longer among `pkg:generic/sqlite`'s source files, and every other change is one `join_before.py` predicted.
- **Goldens:** 0 changes.
