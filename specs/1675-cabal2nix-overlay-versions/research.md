# Research: Haskell versions from repository overlay pins

Spec: [spec.md](spec.md). Every number below that is not labelled *preliminary* comes from a command quoted beside it. The decisive measurement is US1's probe (T-tasks), not this file.

## R0 — Preliminary sighting (2026-11-30, before the probe)

Fetched the two closure targets whose manifest entries mention overlays, at their pinned commits (`git fetch --depth 1`), and grepped their `.nix` files for overlay shapes:

| target @ pin | overlay construct | pinned files |
|---|---|---|
| `nix-closure-slacklinker` @ `72af26a7` | `packagesFromDirectory { directory = ./nix/deps; }` inside `haskell.packages.${ghcVer}.override (oldArgs: { overrides = … })` | `nix/deps/slack-web.nix` (`version = "2.3.0.0"`, `src = fetchgit`), `nix/deps/tmp-postgres.nix` (`version = "1.35.0.0"`, `src = fetchgit`) |
| `nix-closure-openai` @ `8a357137` | `packagesFromDirectory { directory = ./dependencies; }` | none: `dependencies/` holds only `.gitkeep` |

The slacklinker closure golden (`waybill-cli/tests/fixtures/public_corpus/nix-closure-slacklinker/cdx.json`, read from waybill output and labelled so) has:

- `pkg:hackage/slack-web@2.3.0.0?vcs_url=git+…` (built, agrees with the file);
- `pkg:generic/tmp-postgres@1.35.0.0` (built, agrees with the file);
- `pkg:hackage/tmp-postgres@1.34.1.0`, from `package.yaml` through the m926 pass, which is the package-set version and **not** the built one. This is #1763 in a public golden, inside a `--nix-closure` scan.

Preliminary result: 2 of 2 comparable overlay pins agree with the closure. The cached clones of the 10 non-closure Haskell targets and moat contain no overlay pin: the only hits for `mkDerivation {`/`callPackage ./` were moat's own main module and an HLS docs derivation. If the probe confirms this, FR-004 selects outcome **A**, with n = 2.

## R1 — Reference forms

**Decision**: read four forms, each binding a package-set attribute under the scan root:

| form | attribute name | version | hash |
|---|---|---|---|
| `callPackage ./x.nix { }` | the binding's left-hand side | the file's `version` | by source kind (R3) |
| `packagesFromDirectory { directory = ./d; }` | each `d/<name>.nix` basename | the file's `version` | by source kind (R3) |
| `packagesFromDirectory { directory = lib.sourceFilesBySuffices ./d [ ".nix" ]; }` | the same: a filter over one literal directory selects the same `.nix` files | the file's `version` | by source kind (R3) |
| `callHackage "<name>" "<version>" { }` | the binding's left-hand side | the literal | none (resolved through all-cabal-hashes) |
| `callHackageDirect { pkg; ver; sha256; } { }` | the binding's left-hand side | `ver` | `sha256` (Hackage tarball) |

A `packageSourceOverrides { <name> = "<version>"; }` value that is a **string** is the same as `callHackage` (nixpkgs implements it that way), and it is read as one. A **path** value (`./.`) is a project member, which spec 1664 and #1032 already handle, and is ignored here.

**Rationale**: `packagesFromDirectory` is the only form present in the public corpus (R0). Leaving it out would leave the one public instance of #1763 unfixed and give the probe nothing to compare. The clarified three forms are kept, and `packagesFromDirectory` is how two of them arrive in practice.

**Alternatives**: callPackage only, which is #1763's literal shape. Rejected: it misses the only public evidence.

**Spec impact**: FR-008's reference forms gain `packagesFromDirectory` and string-valued `packageSourceOverrides`.

**Added at implementation**: a `directory` value that is a filter over exactly one literal relative directory (the common `lib.sourceFilesBySuffices ./d [ ".nix" ]` idiom) names that directory. A value with no literal path, or with several, names none. So does a quoted string, which is not a Nix path.

## R2 — Where the pins enter

**Decision**: parse the pins into an `OverlayPins` table and apply it to the parsed `PackageSet` in place, after `apply_version_rebinds` and after `apply_evaluated_versions`. Each applied entry takes the pin's version, its own runtime relations (a cabal2nix file lists `libraryHaskellDepends`/`executableHaskellDepends`), its hash per R3 and its license when the file declares one. The entry remembers its origin and the version it superseded.

**Rationale**: this is the shape `apply_evaluated_versions` already uses: same table, same precedence point, losing value kept. Because the pin enters the package set, everything downstream uses it without a second code path:
- the declared loop (m926);
- the transitive walk (m985), which then follows the overlay's own dependency list, not the replaced version's;
- the optional-mark reconciliation (m1273);
- the closure-identity pass (m1275).

Applying after evaluation makes the overlay outrank `--nix-eval`, as the spec's `--nix-eval` edge case requires.

