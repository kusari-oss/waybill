# Quickstart: reproduce spec 1963's measurements

## Local (macOS)

```sh
# Homebrew's Mach-O libraries against the 29 records
python3 -I -B specs/1963-fingerprint-record-model/measurements/homebrew_overlap.py

# version ranges from the libraries' own ledgers
python3 -I -B specs/1963-fingerprint-record-model/measurements/ledgers.py
```

Each probe's header names its inputs. Its output file holds the numbers the note cites.

## CI (the TheRock fixture repository)

```sh
gh workflow run census-1963 --repo kusari-sandbox/waybill-fixture-therock-sdk
gh run list --repo kusari-sandbox/waybill-fixture-therock-sdk --workflow census-1963 --limit 1
```

The run's artifacts are the per-job JSON documents. `measurements/census.md` records:
- the run ID;
- the fixture repository's commit;
- the census script's SHA-256;
- the tables derived from the documents.

## Reading the result

`design.md`. Each table row names the file and run behind it.
