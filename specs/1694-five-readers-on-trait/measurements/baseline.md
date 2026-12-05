# Baselines (FR-003, SC-000)

Base commit: `9eddd9d5`. Written by `waybill-cli/tests/five_readers.rs` with `WAYBILL_UPDATE_FIVE_READERS_BASELINE=1` before any file under `waybill-cli/src` changed, then run without the variable: 10 tests run, 10 passed.

Every scan runs `--offline` with an empty `PATH` and a temporary `HOME`, so a host `go` cannot change a document (the Go baselines record `go-mod-why: skipped, no-toolchain`).

## Trees and their controls

| Baseline | Tree | The control asserts |
|---|---|---|
| `go` | two Go modules; one production import, one test-only import | `pkg:golang/…/lib@v1.2.0`; the test-only dependency has `scope: excluded`; the graph-completeness row; the second module |
| `yocto` | a layer with two recipes and an append | both recipe components with `openembedded=true`; `waybill:bbappend-applied` names the append |
| `pants-go` | `pants.toml` with a Go version pin; a third-party module root with a BUILD file | `pkg:generic/go@1.21`; a `waybill:pants-*` annotation on a Go component (the enrichment step ran) |
| `package-files` | one `.rpm`, one `.ipk`, `etc/os-release` | `pkg:rpm/fedora/…?…distro=fedora-40`; `pkg:opkg/…` |
| `package-files-capped`, `-distro` | the same with `--max-rpm-bytes 64`, `--rpm-distro waybillfixture` | no rpm component; the overridden namespace |
| `package-files-in-tar`, `-capped` | the same files at the root of a tar | the inner scan's rpm carries `distro=fedora-40`; the cap applies inside the archive |
| `other` | a `requirements.txt` only | nothing from the five |
| `package-files.census.json` | `repo report` on the package-files tree | both readers matched one file; the directory counts 2 components |

The fixture `.rpm` is built with a fixed build date and host and the `.ipk` with zero timestamps; a test asserts both are the same bytes on every build, since the tar baseline carries the archive's hash.

## PURL types each reader emits (for `covers()`)

| Reader | Types | Source |
|---|---|---|
| yocto | `generic` | `yocto` baseline |
| pants_go | `generic` | `pants-go` baseline (`pkg:generic/go@1.21`) |
| golang | `golang` | `go` baseline |
| rpm_file | `rpm` | `package-files` baseline |
| ipk_file | `opkg` | `package-files` baseline |

## Census at the base commit

`waybill repo report --offline --path <package-files tree> --output <file>`: `readers` lists `ipk_file` and `rpm_file` with `files_matched: 1` each and `components_emitted: null`; the `pkgs` directory has `components_emitted: 2`. Saved as `package-files.census.json`.

## Found while saving the baselines

`waybill:bbappend-applied` on a Yocto recipe component holds the append file's **absolute host path** (`<temp dir>/waybill-fixture-root/meta-waybill-fixture/…bbappend`). It is the same class of defect as #1843 (gradle). The baselines mask the scan root for that reason. Not fixed here; to be filed.

## Files

