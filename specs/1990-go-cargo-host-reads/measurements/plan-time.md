# Plan-time measurements (main `fd362827d`, 2026-12-22)

main has not moved since `specify-time.md`; the probe stands as recorded there.

## The census: every committed Go and cargo fixture tree, empty `HOME` against this machine's

`census.sh` (the topmost directory holding a `go.mod`, `Cargo.lock` or `Cargo.toml`; public-corpus trees excluded), main's binary, `--offline`, then `census-diff.py`: **60 trees, 3 change** with this machine's `HOME` (`~/go/pkg/mod` warm, 28 GB). All three are Go:

```text
cbom_go__source empty: edges=2 C104=partial srcs=go-sum-fallback×1 incl=unknown×1
cbom_go__source host: edges=2 C104=complete srcs=module-cache×1 incl=
project_discovery__polyglot_nested_independent empty: edges=6 C104=partial srcs=go-sum-fallback×1 incl=not-needed×1
project_discovery__polyglot_nested_independent host: edges=6 C104=partial srcs=module-cache×1 incl=not-needed×1
split_modes__two_dir_polyglot__services__worker empty: edges=2 C104=partial srcs=go-sum-fallback×1 incl=not-needed×1
split_modes__two_dir_polyglot__services__worker host: edges=2 C104=complete srcs=module-cache×1 incl=not-needed×1
```

Their committed baselines (where a test compares one) were made with a fake `HOME` (`tests/common/normalize.rs::apply_fake_home_env` sets `GOPATH`, `GOMODCACHE` and `CARGO_HOME` to absent directories and `WAYBILL_NO_GO_MOD_WHY=1`), so they hold the empty profile. Predicted: no committed baseline changes, except where a test warms a module cache on purpose (25 test files name `GOMODCACHE`, `go/pkg/mod` or `cache/download`; the full-suite census finds which depend on it).

## The bench fixtures in scope (`891f634`, `benchmark/source-tier`, `--offline`, CycloneDX)

| Fixture | empty `HOME` | this machine's `HOME` | `check.py --pair` |
|---|---|---|---|
| `go-module-medium` (36 `go.mod`) | 103,023 | 103,023 | equal |
| `cargo-workspace-medium` | 89,516 | 89,516 | equal |

Their modules and crates are synthetic (`github.com/kusari-oss/waybill-fixture-go-*`), so no host cache holds them. Predicted: unchanged.

## The harnesses

- **Quality corpus** (`xtask/src/quality/measure.rs`): `HOME`, `GOMODCACHE` and `GOPATH` set to an isolated directory; `--offline`. Predicted: no metric changes on any target.
- **Public corpus** (`tests/corpus_harness_195/harness.rs`): the runner's `HOME`, `--offline`. The committed Go goldens hold the empty-cache profile (`specify-time.md`). Predicted: unchanged.
- **The `go mod why` and `--warm-go-cache` paths**: `WAYBILL_NO_GO_MOD_WHY` is set by the fake-`HOME` helper; `warm_go_cache.rs` is the suite that drives `--warm-go-cache`.
