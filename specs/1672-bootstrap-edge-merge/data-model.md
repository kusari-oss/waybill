# Data model: spec 1672

No new wire types. These are in-process and record entities.

- **Build** (probe): `drv` path, `name`, `version`, `ghc` (label from `inputs.drvs`;
  `null` if none), `consumers: [(drv, ghc)]`, `runtime: bool | "not measured"`.
- **Measurement record**: Builds for every `os-string-*` derivation per target,
  the GHC 9.10.3 boot-library row for `os-string` (or absence), the hypothesis, and
  the rows that decide it. It also lists the FR-002 producer of each incoming edge.
- **`ClosureCompilers.by_member`** (existing): `(pname, version) → {GhcRelease}`.
  Branch (a) changes how it is filled, not its type.
- **Edge join** (existing): consumer → `(name, version)`. Branch (b) makes the
  version the one the consumer's own compiler built or shipped. When that compiler
  has none, the edge is left as it is and the record says so.

Validation: every changed edge or scope is listed in the record (SC-003).
