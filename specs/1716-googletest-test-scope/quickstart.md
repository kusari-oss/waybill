# Quickstart: spec 1716

## Run this spec's tests

```sh
cargo nextest run -p waybill --color never -E 'binary(framework_library_scope) | test(/s1716/)'
WAYBILL_UPDATE_FRAMEWORK_LIBRARY_SCOPE=1 cargo nextest run -p waybill --color never -E 'binary(framework_library_scope)'
```

## Rebuild and scan the controls

```sh
sh specs/1716-googletest-test-scope/measurements/build-controls.sh <out>
for t in gtest-install fed-rootfs deb-rootfs brew-prefix; do
  (mkdir -p <out>/scan-$t && cd <out>/scan-$t && \
   NO_COLOR=1 RUST_LOG=info,waybill::test_scope::framework_library=debug \
   waybill --offline sbom scan --path <out>/$t --format cyclonedx-json,spdx-2.3-json,spdx-3-json 2> stderr.txt)
done
grep 'waybill::test_scope::framework_library' <out>/scan-*/stderr.txt
```

## Read the result on the SDK

```sh
jq -r '.metadata.properties[]|select(.name=="waybill:test-scope-coverage").value|fromjson|.scoped["test-framework-library"]' waybill.cdx.json
jq -r 'def props: ((.properties//[])|map({(.name):.value})|add)//{}; def walk_c: .components[]? | (., walk_c);
  [walk_c|select((.purl//"")|startswith("pkg:generic/googletest"))|props["waybill:lifecycle-scope-derivation"]]|group_by(.)|map({(.[0]//"none"):length})|add' waybill.cdx.json
```
