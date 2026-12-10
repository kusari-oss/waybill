# Spec 1715 T011: predictions, written before any rule exists

Each figure is marked held or failed after the run (T015, T016, T021, T023).

## SDK (T023)

| ID | Prediction | Source |
|---|---|---|
| SC-001 | 58 catch_tests components become `named-by-test`. `kernel_composite_test.code` is among them, through `testhipModuleLoadUnloadFunc_exe` | `predicted-reach.tsv` |
| SC-002 | 270 rocrtst files, 246 components, become `named-by-test` through `bin/rocrtst64`'s segment `rocrtst` | `predicted-reach.tsv` |
| `named-by-test` total | 304 components; 328 `scoped` debug events, one per source path (the 2 rocm-debug-agent files are already test-scoped and change nothing) | probe |
| FR-007 | 30 `not-named` paths: the 3 catch_tests files and 27 memory-fault kernels (`probe.md`) | probe |
| SC-004 | 68 components become `installed-example-directory`: 41 in `libexec/hipblaslt-samples`, 27 in `share/rocprofiler-systems/examples`. The 14 installed-library records with a sample path stay runtime (research R7) | research R7 |
| `named-by-example` | 0: the samples carry tree names only as tokens | research R6 |
| SC-005 | `kept-runtime` empty, so the key is absent. 0 `held` events | probe |
| Other components | no other component changes scope, C62 or SPDX 3 purpose | |
| SC-008 sizes | each format +0.2% or less (CycloneDX 20,049,898 → at most about 20.09 MB) | research R11 |
| SC-008 time | within the noise of 3 alternating rounds | research R11 |

**Predicted SDK C226:**

```json
{"declarations":{"ctest":28,"exported-targets":3,"owned-by-os-package":0},"installed-tree":"recognised","locations":{"not-shipped":0,"outside-root":0,"resolved":1267,"unresolved":474},"not-named":["share/hip/catch_tests/chkUUIDInGrandChild_Exe","share/hip/catch_tests/hipDeviceGetP2PAttribute_exe","share/hip/catch_tests/uuidList","share/rocrtst/gfx1010/vector_add_memory_fault_kernels.hsaco", "… one per GPU-target directory, 27 in all …","share/rocrtst/gfx950/vector_add_memory_fault_kernels.hsaco"],"runner-evidence":{"catch2":{"already-scoped":55,"library":0,"scoped":2},"google-benchmark":{"already-scoped":0,"library":0,"scoped":78},"googletest":{"already-scoped":437,"library":2,"scoped":8}},"scoped":{"benchmark-runner":78,"ctest-declaration":432,"ctest-discovery-script":54,"exported-targets-test-package":22,"installed-example-directory":68,"named-by-test":304,"test-directory":94,"test-runner":10}}
```

## This spec's trees (T015, T021)

| Tree | Predicted change from its base baseline |
|---|---|
| `named_same_dir` | `named-by-test`: `waybill-fixture-helper` (W), `waybill-fixture-kernel.code` (P), `waybill-fixture-nested.code` (through the helper). `not-named`: `waybill-fixture-kernel.code.bak`, `waybill-fixture-lonely`, `waybill-fixture-sub.code`, `waybill-fixture-token`. C226 `scoped.named-by-test` 3 |
| `named_by_segment` | `named-by-test`: `share/waybill-fixture-kit/gfxa/kern.hsaco` only. The other `kern.hsaco`, `waybill-fixture-tool` (`bin`), `libwaybill-fixture-x.so` (`lib`, `src`, `build`) and `solo.hsaco` (program name only) are unchanged. `not-named` absent |
| `runtime_holds` | `named-by-test`: the test directory's `c.bin`. `kept-runtime`: `a.bin` (by `waybill-fixture-rt-user`, a name) and `b.so` (by `bin/waybill-fixture-linker`, a dependent). `lib/waybill-fixture-r2/hsaco/c.bin` unchanged. `not-named`: `waybill-fixture-rt-user` |
| `helper_chain` | `named-by-test`: `a`, `b`, `c`. `kept-runtime`: `d` (by `d-user`), `f` (by `f-user`), `e` (by `f`). `not-named`: `d-user`, `f-user` |
| `copies` | byte-identical: one component with two paths, one not named |
| `examples` | `installed-example-directory`: `s1`, `s2`, `e1`, `run-e2` (file tier), `e3` (`Examples/`). `named-by-test`: `s4` (Test wins). `named-by-example`: `e3.code` (segment `waybill-fixture-e3proj`). `kept-runtime`: `libwaybill-fixture-s3.so` (by `bin/waybill-fixture-app`). `not-named` absent |
| `examples_unrecognised` | byte-identical |
| `unlinked_neighbour` | byte-identical |
| `no_inputs` | byte-identical |

## Committed baselines outside this spec (T016, T021): 0 changes

Five suites have test-scoped components in their baselines:
- `binary_tier_cataloger`;
- `listed_binary_ownership`;
- `llvm_runtime_ownership`;
- `rocm_versions_graph`;
- `test_runner_evidence`.

In none of them does a runtime file component share a directory with a test-scoped one. Their test programs' `.rodata` holds their own path and framework strings, not other files' names, so the source-segment arm has nothing to reach.

No committed baseline holds a file component wholly under an FR-006 name in a recognised tree. The two corpus documents that have one, `npm-express` (`benchmarks/run`) and `haskell-language-server` (`bench/MultiLayerModules.sh`), are source trees, and so are not recognised.

Tests that assert C226 in code (`installed_test_scope`, `catch_discovery_scope*`) see no new rule apply, so their C226 is unchanged.

**Corpus:** 0 (research R10).

## Results

| Prediction | Held | Where |
|---|---|---|
| SC-001, SC-002: 304 `named-by-test`, 328 events, the predicted files, arms and namers | yes | `sdk-after.md` |
| FR-007: 30 `not-named` | yes | `sdk-after.md` |
| SC-004: 68 `installed-example-directory` | **no**: 67; `roctx` held by `lib/librocprof-sys.so` | `sdk-after.md` |
| `named-by-example`: 0 | yes | `sdk-after.md` |
| SC-005: `kept-runtime` empty | **no**: 1, `roctx` | `sdk-after.md` |
| SC-008 sizes: +0.2% or less | **no**: +0.45% / +1.35% / +1.53% | `sdk-after.md` |
| SC-008 time: within noise | wall: yes. user: **no**, +0.54 s median (0.8%), ranges apart | `sdk-after.md` |
| This spec's trees, each as listed | yes, all nine | `goldens.md` |
| Committed baselines outside this spec: 0 changes | yes: 11,001 tests passed | `goldens.md` |
| Corpus: 0 | in the PR description | |
