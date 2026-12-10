# Quickstart: Licences for installed trees, and the document root for a TheRock install

## See it on a small tree

```sh
t=$(mktemp -d); mkdir -p "$t/share/doc/waybill-fixture-a" "$t/lib/cmake/waybill-fixture-a"
printf 'set(PACKAGE_VERSION "1.2.3")\n' > "$t/lib/cmake/waybill-fixture-a/waybill-fixture-a-config-version.cmake"
printf 'Copyright waybill fixture\n\nPermission is granted.\n' > "$t/share/doc/waybill-fixture-a/LICENSE"
waybill --offline sbom scan --path "$t" --format cyclonedx-json,spdx-2.3-json,spdx-3-json
jq -c '.components[] | select(.name=="waybill-fixture-a") | .licenses' waybill.cdx.json
jq -c '.hasExtractedLicensingInfos' waybill.spdx.json
jq -r '.metadata.properties[] | select(.name=="waybill:licence-coverage") | .value' waybill.cdx.json
```

**Expected:**
- One `LicenseRef-<id>` licence with the file's text and `url: "share/doc/waybill-fixture-a/LICENSE"`.
- The same text as `extractedText`, not the placeholder.
- C264 with `"attached":1`.

## Homebrew

A keg `Cellar/waybill-fixture-f/1.0/` holding `INSTALL_RECEIPT.json` and `.brew/waybill-fixture-f.rb` with `license any_of: ["MIT", "Apache-2.0"]`: the formula's declared licence is `MIT OR Apache-2.0`.

## TheRock root

A tree with `share/therock/therock_manifest.json` (`the_rock_commit` a 40-hex commit, `rocm_package_version` `9.9.0a20260101`), scanned without `--root-name`:
- the root is `pkg:generic/rocm@9.9.0a20260101`;
- `waybill:root-selection-heuristic` reads `therock-release`.

## Tests

```sh
cargo nextest run -p waybill --test installed_tree_licences --color never
WAYBILL_UPDATE_INSTALLED_TREE_LICENCES=1 cargo nextest run -p waybill --test installed_tree_licences   # regenerate
```

## SDK measurement

```sh
waybill --offline sbom scan --path <sdk> --format cyclonedx-json,spdx-2.3-json,spdx-3-json
python3 -I -B specs/1713-installed-tree-licences/measurements/attribution_predict.py <sdk> <base cdx>   # before the run
```
