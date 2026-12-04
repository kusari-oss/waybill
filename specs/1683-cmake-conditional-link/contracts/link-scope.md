# Contract: the link half's scope and C235

The observable surface this spec changes is the emitted SBOM: an installed-library
record's scope (CycloneDX `scope`, SPDX 2.3 `OPTIONAL_DEPENDENCY_OF`, C122) and
C235 `waybill:cmake-link-conditions`. No CLI flag, annotation key or catalog row
is added.

## Inputs

For each installed-library record (C14 `cmake-package-version` or `pkg-config`),
the links spec 1543 matched to it. Each link has:

- its C235 strings (unchanged reader output), and
- whether it **runs by default**: its chain is empty, or it has no
  `function: ` entry and spec 1641's evaluation of its chain (include-site
  branches, then its own file's branches; option and literal defaults in reach
  of its file; a build tree's configured values when given) is *holds*,
  *platform* or *unknown*.

## Outputs (link half alone)

| record's links | scope from the link half | C122 | C235 |
|---|---|---|---|
| none matched | not decided by this half | — | — |
| at least one with an empty chain | none (as today) | — | absent (as today) |
| all in blocks, at least one runs | none | — | union of all links' strings |
| all in blocks, none runs | Optional | `cmake-conditional-link` | union of all links' strings |

Rows 3 and 4 apply only when nothing else scoped the record, no edge
targets it and no package search requires it, as today; otherwise the link
half writes neither C122 nor C235.

## Combined with the search half (spec 1614 R7.2)

A record whose link half is row 3 is treated as **unconditionally linked**: the
search half cannot make it Optional. A record is Optional only when no link
runs, no search runs, nothing else scopes it, and nothing targets it. When the
search half requires a record, the link half writes nothing on it, neither
C122 nor C235 (as today).

## Invariants

- **L1**: a record with C122 `cmake-conditional-link` has C235, and no link of
  it runs by default.
- **L2**: a record with C235 and no C122 `cmake-conditional-link` has at least
  one running link, every link in a block, no scope from this half, and no
  package search that requires it.
- **L3**: a scan whose links all have empty chains is byte-identical to the
  branch base (FR-008).
- **L4**: edges, owners and root anchors are the same whatever the evaluation
  says (FR-006).
- **L5**: the three formats agree (`waybill sbom parity-check`) and CycloneDX
  validates against the vendored 1.6 schema.

## Documentation (FR-009)

C235's row in `docs/reference/sbom-format-mapping.md` changes from "Present iff
the record's C122 value is `cmake-conditional-link`" to rows 3–4 above. C122's
`cmake-conditional-link` entry gains spec 1641's narrowing sentence for links.
