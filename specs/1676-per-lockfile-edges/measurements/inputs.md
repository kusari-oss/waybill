# Inputs (T001)

Recorded 2026-12-01. The public corpus (`waybill-cli/tests/corpus_harness_195/manifest.rs`) has 29 targets. `image-postgres16` is a container image with no repository, so it has no lockfiles to survey and is out of scope. The other 28 cover **22 distinct repositories**: every `-no-generated-cabal` twin shares its sibling's.

Each repository was taken at its manifest pin:

- **Corpus cache** (`~/.cache/waybill/corpus/<source-id>/<pin>/repo`): go-opentelemetry, nix-closure-moat, maven-guice, the six pants targets, haskell-aeson, haskell-security-advisories, haskell-language-server, hpack-lootbox.
- **Fetched** (`git init`, `git fetch --depth 1 <url> <pin>`, `git checkout FETCH_HEAD`, in a fresh scratch directory): the other closure targets, hpack-hs-opentelemetry, hpack-hs-temporal-sdk, hpack-ogmios.

Four targets pin an annotated release tag: go-cobra (v1.9.1), rust-ripgrep (14.1.1), npm-express (5.1.0) and python-flask (3.1.2). Their manifest `hex` is the tag object, and `git rev-parse <pin>^{commit}` equals the checked-out `HEAD` in all four. Cached clones carry an untracked `emitted/` directory of harness output, which the probe skips.

## Lockfiles per repository, by name (T001/T002)

| repository | lockfiles (ecosystem: count) |
|---|---|
| go-opentelemetry | golang 29 (`go.sum`) |
| hpack-hs-opentelemetry | hackage 2 (pins); nix 1 |
| hpack-ogmios | npm 2 (`clients/TypeScript/yarn.lock`, `server/dashboard/yarn.lock`, both v1) |
| pants-clojure-polyglot | pants 2 (resolve lockfiles) |
| hpack-hs-temporal-sdk | cargo 1; nix 1 |
| go-cobra, pants-example-golang | golang 1 |
| rust-ripgrep | cargo 1 |
| npm-express, pants-example-javascript | npm 1 |
| python-flask | pypi 1 |
| others | none, or `flake.lock` only |

Only the first four have more than one lockfile of an ecosystem, so only they can show #1761's shape.
