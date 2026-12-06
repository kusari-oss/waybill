# Baselines and predictions (FR-003, SC-000)

Base commit: `b3f0b0a0`. Written by `waybill-cli/tests/root_when_reader_lost.rs` with `WAYBILL_UPDATE_ROOT_WHEN_READER_LOST_BASELINE=1` before any file under `waybill-cli/src` changed, then run without the variable: 16 tests run, 16 passed.

No scan names its root. The lost reader is always npm, through a version 1 `package-lock.json` (C255 `{"cataloger":"npm","file":"<dir>/package-lock.json","reason":"unsupported-lockfile-version"}`), which removes every npm project of the scan; survivors are Python, Go and cargo projects. Each test also checks that the three formats name the same root and carry the same root-selection record.

## Every tree at the base commit

| Baseline | Tree | Root | Record | Kind |
|---|---|---|---|---|
| `a-control` | cargo in `rust/`, npm in `web/` | placeholder | `synthetic-placeholder` 0.3 | 1 no loss |
| `a-lost` | the same, and a v1 lockfile in `legacy/` | **the cargo crate** | none | **3 wrong** |
| `b-control` | Python in `app/` | the Python project | none | 1 |
| `b-lost` | the same, and a v1 lockfile in `other/` | **the Python project** | none | **3 wrong** |
| `c-stray-at-root` | Python at the root, v1 lockfile in `third_party/x/` | the Python project | none | 2 right |
| `d-stray-one-down` | Python in `app/`, v1 lockfile in `app/third_party/x/` | the Python project | none | 2 |
| `e-stray-beside-manifest` | Python in `app/`, v1 lockfile in `app/` | the Python project | none | 2 |
| `f-cargo-at-root` | cargo at the root, v1 lockfile in `third_party/x/` | the cargo crate | none | 2 |
| `g-lcp-control` | Go in `svc/` and in `svc/tools/gen/` | the `svc` module | `longest-common-prefix` 0.8 | 1 |
| `g-lcp-lost` | the same, and a v1 lockfile in `other/` | **the `svc` module** | `longest-common-prefix` 0.8 | **3 wrong** |
| `g-repo-root-control` | Python at the root, Go in `tools/gen/` | the Python project | `repo-root-main-module` 0.95 | 1 |
| `g-repo-root-lost` | the same, and a v1 lockfile in `other/` | the Python project | `repo-root-main-module` 0.95 | 2 |
| `g-ecosystem-control` | Python and Go, both at the root | the Go module | `ecosystem-priority` 0.7 | 1 |
| `g-ecosystem-lost` | the same, and a v1 lockfile in `other/` | the Go module | `ecosystem-priority` 0.7 | 2 |
| `h-split.roots.json` | the reproduction plus a second cargo project, `--split` | each document: its cargo crate | none | 2 |

Each tiebreaker's control asserts the rule's name in the record, so a tree that does not reach its rule fails. The first prefix tree did not (see `locations.md`, "Found on the way") and was rebuilt.

**The repo-root and ecosystem-priority rules cannot be made wrong by a loss elsewhere.** Their candidates are at the scan root, which contains anything that can be lost. The spec asked for a tree per inferring rule in which a lost reader changes the answer; for these two no such tree exists, and their `-lost` baselines are kind 2: they must not move.

## Predictions, written before any production change

For the three kind-3 trees, after the change:

| Baseline | Root | Record |
|---|---|---|
| `a-lost` | `pkg:generic/waybill-fixture-root@0.0.0` | `{"confidence":0.3,"heuristic":"synthetic-placeholder","lost-catalogers":["npm"]}` |
| `b-lost` | `pkg:generic/waybill-fixture-root@0.0.0` | the same |
| `g-lcp-lost` | `pkg:generic/waybill-fixture-root@0.0.0` | the same |

In each: the project that was the root becomes an ordinary component carrying its main-module role; no component is added or removed apart from the placeholder root itself; C255 is unchanged; the three formats agree; and the root's dependency list is still not claimed complete (spec 1692). `a-lost` should then match `a-control` in root and in heuristic and confidence.

Every other baseline, the split one included, byte-identical.

## Predictions against the result

Regenerated after the rule, the one call in the scan command and the record were in place.

| Baseline | Root | Record | C255 | Root's dependency claim | Other baselines |
|---|---|---|---|---|---|
| `a-lost` | as predicted | as predicted | unchanged | `incomplete` | |
| `b-lost` | as predicted | as predicted | unchanged | `incomplete` | |
| `g-lcp-lost` | as predicted | as predicted | unchanged | `incomplete` | |

Every other baseline, the split one included, byte-identical (16 tests, the 12 files of the three trees above the only ones changed).

