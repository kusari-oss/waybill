#!/bin/sh
# Spec 1963 T014: the base documents output_shapes.py edits. waybill at this
# branch (no source change in spec 1963) scans a directory holding one file,
# this host's Homebrew OpenSSL 3.6.5 libcrypto.3.dylib, in three formats.
# Run from the repository root:
#     sh specs/1963-fingerprint-record-model/measurements/output_shapes.sh <out-dir>
#     python3 -I -B specs/1963-fingerprint-record-model/measurements/output_shapes.py <out-dir>
set -eu
out=$1
in=$(mktemp -d)
trap 'rm -rf "$in"' EXIT
mkdir -p "$in/lib" "$out"
cp "$(brew --prefix)/Cellar/openssl@3/3.6.5/lib/libcrypto.3.dylib" "$in/lib/"
cargo build -q -p waybill
HOME="$in/home" target/debug/waybill --offline sbom scan --path "$in" --no-deep-hash \
  --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
  --output "cyclonedx-json=$out/base.cdx.json" --output "spdx-2.3-json=$out/base.spdx23.json" \
  --output "spdx-3-json=$out/base.spdx3.json" 2>/dev/null
