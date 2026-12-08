# FR-001: the base, predicted then measured

Census: `census/rocm_1705.py` and `.github/workflows/census-1705.yml` in the fixture repository, run at waybill `0328ccb0` on four trees. The SDK is the pinned tarball `therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz`. The three wheels are `rocm-sdk-{core,libraries,devel}` 10.1.0 from the stable index; each wheel's sha256 is recorded by this run and passed by every later one.

**Change from the spec:** the wheels are the stable index's 10.1.0, not nightlies. Stable releases stay downloadable at a fixed version, so before and after scan the same bytes. #1541 measured nightly `10.3.0a20261106`, so its counts are context, not a baseline.

## Predictions

Written before the run. Sources:
- SDK: fixture run 47273478711 (3,132 components; C225 attributed 605, no-versioned-match 223; exported targets attached 906; 445 googletest trees);
- #1541, #1893, #1894;
- the committed capture.

Ranges are guesses, labelled as such.

| | SDK | core | libraries | devel |
|---|---|---|---|---|
| a. components | ≈3,132; versioned ≈330 (313 installed-library components plus curated matches); commit-pinned 0 | ≈300; versioned ≤5 (#1541: 1 of 296 at a nightly) | ≈30, versioned ≤3 | thousands (the `_devel.tar` is opened); versioned ≈300 |
| b. C225 embedded-paths | no-versioned-match 223, attributed 605 | small or absent (needs a record) | absent | close to the SDK's |
| c. files one package lists | ≈900; with an edge to the package **0**; `libamdhip64` ≈886 incoming edges, `hip@7.14.60850` ≈22 | few | few | close to the SDK's |
| c. files several packages list | a few | 0 | 0 | a few |
| d. bundled tree beside a same-named record | 3–10 (protobuf, absl, re2 in rdc) | 0 | 0 | 3–10 |
| e. unscoped components nested in test containers | ≥435 | 0 | 0 | ≥435 if the tests ship in the tar, else 0 |
| e. nested in runtime containers | includes googletest's 10 | some | some | some |
| f. `librocm_sysdeps_*` files | ≈33 (#1541), every one with verdef `AMDROCM_SYSDEPS_1.0`; listed by a package ≈20 (those with exported targets or a `.pc` reached through a link name); unlisted ≈13 | ≈33 or 0 (only if core ships them) | 0 | ≈33 |
| g. manifest | `share/therock/therock_manifest.json`, 10 submodules | inside the core wheel's package directory | absent | absent |
| g. build paths `/build/<domain>/<subproject>/` | present in hundreds of ELF files | ≈92 (#1541's nightly) | ≈21 | hundreds |
| g. ELF files matching a submodule path | most of them under `rocm-libraries` and `rocm-systems`; `compiler/amd-llvm` for the LLVM tools | — | — | — |
| h. per submodule | `rocm-libraries`, `rocm-systems`: **several**. `llvm-project`: one or none. `half`, `libhipcxx`: none (header-only). `rocm-cmake`, `HIPIFY`, `rocgdb`, `spirv-llvm-translator`, `amd-mesa`: none | — | — | — |

## Measured

(Run ID, per-tree counts, and held / failed for each prediction.)
