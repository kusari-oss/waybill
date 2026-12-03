# Quickstart: checking spec 1682

## Synthetic tree, locally

The test builds every file at test time, with `waybill-fixture-*` names:

```text
tree/
  lib/waybill-fixture-k.hsaco        ELF64, e_machine 224, ET_DYN, e_flags 0x43 (gfx1150), EI_ABIVERSION 2
  lib/waybill-fixture-f.hsaco        same, e_flags 0xe3f (0x3f gfx90a, sramecc on 0xc00, xnack off 0x200) ⇒ gfx90a:sramecc+:xnack-
  lib/waybill-fixture-d.bc           bitcode, module triple amdgcn-amd-amdhsa (unabbreviated record)
  lib/waybill-fixture-h.bc           bitcode, module triple x86_64-pc-linux-gnu
  lib/waybill-fixture-b.co           uncompressed bundle: host + gfx90a + gfx942
  lib/waybill-fixture-c.co           CCOB v3, method 1 (header only)
  lib/libwaybill-fixture-host.so     host ELF with a .hip_fatbin section holding a 2-entry bundle
```

```sh
waybill sbom scan --path tree --format cyclonedx-json,spdx-2.3-json,spdx-3-json \
  --output cyclonedx-json=t.cdx.json --output spdx-2.3-json=t.spdx23.json --output spdx-3-json=t.spdx3.json
```

Expect:
- **`k.hsaco`:** `library`, C250 `{"kind":"code-object","targets":["gfx1150"]}`, no `waybill:linkage-kind`.
- **`f.hsaco`:** targets `["gfx90a:sramecc+:xnack-"]`.
- **`d.bc`:** `file`, C10 `llvm-bitcode`, C250 with `triple`.
- **`h.bc`:** no component.
- **`b.co`:** `file`, C10 `clang-offload-bundle`, C250 with three `entries` and targets `gfx90a`, `gfx942`.
- **`c.co`:** C250 with `compressed` and `"entries-read":false`.
- **`libwaybill-fixture-host.so`:** unchanged except for C251.

The three formats agree (`assert_parity`).

## SDK fixture, CI only

1. Dispatch `measure-full` in `kusari-sandbox/waybill-fixture-therock-sdk` with `waybill_ref=<this branch>` and `base_ref=main`.
2. Run the analysis:

   ```sh
   python3 -I -B specs/1682-gpu-device-code/measurements/analyze.py \
     <census-devicecode artifact>/devicecode.json <measure-full artifact>/branch.cdx.json
   ```

3. Check:
   - every AMDGPU ELF carries C250 with the census's target and no linkage kind (SC-001);
   - every GPU-triple bitcode file and every bundle is present (SC-002);
   - host components differ from `base` only by C251 (SC-005);
   - the three runs are identical (SC-006).

Never download or scan the SDK tarball locally.

## Corpus

Dispatch `public-corpus.yml` with `branch=<this branch>` and `regen_goldens=true`, and check the log's `scanned commit:`. The prediction (research R2) is that all 84 golden files are byte-identical.
