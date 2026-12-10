# Spec 1714 T025: `unowned.jq` with containment counted as ownership.
# A binary is owned when its container, any `dependsOn` target, or a C227
# listing names a package with a version or a declared absence
# (`waybill:version-absence` `not-declared`), the same rule `unowned.jq`
# applies to edges. GPU device code and excluded scope are left out, as there.
def props: ((.properties//[])|map({(.name):.value})|add)//{};
def walk_p($p): .components[]? | ({c: ., p: $p}, (. as $x | walk_p($x)));
def packaged($y): $y != null
  and (($y.purl//"")|test("file-sha256")|not)
  and (($y.version//"") != "" or (($y|props)["waybill:version-absence"]//"") == "not-declared");
[walk_p(null)] as $cp
| ($cp|map({key:.c["bom-ref"], value:.c})|from_entries) as $by
| (.dependencies//[]|map({key:.ref, value:(.dependsOn//[])})|from_entries) as $deps
| ([$cp[]|.c|((props["waybill:embedded-path-binaries"]//"[]")|fromjson|.[].path)]) as $listed
| [$cp[] | .c as $x | .p as $p
   | select($x|props["waybill:binary-class"]) | select(($x|props["waybill:device-code"])|not)
   | select(($x.scope//"") != "excluded")
   | select(packaged($p)|not)
   | select([$deps[$x["bom-ref"]][]?|$by[.]|select(packaged(.))]|length == 0)
   | select((($x|props["waybill:source-files"])|fromjson)|map(. as $s|$listed|index($s))|all(. == null))
   | {path: (($x|props["waybill:source-files"])|fromjson)[0], reason: (($x|props)["waybill:orphan-reason"]//"")}]
