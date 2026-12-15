# Contract: measurement files (spec 1963)

Every number the note uses comes from a file under `measurements/`.

## A local probe (`measurements/<name>.py`, `.sh`)

- **Standard library only.** Run with `python3 -I -B`, or POSIX `sh`.
- **Header comment:**
  - what it measures;
  - its inputs: package, version, SHA-256 or image digest;
  - the exact command line.
- **Output:** written to `measurements/<name>.md` or `.json`. Re-running it on the same inputs reproduces that output (SC-005).

## A census run (CI)

- **Workflow and script:** `census-1963.yml` and `census/fingerprint_records.py`, in `kusari-sandbox/waybill-fixture-therock-sdk`.
- **Recorded in `measurements/census.md`:**
  - the run ID, the fixture repository commit, and the script's SHA-256;
  - each job's inputs, with digests;
  - the derived tables.
- **The script writes one JSON document per job:**

```json
{
  "schema": "census-1963/v1",
  "root": "<name>",
  "inputs": [{ "name": "...", "version": "...", "sha256": "..." }],
  "binaries": [
    {
      "path": "<root-relative>",
      "format": "elf|macho|pe",
      "known_identity": "<purl or null>",
      "known_from": "package|path|banner|null",
      "records": { "<slug>": { "defined": 0, "of": 0 } },
      "discriminators": {
        "soname": "...",
        "symbol_versions": ["..."],
        "build_id": "...",
        "strings": ["..."]
      }
    }
  ]
}
```

- **`records`:** for each of the 29 current records, how many of its symbols the binary defines (never imports: spec 1688), out of how many.
- **`known_identity`:** comes from the binary's owning package, its path, or its own banner. It is never inferred from the symbols under test.
