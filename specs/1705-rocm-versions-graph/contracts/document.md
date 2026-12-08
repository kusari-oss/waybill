# Contract: what a ROCm document says

| Question a consumer asks | Where the answer is |
|---|---|
| What source was this built from? | The component's source: repository and commit, through the native field research R4 picks. The derivation is `therock-manifest`. |
| Which binaries use `hip@7.14.60850`? | Follow edges: binary → `libamdhip64…` (file) → `hip@7.14.60850`. |
| Is `librocm_sysdeps_zstd.so.1` zstd? | Its file component depends on `zstd@1.5.7`, which carries zstd's CPE. |
| Is the protobuf in `rdc` the installed `protobuf@31.1.0`? | Either joined, with the evidence, or a recorded candidate with the reason it was not joined. |
| Is googletest in `rocprim_test` shipped product? | It carries `excluded` and lifecycle scope `test`, derivation `inherited`. |
| Which ROCm release is this? | The `waybill:therock-release` property of `pkg:github/rocm/therock@<commit>`; never a component's version. |
| Was rocBLAS built from `rocm-libraries@<pin>`? | rocBLAS's record keeps its version and has that repository and pin as its source; `rocm-libraries@<pin>` is its own component. |

**Unchanged:** every existing edge, PURL and version, and every document of a tree without these features.
