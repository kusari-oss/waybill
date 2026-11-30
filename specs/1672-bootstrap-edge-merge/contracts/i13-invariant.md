# Contract: invariant I13

**Kind:** `bootstrap-only-build-read-as-runtime`

**Subjects:** Haskell components (`pkg:hackage/`) without C218 whose CycloneDX
dependencies reach at least one `ghc-binary-*` boot library and no
project-compiler boot library. When there are none, the row reports
`NotApplicable`.

**Fails when** a subject reads as runtime in any format:

- CycloneDX: no `scope` of `excluded` or `optional`.
- SPDX 2.3: a `DEPENDS_ON` into it.
- SPDX 3: a `dependsOn` into it with no scope or `scope: runtime`.

The example is `purl (formats)`, using the lowest PURL in sort order.

**Must pass:** all five closure goldens after regeneration (SC-002).
