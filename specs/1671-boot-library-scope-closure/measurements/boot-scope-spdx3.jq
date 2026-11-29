# Spec 1671 FR-001 (T001a): per boot library (C218) in an emitted SPDX 3
# document, its compiler and the scope of every LifecycleScopedRelationship
# whose `to` names it ("-" when only plain Relationships reach it).
# Reads the emitted document only.
.["@graph"] as $g
| ([$g[] | select(.type=="Annotation") | (.statement|fromjson?) as $s
    | select($s.field=="waybill:boot-library-compiler") | {key:.subject, value:$s.value}] | from_entries) as $boot
| ([$g[] | select(.type=="LifecycleScopedRelationship") | .scope as $sc | .to[] | {k:., s:$sc}]
   | group_by(.k) | map({key:.[0].k, value:(map(.s)|unique|join(","))}) | from_entries) as $scoped
| ([$g[] | select(.type=="Relationship" and (.relationshipType|test("License")|not)) | .to[]] | unique) as $plain
| $boot | to_entries[]
| [.value, ($scoped[.key] // "-"), (if (.key|IN($plain[])) then "plain-in" else "no-plain-in" end)] | @tsv
