# Quickstart: checking spec 1971

## A git crate (US1)

```sh
mkdir -p t/src && cd t
cat > Cargo.toml <<'EOF'
[package]
name = "waybill-fixture-app"
version = "0.1.0"
edition = "2021"
EOF
touch src/main.rs
cat > Cargo.lock <<'EOF'
version = 3

[[package]]
name = "waybill-fixture-app"
version = "0.1.0"
dependencies = ["waybill-fixture-fork"]

[[package]]
name = "waybill-fixture-fork"
version = "0.1.0"
source = "git+https://github.com/waybill-fixture/fork.git?branch=main#0123456789abcdef0123456789abcdef01234567"
EOF
waybill sbom scan --offline --path . --output t.cdx.json
jq '.components[] | select(.name=="waybill-fixture-fork") | {purl, supplier, externalReferences}' t.cdx.json
```

Expected:
- `purl` carries `vcs_url` naming `…/fork.git` at `0123456…`;
- one `vcs` reference with that location;
- no `distribution`, no `website`, no `supplier`.

The edge `waybill-fixture-app → waybill-fixture-fork` targets the qualified URL.

## A workspace crate (US2)

On the same tree, `waybill-fixture-app` has no `website`, `distribution` or supplier. Online with an empty `WAYBILL_DEPS_DEV_CACHE_DIR`, nothing is sent to deps.dev for either crate (the cache directory stays empty), and both carry `waybill:deps-dev-outcome` `not-queried:source-not-indexed`.

## A binary and its lockfile (US3)

`measurements/auditable_tree.sh <dir> <waybill>` builds the tree with cargo-auditable and scans it. Expected: one `pkg:cargo/anyhow@1.0.102`, no `?source=crates.io` component.

## caliptra-sw (SC-001, SC-002)

Scan caliptra-sw (`caliptra-1.x` at `8a529ebc`, with submodules) online with an empty deps.dev cache, then compare with `measurements/caliptra_non_crates_io_before.jsonl` using `measurements/cargo_census.jq`. Expected:
- none of the 88 git and workspace crates carries a crates.io reference, supplier or deps.dev data;
- 19 name their commit;
- the deps.dev line says `attempted=642`.
