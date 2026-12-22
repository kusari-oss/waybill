# Data model: cargo host reads

Nothing new is stored. One reader changes what it produces, one internal key carries authors to the writers, and one existing record gains a value.

## The gate

| Name | Where | Values |
|---|---|---|
| `--cargo-host-cache` | `sbom scan` flag, `cli/scan_cmd.rs` | off by default |
| `CargoOptions.host_cache` | `cargo/configured.rs`, reaching the reader as `CatalogContext.cargo` | `bool`; `CARGO_OPTIONS_OFF` false |

The host reads run iff `ctx.scan_mode == ScanMode::Path && ctx.cargo.host_cache`.

## The cargo home

`cargo_home()`: `$CARGO_HOME` if set and non-empty, else `$HOME/.cargo`, else `%USERPROFILE%\.cargo`, else none (no read).

| Cache | Path under the cargo home | Read for | Matched by |
|---|---|---|---|
| registry sources | `registry/src/<index>/<name>-<version>/Cargo.toml` | a crates.io crate's `package.authors` | `<index>` is `index.crates.io-*` or `github.com-1ecc6299db9ec823` |
| git checkouts | `git/checkouts/<repo>-<hash>/<prefix>/` | a git crate's licence (spec 1977, unchanged) | `HEAD` is the full pinned commit |

## A crates.io crate's fields

| Field | Without the opt-in | With it, manifest cached with `authors` |
|---|---|---|
| supplier | `crates.io` | `crates.io` |
| authors (internal `waybill:manifest-authors`) | absent | `[{name, email?}, …]`, in manifest order |
| C340 `waybill:host-cache-facts` | absent | `{"cache": "cargo-registry-src", "fields": ["authors"]}` |

`authors` parsing: `Name <email>` gives `{name: "Name", email: "email"}`; any other string gives `{name: <trimmed string>}`; empty strings are dropped. An empty list adds nothing.

## The writers (A5)

| Format | Field | Value |
|---|---|---|
| CycloneDX 1.6 | component `authors[]` | one `organizationalContact` per author: `name`, and `email` when present |
| SPDX 2.3 | package `originator` | `Person: <name>` or `Person: <name> (<email>)`, for the first author |
| SPDX 3 | package `originatedBy` | one `Person` element IRI per author, elements deduplicated by name |

The internal key is never emitted as a property or annotation (`KeyKind::Internal`).

## C340 `waybill:host-cache-facts`

| `cache` | `fields` | On |
|---|---|---|
| `cargo-git-checkout` | `["licenses"]` | a git crate whose licence came from its checkout (spec 1977) |
| `cargo-registry-src` (new) | `["authors"]` | a crates.io crate whose authors came from its cached manifest |
