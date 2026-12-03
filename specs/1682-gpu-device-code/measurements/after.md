# After: spec 1682 on the ROCm SDK fixture and the corpus

Measured 2026-12-03, in CI only.

| Input | Identity |
|---|---|
| SDK re-measure | `measure-full` run 47054897631: branch `1682-gpu-device-code` at `39788521` (note-first targets) against `main` |
| Earlier re-measure | `measure-full` run 47050768997 at `e5329a82` (flags-only targets): the same `after.py` result, failures none |
| Census | census-devicecode run 47048016793, `devicecode.json` sha256 `97408a682fcfed8b0a3440c01ceb985546d3acb3a02eb7bb2660048a41ef2321` |
| SDK tarball | sha256 `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a` |
| Corpus | `public-corpus.yml` run 47050791624, `regen_goldens=true`; the log's `scanned commit:` is `e5329a82407b7de2292e0e494d6d2681a46096e4` |

## SDK: `after.py`, every file against the census

```text
## Spec 1682 after-measurement

census files checked: {'host': 713, 'code-object': 433, 'bundle-compressed': 69, 'bundle': 40, 'bitcode': 97, 'edges-to-new-device-code': 206}
components: base 2911, branch 3117, new 206 (all device code: True)
new components by kind: {'offload-bundle': 109, 'llvm-bitcode': 97}
hosts with C251: 713
scope of code objects under share/rocrtst: {'-': 297}
failures: none
```

- **SC-001:** all 433 code objects carry C250, and each target agrees with the census target for that file. None did before.
- **Where the targets came from:** the INFO line reports `targets_from_note=432 targets_from_flags=1`, identical in all three runs. The one file without a note target is the census's `extop_gfx1150.co`, and its flags give `gfx1150`. Every note target agrees with the census.
- **SC-002:** all 97 bitcode files carry C250 with the census `llvm-bcanalyzer` triple. All 40 uncompressed bundles list the census entries, and all 69 compressed bundles carry the census header version with `"entries-read": false`. That makes 206 new components, all device code. None was present before.
- **SC-003:** no C250 component has `waybill:linkage-kind` or a version.
- **C251:** all 713 hosts carry it, with the census section size, and the census entries or the compressed header.
- **SC-005:**
  - With C251 removed, and with C250 and C12 removed on code objects, every one of the 2,911 `base` components is identical in `branch`.
  - Each `base` ref's `dependencies` is unchanged except for 206 additions, which are the document root listing the new top-level device-code components. No edge was removed.
  - **Control (run 47050768997):** without that stripping, the same comparison reports 1,146 differing components (433 + 713). That is what this change predicts, and it shows the comparison sees content.
- **SC-006:** the three `branch-run*` CycloneDX documents are identical once serial number and timestamp are removed.
- **FR-006:** the 297 code objects under `share/rocrtst` keep no scope, as research R8 decided.

## SDK scan time

| Run | run 0 | run 1 | run 2 | median |
|---|---|---|---|---|
| 47054897631 base (`main`) | 22.99 s | 22.57 s | 22.60 s | 22.60 s |
| 47054897631 branch | 23.08 s | 23.04 s | 23.03 s | 23.04 s |
| 47050768997 base | 22.76 s | 22.51 s | 22.48 s | 22.51 s |
| 47050768997 branch | 22.96 s | 22.84 s | 22.99 s | 22.96 s |

Both runs put the branch about 0.44 s (1.9–2.0%) slower at the median, and in run 47050768997 every branch run is slower than every base run. That is the cost of reading the 206 device-code files. Reading the metadata note adds nothing measurable beyond it: the branch medians are 22.96 s and 23.04 s, with the base medians themselves moving by 0.09 s. The plan's target was "within the run-to-run spread", and it is narrowly missed. It is recorded here rather than hidden.

## Corpus (SC-004)

All 84 golden files (28 targets × 3 formats) regenerate unchanged at `e5329a82`, as research R2 predicted, and the corpus suite passes 38 of 38.

The later note-first commits change only how an AMDGPU code object's target is read. A local magic scan, and the committed goldens' component names, found no AMDGPU ELF in the corpus (research R2), so they cannot change a golden. Re-dispatched at the PR head anyway (`public-corpus.yml` run 47057212576, `regen_goldens=false`, the log's `scanned commit:` is `39788521a2c8467ce858ca0d56161d2e1a66c6c0`): the corpus suite passes 38 of 38 against the committed goldens.
