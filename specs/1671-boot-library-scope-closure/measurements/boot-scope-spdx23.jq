# Spec 1671 FR-001 (T001a): per boot library (C218) in an emitted SPDX 2.3
# document, its compiler and the relationship types that mention it, tagged
# by side ("as-subject" = spdxElementId, "as-object" = relatedSpdxElement).
# Reads the emitted document only.
def ann($p; $f): [($p.annotations//[])[].comment | fromjson? | select(.field==$f) | .value] | first;
.relationships as $rels
| .packages[]
| ann(.; "waybill:boot-library-compiler") as $c
| select($c != null)
| .SPDXID as $id
| ([$rels[] | select(.spdxElementId==$id and .relationshipType!="DESCRIBES") | "\(.relationshipType):as-subject"]
   + [$rels[] | select(.relatedSpdxElement==$id) | "\(.relationshipType):as-object"]
   | map(select(test("LICENSE")|not)) | unique | join(",")) as $types
| [$c, (if $types=="" then "-" else $types end)] | @tsv
