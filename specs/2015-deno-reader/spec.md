# Feature Specification: a reader for Deno (#2075)

**Feature Branch**: `2015-deno-reader`
**Created**: 2026-12-26
**Status**: Draft
**Input**: Feature work, item 4, second half (the maintainer, 2026-12-26): #2075, `deno.json`, `deno.jsonc` and `deno.lock`. Spec 2013 took the first half; 2014 became the verify tooling.

## Measured on the base (`main` at `2ff74fa`; the probe's `base.txt` from a build of `ca4512e`, which reads Deno the same way)

Probe trees from spec 2013's measurement (`scratchpad m2013/trees`); the real lock was made by `deno install` with deno 2.9.9.

- **A real project** (`deno.json` with two JSR imports and one npm import, and its `deno.lock` version 5) gives no component. The document names both files under `inputs-without-reader: deno`, and says `unknown`.
- **`deno.json` alone**, and **the project one directory down**: the same, no component.
- #2075 also reports that the repository report says a Pants reader claims `deno.lock` (its `<scan_root>/*.lock` pattern), with 0 components.

Census of 40 public `deno.lock` files (GitHub code search, first 40 results, `measurements/deno-lock-census.py`):

| `version` | files | shape |
|---|---|---|
| 5 | 19 | `specifiers`, `jsr`, `npm`, `remote`, `workspace` at top level |
| 4 | 8 | the same keys as version 5 |
| 3 | 7 | `packages: {specifiers, jsr, npm}`, `remote`, `workspace` |
| 2 | 4 | `remote` only |
| unparsable | 2 | |

- 3 of the 40 are below their repository's root. 4 have `workspace.members`.
- 27 of the 38 readable files have a `remote` map, 3,843 URLs in all: `deno.land` 3,193, `esm.sh` 524, then `jspm.dev` 42, `unpkg.com` 31, `cdn.skypack.dev` 18, `cdn.jsdelivr.net` 14, and 5 more hosts. Each URL is one file of a module.
- An npm entry names its dependencies bare (2,017), versioned (153, where the lock holds two versions of a name), or as version 3's map (208 entries).

## Clarifications

### Session 2026-12-26 (with the maintainer)

- Q: item 4's split → A: the silent gaps were spec 2013; Deno is this spec.
- Q: the identity of a JSR package → A: `pkg:jsr`, the type package-url/purl-spec#457 proposes. That type is not registered yet, and waybill already emits the unregistered `pkg:helm`.
- Q: the lock's `remote` URLs → A: one component per module version. `deno.land/x/<name>@<v>/…` and `deno.land/std@<v>/…` become one component each. Another host's URLs are recorded as not read, and counted. No URL is taken as an npm package because of its host.

### Decided by default (agent), for review in the PR

- **D1, which files:**
  - A directory with `deno.json` or `deno.jsonc` is a Deno project, anywhere below the scan root, outside the directories every reader skips.
  - Its lock is `deno.lock` beside it, or the file its `lock` field names, when that is a path inside the scan root. `"lock": false` means no lock.
  - A `deno.lock` with no config beside it is read as the lock of its directory.
  - `deno.jsonc` is read as JSON with comments and trailing commas.
- **D2, the project:**
  - A config with `name` (`@scope/name`) and `version` is a JSR package. Its project is the main module `pkg:jsr/%40scope/name@<version>`, as a `package.json`'s `name` and `version` are npm's.
  - A config without them is a synthesized `pkg:generic/<directory>` project with the C40 role `workspace-root`, as uv's and bun's are. Its packages then reach the subject in a tree that holds other projects too: a graph root with no project was stranded there, as spec 2013 measured for Helm charts. A lock with no config is its directory's project in the same way. *Amended while building, from "not a component".*
  - Same-named projects are one component (spec 2010).
