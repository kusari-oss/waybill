# T025: the local corpus diff

`scripts/corpus-diff-local.sh fd362827d`, 2026-12-22, macOS (arm64), this machine's warm `~/go/pkg/mod` (28 GB) and `~/.cargo`. Exit 1 (goldens differ).

**Goldens that differ, head against base:** 9 files, the three Go targets the prediction named, in all three formats: `go-cobra`, `go-opentelemetry` and `pants-example-golang`. Nothing else.

| Target | Run | C104 | C108 edge sources | Build inclusion | Edges | C345 |
|---|---|---|---|---|---|---|
| `go-cobra` | base | complete | `module-cache` 6 | `not-needed` 1 | 8 | 0 |
| | head | partial | `go-sum-fallback` 6 | `unknown` 6 | 6 | 0 |
| | committed golden | partial | `go-sum-fallback` 6 | `unknown` 6 | 6 | 0 |
| `go-opentelemetry` | base | partial | `module-cache` 298, `go-sum-fallback` 4 | `not-needed` 38 | 1,559 | 0 |
| | head | partial | `go-sum-fallback` 302 | `unknown` 297 | 281 | 0 |
| | committed golden | partial | `go-sum-fallback` 302 | `unknown` 297 | 281 | 0 |
| `pants-example-golang` | base | complete | `module-cache` 2 | — | 4 | 0 |
| | head | partial | `go-sum-fallback` 2 | `unknown` 2 | 4 | 0 |
| | committed golden | partial | `go-sum-fallback` 2 | `unknown` 2 | 4 | 0 |

- **Whole documents, head against the committed (Linux CI) goldens,** `check.py --pair`: **equal** for all three targets in all three formats. On base this machine could not reproduce them; its warm cache made them `complete`. CI's corpus is therefore predicted unchanged; the regeneration (T028) is the check.
- **NOT COVERED** (could not scan here; CI checks them): `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`. None is a Go or cargo target scanned online.
- **`FAILED` test sets:** none in either log (`head.log`, `base.log`).
