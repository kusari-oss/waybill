[ .. | objects | select(has("purl") and (.purl|type=="string") and (.purl|startswith("pkg:cargo/"))) ]
| map({purl, st: ([.properties[]? | select(.name=="waybill:source-type") | .value][0] // "registry"),
       role: ([.properties[]? | select(.name=="waybill:component-role") | .value][0] // null),
       refs: ([.externalReferences[]? | .type] | sort),
       lic: ([.licenses[]? | (.license.id // .license.name // .expression)] ),
       ddm: ([.properties[]? | select(.name=="waybill:deps-dev-match") | .value][0] // null),
       supplier: (.supplier.name // null)})
| unique_by(.purl)
