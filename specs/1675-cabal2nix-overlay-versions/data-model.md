# Data model: overlay pins

In-process only. Nothing persists beyond the emitted document.

## OverlayPin

One binding under the scan root that replaces a package-set attribute.

| field | meaning | rule |
|---|---|---|
| `attribute` | package-set key it replaces | binding LHS; for `packagesFromDirectory`, the file basename without `.nix` |
| `form` | `cabal2nix-file` \| `packages-from-directory` \| `call-hackage` \| `call-hackage-direct` \| `package-source-overrides` | research R1 |
| `file` | path relative to the scan root, `/`-separated | the cabal2nix file, or the file holding the inline call |
| `version` | `Literal(String)` \| `NonLiteral` | only a `"…"` string literal is `Literal` |
| `src` | `Hackage` \| `Git { url, rev }` \| `Other` | research R3; `Git` only with literal URL and revision |
| `sha256_hex` | `Option<String>` | only for `Hackage` src or `callHackageDirect`; decoded from Nix base32, 32 bytes or `None` |
| `relations` | runtime relations | `libraryHaskellDepends` + `executableHaskellDepends`, the rule `package_set::relations_re` already applies |
| `license` | `Option<DeclaredLicense>` | the file's `license`, by `package_set`'s rule |

## OverlayPins

`attribute → Vec<OverlayPin>`, built from every `.nix` file under the scan root that the walker visits.

- One `Literal` pin for an attribute: **applicable**.
- More than one pin for an attribute (several files, or one per compiler): **ambiguous**. Nothing is applied, and the files are recorded (FR-007).
- One `NonLiteral` pin: **unreadable**. Nothing is applied, and the file is recorded (FR-007).
- An unreferenced cabal2nix file is never an `OverlayPin` (FR-008).

## PackageSetEntry (extended)

Gains `origin: Option<OverlayOrigin>`. `OverlayOrigin` holds:
- `form`, `file` and `src`;
- `superseded: Option<String>`, the entry's version before the pin was applied: parsed, rebound or evaluated, whichever was last. `None` when equal or when the set lacked the attribute.

Gains `overlay_unread: Option<(UnreadReason, Vec<String>)>` for an attribute that was ambiguous or unreadable.

## State transitions

```
parse(package set) → apply_version_rebinds → apply_evaluated_versions (--nix-eval) → apply_overlay_pins
```

`apply_overlay_pins` handles three cases:
- **Applicable pin:** overwrite `version`, `runtime_relations`, `source_hash` (per R3) and `license` (when the file declares one), and set `origin`. If the set lacked the attribute, insert a new entry.
- **Ambiguous or unreadable:** set `overlay_unread` only, leaving `version` untouched.
- **Local lock or freeze pin:** unaffected. Those components are not enrichable, as today (m926).

## Emission

`apply_resolved` reads `origin` and `overlay_unread` and writes C169 as in [contracts/wire.md](contracts/wire.md). The PURL gains `vcs_url` for a `Git` src, and the edge rewrite goes through the existing `renames` list (#980).
