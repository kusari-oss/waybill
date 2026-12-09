# Quickstart: spec 1711

## Hashes on binaries

```sh
waybill sbom scan --path <tree with an unowned ELF> --format cyclonedx-json,spdx-2.3-json,spdx-3-json
python3 -I -B specs/1711-binary-hashes-version-files/measurements/hash_coverage.py waybill.cdx.json
echo waybill.spdx.json waybill.spdx3.json | tr ' ' '\n' > /tmp/l && \
  python3 -I -B specs/1711-binary-hashes-version-files/measurements/hashless_per_document.py /tmp/l
```

Expected: `no-hash 0`; every `with-hash` component's hash equals its PURL's `file-sha256`; `TOTAL 0`.

With `--no-hashes`, no component carries a hash.

## CMake version files

A tree with `lib/cmake/waybill-fixture-a/waybill-fixture-aConfig.cmake`, `…Config-version.cmake` (`set(PACKAGE_VERSION "1.2.3")`) and an export set naming `lib/libwaybill-fixture-a.so.1`:

```sh
waybill sbom scan --path <tree> --format cyclonedx-json
jq -r '.components[] | select(.name=="waybill-fixture-a") | .purl' waybill.cdx.json   # pkg:generic/waybill-fixture-a@1.2.3
```

An included version file: `waybill-fixture-c-config.cmake` containing `include(${CMAKE_CURRENT_LIST_DIR}/waybill-fixture-c-version.cmake)`. The component carries `waybill:cmake-version-included-by = lib/cmake/waybill-fixture-c/waybill-fixture-c-config.cmake`.

## CMake's own behaviour

`specs/1711-binary-hashes-version-files/measurements/cmake_probe.sh <empty dir on a case-sensitive filesystem>`.

## Tests

`cargo nextest run -p waybill --test binary_hashes_version_files`; baselines regenerate with `WAYBILL_UPDATE_BINARY_HASHES_VERSION_FILES=1`.
