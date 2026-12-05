# Where waybill's version reaches an output (spec 1691, FR-001, FR-003)

**Read at `main` `58db3028` (0.20.1), 2026-12-04, before any change.** `grep -rn` over `waybill-cli/src` and `waybill-cli/build.rs` for `VERSION`, `TOOL_VERSION`, `CARGO_PKG_VERSION` and `mikebom_version`, every hit read.

## Sites

| Site | Writes | A committed fixture depends on it |
|---|---|---|
| `cli/scan_cmd.rs` (`OutputConfig.mikebom_version`) | the one value the SPDX 2.3, SPDX 3 and OpenVEX emitters read: SPDX 2.3 annotator and document-namespace hash (`generate/spdx/document.rs`), SPDX 3 tool name and identifier hash (`generate/spdx/v3_document.rs`), OpenVEX author and id hash (`generate/openvex/mod.rs`) | yes: 22 goldens |
| `generate/cyclonedx/metadata.rs` | CycloneDX `metadata.tools` version | yes: 11 goldens and `pkg_alias_binding/image-baz.cdx.json` |
| `generate/split.rs::env_pkg_version` | split manifest `waybill_version`, and the version of each sub-document | no fixture; `scan_split_basic.rs` asserts it is a string |
| `config::TOOL_VERSION` → `attestation/builder.rs` | attestation tool version | no |
| `edit/spdx23.rs` | annotator on annotations `sbom edit` adds | reads `CARGO_PKG_VERSION` directly, ignoring the build-time override |
| `edit/derivation.rs` | the derivation record's tool | same |
| `report/mod.rs` | the report's tool version | same |
| `main.rs` (clap) | `--version` | no |
| `enrich/clearly_defined_client.rs`, `scan_fs/package_db/golang/proxy_fetch.rs`, `scan_fs/oci_pull/registry.rs`, `scan_fs/binary/fingerprints/fetch.rs` | user-agent strings | no |
| `lib.rs` | a second include of the generated file, for tests of the library target | no |

Research R2's table was right; the split manifest row is added here.

## Fixtures that state the version: 34

`grep -rlE 'waybill-0\.20\.1|"version": "0\.20\.1"' waybill-cli/tests/fixtures` lists 37 files. 34 state waybill's version: 11 each under `golden/cyclonedx`, `golden/spdx-2.3`, `golden/spdx-3`, and `pkg_alias_binding/image-baz.cdx.json`. The other 3 are corpus goldens (`haskell-language-server`, `nix-closure-slacklinker`, `pants-example-javascript`) in which some scanned dependency happens to be at version 0.20.1; they do not name waybill and did not change at the last bump. A sweep for the tool's version must therefore check that the object names waybill, as the old version-only check did.

| Harness | Fixtures |
|---|---|
| `tests/cdx_regression.rs` | 11 `golden/cyclonedx/*.cdx.json` |
| `tests/spdx_regression.rs` | 11 `golden/spdx-2.3/*.spdx.json` |
| `tests/spdx3_regression.rs` | 11 `golden/spdx-3/*.spdx3.json` |
| `tests/pkg_alias_binding_us1.rs` | `pkg_alias_binding/image-baz.cdx.json` |

All four build their command through `common::normalize::apply_fake_home_env`, at one place each.

**A fifth, found by the gate, not by this survey:** `tests/format_dispatch.rs` compares a default-format scan with `golden/cyclonedx/cargo.cdx.json`. It has no golden of its own, so the fixture grep did not lead to it. Its `run_scan_in` sets the switch too.

## Tests that assert the real version

- `tests/waybill_version_override.rs`: the build-time override; reads `--version`.
- `tests/ebpf_lockfile_version.rs`: the eBPF lockfile's version equals `CARGO_PKG_VERSION`.
- `tests/scan_split_basic.rs`: the manifest's `waybill_version` is a string (not a value).
- No other test compares an output with `CARGO_PKG_VERSION` or `version::VERSION` (`grep -rn 'CARGO_PKG_VERSION\|version::VERSION' waybill-cli/tests`: the two files above).
