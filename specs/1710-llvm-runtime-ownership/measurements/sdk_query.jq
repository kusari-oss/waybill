# Spec 1710: the counts sdk-before.md predicts, from one CycloneDX document.
def props: ((.properties//[])|map({(.name):.value})|add)//{};
def walk_c: .components[]? | (., walk_c);
[walk_c] as $c
| ($c|map({key:.["bom-ref"], value:.})|from_entries) as $by
| (.dependencies//[]|map({key:.ref, value:(.dependsOn//[])})|from_entries) as $deps
| ([$c[]|select(props["waybill:therock-submodule"])|((props["waybill:embedded-path-binaries"]//"[]")|fromjson|.[].path)]) as $listed
| ([$c[]|select(props["waybill:source-mechanism"]=="cmake-package-config" or ((props["waybill:also-detected-via"]//"[]")|fromjson|index("cmake-package-config")))]) as $vl
| def owner($x): [$deps[$x["bom-ref"]][]?|$by[.]|select(.!=null)|select(((.purl//"")|test("file-sha256"))|not)|select((.version//"")!="" or (props["waybill:version-absence"]//"")=="not-declared")];
"versionless packages: \($vl|map(.purl)|join(", "))",
($vl[]|. as $p|"  \($p.name): \([$c[]|select([$deps[.["bom-ref"]][]?]|index($p["bom-ref"]))]|length) components depend on it"),
"lib/llvm binary components: \([$c[]|select(props["waybill:binary-class"])|select((props["waybill:source-files"]|fromjson)[0]|startswith("lib/llvm/"))]|length)",
"lib/llvm runtime components with no owner and no listing: \([$c[]|select(props["waybill:binary-class"])|select((.scope//"")!="excluded")|select((props["waybill:source-files"]|fromjson)[0]|startswith("lib/llvm/"))|. as $x|select(owner($x)|length==0)|select(((props["waybill:source-files"]|fromjson)|map(. as $s|$listed|index($s))|all(.==null)))]|length)",
"static libraries listed by a submodule: \([$c[]|select(props["waybill:binary-class"]=="ar")|select((props["waybill:source-files"]|fromjson)|map(. as $s|$listed|index($s))|any(.!=null))]|length)",
"bundled trees nested under static libraries: \([$c[]|select(props["waybill:binary-class"]=="ar")|.components[]?]|length)",
"records with a vcs reference: \([$c[]|select((props["waybill:source-mechanism"]//"")|test("cmake-package-version|pkg-config"))|select((.externalReferences//[])|map(.type)|index("vcs"))|.name]|unique|join(", "))",
(.metadata.properties[]?|select(.name=="waybill:installed-library-coverage")|.value|fromjson|"C225 exported-targets \(.["exported-targets"]|tostring)\nC225 package-config \(.["package-config"]|tostring)\nC225 embedded-paths \(.["embedded-paths"]|tostring)\nC225 file-package-edges \(.["file-package-edges"]|tostring)"),
(.metadata.properties[]?|select(.name=="waybill:cmake-find-coverage")|"C243 \(.value)")
