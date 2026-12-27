# Predictions: spec 2018

Written before the goldens were regenerated or the gate was run, from the code change and `base.txt`.

## Committed test goldens

- **428 committed files** carry `"vulnerabilities": []` as their last top-level key, all written `,\n  "vulnerabilities": []`. (The census first said 440: it walked the working tree, and 12 were git-ignored `*.actual.json` leftovers.) Each loses exactly that, and nothing else changes: none of their scans makes a statement, so no sidecar, no reference, no C193.
- **Every golden test over those files fails before the edit and passes after it,** with no other difference.
- **The 2 vendored CycloneDX schemas** are not goldens and are unchanged.

## Public corpus (CI regeneration run)

- **The 5 Nix-closure targets** (`nix-closure-moat`, `-openai`, `-shellcheck`, `-slack-web`, `-slacklinker`):
  - `cdx.json` loses `vulnerabilities` (15, 22, 15, 18, 21 entries on main) and gains one `externalReferences[]` entry, `exploitability-statement`, `url` `nix-closure-<t>.openvex.json`, hash masked;
  - `spdx-2.3.json` and `spdx-3.json` are unchanged;
  - each gains `openvex.json`, whose statement count equals main's CycloneDX entry count for the target: one entry per statement on main, a backport's per (component, CVE), a declaration's per statement with its subcomponents as properties.
- **Every other target's `cdx.json`** loses `"vulnerabilities": []` only. Its SPDX goldens are unchanged, and it gains no `openvex.json`.
- **The harness change** makes the dispatched run include the Nix-closure targets (`public-corpus.yml:137`).

## `make verify-local`

- **near-tests, gate:** PASS after the goldens are edited.
- **corpus-diff (local):** DIFFERS. Each target this Mac covers differs in `cdx.json` by the key's removal only; the Nix-closure targets are NOT COVERED here.
- **fixtures:** DIFFERS. The fixture directories whose scans write CycloneDX differ by the key only.
- **quality-diff:** DIFFERS on every target, by the key only.
- **bands:** no band measures `vulnerabilities`, so none moves; `UNMEASURED` on this Mac (#2197).

## Not predicted to change

- SPDX 2.3 and SPDX 3 output of any scan.
- The sidecar's content for any scan (SC-002's control measures it against main's CycloneDX claims).
- C193 and C220 values.
