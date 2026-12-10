# Spec 1714: runtime host binaries no package owns, from one CycloneDX document.
# A binary component counts as unowned when it is:
#   not excluded (runtime);
#   linked by no edge to a package with a version or a declared absence of one;
#   listed by no component (C227 `waybill:embedded-path-binaries`);
#   not GPU device code (C250, #1807).
# Spec 1710's query counted listings on TheRock submodules only; a package's
# listing (spec 1534) is attribution too, so every component's is counted.
def props: ((.properties//[])|map({(.name):.value})|add)//{};
def walk_c: .components[]? | (., walk_c);
[walk_c] as $c
| ($c|map({key:.["bom-ref"], value:.})|from_entries) as $by
| (.dependencies//[]|map({key:.ref, value:(.dependsOn//[])})|from_entries) as $deps
| ([$c[]|((props["waybill:embedded-path-binaries"]//"[]")|fromjson|.[].path)]) as $listed
| def owner($x): [$deps[$x["bom-ref"]][]?|$by[.]|select(.!=null)|select(((.purl//"")|test("file-sha256"))|not)|select((.version//"")!="" or (props["waybill:version-absence"]//"")=="not-declared")];
[$c[]|select(props["waybill:binary-class"])|select(props["waybill:device-code"]|not)
 |select((.scope//"")!="excluded")
 |. as $x|select(owner($x)|length==0)
 |select(((props["waybill:source-files"]|fromjson)|map(. as $s|$listed|index($s))|all(.==null)))
 |{path:(props["waybill:source-files"]|fromjson)[0], type:.type, class:props["waybill:binary-class"]}]
