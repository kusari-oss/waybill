# npm: a version 1 `package-lock.json` (FR-002, FR-003, FR-004)

Measured at the base commit with the baseline tests. Each tree was scanned three times with identical results. "Removed" is the same tree written without its version 1 lockfile.

## What each tree holds today (CycloneDX; SPDX 2.3 and SPDX 3 hold the same packages)

| Tree | npm packages | C255 | Completeness |
|---|---|---|---|
| `npm-v3-then-v1` (`a-web/` v3, `b-legacy/` v1) | none | npm, `b-legacy/package-lock.json` | `partial`, `cataloger-input-unsupported: npm` |
| removed | `web@1.0.0`, `new@1.0.4`, `legacy@1.0.0` | none | `complete` |
| `npm-v1-then-v3` (`a-legacy/` v1, `b-web/` v3) | none | npm, `a-legacy/package-lock.json` | `partial` |
| removed | `web@1.0.0`, `new@1.0.4`, `legacy@1.0.0`, `old` (no version) | none | `partial`, `transitive-edges-unresolvable: npm` |
| `npm-v1-alone` | none | npm, `legacy/package-lock.json` | `partial` |
| removed | `legacy@1.0.0`, `old` (no version) | none | `partial`, `transitive-edges-unresolvable: npm` |
| `npm-v1-with-yarn` | none | npm, `legacy/package-lock.json` | `partial` |
| removed | `legacy@1.0.0`, `old@1.0.7` (from `yarn.lock`) | none | `complete` |
| `npm-v1-workspace` | none | npm, `mono/package-lock.json` | `partial` |
| removed | `mono@1.0.0`, `member@1.0.0`, `old`, `inner` (no versions) | none | `partial`, `transitive-edges-unresolvable: npm` |
| `npm-two-v1` | none | npm, `a-legacy/package-lock.json` **only** | `partial` |
| removed | `legacy@1.0.0`, `older@1.0.0`, `old`, `oldest` (no versions) | none | `partial`, `transitive-edges-unresolvable: npm` |

(Package names are shortened: each is `pkg:npm/waybill-fixture-<name>`.)

Confirmed: one version 1 lockfile removes every npm package of the scan, in both walk orders. With two version 1 lockfiles only the first is named.

Warnings today on every tree with a version 1 lockfile, two lines: the reader's (`npm package-lock.json v1 unsupported; skipping npm reader for this scan. …`, with the lockfile's path) and the dispatcher's (`cataloger failed; its results are not in the document`).

## What a project with no lockfile contributes (FR-003)

Its own main module (`pkg:npm/<name>@<version>`) and:

- when no project read before it in the scan produced lockfile entries: each declared dependency as a component with no version (design tier), and npm is `transitive-edges-unresolvable`;
- when one did: no component for a declared dependency that the other projects' lockfiles do not hold; the name is recorded on the main module as an unresolved declared dependency, with one warning.

**Found, not changed**: which of the two applies depends on the order projects are read in. The same two projects give `old` as a component when the lockfile-less project sorts first (`npm-v1-then-v3-removed`) and no such component when it sorts second (`npm-v3-then-v1-removed`). This is the existing behaviour of a project with no lockfile; after this change a version 1 project inherits it.

## Who reads the list of lost readers (T010)

| Reader of the list | What it does | With npm entries present and an npm record |
|---|---|---|
| `graph_completeness::apply_cataloger_failures` | adds `cataloger-input-unsupported: npm`, sets the verdict `partial` | as before; the code does not look at components |
| `compositions` (CycloneDX) and the SPDX equivalents | read the ecosystems named by that reason code and lower their claims; `root_loss` lowers the root's dependency claim | lowers claims on npm components that are now present (they were absent before) |
| `root_selector::mark_uncontained` | a known gap with a file is a project at that file's directory that the scan did not see | still applied. The version 1 project's own main module now exists and contains the loss, so it can be the inferred root |
| `archive/merge.rs` | rewrites the file to `<archive>!/<member>` | unchanged |
| C255 emitters (three formats) | write the list | unchanged |
| `catalog/inputs.rs`, `dispatch.rs` | `lost`/`degraded` sets come from errors, not from this list | the new record does not touch them |

No reader of the list assumes that the cataloger named has no components in the document.

## The corpus (FR-004)

`find ~/.cache/waybill/corpus -name package-lock.json` over the 18 cached checkouts (the 17 census targets of spec 1695 are among them): 2 files, at `lockfileVersion` 3 and 2. `~/.cache/waybill/quality-corpus`: 0 files. No version 1 lockfile, so no corpus golden is predicted to change. Image targets are not cached as trees; their goldens are checked by the regeneration (T040).

Committed fixtures: no `package-lock.json` at version 1 is committed (the five files matching `"lockfileVersion": 1` are `bun.lock` files, a different format). Tests that write one at run time are listed in `baseline.md`.
