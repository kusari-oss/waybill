# Quickstart: spec 1968

## One package, one component

```sh
mkdir -p tree/gradle tree/maven
cat > tree/gradle/build.gradle <<'EOF'
dependencies { implementation 'com.amazonaws:aws-lambda-java-core:1.2.0' }
EOF
cat > tree/maven/pom.xml <<'EOF'
<project xmlns="http://maven.apache.org/POM/4.0.0"><modelVersion>4.0.0</modelVersion>
  <groupId>waybill.fixture</groupId><artifactId>waybill-fixture-hello</artifactId><version>1.0</version>
  <dependencies><dependency><groupId>com.amazonaws</groupId><artifactId>aws-lambda-java-core</artifactId><version>1.2.0</version></dependency></dependencies>
</project>
EOF
waybill --offline sbom scan --path tree --format cyclonedx-json --output cyclonedx-json=o.json
jq -c '[.. | objects | select(.purl? == "pkg:maven/com.amazonaws/aws-lambda-java-core@1.2.0") | {name, tier: ([.properties[]? | select(.name=="waybill:sbom-tier") | .value][0])}]' o.json
# [{"name":"aws-lambda-java-core","tier":"source"}]
```

## License identifiers per version

A component whose license is `SMAIL-GPL`:
- written as CycloneDX 1.6 (the default), it carries `{"license": {"name": "SMAIL-GPL", …}}`;
- with `--cyclonedx-version 1.7`, it carries `{"license": {"id": "SMAIL-GPL", …}}`.

Both documents validate against their official schema with the real license list.

## Reproduce the measurements

```sh
python3 -I -B specs/1968-cdx-validity-fixes/measurements/license_lists.py \
  waybill-cli/src/generate/cyclonedx/spdx-1.6.schema.json waybill-cli/src/generate/cyclonedx/spdx-1.7.schema.json \
  ~/.cargo/registry/src/*/spdx-0.10.9/src/identifiers.rs
git ls-files '*.json' | python3 -I -B specs/1968-cdx-validity-fixes/measurements/unlisted_ids.py \
  waybill-cli/src/generate/cyclonedx/spdx-1.6.schema.json waybill-cli/src/generate/cyclonedx/spdx-1.7.schema.json
specs/1968-cdx-validity-fixes/measurements/consumer_probe.sh /tmp/probe
```
