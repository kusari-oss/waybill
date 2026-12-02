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
