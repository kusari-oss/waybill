# Data model: spec 1971

## Lockfile source (`cargo::source::LockSource`)

A `Cargo.lock` package entry's `source`, classified once.

| Variant | Recorded as | Package URL | `waybill:source-type` (C1) |
|---|---|---|---|
| `CratesIo` | `registry+https://github.com/rust-lang/crates.io-index`, `sparse+https://index.crates.io/` | `pkg:cargo/<name>@<version>` | absent |
| `Registry { index }` | any other `registry+…` or `sparse+…`; an unknown scheme | `…?repository_url=<index>` | absent |
| `Git { url, commit }` | `git+<url>[?rev=…\|?branch=…\|?tag=…]#<commit>` | `…?vcs_url=git+<url>@<commit>` | `git` |
| `Path` | `path+file://…` | `pkg:cargo/<name>@<version>` | `path` |
| `Workspace` | no `source` | `pkg:cargo/<name>@<version>` | `workspace` |

Rules:
- `<index>` loses its `registry+` or `sparse+` prefix. `<url>` loses `git+`, its query and its fragment. Both lose userinfo (spec 1640).
- The URL is built by `Purl::from_parts`, which encodes the qualifier value (#1046).
- Only `CratesIo` has its authors read from the local registry cache. Any registry's checksum is kept as a hash: it is the crate's own digest (research R16).

## Binary source (cargo-auditable `source`)

| Value (upstream) | Meaning | Package URL | C272 |
|---|---|---|---|
| `crates.io` | crates.io | `pkg:cargo/<name>@<version>` | absent |
| `registry` | another registry, unnamed | `…?source=registry` | `registry` |
| `git` | a git repository, unnamed | `…?source=git` | `git` |
| `local` | the workspace | `…?source=local` | `local` |
| anything else | unknown | `…?source=<value>` | the value |

## The crates.io predicate

`from_crates_io(purl, source_type)` is true when all three hold:
- the URL's type is `cargo`;
- it has no qualifier;
- `source_type` is not `workspace`, `path` or `git`.

Only then may a component carry the crates.io facts:

| Fact | Format homes |
|---|---|
| `distribution` reference (crates.io download URL) | CycloneDX `externalReferences`, SPDX 2.3 `externalRefs`, SPDX 3 `software_downloadLocation` |
| `website` reference (crates.io page) | CycloneDX `externalReferences`, SPDX 2.3 `externalRefs`, SPDX 3 `software_homePage` |
| supplier `crates.io` | CycloneDX `supplier.name`, SPDX 2.3 `supplier`, SPDX 3 supplier |
| deps.dev licences, references, match (C-rows of milestone 776, `waybill:deps-dev-match`) | as today |
| ClearlyDefined licences | as today |
| registry-cache authors | the component's maintainer, then its supplier |

A component the predicate rejects:
- is not sent to deps.dev or ClearlyDefined, and no cached answer is applied to it;
- carries C191 `not-queried:source-not-indexed` when deps.dev is enabled and the scan is online.

## The git crate's `vcs` reference

Derived from the URL's `vcs_url` by `external_refs_from_purl` (new `Purl::qualifier`), with the value unchanged. It sits in row A10's homes in all three formats.

## Edges

A dependency string `name version (source)` resolves, within its lockfile, to the exact URL of the package with that name, version and classified source. Any other string resolves through the name indexes as before; those now hold the qualified URL of a git or alternate-registry entry.
