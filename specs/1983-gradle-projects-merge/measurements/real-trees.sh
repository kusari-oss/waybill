#!/usr/bin/env bash
# Spec 1983 (T021): scan the measured trees with one binary.
#
#   real-trees.sh <waybill binary> <out dir> <opfab checkout> <solr checkout> <bench fixture>
#
# Offline, an empty HOME (and GOMODCACHE/GOPATH, as the quality harness sets
# them), CycloneDX. opfab and solr with no override (the subject is what the
# selector picks); solr again with the quality harness's --root-name and
# --root-version; the bench fixture in the bench's default mode (deep hashing).
set -euo pipefail
B=$1 OUT=$2 OPFAB=$3 SOLR=$4 BENCH=$5
mkdir -p "$OUT"
scan() {
  local name=$1 dir=$2; shift 2
  local home="$OUT/home-$name"
  rm -rf "${home:?}"; mkdir -p "$home"
  HOME="$home" GOMODCACHE="$home" GOPATH="$home" "$B" --offline sbom scan --path "$dir" \
    --format cyclonedx-json --output "$OUT/$name.cdx.json" "$@" 2>"$OUT/$name.log"
}
scan opfab "$OPFAB" --no-deep-hash
scan solr "$SOLR" --no-deep-hash
scan solr-quality "$SOLR" --root-name gradle-apache-solr --root-version 28c1bc1
scan bench "$BENCH"
