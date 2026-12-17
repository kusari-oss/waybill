# Spec 1971 measurements on the branch

Branch `1971-cargo-source-identity` over main `5db72c430`, waybill debug build.

## Committed documents (T023)

Each suite in `predicted_documents.txt` was regenerated with its variable, one at a time.

- **Changed files** (`git status --short -- waybill-cli/tests/fixtures`): 65.
  - All 64 predicted non-corpus documents changed.
  - One unpredicted file changed: `pre_join_passes/operator-inputs-valid.log.txt`. Its INFO lines count what the predicted change removed: `source-provenance references emitted total_references=1 by_kind=website=1` became `0`, and the SPDX 3 graph has one element fewer (40 → 39), the `crates.io` Organization nothing now supplies.
- **`check_docs.py`, base (main's copy) against branch:** 64 of 64 agree.
- **First run, 60 of 64:** the four disagreements were the script's, each fixed before the run above:
  - it decoded `vcs_url` with form decoding (`+` became a space);
  - it renamed exact strings only, missing nested `bom-ref`s (`<url>#<parent>`);
  - its SPDX 3 document-id mask needed a trailing `/`, which the document's own id lacks.
- **Controls after the fixes**, each reported:
  - an unchanged base against itself (`cataloger_errors/good.cdx.json`, `binary_tier_cataloger/rust-binary.spdx3.json`);
  - a crates.io crate's reference dropped;
  - a component's version changed.

  Documents with nothing to predict (`golden/*/npm.*`) give 0 differences.

## caliptra-sw (T024, SC-001, SC-002)

Online, empty `WAYBILL_DEPS_DEV_CACHE_DIR`. `check_caliptra.py main.cdx.json branch.cdx.json`:

- `88 predicted components, 550 crates.io crates at main, 0 changed, 0 findings`.
  - All 19 git crates name their lockfile commit in `vcs_url`, with one `vcs` reference of that value.
  - None of the 88 has a crates.io reference, supplier, licence, deps.dev match or `documentation` reference.
  - Each carries C191 `not-queried:source-not-indexed`.
  - The 550 crates.io crates are byte-identical to main's.
- **Control,** main's document against itself: 316 findings.
- **deps.dev:** `attempted=642 network_lookups=642` (main: 730; predicted 642). The cache directory holds 642 entries (main: 730).
- **Edges:** 2,613, as at main. Components: 810 top-level, as at main. The 19 git crates are renamed and nothing else is added or lost.

## A Cargo.lock and its cargo-auditable binary (T024, SC-003)

`auditable_tree.sh`'s tree, scanned `--offline` with CycloneDX and SPDX 2.3:

| Package URL | CycloneDX `bom-ref` | C1 / C272 | References |
|---|---|---|---|
| `pkg:cargo/anyhow@1.0.102` | `pkg:cargo/anyhow@1.0.102` | | distribution, website |
| `pkg:cargo/anyhow@1.0.102` | `…#pkg:generic/waybill-fixture-app?file-sha256=…` (nested in the binary) | | distribution, website |
| `pkg:cargo/waybill-fixture-app@0.1.0?source=local` | `…#pkg:generic/waybill-fixture-app?file-sha256=…` | C272 `local` | none |
| `pkg:cargo/waybill-fixture-app@0.1.0` | `pkg:cargo/waybill-fixture-app@0.1.0` | C1 `workspace` | none |

- **SPDX 2.3:** one package each for `pkg:cargo/anyhow@1.0.102`, `…waybill-fixture-app@0.1.0` and `…?source=local`.
- **Before** (`auditable_tree_before.tsv`):
  - `anyhow` had two package URLs, the second `?source=crates.io`;
  - the local crate had a crates.io `distribution` and `website`;
  - the workspace crate had a `website`.
- **What one identity means:** a crate the binary records is the lockfile's package, and CycloneDX nests a copy of it under the binary, the containment model every binary's contents use (bom-ref `<url>#<parent>`). Merging them into one CycloneDX component was never possible: the deduplicator keys on the container, so a binary's crate is always its own copy (research R13).

## This repository's own Cargo.lock (T024)

The lockfile alone in an empty directory, `--offline`:
- **The git crate:** `sigstore 0.11.0` (`source = "git+https://github.com/kusari-sandbox/sigstore-rs.git?tag=v0.11.0-waybill-3#b6d9765…"`) is `pkg:cargo/sigstore@0.11.0?vcs_url=git+https://github.com/kusari-sandbox/sigstore-rs.git%40b6d9765d7c0a367a4ee8637d36c3c6652e33c971`, with that `vcs` reference and no supplier or crates.io reference. crates.io publishes a `sigstore` 0.11.0, so at main this fork carried the upstream crate's identity.
- **Its crates.io neighbours** (`sigstore_protobuf_specs`, `sigstore-protobuf-specs-derive`) keep their crates.io references and their supplier from the registry cache.
