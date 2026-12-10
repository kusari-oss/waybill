# Spec 1714: binary components a package or TheRock submodule lists (C227)
# that still carry `waybill:orphan-reason` `unowned-binary`.
def props: ((.properties//[])|map({(.name):.value})|add)//{};
def walk_c: .components[]? | (., walk_c);
[walk_c] as $c
| ([$c[]|((props["waybill:embedded-path-binaries"]//"[]")|fromjson|.[].path)]) as $l
| [$c[]|select(props["waybill:orphan-reason"]=="unowned-binary")
       |select((props["waybill:source-files"]//"[]")|fromjson|map(. as $s|$l|index($s))|any(.!=null))
       |(props["waybill:source-files"]|fromjson)[0]]
