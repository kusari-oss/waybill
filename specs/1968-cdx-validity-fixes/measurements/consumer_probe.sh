#!/usr/bin/env bash
# Spec 1968 research R4: does a consumer read a license from `license.name`
# as it does from `license.id`? Four CycloneDX 1.6 documents differing only in
# one component's concluded license: SMAIL-GPL in id, SMAIL-GPL in name, MIT
# in id (listed control), prose in name (negative control). Scored by sbomqs
# (the quality tool the project already uses, milestone 770).
#
#   specs/1968-cdx-validity-fixes/measurements/consumer_probe.sh <out dir>
set -euo pipefail
out=$1; mkdir -p "$out"
for case in "id:{\"id\":\"SMAIL-GPL\"}" "name:{\"name\":\"SMAIL-GPL\"}" "id-listed:{\"id\":\"MIT\"}" "name-prose:{\"name\":\"waybill fixture licence\"}"; do
  label=${case%%:*}; lic=${case#*:}
  jq -n --argjson lic "$lic" '{bomFormat:"CycloneDX",specVersion:"1.6",serialNumber:"urn:uuid:3e671687-395b-41f5-a30f-a58921a69b79",version:1,
    metadata:{timestamp:"2026-01-01T00:00:00Z",tools:{components:[{type:"application",name:"waybill-fixture-tool",version:"1"}]},
      component:{type:"application",name:"waybill-fixture-root",version:"1","bom-ref":"root"}},
    components:[{type:"library",name:"waybill-fixture-lib",version:"1.0","bom-ref":"lib",purl:"pkg:generic/waybill-fixture-lib@1.0",
      licenses:[{license:($lic + {acknowledgement:"concluded"})}]}],
    dependencies:[{ref:"root",dependsOn:["lib"]},{ref:"lib",dependsOn:[]}]}' > "$out/probe-$label.cdx.json"
  printf '%-11s ' "$label"
  sbomqs score --json "$out/probe-$label.cdx.json" 2>/dev/null \
    | jq -r '[.files[0].comprehenssive[] | select(.category|test("Licen")) | .features[] | select(.key|test("comp_")) | "\(.key)=\(.score)"] | join(" ")'
done
