# Spec 1715: the probe's inputs, from one CycloneDX document of the scanned tree.
# Walks nested components (spec 1714 contains binaries in their packages).
#   jq -r --arg want all     -f inputs.jq waybill.cdx.json  # every binary's source paths
#   jq -r --arg want test    -f inputs.jq waybill.cdx.json  # test-scoped ELF (the namers)
#   jq -r --arg want runtime -f inputs.jq waybill.cdx.json  # runtime ELF (FR-004's namers)
def props: ((.properties//[])|map({(.name):.value})|add)//{};
def walk_c: .components[]? | (., walk_c);
walk_c
| select((.purl//"")|test("file-sha256"))
| select(props["waybill:binary-class"])
| if $want == "all" then (props["waybill:source-files"]//"[]")|fromjson|.[]
  elif $want == "test" then select(props["waybill:binary-class"]=="elf" and .scope=="excluded") | (props["waybill:source-files"]|fromjson|.[0])
  else select(props["waybill:binary-class"]=="elf" and (.scope//"required")!="excluded") | (props["waybill:source-files"]|fromjson|.[0])
  end