- **D3, JSR packages:**
  - `pkg:jsr/%40<scope>/<name>@<version>`, following npm's scoped form, since #457 shows none.
  - The lock's `integrity` (sha256, hex) is the component's hash.
  - Its `dependencies` (`jsr:` and `npm:` specifiers) are edges, each resolved through the lock's `specifiers` map.
- **D4, npm packages:**
  - `pkg:npm/<name>@<version>`, as the npm reader names them.
  - A key's peer suffix (`_<peer>@<v>`) is not part of the identity.
  - `integrity` (SRI) is the hash.
  - A dependency is resolved by version 3's map, by `name@version`, or by a bare name the lock holds at exactly one version. A bare name the lock holds at several versions leaves the package's dependencies claimed unread.
- **D5, the direct set:**
  - `workspace.dependencies` in the lock is what the project depends on. Each member in `workspace.members` depends on its own list.
  - A `jsr:` or `npm:` import in the config that the lock does not resolve is a design-tier declaration with its range, and the reason `declared in deno.json; not in deno.lock`. With no lock, every such import is a declaration with the reason `declared in deno.json; no deno.lock`.
  - An `importMap` file the config names, inside the scan root, is read as its `imports`. One outside it is C341 `form-not-read`. *Amended while building: `path-outside-scan-root` counts toward pip's `declarations-unread`.*
- **D6, remote modules (the maintainer's answer):**
  - `https://deno.land/x/<name>@<v>/…` is `pkg:generic/<name>@<v>?download_url=https://deno.land/x/<name>@<v>`.
  - `https://deno.land/std@<v>/…` is `pkg:generic/std@<v>?download_url=https://deno.land/std@<v>`.
  - One component per module version, whatever number of its files the lock lists. They are graph roots of the project.
  - The lock's per-file sha256 values are **not** emitted in this spec. A module version spans many files, so none of them is the component's hash, and carrying the list needs a new property row. That is a follow-up issue.
  - Every other URL is C341 `form-not-read`, one record per host and first path segment (`esm.sh/react@18.2.0`), not one per file.
- **D7, losses:**
  - Lock version 2 is read for `remote` only. Versions 3, 4 and 5 are read in full. Another version is C255 `unsupported-lockfile-version`.
  - A file that does not parse is C255 `unreadable-entry`. Then the config's imports are declarations with the reason `declared in deno.json; deno.lock not read`, not "no deno.lock".
  - A specifier or key that cannot be named is C341 `name-not-a-purl`.
- **D8, the repository report:** `deno` is no longer a kind no reader reads (`passed_over.rs`, `ecosystems.data`), and the report names it `supported`. *Amended while building:* the Pants `**/*.lock` pattern still claims `deno.lock`. Patterns match basenames, and a Pants JVM lockfile is commonly `default.lock`, so no glob can exclude `deno.lock` alone. That's a follow-up issue.

## Requirements

- **FR-001 (#2075)**: A Deno project's config and lock MUST be read under D1 to D5.
- **FR-002**: The lock's `remote` URLs MUST be read under D6.
- **FR-003**: What is not read MUST be recorded (D6, D7), and the document MUST NOT say `complete` because of it.
- **FR-004**: The repository report MUST change under D8, as amended.
- **FR-005**: No other document MAY change, except as predicted before the suite and the corpus run.

## Success Criteria

- **SC-001**: Each probe tree behaves as FR-001 to FR-004 say (`measurements/after.md`). The real project gives its 3 JSR and 11 npm packages, with the lock's edges, under the subject's 3 direct dependencies.
- **SC-002**: Every committed document, corpus golden and quality target changes only as predicted, its bands included.
- **SC-003**: Each decision point fails a test when it is removed.

## Assumptions

- Lock versions 3 to 5 are as the census's files show. The census files are third-party and not committed; only the counts are (`measurements/deno-lock-census.txt`).

## Out of scope

- The remote modules' per-file hashes (D6, follow-up).
- Resolving a URL import from another host to a package (the maintainer's answer).
- Running `deno`.
