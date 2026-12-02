# Contract: reason texts (FR-009, research R11)

## C151 `waybill:unresolved-reason`: the locked string set gains two values

| Situation | String |
|---|---|
| A `stack.yaml` governs, and **no** `stack.yaml.lock` governs (unchanged) | `declared in stack.yaml / .cabal; no stack.yaml.lock fallback` |
| A lock governs, and the dependency is not pinned by the lock (**new**) | `declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read` |
| A boot library under a lock that the pass could not version (**new**, written by the Stack pass) | `supplied by the GHC the Stack snapshot names; compiler not established` |
| cabal-only (unchanged) | `declared in .cabal / package.yaml; no cabal.project.freeze fallback` |

Invariant (SC-003): no component governed by a `stack.yaml.lock` carries the first string. Test: every Stack fixture with a lock, all three formats.

## C170 `waybill:haskell-version-unresolved-reason`

No new value. A boot library the Stack pass could not version gains `compiler-supplied`. Before, in a Stack-only scan, it carried no C170, because only the nixpkgs pass wrote one. The document-scope reason is in C219 `reason`.

## C218 / C170 exclusivity (unchanged)

A component carries C218 xor C170 `compiler-supplied`. The existing invariant is extended to the US2/US3 fixtures.
