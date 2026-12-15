# Contract: `sbom scan --cbom`

- `--cbom` (environment `WAYBILL_CBOM`, boolish): adds the cryptographic inventory. The `go_crypto` cataloger runs; the Go-binary reader also reads function tables.
- Without it: `go_crypto` is kept out (as `--nix-closure` keeps `nix_closure` out), and every output is byte-identical to a build without this feature.
- `--catalogers=-go_crypto` with `--cbom` deselects it (spec 1703); without `--cbom`, naming `go_crypto` in `--catalogers` is refused as kept out, as for other kept-out catalogers.
- Not with `--no-package-db` (no cataloger runs): refused with a message, as `--import-catalogers` is.
- `waybill catalogers list` shows `go_crypto` and that `--cbom` enables it.
