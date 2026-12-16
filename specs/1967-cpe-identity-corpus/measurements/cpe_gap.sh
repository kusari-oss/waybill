#!/usr/bin/env bash
# Spec 1967 (research R3): why versioned, non-file `pkg:generic` components
# carry no CPE, and which ones the new lookup would reach.
#
#   specs/1967-cpe-identity-corpus/measurements/cpe_gap.sh \
#     <corpus clone> <corpus commit> <out dir> <cdx document>...
#
# Run from the waybill repository root (it reads cpe_table.toml there).
# Classifies every versioned `pkg:generic` component without `?file-sha256=`
# and without a CPE:
#   row-but-no-cpe        its own name has a table row (version rules withheld it)
#   shared-name           two or more corpus libraries list its name
#   name-of-row-library   one library lists its name, and that library has a row
#   corpus-library-no-row one library lists its name; that library has no row
#   no-identity-data      no corpus library lists its name
# Then lists components whose CycloneDX `binary-analysis` value (spec 1966)
# names a library other than their own name: the symbol-evidence step.
set -euo pipefail
corpus=$1; commit=$2; out=$3; shift 3
mkdir -p "$out"

grep '^key' waybill-cli/src/generate/cpe_table.toml \
  | sed 's/.*"pkg:generic\/\(.*\)"/\1/' | sort -u > "$out/rows.txt"

# name <TAB> slug, every library's slug and names, from both directories.
for d in libraries symbols; do
  git -C "$corpus" ls-tree --name-only "$commit" "$d/" | grep -v '/index.json$' | while read -r p; do
    git -C "$corpus" show "$commit:$p" \
      | jq -r '[.slug] + (.names // []) | .[0] as $s | .[] | [., $s] | @tsv'
  done
done | sort -u > "$out/names.tsv"

q='[.. | objects | select(has("purl") and (.purl|type=="string") and (.purl|startswith("pkg:generic/"))
     and ((.version // "")|length > 0) and ((.purl|test("file-sha256="))|not))]
   | unique_by(.purl)[] | [(.purl|sub("@.*";"")|sub("^pkg:generic/";"")), (if .cpe then "cpe" else "nocpe" end)] | @tsv'
for f in "$@"; do
  jq -r "$q" "$f" | sed "s|^|$f\t|"
done > "$out/generic.tsv"

awk -F'\t' -v OFS='\t' '
  FILENAME==ARGV[1] { row[$1]=1; next }
  FILENAME==ARGV[2] { if (!(($1 SUBSEP $2) in seen)) { seen[$1 SUBSEP $2]=1; n[$1]++; lib[$1]=$2 } next }
  $3=="nocpe" {
    nm=$2
    if (nm in row) k="row-but-no-cpe"
    else if (n[nm]>1) k="shared-name"
    else if ((nm in lib) && (lib[nm] in row)) k="name-of-row-library(" lib[nm] ")"
    else if (nm in lib) k="corpus-library-no-row(" lib[nm] ")"
    else k="no-identity-data"
    print $1, $2, k
  }' "$out/rows.txt" "$out/names.tsv" "$out/generic.tsv" > "$out/classified.tsv"

for f in "$@"; do
  jq -r --arg f "$f" '.. | objects | select(.purl? and (.purl|startswith("pkg:generic/"))) | . as $c
    | [.evidence.identity[]?.methods[]?.value // empty | capture("set of pkg:generic/(?<lib>[^ ]+)$").lib] | unique[]
    | [$f, $c.purl, ., (if $c.cpe then "cpe" else "nocpe" end), ($c.version // "")] | @tsv' "$f"
done > "$out/symbol-libs.tsv"

echo "components: $(wc -l < "$out/generic.tsv"), with a CPE: $(awk -F'\t' '$3=="cpe"' "$out/generic.tsv" | wc -l)"
echo "without a CPE, by reason:"
awk -F'\t' '{k=$3; sub(/\(.*/,"",k); print k}' "$out/classified.tsv" | sort | uniq -c | sort -rn
echo "named by one library that has a row:"
awk -F'\t' '$3 ~ /^name-of-row-library/ {print "  " $2 " -> " $3}' "$out/classified.tsv" | sort | uniq -c
echo "symbol evidence naming another library (no CPE, versioned):"
awk -F'\t' 'FILENAME==ARGV[1]{row[$1]=1;next} {n=$2; sub(/^pkg:generic\//,"",n); sub(/[@?].*/,"",n);
  if (n!=$3 && $4=="nocpe" && $5!="") print "  " n " -> " $3 ($3 in row ? " (has a row)" : " (no row)")}' \
  "$out/rows.txt" "$out/symbol-libs.tsv" | sort | uniq -c
echo "table rows that are corpus libraries: $(cut -f2 "$out/names.tsv" | sort -u | comm -12 "$out/rows.txt" - | wc -l) of $(wc -l < "$out/rows.txt")"
echo "corpus libraries with no row: $(cut -f2 "$out/names.tsv" | sort -u | comm -13 "$out/rows.txt" - | tr '\n' ' ')"
