# Specify time (2026-12-24)

Base: spec 2001's `693a7ed` (same production code as its head), debug, macOS arm64. `probe.sh` builds each tree and runs `waybill sbom parity-check --format json`; failing rows, by verdict:

```text
== hs-versionless: not-checked=344 pass=24
== cargo-alone: not-checked=344 pass=24
== no-licence: fail=1 not-checked=340 pass=27
  A7 license — declared cdx=2 spdx23=2 spdx3=2
== cmake-data: fail=5 not-checked=334 pass=29
  A1 PURL cdx=6 spdx23=6 spdx3=3
  A2 name cdx=6 spdx23=6 spdx3=3
  A6 hashes cdx=3 spdx23=3 spdx3=-
  B1 dependency edge (runtime) cdx=1 spdx23=1 spdx3=2
  B2 dependency edge (dev/build/test scope) cdx=1 spdx23=- spdx3=-
```

D1 for `hs-versionless` and `cargo-alone` (and a lone `pyproject.toml`): `pass`, present once in each format; #1844 and #1775 were fixed by spec 1992 and are closed.
