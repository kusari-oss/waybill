# Quickstart: Go and cargo host reads

```sh
S=<scratch dir>
bash specs/1990-go-cargo-host-reads/measurements/go-host-probe.sh target/debug/waybill "$S/head"
```

The probe needs `go` on PATH and no network.

## US1 and US2: without the flag

Every directory row gives the `cold` row's values, and so do the online rows (`online-cold`): C104 `partial`, every module `go-sum-fallback`, `unused` `unknown`. The rows are `cold`, `cold-no-go`, `warm-home`, `warm-gomodcache`, `warm-gopath` and `warm-home-no-go`. Both image rows give the `image-cold` values.

`check.py --pair` of `cold` against each warm row, in all three formats: equal, no notes.

## US4: with the flag

Rerun with `--go-host-cache` added to each scan; the probe gains these rows at implement time.
- **`warm-home`, `warm-gomodcache` and `warm-gopath`:** C104 `complete`, `dep → indirect`, `unused` `not-needed`. The `GOPATH` row now agrees with the others (FR-004).
- **Each `module-cache` module:** carries C345 `go-module-cache` with its `.mod` path; `unused` carries C345 `go mod why` / `build-inclusion`.
- **The image rows:** unchanged.

The warm rows print the warning on stderr without the flag, and not with it.

## US3: cargo

Copy `waybill-cli/tests/fixtures/optional_dep/cargo` out, then scan it online (`--no-deps-dev --no-clearly-defined --enrich-no-cache`). The default run uses an empty `HOME`; the warm run uses this machine's.

- **Without `--cargo-host-cache`:** the two documents are equal (the five proc-macro crates required).
- **With the flag and this machine's `HOME`:** the five are `build`-scoped, each with C345 `cargo-home`.
