# Contract: C203 value `bootstrap-compiler`

Row: C203 `waybill:scope-classification-source` (existing, closed enum).

**New value**: `bootstrap-compiler`.

**Population**: exactly the components carrying C218 whose label names a
bootstrap GHC release (`ghc-binary-*`) in a `--nix-closure` scan, and which no
other pass had already given an artifact presence.

**Meaning**: the component is a boot library of the compiler that built the
project's compiler. It is never linked into the project's artifact, so it is
not in it. Decided by compiler role, not by graph reachability (research R3).

**Native carriers, unchanged mapping** (`ArtifactPresence::NotInArtifact`):

| format | carrier |
|---|---|
| CycloneDX 1.6 | `component.scope = "excluded"` |
| SPDX 2.3 | `BUILD_TOOL_OF` from the library to each root (`--spdx2-relationship-compat=full`); incoming dependency edges `BUILD_DEPENDENCY_OF` |
| SPDX 3.0.1 | `usesTool` from each root, `scope: build`; incoming dependency edges `scope: build` |

**Parity**: C203 `SymmetricEqual`, as today.

**Never**: on a project-compiler boot library; on any document without
`--nix-closure`.
