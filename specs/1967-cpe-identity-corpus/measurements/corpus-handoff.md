# Handoff to the identity corpus: `cpe/` (spec 1967, #1667)

For the corpus session (kusari-sandbox/waybill-fingerprints). waybill reads a new top-level directory, `cpe/`, holding the curated CPE pairs that `waybill-cli/src/generate/cpe_table.toml` holds today. This repository owns the format and the reader. The corpus owns the data, its evidence and its checks.

## What to commit

1. **`cpe/`**: generate it with the converter, which copies every row exactly, with no hand edits:

   ```sh
   # in a waybill checkout at f7772d3b or later, Python 3.11+ (tomllib)
   python3 -I -B specs/1967-cpe-identity-corpus/measurements/toml_to_cpe.py <out> --evidence-prefix measurements/cpe
   ```

   It writes `<out>/cpe/index.json` and 84 `<out>/cpe/<slug>.json` (99 pairs), plus `<out>/evidence.tsv`. The same files are in waybill's branch at `waybill-cli/src/scan_fs/binary/identity/snapshot/cpe/`.

   The format is `specs/1967-cpe-identity-corpus/contracts/cpe-data.md`:
   - `index.json` `{"version": 1, "entries": [{"slug", "path"}]}`, sorted by slug;
   - each entry `{"slug", "pairs": [{"vendor", "product", "dictionary_entries", "observed", "dictionary_evidence", "title_evidence"}]}`, primary pair first;
   - unknown fields refused; every field required.

2. **The evidence:** the 9 files the pairs cite. Copy each from waybill at `f7772d3b` to its corpus path (`evidence.tsv`):

   | waybill path | corpus path |
   |---|---|
   | `specs/1283-nix-allow-ifd/measurements/cpe/nvd-titles.txt` | `measurements/cpe/1283-nix-allow-ifd/nvd-titles.txt` |
   | `specs/1375-generic-cpe-table/measurements/nvd-titles-2026-11-12.txt` | `measurements/cpe/1375-generic-cpe-table/nvd-titles-2026-11-12.txt` |
   | `specs/1375-generic-cpe-table/measurements/nvd-titles-existing.txt` | `measurements/cpe/1375-generic-cpe-table/nvd-titles-existing.txt` |
   | `specs/1375-generic-cpe-table/measurements/nvd-titles.txt` | `measurements/cpe/1375-generic-cpe-table/nvd-titles.txt` |
   | `specs/1375-generic-cpe-table/measurements/nvd-vendor-cves-2026-11-13.tsv` | `measurements/cpe/1375-generic-cpe-table/nvd-vendor-cves-2026-11-13.tsv` |
   | `specs/1395-nix-python-cpe/measurements/nvd-titles.txt` | `measurements/cpe/1395-nix-python-cpe/nvd-titles.txt` |
   | `specs/1644-bare-version-anchors/measurements/nvd-titles-2026-11-22.txt` | `measurements/cpe/1644-bare-version-anchors/nvd-titles-2026-11-22.txt` |
   | `specs/1644-bare-version-anchors/measurements/nvd-vendor-cves-2026-11-22.tsv` | `measurements/cpe/1644-bare-version-anchors/nvd-vendor-cves-2026-11-22.tsv` |
   | `specs/nix-curated-cpe-gaps/measurements/nvd-titles.txt` | `measurements/cpe/nix-curated-cpe-gaps/nvd-titles.txt` |

   The per-directory level is needed: three source directories each hold an `nvd-titles.txt`. If the corpus prefers another layout, rerun the converter with its `--evidence-prefix`, or say which layout and I will change the converter.

3. **`scripts/probe-cpe-dictionary.sh`** from waybill, pointed at `cpe/` instead of the TOML. Its header cites another tool's issues as the history of the failure it prevents; keep the rule, drop that history, since the corpus is public and makes no tool comparisons.

