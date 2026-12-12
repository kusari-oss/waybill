#!/usr/bin/env bash
# T001: the committed test files that exercise each pre-join pass, found by
# what each pass reads or emits. Full lists are saved per pass; counts printed.
#   bash specs/1720-pre-join-pass-hooks/measurements/find_suites.sh
set -u
cd "$(dirname "$0")/../../.."
OUT=specs/1720-pre-join-pass-hooks/measurements/sites
PASSES=(
  "01|mark-uncontained|lost-catalogers|root-uncontained"
  "02|root-heuristic-warning|operator override recommended"
  "03|deps-dev-licences|deps\.dev added licenses|EnrichmentPass::Initial|unqueried_offline"
  "04|clearly-defined|ClearlyDefined added|--clearly-defined\""
  "05|deps-dev-graph|transitive dep-graph edges|declared-not-cached"
  "06|enriched-dedup|folded declared-not-cached|canonicalize_source_files_by_purl"
  "07|deps-dev-licences-post-graph|contributed by the dep-graph pass|EnrichmentPass::PostGraph"
  "08|enriched-design-source-reconcile|reconcile_design_source_tiers|waybill:reconciled"
  "09|early-tier-filter|\"--tier\""
  "10|pkg-alias|--pkg-alias"
  "11|bind-to-source|--bind-to-source"
  "12|identifiers|\"--repo\"|\"--git-ref\"|\"--image-id\"|waybill:identifier"
  "13|user-metadata|--creator|--metadata-file|--annotator"
  "14|supplement|--supplement-cdx"
  "15|reader-root-anchors|waybill:build-reference|declared_root_anchors|root_attach"
  "16|layer-digest|waybill:layer-digest"
  "17|workspace-member|waybill:workspace-member"
  "18|project-discovery|--project-discovery"
  "19|conclude-licenses|--conclude-licenses"
  "20|nix-eval-config|--nix-eval-system|--nix-allow-ifd"
  "21|closure-compilers|GHC compilers identified|waybill:compiler-identity|project-compiler"
  "22|stack-compiler|stack-compiler|stack\.yaml\.lock"
  "23|nixpkgs-haskell|waybill:nixpkgs-haskell"
  "24|nixpkgs-haskell-edges|haskell-runtime-closure|closure dependency edges|optional-mark"
)
for p in "${PASSES[@]}"; do
  IFS='|' read -r -a f <<< "$p"
  num=${f[0]}; name=${f[1]}; pat=$(IFS='|'; echo "${f[*]:2}")
  file="$OUT/pass-$num-$name.txt"
  grep -rlE --include='*.rs' -e "$pat" waybill-cli/tests | sort > "$file"
  echo "$num $name: $(wc -l < "$file" | tr -d ' ') files"
done
