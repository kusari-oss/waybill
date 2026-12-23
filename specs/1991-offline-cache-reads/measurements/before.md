# Before (T001)

- **Base:** main `924b71e41` (`<scratch>/m1991/waybill-base`), 2026-12-23T00:28:38Z, macOS arm64, go 1.27.5.
- **Run:** `cache-probe.sh <base> <out>`, then `compare-arms.sh <out>`. Each cell is cold-vs-cold / cold-vs-warm, through `check.py --pair` with this directory's `check.py` (`BASE = 924b71e41`, 25 controls passing).
- **deps.dev timing:** each arm ran offline within minutes of its warm-up, inside the entries' one-hour bound.

| Arm | CycloneDX | SPDX 2.3 | SPDX 3 |
|---|---|---|---|
| stack | equal / DIFFERS | equal / DIFFERS | equal / DIFFERS |
| nixpkgs-moat | equal / DIFFERS | equal / DIFFERS | equal / DIFFERS |
| nixpkgs-slackweb | equal / equal | equal / equal | equal / equal |
| depsdev-express | equal / DIFFERS | equal / DIFFERS | equal / DIFFERS |
| depsdev-flask | equal / DIFFERS | equal / DIFFERS | equal / DIFFERS |
| depsdev-cobra | equal / DIFFERS | equal / DIFFERS | equal / DIFFERS |
| identity | equal / equal | equal / equal | equal / equal |

What each warm cache changes (CycloneDX, `cdxdiff.py`):

```text
stack:    20 dependency lists changed
stack:     8 component removed
stack:     8 component added
stack:     1 doc:waybill:ghc-boot-libraries
stack:     1 doc:waybill:compiler-advisory-identity
nixpkgs-moat:    57 dependency lists changed
nixpkgs-moat:    44 component added
nixpkgs-moat:    12 component removed
nixpkgs-moat:     9 prop:waybill:nixpkgs-component-origin
nixpkgs-moat:     7 prop:waybill:nixpkgs-candidate-compilers
nixpkgs-moat:     7 prop:waybill:haskell-version-unresolved-reason
nixpkgs-moat:     7 prop:waybill:unresolved-reason
nixpkgs-moat:     1 doc:waybill:cpe-coverage
nixpkgs-moat:     1 doc:waybill:nixpkgs-haskell-degraded
nixpkgs-moat:     1 doc:waybill:nixpkgs-haskell-closure
nixpkgs-moat:     1 doc:waybill:nixpkgs-haskell-resolution
nixpkgs-moat:     1 doc:waybill:scope-exemptions
depsdev-express:   369 externalReferences
depsdev-express:   369 prop:waybill:deps-dev-match
depsdev-express:     1 prop:waybill:license-source
depsdev-express:     1 licenses
depsdev-flask:   105 prop:waybill:deps-dev-match
depsdev-flask:   101 externalReferences
depsdev-flask:    79 licenses
depsdev-flask:    79 prop:waybill:license-source
depsdev-cobra:     7 prop:waybill:deps-dev-match
depsdev-cobra:     6 licenses
depsdev-cobra:     6 prop:waybill:license-source
depsdev-cobra:     4 externalReferences
depsdev-cobra:     1 prop:waybill:licence-disagreement
```

This matches `specify-time.md`. `nixpkgs-moat` also changes five document-level properties there: `nixpkgs-haskell-degraded`, `-closure`, `-resolution`, `scope-exemptions` and `cpe-coverage`.