4. **Schemas:** `schema/cpe-index.v1.json` and `schema/cpe-entry.v1.json`, matching the contract.

## Checks that move to the corpus's CI

These are waybill unit tests today, and waybill removes them once it pins the data. Each reads the rows and the evidence files, which will live in the corpus:

| waybill test (`generate/cpe.rs`) | What it checks |
|---|---|
| `mappings_alphabetically_sorted`, `m1375_no_duplicate_slug` | rows sorted by slug, no slug twice |
| `mappings_all_emit_valid_cpe23` | every pair forms a valid CPE 2.3 name |
| `every_table_pair_exists_in_the_nvd_dictionary` | every pair probed, `dictionary_entries` > 0 |
| `m1491_every_evidence_path_exists` | every cited evidence file exists |
| `m1491_every_count_matches_its_evidence` | each `dictionary_entries` equals the count in its `dictionary_evidence` file |
| `m1491_shared_pairs_agree` | a pair in two rows carries the same evidence |
| `m1375_every_product_has_a_committed_title_query` | each product has a `=== <product> (` title query in its `title_evidence` |
| `m1375_the_vendor_is_nvds_not_the_component_name` | the vendors measured to differ from the name stay NVD's |
| `m1491_the_table_carries_no_vulnerability_data` | the data holds identifiers and evidence only |

waybill keeps, against its embedded snapshot:
- the decode rules;
- every curated library has a row or is on the omission list (BoringSSL: no release version);
- the rejected names below get no CPE;
- every lookup and version-rule test.

## Names deliberately without a row

From `generate/cpe.rs` (milestone 1375, #1381, and `specs/nix-curated-cpe-gaps/`). Each is in NVD's dictionary, and each would assert software that is not present. Record them, with these reasons, where a contributor adding a row will see them:
- **`ninja`**: 126 entries across three vendors, all other products (a Java web framework, an ITRS product, a WordPress plugin). The build tool is not in NVD.
- **`cmake`**: one vendor, `cmake_project`, whose title is a Node.js package. `kitware:cmake` returns 0.
- **`libxcrypt`**: one entry under `elektrobit`, an automotive vendor. It may be upstream coverage filed under a downstream vendor, or a vendored copy; a wrong vendor matches nothing, so it is rejected in the conservative direction.
- **`warp`**: in the measured closures, Haskell's WAI web server. NVD's only `warp` is `cloudflare:warp`, Cloudflare WARP for Windows.
- **`cmark-gfm`**: in the measured closures, the Hackage binding at `0.2.6`. NVD's `github:cmark-gfm` is GitHub's C library, versioned `0.29.0.gfm.N`; a row cannot tell the two apart by name.

## What waybill does with it

- **Lookup:** a `pkg:generic` component's CPE comes from the first of:
  1. its own name, when `cpe/` has that slug;
  2. the one library whose `libraries/` or `symbols/` names list its name.

  A name two libraries list gives none. Keep one property in the data: no name is one library's slug and another library's name. waybill tests it on every snapshot.
- **Older commits:** a corpus commit with no `cpe/` is refused by `--corpus-rev` and `waybill corpus update`. Once the data merges, waybill pins the merge commit and names it in that refusal.
- **Released waybills:** the nightlies since 2026-12-15 read only `libraries/` and `symbols/`, so a new directory leaves them working. Nothing may be added to `libraries/` or `symbols/` entries.

## Order

1. The corpus opens a PR with the four items above.
2. I compare its `cpe/` with waybill's branch (`scripts/check-identity-snapshot.sh --against <checkout>`), byte for byte or by the agreed evidence layout. I also re-run the rows-equal test and the slug-and-name check against its names.
3. After the merge, waybill pins the commit and removes `cpe_table.toml`.
4. Rows for the 12 corpus libraries without one (libblkid, libcap, libdrm, libdw, libelf, libmount, libnl, libva, mpfr, numactl, zstd; BoringSSL deliberately none) are corpus data PRs after that, each probed first.
