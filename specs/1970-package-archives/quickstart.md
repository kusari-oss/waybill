# Quickstart: spec 1970

## A cached gem

```sh
mkdir -p g/cache g/meta && cd g/meta
printf -- '--- !ruby/object:Gem::Specification\nname: waybill-fixture-gem\nversion: !ruby/object:Gem::Version\n  version: 1.2.3\nplatform: ruby\nlicenses:\n- MIT\n' | gzip > metadata.gz
mkdir d && echo 'puts 1' > d/x.rb
tar -czf data.tar.gz -C d . && tar -cf ../cache/waybill-fixture-gem-1.2.3.gem metadata.gz data.tar.gz
cd .. && rm -rf meta
waybill --offline sbom scan --path . --format cyclonedx-json --output cyclonedx-json=o.json
jq -c '[.metadata.component.purl] + [.components[] | {purl, licenses, hashes: (.hashes|length)}]' o.json
# ["pkg:generic/g@0.0.0",{"purl":"pkg:gem/waybill-fixture-gem@1.2.3","licenses":[{"license":{"acknowledgement":"declared","id":"MIT"}}],"hashes":2}]
```

## Reproduce the measurements

```sh
python3.14 -I -B specs/1970-package-archives/measurements/crate_manifests.py ~/.cargo/registry/cache
sh specs/1970-package-archives/measurements/gem_metadata.sh "$(mktemp -d)"
```
