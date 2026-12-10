# Base measurements (spec 1713)

**What was scanned.** The SDK scan is spec 1712's branch build at `c43139ed`, round 1 of `specs/1712-bsi-sha512-deployable-hash/measurements/sdk-after.md`. `main` `2fce5c36` differs from it only by `.github/dependabot.yml`.

The command was `waybill --offline sbom scan --path <sdk> --format cyclonedx-json,spdx-2.3-json,spdx-3-json`, with no `--root-name`. The SDK is ROCm SDK gfx1150 `7.14.0a20260612`, the same local copy as spec 1712 (tarball sha256 `efeb6b07…c8bc5a`).

## Licences in the SDK document

- **No component carries a licence:** 0 of 3,983 CycloneDX components have a `licenses` field. Of these, 2,796 are file components and 1,187 package components.

### Licence files in the tree

| Where | Count |
|---|---|
| Anywhere: files named `LICENSE*`, `COPYING*`, `NOTICE*` | 65 |
| `share/doc/<name>/` directories holding one | 53 |
| Licence files in those directories | 54 (109,182 bytes; largest 15,014) |
| `share/doc/NOTICES.txt`, outside any `<name>` directory | 40,897 bytes |

- **CMake's convention.** The directory name is CMake's `PROJECT_NAME`: `cmake --help-module GNUInstallDirs` gives `DOCDIR` as `DATAROOTDIR/doc/PROJECT_NAME`.
- **The same layout inside bundled prefixes:**
  - `lib/rocm_sysdeps/share/doc/<lib>` (4 directories);
  - `lib/rdc/grpc/lib/rocm_sysdeps/share/doc/<lib>` (2 directories).

### Attribution by exact name

- **34 of 53** `share/doc/<name>` directories equal the name of a package component. All 34 have versions: 32 from `cmake-package-version` and 2 from `therock-manifest`. No name has two distinct package URLs.
- **19 have no same-named component:** `amd-smi-lib`, `composablekernel`, `hip-asan`, `hipcc`, `hsa-amd-aqlprofile`, `miopen-hip`, `opencl`, `opencl-asan`, `rccl-tests`, `rdc`, `rocm-dbgapi`, `rocm-dbgapi-asan`, `rocm-debug-agent`, `rocm-smi-lib`, `rocminfo`, `rocprofiler-compute`, `rocr`, `roctracer`, `roctracer-asan`.
- **Fuzzy matching gets these wrong.** Removing `-`, `_` and suffixes, then matching substrings, maps `rocr` to `rocrand` and `rocroller`, and `roctracer` to a test target.
- **`Upstream-Name` would attribute to the wrong ecosystem.** `share/doc/amd-smi-lib/copyright` is a Debian machine-readable copyright file (`License: MIT`, `Upstream-Name: amdsmi`). `amdsmi` is the PyPI package `pkg:pypi/amdsmi@26.5.0+1b2a555677` (source `share/amd_smi`), not the CMake package `amd_smi@26.5.0.99999` that ships `libamd_smi.so`.

### Identifying a licence from its text

Results are in `licence_probe.py` and `licence_probe.txt`. The probe compares each file with the 699 licence texts of the `spdx` crate (0.10.9, feature `text`, 6.3 MB of source). These are plain texts, not SPDX matching templates.

- **"Contains the licence text" matched 8 files.** Three are certainly wrong, because their title line is "MIT License":
  - `hipblas` and `rocblas` came out as `BSD-3-Clause-Open-MPI`;
  - `miopen-hip` came out as `BSD-1-Clause`.

  `hipcub`, `rocsolver`, `rccl`, `rccl-tests` and `lib/rocrtst/lib/LICENSE` also came out as `BSD-1-Clause`; those five were not checked by hand. These files append third-party notices after the main licence, and a short licence's text appears inside a longer one.
- **Token-set similarity picks lookalikes.** `rocthrust`'s Apache License scores 0.99 against `Pixar`, an Apache-2.0 derivative.
- **`SPDX-License-Identifier` headers:** `composablekernel` (`MIT`) and `rocshmem` (`MIT`) in `share/doc`, and `lib/llvm/include/llvm/Support/LICENSE.TXT` (`Apache-2.0`).

## Root

- **The document's root is a placeholder:** `pkg:generic/sdk@0.0.0`, `waybill:root-selection-heuristic` = `{"confidence":0.3,"heuristic":"synthetic-placeholder"}`.
- **TheRock's own component is identified:** `pkg:github/rocm/therock@4230b2b515f3cd055f19e41da06cdf0b3b24b2de`, with C258 = `{"manifest":"share/therock/therock_manifest.json","rocm_package_version":"7.14.0a20260612","rocm_version":"7.14.0"}`.
- **Manifest keys:** `flags`, `github_job`, `github_run_id`, `rocm_package_version`, `rocm_version`, `submodules`, `the_rock_commit`. There is no GPU target key.
- **Root selection has no TheRock rule** (`generate/root_selector.rs`).
- **Neither CI view shows this:** the corpus harness passes `--root-name` for every target (`tests/corpus_harness_195/harness.rs:291`), and so does the fixture repository's measure workflow.

