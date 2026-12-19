# Before (main's code at the spec 1978 merge, 2026-12-18)

Binary built from main's code (`370828c7` carries no code change since; `a87c95921` changes tests and CI only). Trees: `fetch_trees.sh` (go-agent `ca833510`, kubernetes v1.37.0 = commit `f54c212e` (the quality corpus's pin `157e582f` is the annotated tag), rustdesk `29e1852a`, BookStack `173fd868`), spec 1978's `fetch_trees.sh` (vue-core, guac-visualizer), and the public corpus caches (express, ripgrep, flask, guice).

```
real_trees.sh <bin> <out> offline go-agent=… kubernetes=… rustdesk=… bookstack=…
real_trees.sh <bin> <out> pair vue-core=… guac=… express=… ripgrep=… flask=… guice=…
```

## Own data (`own_data.py`, offline)

| Tree | Before |
|---|---|
| BookStack (#2043) | 149 locked packages, 149 with a `license`; 0 composer components licensed |
| go-agent (#2056) | 63 own modules: 60 with one plain-named licence file, 3 with none, 0 with suffixed files; 0 of 63 main modules licensed |
| kubernetes v1.37.0 (#2056) | 39 own modules: 34 with one plain-named file, 5 with none; 0 of 39 licensed |
| rustdesk (#2046) | 15 vcpkg components, 0 versioned, 0 licensed. Includes the overlay ports' host dependencies (`vcpkg-cmake`, `vcpkg-cmake-config`, `vcpkg-cmake-get-vars`, `vcpkg-msbuild`, `vcpkg-pkgconfig-get-modules`) as if the project declared them |

## What an online lookup adds (`licence_classes.py`, offline against online with an empty deps.dev cache)

| Tree | Ecosystem | doubled | differs | fill |
|---|---|---|---|---|
| express | npm | 3 | 0 | 1 |
| vue-core | npm (pnpm) | 0 | 0 | 631 |
| guac-visualizer | npm (yarn) | 0 | 0 | 905 |
| ripgrep | cargo | 0 | 0 | 51 |
| flask | pypi | 0 | 0 | 81 |
| guice | maven | 0 | 3 | 64 |

- **doubled:** e.g. `type-fest@0.20.2`: offline `(MIT OR CC0-1.0)`, the lookup adds `CC0-1.0 OR MIT` (#2044's shape).
- **differs:** e.g. `guice-parent@7.0.0`: offline `The Apache Software License, Version 2.0` (not an SPDX expression), the lookup adds `Apache-2.0`. This is clarify Q2's case: the lookup's is declared, and the package's own text is recorded.
- **fill:** the package's own data has no licence (pnpm and yarn locks carry none); the lookup's is used, as today, and nothing changes.

## Controls

- `licence_classes.py` on spec 1979's #2044 fixture reports `dompurify` as `doubled` (positive).
- Its parser: `(MPL-2.0 OR Apache-2.0)` = `Apache-2.0 OR MPL-2.0`; `(MIT AND BSD-3-Clause) OR Apache-2.0` = `Apache-2.0 OR (BSD-3-Clause AND MIT)`; `MIT AND Apache-2.0` ≠ `MIT OR Apache-2.0`; `GPL-2.0-only WITH Classpath-exception-2.0` ≠ `GPL-2.0-only`; `SEE LICENSE IN LICENSE.md` does not parse.

## Committed documents, predicted from inputs

- Both corpora scan offline (`corpus_harness_195/harness.rs`, `xtask/src/quality/measure.rs`); the Nix closure targets pass `--no-deps-dev`. #2044's rule changes no golden or band.
- Corpus caches and committed fixtures with a licensed `composer.lock`: 0. With vcpkg `overlay-ports`: 0. Test sources writing either, or a `go.mod` beside a licence file: 0.
- Go modules with a plain licence file in the corpus caches: go-cobra (`LICENSE.txt`), go-opentelemetry (`LICENSE`), pants-example-golang (`LICENSE`), each the repository's root module. Their goldens carry that module (e.g. `pkg:golang/github.com/spf13/cobra@v1.9.1`) with no `licenses`. **Predicted:** in those three targets the root module gains a declared licence in all three formats, and nothing else changes.
- Unit tests in `golang/legacy.rs` asserting that a plain-text `LICENSE` gives no licence change by design.
