# Quickstart

```sh
specs/1669-case-sensitive-edges/measurements/fixture.sh target/debug/waybill specs/1669-case-sensitive-edges/measurements/main
cargo nextest run --test case_sensitive_edges
```
Expect, on the branch: the #1686 fixture has 4 main-module edges through `.cabal` and hpack; on `main`, 2.
