# Corpus (local), quality and cost, on the uncommitted head against `main` (`9c6ea86`)

Measured twice: first with a walk of the pass's own, then (D8) with the files collected in the shared walk. Both gave the same documents: the quality comparison's output is byte-identical between the two, and the local corpus diff names the same goldens. The figures below are the shared walk's.

## Corpus, local

`scripts/corpus-diff-local.sh origin/main` (exit 1, its code for "goldens differ"; head and base each fail the same 7 targets locally, `38 passed; 7 failed`: the 6 NOT COVERED and `nix-closure-moat`, whose golden is Linux-only): the goldens that differ are `hpack-ogmios` and `hpack-ogmios-no-generated-cabal`, all three formats each, as predicted. In each:
- C348 lists `clients/TypeScript/docker-compose.yml` and `docker-compose.yml` (`compose`);
- C105 gains `; inputs-without-reader: compose`;
- the root's own `compositions[]` record goes from `complete` to `incomplete`;
- components and `dependencies` are unchanged.

NOT COVERED here (CI checks them): `hpack-hs-opentelemetry` and `-no-generated-cabal` (predicted to change the same way), `hpack-hs-temporal-sdk` and three nix closures (predicted unchanged).

## Quality

All 18 targets, scanned with `main`'s release binary and the head's, as `xtask quality` scans them (`--offline`, `--root-name`, `--root-version`, an isolated `HOME`/`GOPATH`/`GOMODCACHE`), whole CycloneDX documents compared with `serialNumber` and timestamp removed (`quality.sh`).

- **11 are identical**, as predicted.
- **7 differ**, the predicted 7, in C104/C105, C255 or C348 and `compositions[]` only. Components and `dependencies` are identical in all 18.

| Target | C348 | C255 `directory-skipped` | Prediction |
|---|---|---|---|
| `cpp-mongo` | 9: `python-setuptools` 6, `compose` 2, `autotools` 1 | 42: cmake 25, bazel 11, pip 2, cargo, conan, gem, swift | kinds and codes right; **counts wrong**, see below |
| `gradle-apache-solr` | `compose` 1 | — | as predicted |
| `pants-backend-ai` | `compose` 2, `python-setuptools` 1 | — | as predicted |
| `python-ansible` | `python-setuptools` 1 (`test/integration/targets/pip/files/setup.py`) | — | as predicted |
| `python-pytorch` | `python-setuptools` 11 | — | as predicted (11 of 13; not the root shim) |
| `ruby-rails` | `compose` 2 (both `.devcontainer/`) | — | as predicted |
| `uv-meilisearch-python` | `python-setuptools` 1 | — | as predicted (the `Pipfile` has its lock) |

**Where the prediction was wrong (cpp-mongo):** 29 skipped files were predicted, 42 are listed. The census name list was narrower than the reader table: it did not search for `MODULE.bazel`, `conanfile.*`, `Package.swift` and others the table holds. Predicted: one compose file and autotools only under the skipped `dist/` directories. Found: two compose files (`wiredtiger/tools/antithesis/docker-compose.yaml` too) and a `configure.in` under `boost/libs/config/tools`, outside them. The census line holding them was cut at 300 characters when I read it. Every listed file was checked against the tree by name: each is a regular file at that path.

## Cost

Release binaries, `--offline`, alternating base and head, 3 runs each (`timing/times.txt`):

| Target | base min / median / max | head min / median / max |
|---|---|---|
| `go-kubernetes` | 14.03 / 14.17 / 14.21 s | 13.97 / 14.18 / 14.23 s |
| `cpp-mongo` | 4.98 / 5.16 / 8.94 s | 4.75 / 4.94 / 4.95 s |

No difference beyond run-to-run noise. The separate walk had cost 1.2–1.5% (medians 14.26 → 14.48 s, 4.95 → 5.01 s). The bench fixtures were not run locally; they are far smaller trees than these two.