- `go.cdx.json` `3fc9440e870b715da7a665d7279a4f3d6658daa6c8e0a466d0a965ac22418f8c`
- `go.spdx.json` `f9ebbc7735e1b0418321ac21581351e2090004005e73e8c754786e9c1dbf6f4e`
- `go.spdx3.json` `b2991b9dafb24212a27c6f8ecd1877a4c7b766ca73abdcbf4a2d967acbf942d7`
- `go.warnings.txt` `92be1e70f4ff4002d02ed25ec66cd3d50a8bccafb3669d6f705f9d738379e713`
- `other.cdx.json` `7a92d63c35ef3c9b4c96551434f6801aad7943ba7fa35aac35d17d9ff72be398`
- `other.spdx.json` `e1794edd72609c82e0bcd36c7b62def74c4721a1a5db4dceea33ad3e1e2c3da3`
- `other.spdx3.json` `9ee75661726170b6ec8aecd112aba498c1de82ca2f8cd86649deccbf63d14a7d`
- `other.warnings.txt` `01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b`
- `package-files-capped.cdx.json` `ec9b950191b92742e804f89f062933c87325b1efac96fcc0a143ac0c8b1b14a3`
- `package-files-capped.spdx.json` `2e1461787ddd2d26ef5f875b720b37ccbcb328b9e94fcef3197b9e64d8289780`
- `package-files-capped.spdx3.json` `d1bb2594623429fa3ba77343029a9771a1f44598a796eedfe08ae407cafa35ea`
- `package-files-capped.warnings.txt` `b5fffcd052629c77ee6cde37ddd54b6f9543bf1ff82de1ba5ef77d953cc20bf0`
- `package-files-distro.cdx.json` `d212dd8223defa0a1fddb22aad9b3bfd0fd8bf34424da3623ef48fa66615c99d`
- `package-files-distro.spdx.json` `b7603a4f134fdcc14dcb80a031ccfa5fd9fec7ce76939e448e9554e793591fbf`
- `package-files-distro.spdx3.json` `3f84d8a7b9ae6b583fdecb8f491802e2938434fa03b154c96c0f21730c86d21c`
- `package-files-distro.warnings.txt` `99b86675f9395377d12cbdecd4d51c32d8acde617540d97009c0b159a2bd2532`
- `package-files-in-tar-capped.cdx.json` `636a9a48fc84c6a0e9f14e82692668ed8b6602f8a6ba13bb872e4adbeb644796`
- `package-files-in-tar-capped.spdx.json` `5ff4f1a07aae4629a8a5eb6cc073ddda2ec93de7d5d6687996c3a5ece9a89522`
- `package-files-in-tar-capped.spdx3.json` `a55f6e3d913ddcf491f68c0d3523054381b8f0c9b935b46d248cb0f634f00ff3`
- `package-files-in-tar-capped.warnings.txt` `4bd55811315a34db831e688b1d272a2223f2759bf3907401adfa61142d487d83`
- `package-files-in-tar.cdx.json` `3dfe2f6a0793cf55238ab2367830b89f7ce2a9253a988dca714f3b003991a4c6`
- `package-files-in-tar.spdx.json` `6e80ce707a6458a121880e21789818d5118fdc164a1c4f4817b15cbeb1052888`
- `package-files-in-tar.spdx3.json` `bf6528eebf6829afe0feed3ef694f4655d9b45de0271579cc76f22bd5e554f92`
- `package-files-in-tar.warnings.txt` `99b86675f9395377d12cbdecd4d51c32d8acde617540d97009c0b159a2bd2532`
- `package-files.cdx.json` `2858bc2bca85b3235234119d57d305fbc07a631eb1fce56fb5a09f5d41ec17ae`
- `package-files.census.json` `838ae09ff1d0f4fca5f1e45a21d140fb550e89ea1470b59562fca9466c7d1def`
- `package-files.spdx.json` `bcc2ba6c1d540fc7d69489986bf4496ad218e583bd1a0143bcc17fa447ec8872`
- `package-files.spdx3.json` `5866dfc16b3c2c1f0e5b7c907ac4f4ecf378024910449493409443e7d0c2ce08`
- `package-files.warnings.txt` `99b86675f9395377d12cbdecd4d51c32d8acde617540d97009c0b159a2bd2532`
- `pants-go.cdx.json` `393cd1e6b0ae8cf7b1f4a0f9041c18b8fda9cdebf156c4f053419f0fb02f5f5c`
- `pants-go.spdx.json` `1b2f9cdf832ec95241bc552dd567b39baa398e85538dc970f0628d70f41fad21`
- `pants-go.spdx3.json` `21f6460d805cbc1562b8ebb1f5756252e73844052ec8baa61c45866d09c939af`
- `pants-go.warnings.txt` `92be1e70f4ff4002d02ed25ec66cd3d50a8bccafb3669d6f705f9d738379e713`
- `yocto.cdx.json` `c99fb284e4c1c7b71531b45fb28422c2e202ddbe8686bb00c9d94abc583b8c06`
- `yocto.spdx.json` `620037744a59c38e5b9e09ca4071ef49b42da9b98a11e6d76581c0e26e407272`
- `yocto.spdx3.json` `8d06b22f38cb5f0e3ea0e344315efe819ba88be4b3010b1a7816c046b79b73be`
- `yocto.warnings.txt` `01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b`
