# Corpus census (spec 1683, FR-001c)

**Date:** 2026-12-03.
**Probe:** `../containers.py` (run as `python3 -I -B containers.py <tree> <out.json>`).

## How each file was produced

**`<target>.json`:** the probe over the public-corpus target's tree at the commit pinned in `waybill-cli/tests/corpus_harness_195/manifest.rs`. The trees came from two places:
- 17 trees from the local corpus cache (`~/.cache/waybill/corpus/<source-id>/<pin>/`);
- 7 trees cloned at their pins into a scratch directory, with `.git` removed before the census: the trees of `nix-closure-slack-web`, `nix-closure-openai`, `nix-closure-slacklinker`, `nix-closure-shellcheck`, `hpack-hs-opentelemetry`, `hpack-hs-temporal-sdk` and `hpack-ogmios`.

The three `-no-generated-cabal` targets share their twin's tree, so they have no file of their own.

**`image-postgres16.json`:** the probe over the root filesystem of `docker.io/library/postgres` at the pinned digest `sha256:4c9405bdf36a7a96c5637acec4b39545681f0d2154a7b1e622890607aad6bf56` (`linux/amd64`), exported with `docker create` + `docker export`, `dev/*` excluded.

**Ownership:** split by the paths listed in the image's `var/lib/dpkg/info/*.list` files.
- 453 records: gzip single files, all dpkg-owned (excluded by spec Edge Cases).
- 1 record: `var/log/apt/eipp.log.xz`, an xz stream that no package owns.

## Prediction (research R2)

**Corpus (28 targets, 84 golden files):**

| Target | Archives by magic, outside skipped and OS-owned paths | Predicted change |
|---|---|---|
| `hpack-ogmios`, `hpack-ogmios-no-generated-cabal` | `clients/TypeScript/docs/ogmios-typedoc-theme.tar.gz`: a gzip tar of 32 css/js/png/hbs members | +1 archive component (role `Archive`, C10 `archive`, orphan reason `unowned-archive`), opened, so no C252. No member component is predicted, since no reader or binary magic matches those members. The `generic` composition record gains the archive's ref. 6 golden files. |
| `image-postgres16` | 453 gzip single files, all dpkg-owned (excluded); `var/log/apt/eipp.log.xz`, owned by no package | +1 archive component for the xz stream; C252 `[{compression: xz, format: stream, path: var/log/apt/eipp.log.xz, reason: unsupported-compression}]`; both `complete` `assemblies` records (142 and 3 refs) become `incomplete`, and the E1 annotation's `complete_ecosystems` loses them (R6). 3 golden files. |
| `rust-ripgrep` | 5 compressed single files (`bz2`, `gz`, `lz4`, `xz`, `zst`), all under `tests/data/` | none (test-input directory) |
| the other 23 targets | none | none: byte-identical |
