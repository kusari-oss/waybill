# Spec 1715 T001: the base

**Binary.** `target/release/waybill-base-1715`, built at `7c14accc`. The branch changes no production code: `git diff --stat 7c14accc HEAD -- waybill-cli/src waybill-common` is empty.

**Command.** `waybill --offline sbom scan --path <sdk> --format cyclonedx-json,spdx-2.3-json,spdx-3-json`, no `--root-name`, `RUST_LOG=info`. The SDK is ROCm SDK gfx1150 `7.14.0a20260612`, the same local copy as specs 1712–1714.

**Identity with spec 1714's after-run.** All three documents are identical to it once serial numbers, timestamps and tool versions are masked. Research's figures, taken from that document, therefore describe this base.

## Sizes

| Format | Bytes |
|---|---|
| CycloneDX | 20,049,898 |
| SPDX 2.3 | 16,169,900 |
| SPDX 3 | 23,145,545 |

## C226

```json
{"declarations":{"ctest":28,"exported-targets":3,"owned-by-os-package":0},"installed-tree":"recognised","locations":{"not-shipped":0,"outside-root":0,"resolved":1267,"unresolved":474},"runner-evidence":{"catch2":{"already-scoped":55,"library":0,"scoped":2},"google-benchmark":{"already-scoped":0,"library":0,"scoped":78},"googletest":{"already-scoped":437,"library":2,"scoped":8}},"scoped":{"benchmark-runner":78,"ctest-declaration":432,"ctest-discovery-script":54,"exported-targets-test-package":22,"test-directory":94,"test-runner":10}}
```

## C62 on `?file-sha256=` components

| Value | Components |
|---|---|
| (none) | 2,034 |
| `ctest-declaration` | 432 |
| `benchmark-runner` | 78 |
| `test-directory` | 65 |
| `ctest-discovery-script` | 54 |
| `exported-targets-test-package` | 22 |
| `test-runner` | 10 |

C226 counts 94 under `test-directory`. The other 29 are file-tier components, which carry no `?file-sha256=` PURL.

## Runtime file components, by unique PURL

| Directory | Expected | Measured |
|---|---|---|
| `share/hip/catch_tests` | 61 | 61 |
| `share/rocrtst` | 273 | 273 |
| `libexec/hipblaslt-samples` | 41 | 41 |
| `share/rocprofiler-systems/examples` | 27 | 27 |

## `inputs.jq`

| `--arg want` | Expected | Measured |
|---|---|---|
| `all` | 3,012 | 3,012 |
| `test` | 654 | 654 |
| `runtime` | 1,014 | 1,014 |
