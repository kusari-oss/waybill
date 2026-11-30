# Research: whole boot-library set (#1709)

Anything not yet measured is marked **inference** and stays that way until the T-numbered task that measures it.

## R1. What the "whole set" is, per compiler

- **Decision**: a compiler's whole set is every row of `ghc_boot_dependencies.tsv` whose `ghc` column equals that compiler's version (36 releases, 1,371 rows, observed 2026-11-24). The versions come from milestone 966's `ghc_boot_libraries.tsv`, filtered on platform `all|linux|unix`, the same rule `specs/1655-reachable-boot-libraries/measurements/shared_purls.py` uses. Compilers come from each golden's C219, with project and bootstrap kept apart.
- **Rationale**: these are the two tables the shipped binary embeds. Reusing them keeps the record consistent with what waybill would emit under outcome B.
- **Alternatives**: reading each GHC store path's `package.conf.d`. Rejected because it needs the store, and the tables were generated from the same release tarballs.

## R2. Already a component, added by spec 1655, or neither

- **Decision**: "already a component" means the purl `pkg:hackage/<name>@<version>` appears anywhere in the golden's CycloneDX document, with nested components counted (memory: CDX components nest). "Added by spec 1655" means it carries C218 and is not reachable from a project component on main's predecessor; in practice the probe re-runs spec 1655's `reach.py` logic and doesn't infer from annotations. "Neither" is the rest.
- **Rationale**: FR-001 allows the goldens only for the "already a component" test. Getting the spec 1655 group from the table walk, not from waybill's annotations, keeps the instrument independent of its subject.
- **Alternatives**: classifying from C203 values. Rejected: the producer writes them, so they share a source with what's being checked.

## R3. Runtime membership: there is no per-library store path

- **Finding (inference, measured by T006)**: in nixpkgs, a GHC's boot libraries are installed inside the compiler's own output (`<ghc>/lib/ghc-<v>/lib/...`) and have no derivation of their own. So the spec's "store path of a neither-group library" reduces to two separate questions:
  1. **Is the compiler's output in the runtime closure** of the selected output? If it is, every boot library's files ship, linked or not.
  2. **Is the library's code linked into a shipped executable?** By default nixpkgs links Haskell executables statically against Haskell libraries (**inference**), so a library can ship as code even when the compiler path is absent. GHC's symbol names carry the z-encoded unit id (`textzm2zi1zi1_...`), so `nm` over each shipped ELF can tell which boot libraries were linked.
- **Decision**: measure both, as two fields. Outcome C fires if the compiler output is in a runtime closure, or a neither-group library is linked.
- **Symbol rule**: a library's symbol prefix is the z-encoding of its unit `id` from the compiler's own `package.conf.d`, plus `_`. Wired-in packages (`base`, `ghc-prim`, …) have an unversioned id, so the rule covers them without a name list. The capture job uploads the `id:` lines.
- **Stripped binaries** (measured, run 46524391950): Haskell executables are stripped by Cabal at install time, and `dontStrip = true` does not stop it, so static-link evidence for executables stays `not-measured`. Original text: nixpkgs strips executables by default (**inference**, checked by T005). If the `base` control finds no symbols, re-run the capture with the selected output overridden to `dontStrip = true`. Measurement only: stripping happens after linking, so the linked set is the same (**inference**). The record names which method each target used.
- **Why not the cache**: spec 1672 found `nix path-info -r --store https://cache.nixos.org` unusable: it tried to upload `.drv` files and got 404 (`specs/1672-bootstrap-edge-merge/measurements/os-string-builds.md`). Project outputs aren't in the public cache in any case.
- **Decision on how**: a branch-only CI job builds each target's selected output on x86_64-linux at its corpus pin, then uploads `nix path-info -r --json ./result` and `nm --defined-only` over every ELF in the runtime closure. It's removed before the PR, as spec 1672's T001 was.
- **If the build fails or times out**: runtime membership is "not measured" for that target. Outcome A then can't be named for it, so stop and report. Never record a failure to measure as absence (memory: a zero result can mean broken).

