# Data model (spec 1671)

## Boot library (existing `ResolvedComponent`)

- C218 `waybill:boot-library-compiler`: the compiler label, e.g. `ghc-9.10.3`
  or `ghc-binary-9.8.4`.
- `artifact_presence: Option<ArtifactPresence>`: set to `NotInArtifact` by
  this feature when the compiler is a bootstrap release; otherwise untouched.
- `scope_evidence: Option<ScopeEvidence>`: `BootstrapCompiler` when the above
  is set.

## Compiler role (existing `GhcRelease`)

- `bootstrap: bool`, parsed from the store path name (`-ghc-binary-` vs
  `-ghc-`). A boot library is a bootstrap one when its C218 label equals the
  `label` of a `GhcRelease` in `ClosureCompilers.seen` with `bootstrap`.

## State transitions

| C218 compiler role | before | after |
|---|---|---|
| project | no scope, no C203 | unchanged |
| bootstrap, no presence | no scope, no C203 | `excluded`, C203 `bootstrap-compiler` |
| bootstrap, presence already set | as set | unchanged (FR-008) |
| any, scan without `--nix-closure` | unchanged | unchanged |
