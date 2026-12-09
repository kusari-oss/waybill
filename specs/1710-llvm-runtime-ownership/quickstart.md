# Quickstart

```sh
cargo nextest run -p waybill --test llvm_runtime_ownership
# Baselines were saved at the base commit:
WAYBILL_UPDATE_LLVM_RUNTIME_OWNERSHIP=1 cargo nextest run -p waybill --test llvm_runtime_ownership
```

On the ROCm SDK (local copy), with spec 1709's scripts:

```sh
M=specs/1709-shipped-binaries-complete/measurements
$M/sdk_measure.sh target/release/waybill <sdk> <out>
$M/sdk_timing.sh <sdk> <out> 3 base=<base binary> branch=target/release/waybill
```

Compare before and after:
- `lib/llvm` components with no owner (142 → predicted in tasks);
- components depending on `pkg:generic/amddevicelibs` (64) and `pkg:generic/openmp`;
- static libraries listed by the `llvm-project` submodule;
- new bundled-tree components under static libraries.