## R4. OSV queries

- **Decision**: `POST https://api.osv.dev/v1/querybatch`, two queries per library: `{"package":{"name":N,"ecosystem":"Hackage"},"version":V}` and `{"package":{"purl":"pkg:hackage/N@V"}}`. Follow `next_page_token` until it is absent. Fetch each returned ID's affected ranges with `GET /v1/vulns/<id>`.
- **Controls in the same run**: the spec 1655 names, and `base` and `process` at a version known to be affected. The probe first asks OSV for those names with no version, picks an affected version from the response, and records it. A run where the positive control returns nothing is void (FR-003, SC-002).
- **Rationale**: the CLAUDE.md rule "measure external behaviour": the batch endpoint's paging is undocumented-in-practice. The probe records page counts so a truncated answer is visible.
- **Scope**: measurement only (FR-007). Nothing is written to waybill output, and no CVE table is committed. The record holds IDs only, as evidence for the outcome.

## R5. If B: how added libraries are marked

- **Decision**: reuse spec 1671's build-only shape: CycloneDX `scope: excluded`, SPDX 2.3 `BUILD_TOOL_OF` plus incoming `BUILD_DEPENDENCY_OF`, SPDX 3 `usesTool` / `scope: build`. C203 gets a new value (`compiler-ships-unused`, provisional name, fixed in the contract if B is reached).
- **Where**: the producer that spec 1655 added for reachable boot libraries. The selection widens from "reachable" to "the whole set of the C219 project compiler". Selection by compiler role only (FR-005).
- **Rationale**: one marker shape for every non-shipped boot library, which I12 and I13 already read.
- **Alternatives**: a new annotation. Rejected under Principle V: native fields come first.

## R6. Outcome table

| record shows | outcome | deliverable |
|---|---|---|
| no compiler output in any runtime closure, nothing linked, no advisory match | A | record only; close #1709 |
| same runtime result, an advisory match on a neither-group library the project compiler ships | B | US2 |
| an advisory match only on a bootstrap compiler's library | A or B as above | recorded; follow-up issue filed |
| a project compiler output in a runtime closure, or a neither-group library linked | C (revised 2026-11-30) | US2 with evidence scoping (FR-011): linked → `required`, high confidence; present only → `optional`, low confidence |
| runtime membership not measured for any target | — | stop and report; no outcome named |

## R7. Evidence and confidence under C (added 2026-11-30)

- **Measured** (run 46487971150): the project GHC output is in the runtime closure of moat, openai and slack-web (library targets), and of neither executable target. No bootstrap compiler is in any runtime closure.
- **Why closure membership alone is weak**: Nix computes runtime references by scanning output bytes for store hashes, so a hash in a config or doc file counts the same as a link. "In the closure" proves the files are present, not that the code is used.
- **Link evidence**: the capture records, for every ELF in the runtime closure, its `NEEDED` entries (`readelf -d`) and its dynamic undefined symbols (`nm -D -u`). A library counts as linked if a file **outside the compiler output** needs its `libHS<unit-id>-ghc<v>.so`, or imports a symbol with its z-encoded unit-id prefix. Files inside the compiler output are excluded, since they define every boot library's symbols (this fixes the defined-symbol method's false positives).
- **Static executables**: the `nostrip` capture's defined symbols show statically linked boot libraries.
- **Native fields first** (revised 2026-11-30): the vendored CycloneDX 1.6 schema defines `optional` as "not capable of being called due to them not being installed" and requires an installed component to be `required`; `evidence.identity` is confidence in the identification. Neither carries "installed, not shown to be linked", so the added libraries are `required` and the low confidence is C203 `compiler-output-present` (Principle V: no native carrier, so a `waybill:*` value, here a new value of an existing row).
- **Selection without ELF reads**: every library the probe could classify on the three targets was present-only, so the producer decides from the compiler member's scope alone (the closure tier's existing runtime evidence) and reads no binary. The member is joined to C219's project compiler by store path (`ClosureCompilers.project_members`), never by name (FR-005).
