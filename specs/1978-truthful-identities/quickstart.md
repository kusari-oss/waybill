# Quickstart: checking truthful identities (spec 1978)

Run from the repository root with the debug binary (`cargo build -p waybill --bins`).

## The issue fixtures

`waybill-cli/tests/truthful_identities.rs` builds each in a temporary directory:

```sh
cargo nextest run -p waybill --test truthful_identities --no-fail-fast --color never
```

Each user story is one module:
- **`us1_`:** pip lines;
- **`us2_`:** JavaScript non-registry dependencies, from the committed lockfiles the four tools wrote;
- **`us3_`:** Gradle variables and one-line blocks;
- **`us4_`:** templates, one per reader;
- **`us5_`:** Dart SDK and git.

## Real trees, before and after

```sh
M=specs/1978-truthful-identities/measurements
$M/real_trees.sh target/debug/waybill <trees-dir> <out-dir>        # trees fetched as research R0 lists
$M/js_lockfiles_probe.sh target/debug/waybill <out-dir>            # needs npm, yarn, pnpm, bun; network
python3 -I -B $M/count_defects.py <out-dir>/*.cdx.json
```

Expected after (SC-001, SC-002):
- **Every defect count is 0.**
- **OctoPrint:** no `pkg:pypi/unknown`, and no self-edge.
- **The Android repository:** the 13 `$variable` versions become the literal versions its build files define.
- **tauri and wasm-pack-template:**
  - no placeholder component, and their subject is not a placeholder;
  - C342 lists the template files.

## Committed documents

```sh
python3 -I -B specs/1978-truthful-identities/measurements/check.py
```

It compares every committed document against the base commit. It allows exactly the predicted change (R9). In `declared_url_credentials/ctl-golden`, two components may change: the `waybill-fixture-cred` pip component (purl, version, supplier, download location) and the Dart git package (purl). Its controls must fail.

## Credentials

```sh
cargo nextest run -p waybill --test declared_url_credentials --no-fail-fast --color never
```

The new cases put credentials in a pip VCS URL, a pip archive URL and an npm git URL. The test fails if any credential text reaches any field.

## Quality corpus (before the PR)

```sh
gh workflow run quality-corpus.yml --ref 1978-truthful-identities -f branch=1978-truthful-identities
```

Expected: all 18 targets inside their bands (R9).
