# Spec 1671 FR-001: per boot library (C218), its compiler, scope, tier, and
# whether the document root reaches it through components that are not
# `excluded`. Reads an emitted CycloneDX document only.
([..|objects|select(has("bom-ref"))]) as $c
| ($c|map({key:."bom-ref",value:.})|from_entries) as $m
| ((.dependencies//[])|map({key:.ref,value:(.dependsOn//[])})|from_entries) as $g
| .metadata.component["bom-ref"] as $root
| def boot($r): (($m[$r].properties//[])|map(select(.name=="waybill:boot-library-compiler").value)|first);
  def walk: . as $s
    | ($s + [$s[] as $r | ($g[$r]//[])[] | select(($m[.].scope//"") != "excluded")] | unique)
    | if length == ($s|length) then . else walk end;
  ([$root]|walk) as $live
| $c[] | select(boot(."bom-ref") != null)
| [boot(."bom-ref"), (.scope//"-"),
   ((.properties//[])|map(select(.name=="waybill:sbom-tier").value)|first),
   (if (."bom-ref"|IN($live[])) then "live" else "not-live" end)]
| @tsv
