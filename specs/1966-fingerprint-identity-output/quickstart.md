# Quickstart: spec 1966

## See a symbol identification's evidence

```sh
waybill --offline sbom scan --path <tree with a library waybill identifies by symbols> \
  --format cyclonedx-json --output cyclonedx-json=out.cdx.json
jq '.. | objects | select(.purl? // "" | startswith("pkg:generic/")) | select(.evidence.identity[0].concludedValue?) | {purl, identity: .evidence.identity}' out.cdx.json
```

Each such component's identity entry concludes its package URL. Its `binary-analysis` method states how many of which set's symbols the file defines.

## See a version range

A statically linked program that uses part of OpenSSL and carries no version banner:

```sh
jq -r '.. | objects | select(.properties?) | .properties[] | select(.name == "waybill:version-range") | .value' out.cdx.json
# {"evidence":"series 3.5: …","range":"vers:generic/>=3.5.0|<3.6.0"}
```

The same value appears in SPDX 2.3 and 3.0.1 as an annotation. A component with a version never carries a range.

## Check the rule against the corpus

```sh
python3 -I -B specs/1966-fingerprint-identity-output/measurements/version_rule.py \
  --corpus-repo <identity corpus clone> --commit 9aa3669a21f8b2420a6a8f0751637796009dc90d
```

It prints every observed OpenSSL file that reaches the `libcrypto` set, its consistent series and range, and whether the range contains the file's true version (0 excluding at `9aa3669`).
