#!/usr/bin/env bash
# Spec 1994 (specify time). Scan each tree under SRC --offline with a fresh
# HOME, in all three formats; one block per tree: C104, C105, C255, the
# components by package-URL type, and the scan's WARN lines. `tier` is
# scanned in three --tier modes (with a copy of /bin/ls as its binary),
# `split-*` with --split --output-dir from an empty working directory, and
# `rpm-bdb` with --include-legacy-rpmdb.
# Usage: probe.sh WAYBILL SRC OUT  (SRC = this directory's trees/; the rpm trees
# are built from the fixtures cache)
set -u
WB=$1; SRC=$2; OUT=$3; rm -rf "${OUT:?}"; mkdir -p "$OUT/trees"
cp -R "$SRC/." "$OUT/trees/"; T=$OUT/trees; cp /bin/ls "$T/tier/bin/waybill-fixture-tool"
# The rpm trees use the bench fixtures' 11-package rpmdb.sqlite (tests/fixtures.rev).
FX=${WAYBILL_FIXTURES_DIR:-$HOME/.cache/waybill/fixtures/$(cat "$(dirname "$0")/../../../tests/fixtures.rev")}
for t in rpm-plain rpm-wal rpm-wal-empty; do
  mkdir -p "$T/$t/var/lib/rpm" "$T/$t/etc"
  cp "$FX/rpm/rhel-image/var/lib/rpm/rpmdb.sqlite" "$T/$t/var/lib/rpm/"
  cp "$FX/rpm/rhel-image/etc/os-release" "$T/$t/etc/os-release"
done
# A WAL file with content the reader does not apply, and an empty one (nothing unread).
printf 'waybill-fixture-wal-frames' > "$T/rpm-wal/var/lib/rpm/rpmdb.sqlite-wal"
: > "$T/rpm-wal-empty/var/lib/rpm/rpmdb.sqlite-wal"
summary() {  # doc.cdx.json err
  jq -r '
    def mp($n): [.metadata.properties[]? | select(.name==$n) | .value] | first // "-";
    "  C104=\(mp("waybill:graph-completeness"))  C105=\(mp("waybill:graph-completeness-reason"))",
    "  C255=\(mp("waybill:cataloger-failures"))",
    "  components: \([..|objects|select(has("purl"))|.purl|split(":")[1]|split("/")[0]]|group_by(.)|map("\(.[0])=\(length)")|join(" "))",
    "  scan-ambiguity mentions: \(tostring|[scan("scan-ambiguity")]|length)"' "$1"
  perl -pe 's/\e\[[0-9;]*m//g; s/^\S+\s+WARN\s+/WARN /' "$2" | grep '^WARN ' | sed -E "s#$T/#<trees>/#g" | cut -c1-220 | sort -u | sed 's/^/  /'
}
scan() {  # name out-prefix extra-args...
  local t=$1 o=$2; shift 2; local h="$OUT/$o.home"; mkdir -p "$h"
  env HOME="$h" WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z "$WB" --offline sbom scan --path "$T/$t" --no-deep-hash "$@" \
    --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
    --output "cyclonedx-json=$OUT/$o.cdx.json" --output "spdx-2.3-json=$OUT/$o.spdx.json" --output "spdx-3-json=$OUT/$o.spdx3.json" > /dev/null 2> "$OUT/$o.err"
  echo "  exit=$?"
}
for t in $(cd "$T" && ls); do
  case "$t" in
    tier)
      for m in all source-and-binary source-only; do echo "== tier --tier=$m"; scan tier "tier-$m" --tier=$m; summary "$OUT/tier-$m.cdx.json" "$OUT/tier-$m.err"; done ;;
    split-*)
      echo "== $t --split --output-dir"; mkdir -p "$OUT/$t.cwd" "$OUT/$t.out" "$OUT/$t.home"
      ( cd "$OUT/$t.cwd" && env HOME="$OUT/$t.home" "$WB" --offline sbom scan --path "$T/$t" --split --output-dir "$OUT/$t.out" --format cyclonedx-json > /dev/null 2> "$OUT/$t.err"; echo "  exit=$?" )
      echo "  in the working directory: $(ls "$OUT/$t.cwd" | tr '\n' ' ')"
      echo "  in --output-dir: $(ls "$OUT/$t.out" | tr '\n' ' ')" ;;
    rpm-bdb)
      echo "== $t --include-legacy-rpmdb"; scan "$t" "$t" --include-legacy-rpmdb; summary "$OUT/$t.cdx.json" "$OUT/$t.err" ;;
    *)
      echo "== $t"; scan "$t" "$t"; summary "$OUT/$t.cdx.json" "$OUT/$t.err" ;;
  esac
done
