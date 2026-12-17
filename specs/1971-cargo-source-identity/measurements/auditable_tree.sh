#!/usr/bin/env bash
# Spec 1971: a tree holding a Cargo.lock and the binary cargo-auditable built
# from it. Needs nix (for cargo-auditable 0.7.7) and anyhow 1.0.102 in the
# local cargo registry cache (`--offline`). Usage: auditable_tree.sh <dir> <waybill>
set -euo pipefail
dir=$1; waybill=$2
mkdir -p "$dir/src"
cat > "$dir/Cargo.toml" <<'EOF'
[package]
name = "waybill-fixture-app"
version = "0.1.0"
edition = "2021"

[dependencies]
anyhow = "=1.0.102"
EOF
printf 'fn main() -> anyhow::Result<()> { println!("hi"); Ok(()) }\n' > "$dir/src/main.rs"
(cd "$dir" && nix shell nixpkgs#cargo-auditable -c cargo auditable build --release --offline -q)
mkdir -p "$dir/bin" && cp "$dir/target/release/waybill-fixture-app" "$dir/bin/" && rm -rf "$dir/target"
"$waybill" sbom scan --offline --path "$dir" --output "$dir.cdx.json"
jq -r '[.. | objects | select(has("purl") and (.purl|type=="string") and (.purl|startswith("pkg:cargo/")))
  | {purl, st:([.properties[]?|select(.name=="waybill:source-type" or .name=="waybill:cargo-auditable-source")|.name+"="+.value]|join(" ")),
     refs:([.externalReferences[]?|.type]|join(","))}] | unique_by(.purl)[] | "\(.purl)\t\(.st)\t\(.refs)"' "$dir.cdx.json"
