# Spec 1716 T001: the base

**Code.** `git diff --stat 06f98b17 HEAD -- waybill-cli/src waybill-common` is empty, so this branch's production code is spec 1715's `06f98b17` (`main` at `299e6e5b`). The base binary is `target/release/waybill-after-1715`, and the base documents are spec 1715's SDK after-run (ROCm SDK gfx1150 `7.14.0a20260612`, `--offline sbom scan --path <sdk>`, no `--root-name`).

## Sizes

| Format | Bytes |
|---|---|
| CycloneDX | 20,140,992 |
| SPDX 2.3 | 16,388,681 |
| SPDX 3 | 23,500,410 |

## C226

`scoped`: `benchmark-runner` 78, `ctest-declaration` 432, `ctest-discovery-script` 54, `exported-targets-test-package` 22, `installed-example-directory` 67, `named-by-test` 304, `test-directory` 94, `test-runner` 10.

`runner-evidence`: `googletest` `{already-scoped: 437, library: 2, scoped: 8}`; `catch2` `{55, 0, 2}`; `google-benchmark` `{0, 0, 78}`.

## googletest

- **Copies:** 446 nested, with one PURL (`pkg:generic/googletest`) and one SPDX 2.3 package. 0 have a scope.
- **Containers by scope:** 444 `excluded` (test), 2 `required`.
- **The 2 runtime containers:**

| Component paths | Parent | Incoming edges | C45 | Nested |
|---|---|---|---|---|
| `share/rdc/rdctst_tests/libgtest.so`, `…/libgtest.so.1.14.0` | none | none | `unrecorded-vendoring-project` | `pkg:generic/googletest` |
| `share/rdc/rdctst_tests/libgtest_main.so`, `…/libgtest_main.so.1.14.0` | none | none | `unrecorded-vendoring-project` | `pkg:generic/googletest` |

- **Their directory:** `share/rdc/rdctst_tests/rdctst` (application, `test-runner`), the pair and its two links, and `rdctst.exclude`.
- **Names:** across spec 1715's committed probe output (654 test-scoped and 1,014 runtime ELF files), 0 whole-string or path names of `libgtest*.so*`.

## The other shared bundled trees (unchanged by this spec)

| PURL | Runtime containers | Test containers |
|---|---|---|
| `pkg:generic/abseil-cpp` | 42 | 20 |
| `pkg:generic/fmt` | 13 | 15 |
| `pkg:generic/ptl` | 5 | 11 |
