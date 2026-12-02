# After: spec 1678 measured (T043, T044)

## SC-001 / SC-002: `haskell-security-advisories` with `--nix-eval` (T044)

Run 2026-12-01 on an aarch64-darwin host. The input was the corpus checkout at `4dc0b9b921bd71688388b1cd8486c26fde568b76`, scanned online with
`sbom scan --no-deep-hash --no-deps-dev --no-clearly-defined --root-name haskell-security-advisories --nix-eval --format cyclonedx-json`.

- **Base:** `d1c1380e`. Binary sha256 `2a8b27a7…` (measurements/README.md).
- **Branch:** `6b7c75c5`.

The evaluation tier ran in both arms: `nix-eval-tier` `degraded-reason: null`, evaluated 242 / 243.

| | base | branch |
|---|---|---|
| Hackage components | 248 | 249 |
| versionless | 27 | 0 |
| C170 `compiler-supplied` | 27 | 0 |
| C218 (all `ghc-9.10.3`) | 0 | 24, every one `waybill:sbom-tier = source` |
| `base` | versionless | `4.20.2.0` |
| `process` | versionless | `1.6.26.1` |
| `haddock-library` | versionless | `1.11.0` (nixpkgs; no C218) |
| `file-io` | versionless | `0.1.6` (nixpkgs; no C218) |
| `directory-ospath-streaming` | versionless | `0.2.2` (nixpkgs; no C218) |
| C219 | absent | `{"compilers":{"ghc-9.10.3":"in-table"},"project":"ghc-9.10.3","schema":1,"sets":["haskellPackages"],"source":"nix-eval","system":"aarch64-darwin","table":"2026-11-12"}` |

**SC-001 met:**
- the 24 boot libraries in 9.10.3's row are versioned;
- the 3 union-only packages carry nixpkgs' versions;
- 0 versionless remain, down from 27.

**The one added component:** `atomic-counter@0.1.2.4` (`nixpkgs-component-origin: transitive`), reached through `directory-ospath-streaming@0.2.2 -> atomic-counter@0.1.2.4`.
- `directory-ospath-streaming` leaves the boot set, so milestone 985's walk follows it. This is side effect (2) in `consumers.md`.
- No component changed scope, which rules out side effect (3) here.

osv-scanner 2.7.1, `scan source --offline --download-offline-databases --format json -L <bom>.cdx.json`:

| | base | branch |
|---|---|---|
| findings | 8 (all HSEC) | 9 (all HSEC) |
| added | | `base@4.20.2.0` HSEC-2023-0007 |

**SC-002 met:**
- HSEC-2023-0007 is reported on `base`.
- No HSEC advisory is reported on any boot library whose range excludes its emitted version. HSEC-2024-0006 (`base` 4.15.0.0 only) is not reported.
- The other 8 findings are identical in both arms.

## SC-004 / FR-010: regenerated goldens against the prediction (T042, T043)

The `public-corpus.yml` dispatch with `regen_goldens=true` is run 46789887419. Its log line `scanned commit: fa8048186a167b844814dcf2e7959791048e1251` is this branch's head; run 46786384112, the first dispatch, failed I9 (see `mutations.md`).

The artifact `corpus-goldens-regen` holds 28 targets × 3 formats, every file present.
- Compared byte for byte with the committed goldens, **21 files differ**: 7 targets × 3 formats, exactly the targets `probe-before.md` predicted to change.
- **63 are identical, including all five `nix-closure-*` targets (FR-010).** `haskell-aeson` and both `hpack-ogmios` targets are also identical, as predicted.

`golden_diff.py` (output in `golden-diff.txt`) compares the CycloneDX goldens against `probe-before.md`'s predictions:
- 269 component changes and 7 C219 values. Each matches a predicted line, value included.
- **0 mismatches, 0 misses.**

Changes outside the probe's prediction, each explained:

| Target | Change | Cause |
|---|---|---|
| hpack-hs-opentelemetry (×2) | C174 `unresolved.offline` 85 → 70 | The 15 boot libraries the Stack pass versioned are no longer left for the (offline-degraded) nixpkgs pass. 85 − 15 = 70. |
| hpack-hs-opentelemetry (×2), hpack-lootbox (×2) | C202 `scope-exemptions` absent → `{"compiler-supplied":15}` / `{"compiler-supplied":8}` | Milestone 1276's exemption now covers the Stack pass's boot libraries (the I9 fix). The counts equal the boot libraries versioned (15 and 8). |
| same | `scope: excluded` withdrawn on `deepseq` and `unix` (hs-opentelemetry), `exceptions` (lootbox) | Exactly the components run 46786384112's I9 failure named: boot libraries whose only declaration is a test suite. |
| same | dependency entries: 67 (hs-opentelemetry), 20 (lootbox) refs changed, entry counts unchanged | Edges into the renamed purls (`base` → `base@4.20.2.0`, …), rewritten by `apply_renames` (#980). |

For the three Nix-only targets (`haskell-security-advisories`, `haskell-language-server`, `hpack-hs-temporal-sdk`), the only change is C219 `{"reason":"not-requested",…}`. The corpus scans `--offline` without `--nix-eval` (research R10), and their dependency entries are unchanged.