**Alternatives**:
- Rewriting components after resolution: rejected, because the m985 walk would still follow the replaced version's relations.
- A new pass in `scan_cmd`: rejected for the same reason, and it would add a fourth rename site (#980).

## R3 — Source kind, hash and identity

**Decision**, by the file's `src`:
- **No `src`, or a Hackage URL** (`mirror://hackage/…`, `hackage.haskell.org`): cabal2nix's own default. `sha256` is the Hackage tarball's, decoded with the existing `nix_base32`, and becomes the native hash.
- **`fetchgit` / `fetchFromGitHub` with literal `url` (or `owner`+`repo`) and `rev`**: the version is the file's. No source hash: the `sha256` is the git checkout's, not a Hackage tarball's, and emitting it as the release hash would be false. The PURL carries `vcs_url=git+<url>@<rev>` and a `vcs` external reference, built by the closure tier's `VcsSource`, so the m926 component and a closure member have one identity.
- **Anything else** (a local path, a non-literal fetch): the version is the file's, with no hash and no qualifier, and C169 records `src: "other"`.

**Rationale**: spec FR-005 says "take its native source hash from the file's `sha256`". R0 shows that is wrong for both public instances, which are git-sourced. Principle IX: a hash that describes a different artifact is worse than none.

**Spec impact**: FR-005's hash bullet is narrowed to Hackage-sourced pins. Git-sourced pins gain the qualifier.

## R4 — Wire shape (extend C169; no new row)

**Decision**: C169 `waybill:nixpkgs-resolved-via` keeps its object shape. For a component resolved through an overlay pin it reads:

```json
{"source":"repository-overlay","form":"cabal2nix-file"|"packages-from-directory"|"call-hackage"|"call-hackage-direct"|"package-source-overrides",
 "file":"nix/deps/tmp-postgres.nix","src":"hackage"|"git"|"other",
 "superseded":"1.34.1.0","revision":"<40-hex>","matched-by":"…","pin-state":"…",
 "confidence":"static-read"}
```

- `superseded` is the package-set version (or the evaluated one under `--nix-eval`). It is present only when that version differs from the pin's.
- `confidence: "static-read"` is present only under outcome A′ (FR-005a).
- A package-set-resolved component the overlay could not settle (FR-007) keeps `source: "nixpkgs"` and gains `"overlay-unread":{"reason":"non-literal-version"|"several-pins","files":[…]}`.

**Rationale**: C169 is already the "where this version came from" row, has a parity extractor, and is already an object. Every new field is additive. C177 is the evaluation-specific row, and reusing it would mislabel the source. Principle V: no native CycloneDX or SPDX field states a version's provenance, the same audit C169 already records.

**Alternatives**:
- a new row per fact: rejected, it would mean three rows for one provenance statement;
- CycloneDX `evidence.identity.confidence`: rejected, because the identity is not in doubt. The spec says so (FR-005a).

## R5 — `--nix-closure` scans

**Finding**: the m926 pass also runs inside `--nix-closure` scans. It produced `pkg:hackage/tmp-postgres@1.34.1.0` in the slacklinker closure golden (R0).

**Decision**: overlay pins apply in that pass too. Closure-built versions keep their authority where the existing twin merge joins a declared component to a closure member. This spec changes neither the merge nor any closure member.

**Expected golden change**: `nix-closure-slacklinker`: `tmp-postgres` 1.34.1.0 becomes 1.35.0.0 with `vcs_url`, and `slack-web` gains overlay provenance. To be confirmed by the regeneration run, line by line.

**Spec impact**: FR-009 is worded "no Nix evaluation; closure members and the closure-versus-declared merge are unchanged", in place of "changes nothing on that path", which R0 shows would have preserved a wrong version.

## R6 — Reading `.nix` files

**Decision**: reuse spec 1664's `haskell::nix_refs::strip_comments` (comment-aware) and `resolve` (relative-path resolution confined to the scan root). Enumerate `.nix` files through the existing `scan_fs::walk::safe_walk` with the scan's exclusions, and add no `fn walk*` (walker audit). Parse with the `regex` crate, as `package_set.rs` does, plus a small brace-matching helper to decide whether an inline pin sits inside an overlay function (`<a>: <b>: { … }`) or an `overrides =`/`extend`/`overrideScope` value (FR-008).

**Rationale**: one comment rule for every `.nix` read; spec 1664 measured it. No Nix parser crate (FR-013).

## R7 — The probe

**Decision**: `measurements/overlay_pins.py`, standard library only, run as `python3 -I -B`. It takes the corpus clone directories and the cached nixpkgs package-set file as arguments. For each target it emits one row per pin with:
- form, file, attribute and version, and whether the version is literal;
- whether a reference reaches it;
- the package-set version;
- the closure version, read from the closure golden and labelled as waybill output.

It also records input sha256s and the run date. Clones come from `~/.cache/waybill/corpus/` or `git fetch --depth 1` at the manifest pin.

**Rationale**: FR-001/FR-002. The probe never re-parses waybill's own reading (memory: never model the reader). The one waybill-derived column is labelled.

## R8 — Closure members confirmed against an overlay pin (added 2026-12-01)

**Decision**: the closure-identity pass (m1275) receives the package set with the overlay pins applied, not a pre-overlay copy. A GHC-built member whose exact `(name, version)` a pin holds becomes `HackageIdentity::ConfirmedRepositoryOverlay` (C201 `confirmed-repository-overlay`). Its PURL is `pkg:hackage/<name>@<version>`, plus `vcs_url` for a git-sourced pin, so it is the PURL the declared component took from the same pin. Static linking (spec 1672) and the confirmed count treat both confirmed values alike (`closure_identity::is_confirmed_wire`).

**Rationale**: with the pre-overlay copy, a member the overlay pins and the closure built (slacklinker's `tmp-postgres 1.35.0.0`, research R0) stays `pkg:generic`. If the project also declares it, a Hackage twin of a different identity would sit beside it. The exact-version and GHC rules are unchanged; only the set they read gains the pin.

**Where it acts**: a member that is declared **and** built at the pin's version merges with its declared component earlier, in `merge_closure_components` (same name and version), and never reaches the identity pass, so it carries no C201. A built member nothing declares reaches the identity pass and is confirmed against the pin. Both shapes are tested in `closure_haskell_overlay.rs`. Mutation M6 (hand the pass the pre-overlay set) fails the second.
