# Quickstart: spec 1670

Re-run the probe (needs curl, jq, osv-scanner):

    specs/1670-ghc-compiler-identity/measurements/probe.sh

Read C249 from a closure document:

    jq -r '.metadata.properties[]|select(.name=="waybill:compiler-advisory-identity").value' out.cdx.json

Use it by hand. This is a consumer step; waybill itself queries nothing:

    curl -s -X POST https://api.osv.dev/v1/query \
      -d '{"version":"9.2.4","package":{"ecosystem":"GHC","name":"ghc"}}'

Gate:

    ./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' \
      --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
      prepr -- ./scripts/pre-pr.sh