## Homebrew

Results are in `homebrew_census.py` and `homebrew_census.txt`, from this Mac's `/opt/homebrew/Cellar`, 174 kegs.

- **The reader emits no licence.** `brew.rs` sets `licenses: Vec::new()`, and a test notes "FR-011 deferred".
- **Every keg has `.brew/<formula>.rb`. 169 declare `license`:**

| Form | Count |
|---|---|
| a single SPDX id string | 136 |
| `any_of:`/`all_of:` on one line | 17 |
| multi-line `all_of: [ … ]`, nesting `{ any_of: [...] }`, `{ all_of: [...] }` and `any_of:` entries, with `#` comments | 13 |
| `"<id>" => { with: "<exception>" }` | 3 |
| none | 5 |

- **`share/doc/<dir>`:** in 28 kegs, 22 of them named as the formula. Only 9 have a licence file there. 161 kegs have a licence file at the keg root.

## BSI TR-03183-2 v2.1.0 licence mapping (§3.2.8, §8.1.13, §8.2)

- **Distribution licences (Table 3, required)** map to `acknowledgement: "concluded"` in CycloneDX and `hasConcludedLicense` in SPDX 3.
- **Original licences (Table 5, additional)** map to `acknowledgement: "declared"` and `hasDeclaredLicense`.
- **Effective licence (Table 6, optional)** is set by the SBOM creator.

On waybill's side:
- `ResolvedComponent.concluded_licenses` is filled only by external analysis (ClearlyDefined).
- `sbom scan --conclude-licenses` copies declared to concluded as an operator assertion, with `waybill:license-concluded-source = "operator-asserted"`.
- Without that flag, SPDX `licenseConcluded` is `NOASSERTION`.

## T002: base binary (`waybill-base-1713`, `2fce5c36`)

SDK, three formats, no `--root-name`, exit 0.

| | CycloneDX | SPDX 2.3 | SPDX 3 |
|---|---|---|---|
| size (B) | 19,190,731 | 15,789,427 | 21,561,524 |

These are byte-for-byte spec 1712's branch sizes (`specs/1712-…/measurements/sdk-after.md`), as expected: same code.

- **Components with a licence:** 0 in CycloneDX. In SPDX 2.3, 0 packages have a `licenseDeclared` other than `NOASSERTION`. In SPDX 3 there are 0 `hasDeclaredLicense` relationships.
- **Root:** `pkg:generic/sdk@0.0.0`, `{"confidence":0.3,"heuristic":"synthetic-placeholder"}`.

## T003: attribution prediction and `image-postgres16`

**SDK.** `attribution_predict.py` against the base document gives `attribution_predicted.txt`:
- **54 directories:** **35 attach** (33 at the root, `mxDataGenerator` by case, `mpfr` in `lib/rocm_sysdeps`), 19 `no-component`, 0 `several-components`.
- **1 loose file:** `share/doc/NOTICES.txt`.
- **Forms:**
  - `rocshmem` has `SPDX-License-Identifier: MIT`;
  - `composablekernel`'s header file (`MIT`) and `amd-smi-lib`'s DEP-5 `copyright` (`MIT`) are in directories with no component;
  - every other attached file is text.
- `half` and `rocm-cmake` attach to TheRock submodule components (`pkg:github/rocm/…`).

**`image-postgres16`.** The corpus pin `docker.io/library/postgres@sha256:4c9405bd…` (linux/amd64), filesystem from `docker export`, 142 dpkg `.list` files:

| Licence-named files under `usr/share/doc/*/` | 142 |
|---|---|
| Not named by any `.list`, as found | 3 |
| Not named after resolving symlinks | **0** |

- **The three:** 3 `usr/share/doc/<pkg>` directories are symlinks to another package's directory, and their files are named only under the target path.
- **No loose files** directly under `usr/share/doc`, and no other `share/doc` prefix.
- **With FR-010's resolved-path check**, the new cataloger sees nothing there: C264 is absent and the golden is unchanged. Without the check, these 3 files would reach it, which mutation (o) must catch.
- **Corrected at T026: the last sentence is wrong for waybill.** This probe walked the link paths, as `os.walk` does. The shared walker builds every child path from its directory's canonical path, so these 3 files reach the cataloger under the target package's directory, where its `.list` names them. They are claimed as found, and the resolved check is not needed for them. Mutation (o) survived `doc_dpkg`, which has this shape. It is killed by an unlisted symlink *file* instead (`measurements/mutations.md`).
