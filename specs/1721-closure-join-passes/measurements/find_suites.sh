#!/usr/bin/env bash
# T001: the committed test files that exercise each join pass, found by what
# each pass emits or reads; and every test naming a join call. Full lists saved.
#   bash specs/1721-closure-join-passes/measurements/find_suites.sh
set -u
cd "$(dirname "$0")/../../.."
OUT=specs/1721-closure-join-passes/measurements/sites
PASSES=(
  "25|closure-merge|nix-closure: supplementing|nix-closure: degrading|--nix-closure"
  "26|closure-identity|nix-closure: identity pass|--no-hackage-lookup|hackage_url|WAYBILL_HACKAGE_URL"
  "27|closure-twin-merge|design/build twins merged|twin"
  "28|closure-ecosystem-identity|waybill:closure-ecosystem-identity"
  "29|closure-contents|waybill:closure-contents|waybill:closure-binary-identity"
  "30|closure-backport-identities|nix_drv|backport"
  "31|closure-graph-edges|contributing dependency edges|unanchored"
  "32|closure-root-heuristic-warning|operator override recommended"
)
for p in "${PASSES[@]}"; do
  IFS='|' read -r -a f <<< "$p"
  num=${f[0]}; name=${f[1]}; pat=$(IFS='|'; echo "${f[*]:2}")
  grep -rlE --include='*.rs' -e "$pat" waybill-cli/tests | sort > "$OUT/pass-$num-$name.txt"
  echo "$num $name: $(wc -l < "$OUT/pass-$num-$name.txt" | tr -d ' ') files"
done
CALLS='closure::emit::components\(|merge_closure_components\(|load_package_set\(|boot_set\(|closure_identity::reclassify\(|twin_merge::merge\(|run_closure_ecosystem_identity\(|run_closure_contents\(|qualify_backport_identities\(|log_backport_census\(|closure::graph::relationships\(|warn_if_root_heuristic_outranked\('
grep -rnE --include='*.rs' -e "$CALLS" waybill-cli/tests > "$OUT/tests-naming-join-calls.txt"
echo "tests naming join calls: $(wc -l < "$OUT/tests-naming-join-calls.txt" | tr -d ' ') lines in $(cut -d: -f1 "$OUT/tests-naming-join-calls.txt" | sort -u | wc -l | tr -d ' ') files"
