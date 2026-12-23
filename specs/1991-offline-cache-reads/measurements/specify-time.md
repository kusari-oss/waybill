# Specify time (2026-12-22, main `924b71e41`, macOS arm64)

## waybill's own caches (#2132)

`cache-probe.sh <waybill> <out>`. Each arm runs `--offline` on a cached corpus clone, with every cache variable (`WAYBILL_STACK_SNAPSHOT_CACHE`, `WAYBILL_NIXPKGS_CACHE`, `WAYBILL_DEPS_DEV_CACHE_DIR`, `WAYBILL_IDENTITY_CACHE_DIR`) pinned to an empty directory except the one under test. `HOME` is an empty directory and Hackage is unreachable (`WAYBILL_HACKAGE_URL=http://127.0.0.1:9`). Each arm runs cold twice, then warm. Whole documents are compared with `specs/1990-go-cargo-host-reads/measurements/check.py --pair`, in all three formats; `cdxdiff.py` summarises the CycloneDX differences.

| Arm | Control (cold vs cold) | Cold vs warm | Warm changes |
|---|---|---|---|
| Stack, `serokell/lootbox` (pins `fe8926…`, held by `corpus-stack-snapshots`) | equal ×3 | DIFFERS ×3 | 8 components removed, 8 added, 20 dependency lists; `waybill:ghc-boot-libraries` from `{"reason":"offline",…}` to `{"compilers":{"ghc-9.0.2":"in-table"},"evidence":"stack.yaml.lock",…}`; `waybill:compiler-advisory-identity` added (`ghc-9.0.2`) |
| nixpkgs, `MercuryTechnologies/moat` (flake pins `a799d3e…`, held by `corpus-nixpkgs`) | equal ×3 | DIFFERS ×3 | 44 components added, 12 removed, 57 dependency lists; on 7: `waybill:haskell-version-unresolved-reason` from `offline` to `compiler-supplied`, and `waybill:nixpkgs-component-origin` and `waybill:nixpkgs-candidate-compilers` added; `waybill:cpe-coverage` changes |
| nixpkgs, `MercuryTechnologies/slack-web` (pins `5ae3b07…`, held) | equal ×3 | equal ×3 | — |
| nixpkgs, `haskell/aeson` | equal ×3 | equal ×3 | — (its scan logs nothing of Nix or Haskell package sets: a vacuous arm, replaced by the two above) |
| deps.dev, `expressjs/express` (cache from one online scan: 369 files) | equal ×3 | DIFFERS ×3 | `waybill:deps-dev-match` 369, `externalReferences` 369, `licenses` 1, `waybill:license-source` 1 |
| deps.dev, `pallets/flask` (108 files) | equal ×3 | DIFFERS ×3 | `deps-dev-match` 105, `externalReferences` 101, `licenses` 79, `license-source` 79 |
| deps.dev, `spf13/cobra` (8 files) | equal ×3 | DIFFERS ×3 | `deps-dev-match` 7, `licenses` 6, `license-source` 6, `externalReferences` 4; the root's `waybill:licence-disagreement` added |
| identity corpus, a directory holding the waybill binary (`waybill corpus update`: "8b2d1c370e4f is current") | equal ×3 | equal ×3 | — (the cache held the embedded commit) |

None of the deps.dev differences records that the answer came from a cache, or its age.

**Found in clarify (2026-12-22 23:58 UTC):** each deps.dev cache entry stores `fetched_at` and `max_age_secs`, which is deps.dev's `Cache-Control: max-age`, 3600 s. `deps_dev_disk_cache.rs::get` treats an entry at or past it as a miss. The deps.dev arms above ran minutes after their online warm-up. Rescanned with the same caches 62 minutes later (cobra's 8 entries, all 3,712 s old), `cobra` and `flask` `--offline` are **equal** to their cold documents. The first cobra rescan differed only because it dropped `go` from `PATH`: a second variable, which changes C196. So the host dependence lasts one hour after an online scan by default, or as long as `--enrich-cache-max-age` set when the entries were written.

## Go's build cache and telemetry (#2141)

`go-opentelemetry`, `--offline`, `GOTELEMETRY=off`, `GOCACHE` primed once and then reused ("warm"), against a fresh empty `GOCACHE` per run ("fresh"), interleaved (`gocache-times.txt`):

| | Run 1 | Run 2 | Run 3 | Median |
|---|---|---|---|---|
| fresh (s) | 1.74 | 1.67 | 1.72 | 1.72 |
| warm (s) | 1.33 | 1.26 | 1.37 | 1.33 |

Documents: fresh equal to warm (`check.py --pair`). The build cache holds 1,369 files after one scan. `go-cobra` runs no `go` child offline: 0 build-cache files, 0.12–0.13 s either way.

A scan of spec 1990's probe tree with an empty `HOME`:
- **head of spec 1990:** leaves 62 files under `HOME`. 59 are in `Library/Caches/go-build`, plus `Library/Application Support/go/telemetry/local/` (`upload.token`, a `.count` file, `weekends`).
- **its base `fd362827d`:** leaves 63, with `go/pkg/mod` too.

## Test hygiene (#2140)

Measured during spec 1990 (T011): 313 empty `waybill-scratch-*` directories in `$TMPDIR` before one full `cargo nextest run --workspace`, 29 more after it, 13 of which hold a module cache (up to 252 KB). Real scans (offline, online, `--warm-go-cache`) left none.

## The harnesses (read from the code)

- **`waybill-cli/tests/corpus_harness_195/harness.rs`** sets `WAYBILL_NIXPKGS_CACHE` and `WAYBILL_STACK_SNAPSHOT_CACHE` to corpus-owned caches, which `cache.rs` hydrates before the scan "so the offline scan reads what an online one would".
- **`.cargo/config.toml`** sets `WAYBILL_DEPS_DEV_NO_CACHE=1` and `WAYBILL_IDENTITY_CACHE_DIR=target/identity-cache` for every test, the corpus included.
- **`xtask/src/quality/measure.rs`** sets `HOME`, `GOMODCACHE` and `GOPATH` to an isolated directory.
- **Workflows:** no `actions/cache` step restores waybill's caches. `public-corpus.yml` and `quality-corpus.yml` cache Rust builds only (`shared-key`).
