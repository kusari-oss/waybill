# Wire contract: overlay pins

All changes are additive fields on the existing row **C169 `waybill:nixpkgs-resolved-via`**. That row is per-component and carried as follows:
- CycloneDX: `properties[]`;
- SPDX 2.3: an `annotations[].comment` envelope;
- SPDX 3: an `Annotation.statement` envelope.

The value is identical in all three. There is no new row and no change to C172 or C174 except as stated.

## W-1: resolved through an overlay pin (outcomes A, A′)

```json
{"source":"repository-overlay",
 "form":"packages-from-directory",
 "file":"nix/deps/waybill-fixture-pinned.nix",
 "src":"git",
 "superseded":"1.34.1.0",
 "revision":"<40-hex>", "matched-by":"root-input-name", "pin-state":"branch-or-tag",
 "confidence":"static-read"}
```

- `form`: one of `cabal2nix-file`, `packages-from-directory`, `call-hackage`, `call-hackage-direct`, `package-source-overrides`.
- `file`: relative to the scan root, `/`-separated.
- `src`: `hackage`, `git` or `other`.
- `superseded`: present only when the replaced version (parsed, or evaluated under `--nix-eval`) differs from the pin's.
- `revision`, `matched-by` and `pin-state` keep their m926 meaning: the package set the pin was applied over.
- `confidence`: present only under outcome A′, with the single value `static-read`.

The component also changes:
- **version and PURL:** both carry the pin's version.
- **`git` src:** the PURL gains `vcs_url=git+<url>@<rev>`, and an external reference of type `vcs` is added (CycloneDX `externalReferences`, SPDX 2.3 `externalRefs`, SPDX 3 `software_sourceInfo`), as the closure tier writes for the same source.
- **hash:** a SHA-256 hash only for `hackage` src or `call-hackage-direct`, and otherwise none.
- **tier:** `sbom_tier` is `source`.
- **C151 and disagreements:** C151 is removed as m926 does, and no C172 disagreement is written for the pin.

## W-2: overlay present but not readable (FR-007)

The component keeps its m926 resolution, and C169 gains one field:

```json
{"source":"nixpkgs", …, "overlay-unread":{"reason":"non-literal-version","files":["nix/overlay.nix"]}}
```

`reason` is `non-literal-version` or `several-pins`. `files` is sorted.

## W-3: outcome B only (if the probe finds a disagreement)

No W-1 or W-2. The component keeps its m926 resolution and gains a C172 entry naming the pin's file and version, worded by spec 1666's rules. C174 `disagreements` counts it.

## W-4: closure members (spec 1675 FR-009, revised)

A GHC-built closure member whose exact `(name, version)` an overlay pin holds, and which no declared component absorbed first, carries C201 `waybill:closure-identity` = `confirmed-repository-overlay`. Its PURL is `pkg:hackage/<name>@<version>`, with `vcs_url=git+<url>@<rev>` when the pin's source is git. A declared component and its built member at the pin's version already share that PURL and are one component.

## Parity

The C169 extractor compares the whole value, so every field above is checked in all three formats by `waybill sbom parity-check`. `docs/reference/sbom-format-mapping.md` C169's row documents W-1 and W-2.

## Unchanged

- Components that no overlay pin binds are unchanged.
- Main modules are unchanged.
- Components with a `cabal.project.freeze` or `stack.yaml.lock` pin are unchanged.
- Closure members are unchanged.
- Other ecosystems are unchanged.