**One mismatch on the first regeneration.** The prediction said the project that had been the root "becomes an ordinary component carrying its main-module role". In `a-lost` and `b-lost` it did not: the cargo crate, and the Python project, were in the SPDX documents and absent from the CycloneDX one. The CycloneDX builder decides for itself whether the lone main module was promoted to the root, by counting main modules (`generate/cyclonedx/builder.rs`, the rule #1170 and milestone 1377 each had to correct for their own rung). With the root now the placeholder it still dropped the lone main module from `components[]`, so the project was in the document nowhere. That is a twelfth consumer of "which project is the root" that `callers.md` did not list, because it does not call the ladder. Fixed: a main module the selector refused is not a promoted one. A cross-format check was added to every test of this file (the three formats hold the same packages), and it passes on the base-commit baselines too. After the fix the three trees match the prediction in every field listed.

**A second, found before any baseline changed.** The first form of the rule removed marked projects from the candidates before the ladder ran. `g-repo-root-lost` then changed: its root was the same, but with the marked Go module gone the single-project rule fired instead of the repo-root rule, and the record disappeared. A kind-2 baseline had moved, so the rule was changed to run the ladder as before and withdraw its choice only when the chosen project is marked.

**The scan command agrees with the documents.** The warning the scan command logs about its own selection names the placeholder as selected and the surviving projects as not chosen, in each of the three trees (`*.warnings.txt`).

## Files (after the change)

- `a-control.cdx.json` `bf3713d2623aaf77e7a9eb95adcd4ad05b63610584345ae73f09108bfbda82a3`
- `a-control.spdx.json` `d884039937a999acea29e7bd6f71d6809f6a90bf30b55d97ac22de5e8f374138`
- `a-control.spdx3.json` `838c1bf275905a6ee9cf16b26b137f6dd4c00020d132eff130b4dce841fa3518`
- `a-control.warnings.txt` `ccb48bafb2a27eb695464a518519d8856bef46aafc21404b98263944be906c2e`
- `a-lost.cdx.json` `4781816492f763c393e11c6a1e3e292a401e1b5bd7cbdec674c2e40c1a040de7`
- `a-lost.spdx.json` `87929d9f9b4370d44ba580cf45c19ebc296b5f098a4325b6a4ba84137f19fcf8`
- `a-lost.spdx3.json` `2321045f30c925ebc740beab4dedfe06982ae087c43bb1af59fe7a525cee34b6`
- `a-lost.warnings.txt` `297d3dbaeff9ed478092ac03ed1fb14a85ad9d78277ffd5c90aa4248d69dba51`
- `b-control.cdx.json` `94537b23a2eedf44325e65cddb1ee3283149f4ac919cd356e57f81cd4bf28868`
- `b-control.spdx.json` `6a61021700d54d7ead6d5afc12389053c0b6255e05153477624539f508e784da`
- `b-control.spdx3.json` `f004de27c68e6a58ee92848636e878adc70ecc35cf0c3d1423cb26af35c1c661`
- `b-control.warnings.txt` `01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b`
- `b-lost.cdx.json` `65a50670b56bd59e5fb4771d9ae11620e5db6b92fdc79461d62b7daa7ae11dcd`
- `b-lost.spdx.json` `078fef9a5959f61858265d399b0ed0c04193d7c7e2d8e5fc2d4bf446e9400af7`
- `b-lost.spdx3.json` `59700705500923279bb0cd9e60808b86921a21b8faecb8a128bb14a6e6379059`
- `b-lost.warnings.txt` `3bfb6b43641bf1103e03216904f7907a2f4d58e2f94f4fc18c8e535ee338ece8`
- `c-stray-at-root.cdx.json` `11fdaca501e2dab0e8de0e0391a47434a83d4b4d34a56f72e7fb4aa6ed405a32`
- `c-stray-at-root.spdx.json` `97c0983f8e5c1267d257809a5ee5a1bbae49fca4374982936405763025be0eff`
- `c-stray-at-root.spdx3.json` `c489be0dcb3199ff49263cf6ecd0e1387ecb614689704ae8db632db58cfe465f`
- `c-stray-at-root.warnings.txt` `323c7cfff1cc8c53b8997fe2573ee2f1958ea283f6938b57251e7ffb25ba1343`
- `d-stray-one-down.cdx.json` `711d2b7bb9e5fbb0e0844cd66807eef522c6d3df362be21fb427d23d646b57d3`
- `d-stray-one-down.spdx.json` `5e37075cb464110a4682470835c55e8951ecb4893f46bb0bb431b509a9ebb49b`
- `d-stray-one-down.spdx3.json` `b27dd2a9f9a3b7fde5157e71b6d8fc52b9c53143697bc1b4e39fef36eb685b1b`
- `d-stray-one-down.warnings.txt` `56f4a2b75cbf67835b40d797c44aa2fe8326802712b608e769aa72edabfd6b21`
- `e-stray-beside-manifest.cdx.json` `86722b6fe819dcf3ba626d591ecb4104fc8db191d7ed775d8b93aae6a1caf32c`
- `e-stray-beside-manifest.spdx.json` `485aed07fc7d8f2fa4148f823b9100bb97e52cbfa8784f26d32d60583e00e0a0`
- `e-stray-beside-manifest.spdx3.json` `45fe4a14c756ba01b5155eeb0b325a706f47187baaefa6b887a119a5740e7527`
- `e-stray-beside-manifest.warnings.txt` `5cf0b15695c42adfcf4ea0e8268139313efe26bc2d640a44eb7fffea4b59a26e`
- `f-cargo-at-root.cdx.json` `bfe0757835f132202a941c1f5d0bbf43a5600cfe41ca35bf70214da03c20a883`
- `f-cargo-at-root.spdx.json` `910399b71086c0079d2c353fffcf95619626376368b55aa54665fef03a3cde6b`
- `f-cargo-at-root.spdx3.json` `bead43d4ffca3b41e08b4aa124067c4d1b34e9bf63d92f54210f51e8a5e50e71`
- `f-cargo-at-root.warnings.txt` `323c7cfff1cc8c53b8997fe2573ee2f1958ea283f6938b57251e7ffb25ba1343`
- `g-ecosystem-control.cdx.json` `38c8f265fbe39b8a0c378674bc4c9380bc539fbb52f2f50c9e672afc9d67154d`
- `g-ecosystem-control.spdx.json` `715b378c856e54fcb58257952157a6138a9c96698233fffb5364cb1bef328408`
- `g-ecosystem-control.spdx3.json` `b8f0edcd7b14080d5d8e1c16d21ab7142ab762d9e2080d463dffab0ead216a15`
- `g-ecosystem-control.warnings.txt` `bf6129d4d5ba110554cf9c4a85a54d62d5ca51da7bf42e692b86647498301251`
- `g-ecosystem-lost.cdx.json` `9c7433657a7b003e05b72bf5d78070caa56a61b7a03c60a40f7fff2dd5ecf111`
- `g-ecosystem-lost.spdx.json` `f36c58af0aa4ae86f57ebd021ea55f62eb0c4b687c009ef7563cbd50ae685860`
- `g-ecosystem-lost.spdx3.json` `d430cfc7b831c4755d3fdaf97ae169ccfe1dd78e6ef4bbd7cb66b55feccc310e`
- `g-ecosystem-lost.warnings.txt` `9cac5ffc58c465c858204d1eb9f6e291977b8271fcb61b2282364156d0d53241`
- `g-lcp-control.cdx.json` `aa3ca58eba780da1a32e506d1709b584947aeeaf88db58a69e89c96c2c0bbb2d`
- `g-lcp-control.spdx.json` `1e61d3d26c6a200013a7a92fcc28658d55c1d0e7acf0b50d997f2d4805049d41`
- `g-lcp-control.spdx3.json` `55b2a19b2a65994b7e082c18f0019282332111694f383a1aa52bda773e715dea`
- `g-lcp-control.warnings.txt` `1fc064dc62364231b90a91a3b6b8580a09eddefeac999b27c029f072b494ff8b`
- `g-lcp-lost.cdx.json` `6ab523b25cf0b9261fd1f4ba2259910c42c60815482fa29e049e130c07c4e4ec`
- `g-lcp-lost.spdx.json` `31dbe7379294b071c8d2211e42fb2530083e03fb8abd6ef3f4a2e56c14ad1f73`
- `g-lcp-lost.spdx3.json` `504afca6348f9ecf01b5bd1a4b2b2d9649bb5d86c72473e48bcd36f0215d5614`
- `g-lcp-lost.warnings.txt` `739d3d36a323462844a527b0bbf0151ab27fd01e6ce3d84624f1ffa309fa6a5b`
- `g-repo-root-control.cdx.json` `219c97f7fc0f256231e44264bb500eb2ad5046641bb681c23606f5441bbef069`
- `g-repo-root-control.spdx.json` `073f0172e942803e7dfd25c52a36ae19f8f505bfd1da1d116e4712fa7ad4d72c`
- `g-repo-root-control.spdx3.json` `1cce91eb98183e69301c0f706436eb6db44da12d0e1f721ff449c4b5cd4948c5`
- `g-repo-root-control.warnings.txt` `78bef49deae4ac3b24a224d0d3d38727f10c3bbdaf2fb8ca2aad0f1063ada43f`
- `g-repo-root-lost.cdx.json` `476bb82510f0c62030f2979bc35319d31dc6f1c00bd232082d08d63677d691d8`
- `g-repo-root-lost.spdx.json` `609d07803ba4467e5c68ec583d107031508dfa99d8b2b381297f636d00d41178`
- `g-repo-root-lost.spdx3.json` `8eff2e034a4ffa4ab3485a9fbfcacdbce902670bf11a5dfa3b61b5cc836fd397`
- `g-repo-root-lost.warnings.txt` `5bf6914601b70b4fc8f9228455e62e1c5c662530d454c2e84503e87996bcbdc5`
- `h-split.roots.json` `3ebbafc75c79dec70c370f62bddd58717db17ed9f707178f453686d7f6d7e3d1`
