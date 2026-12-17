# Contract: a cargo crate's identity and registry facts (spec 1971)

What a document says about a `pkg:cargo` component, by the crate's recorded source. The same in CycloneDX 1.6 and 1.7, SPDX 2.3 and SPDX 3.

## Identity

| Source | Package URL |
|---|---|
| lockfile, crates.io | `pkg:cargo/<name>@<version>` |
| lockfile, another registry | `pkg:cargo/<name>@<version>?repository_url=<index URL>` |
| lockfile, git | `pkg:cargo/<name>@<version>?vcs_url=git%2B<url>%40<commit>` (encoded by the reference serializer) |
| lockfile, path or workspace | `pkg:cargo/<name>@<version>` with `waybill:source-type` `path` or `workspace` |
| binary, `crates.io` | `pkg:cargo/<name>@<version>` |
| binary, any other value | `pkg:cargo/<name>@<version>?source=<value>` |

A binary's `crates.io` crate and a lockfile's crates.io crate of the same name and version share one package URL: SPDX holds one package, and CycloneDX nests the binary's copy under the binary (`bom-ref` `<url>#<binary>`), as it does every binary's contents.

## Registry facts

| | crates.io crate | any other crate |
|---|---|---|
| `distribution` reference (`https://crates.io/api/v1/crates/<n>/<v>/download`) | yes (placeholder versions, snapshots and main modules excepted, as today) | never |
| `website` reference (`https://crates.io/crates/<n>/<v>`) | yes | never |
| supplier `crates.io` | when no authors were read | never |
| deps.dev lookup (licences, references, `waybill:deps-dev-match`) | yes | never sent, never served from cache |
| ClearlyDefined lookup | when enabled | never |
| authors from the local registry cache | yes | never |
| C191 `waybill:deps-dev-outcome` | as today | `not-queried:source-not-indexed`, when deps.dev ran online |
| `vcs` reference | from deps.dev, as today | git crates only: the `vcs_url` value (row A10's homes) |

## Rows that change

- **C191** `waybill:deps-dev-outcome`: the closed set gains `not-queried:source-not-indexed`, meaning no request was sent because the crate's recorded source is not the registry deps.dev indexes (a git, path, workspace or alternate-registry crate, or a binary crate not from `crates.io`). C192 counts it.
- **C272** `waybill:cargo-auditable-source`: absent when the value is `crates.io` (was: when it is `registry`).

No new row. Every change is to a native field (package URL, external references, supplier) or a value of an existing row (Principle V).

## Edges

- A `Cargo.lock` dependency written with its source (`name version (source)`) points to the crate from that source.
- Two crates with one name and version are two components, each with its own hash and edges.
