# Contract: invariant I13

**Kind:** `runtime-component-reaches-only-bootstrap-libraries`
**Applies to:** documents that contain at least one C218 `ghc-binary-*`
component; otherwise `NotApplicable`.

**Fails when** a component meets all of these:

1. It is not a boot library (it has no C218).
2. It carries no non-runtime marker: CycloneDX `scope` is not `excluded` or
   `optional`, and no `NotInArtifact` evidence is present.
3. It has at least one outgoing dependency edge, and every one of them goes to a
   bootstrap boot library.
4. A runtime-typed edge points to it: SPDX 2.3 `DEPENDS_ON`, or SPDX 3 `dependsOn`
   with no scope or `runtime`.

The check is evaluated per format and reported as `purl (formats)`. The example
is the lowest purl in sort order, as in I12.

**Must pass:** all five closure goldens after the fix (SC-002). Under branch
(c), the cells are declared in `invariant-declarations.toml` with the record as
the reason, rather than passing.
