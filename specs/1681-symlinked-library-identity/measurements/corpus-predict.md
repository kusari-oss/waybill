# Spec 1681 FR-001(c): corpus golden prediction (proxy, see the probe's docstring)

Date: 2026-12-03. Goldens at the branch base f7c7c35e.

- image-postgres16: binary-tier file components 1, shared-hash extras 0, soname components 0, resolvable in-document 0

TOTAL: file components 1, shared-hash extras 0, soname components 0, resolvable 0

Prediction: no corpus golden changes. The closure tier's `embedded_contents` keeps today's discovery set (affected-tests.md), so the nix-closure goldens cannot move through it either.
