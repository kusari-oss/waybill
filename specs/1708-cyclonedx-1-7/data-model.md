# Data model

## CycloneDxVersion

`enum CycloneDxVersion { V1_6, V1_7 }`, default `V1_6`.

| Variant | CLI value | `specVersion` written | `sbom edit` label |
|---|---|---|---|
| `V1_6` | `1.6` | `"1.6"` | `cyclonedx-1.6` |
| `V1_7` | `1.7` | `"1.7"` | `cyclonedx-1.7` |

**Resolution:** `--cyclonedx-version`, else `WAYBILL_CYCLONEDX_VERSION`, else `V1_6`. Any other value is refused before the command runs.

## Where it travels

| Place | Rule |
|---|---|
| `sbom scan` → `ScanArtifacts.cyclonedx_version` → `CycloneDxConfig.version` → `specVersion` | the setting |
| each `--split` document (`ScanArtifacts::narrow`, `..self.clone()`) | the setting |
| `sbom generate` → `CycloneDxConfig.version` | the setting |
| `sbom edit` | the input's version, kept; label from `Format` |
| signing (`--sign-key`, keyless) | the document's version, kept (signing never writes `specVersion`) |
| SPDX 2.3, SPDX 3 | not affected |

## Accepted input versions

| Reader | Before | After |
|---|---|---|
| `--supplement-cdx` | 1.4, 1.5, 1.6 | 1.4, 1.5, 1.6, 1.7 |
| `sbom edit` | 1.6 | 1.6, 1.7 |
| signature verification, binding verification, trace binding | any | any (unchanged) |
