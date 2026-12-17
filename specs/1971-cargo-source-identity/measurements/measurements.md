# Spec 1971 measurements (before the change)

All at main `5db72c430` (the plan's base; `origin/main` unchanged on 2026-12-17), waybill debug build.

## caliptra-sw

`chipsalliance/caliptra-sw`, branch `caliptra-1.x` at `8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7`, cloned with submodules.

```sh
WAYBILL_DEPS_DEV_CACHE_DIR=<empty dir> waybill sbom scan --path . --output cal.cdx.json
jq -f cargo_census.jq cal.cdx.json   # one record per pkg:cargo package URL
```

- Components 810. deps.dev: `attempted=730 cache_hits=0 network_lookups=730 matched=649 enriched=647` (pass `initial`).
- `pkg:cargo` by source type: crates.io 550, git 19, workspace 69 (`caliptra_non_crates_io_before.jsonl` holds the 88).

| Source type | Components | `distribution` | `website` | `vcs` | deps.dev match | supplier `crates.io` |
|---|---|---|---|---|---|---|
| git | 19 | 19 | 19 | 6 | 7 | 19 |
| workspace | 69 | 1 | 66 | 2 | 2 | 69 |
| crates.io | 550 | 550 | 550 | 549 | 550 | 206 |

- **Git sources** in the root `Cargo.lock`: 6 repositories, 8 `?rev=…#<commit>` pins (caliptra-cfi ×2, caliptra-dpe ×2, caliptra-infra, caliptra-sw, clundin25/rust-openssl, korran/ufmt).
- **The 66 workspace pages** (`caliptra_workspace_pages.txt`, crates.io API at 1 request per second): 64 return 404; `example/0.1.0` and `xtask/0.1.0` return 200 and are unrelated crates. A first run printed every line with the last crate's name, because curl's `-w` is global; the file is the second run, which prints each URL.
- **The git crates' own manifests** (cargo's git checkout cache on this host, all 8 commits present): caliptra-dpe `e63241c`'s `crypto`, `dpe` and `platform` declare no `license`; the rust-openssl fork declares `Apache-2.0` (openssl), `MIT` (openssl-sys), `MIT OR Apache-2.0` (openssl-macros); the ufmt fork declares `MIT OR Apache-2.0`.
- **Two-source coordinates:** none in any of caliptra-sw's three lockfiles.
- **Placeholders:** none of the 88 has a placeholder version, so all 88 were among the 730 deps.dev requests.

## A Cargo.lock and its cargo-auditable binary

`auditable_tree.sh` (cargo-auditable 0.7.7 through nix, anyhow 1.0.102 from the local registry cache), scanned `--offline`. Result: `auditable_tree_before.tsv`.

- `pkg:cargo/anyhow@1.0.102` (lockfile) and `pkg:cargo/anyhow@1.0.102?source=crates.io` (binary): one crate, two components.
- `pkg:cargo/waybill-fixture-app@0.1.0` (workspace, `website` only) and `…?source=local` (binary, crates.io `distribution` and `website`).

Upstream's `Source` (`rust-secure-code/cargo-auditable`, `auditable-serde/src/lib.rs` at `74ae2874`): "Serializes to "git", "local", "crates.io" or "registry"", with `Other(String)` for anything else.

## Two sources, one coordinate (synthetic)

One member depends on registry `waybill-fixture-x 0.1.0`, another on git `waybill-fixture-x 0.1.0`; `Cargo.lock` writes each dependency with its `(source)`. Result at main: one `pkg:cargo/waybill-fixture-x@0.1.0`, `waybill:source-type` `git`, no hash; both edges point to it.

## Consumers

`osv_qualifier_probe.sh`, output `osv_qualifier_probe.txt`: the OSV API and osv-scanner 2.7.1 give `pkg:cargo/openssl@0.10.72` 16 advisories with no qualifier and with each of `vcs_url`, `repository_url`, `download_url`; `pkg:generic/…?vcs_url=…` none; osv-scanner reads `pkg:github/…` as GitHub Actions. Spec 1046 measured the same for `pkg:hackage` with `vcs_url` (`specs/1046-haskell-overlay-identity/measurements/qualifier-match-probe-2026-11-13.txt`).

## Committed documents

`committed_documents_before.tsv`: every tracked CycloneDX document under `waybill-cli/tests/fixtures` with a `pkg:cargo` component that is not a plain crates.io crate (a non-registry source type, or any qualifier). 24 documents; jq over each, checked against the caliptra-sw document (88 found, as above). The fixture repository at the pin (`tests/fixtures.rev`, `891f6342`) has one non-crates.io source: `cargo/lockfile-v3`'s `my-fork`, `git+https://github.com/me/my-fork?branch=main#abcdef1234567890abcdef1234567890abcdef12`.

## Lockfiles name crates.io by its git index

This repository's own `Cargo.lock`, written by cargo 1.98.1 (whose default protocol is sparse), names crates.io as `registry+https://github.com/rust-lang/crates.io-index` 513 times and nothing else; its one other source is a git crate (`kusari-sandbox/sigstore-rs`, `?tag=v0.11.0-waybill-3#b6d9765…`).
