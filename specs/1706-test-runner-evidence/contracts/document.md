# Contract: what a document says about a shipped test or benchmark program

| Question | Answer |
|---|---|
| Is `rocfft-test` shipped product? | It is test-scoped (CycloneDX `scope: excluded`, C42 `test`, the SPDX test relationship and purpose), C62 `test-runner`. |
| Is `rocblas-bench`? | The same, C62 `benchmark-runner`, if the adopted rule covers it. |
| Why was `libgtest.so` in a `-dev` package left alone? | No adopted signal makes a framework library test (FR-006); C226 counts it as not scoped. |
| Is googletest in the ROCm SDK test? | Through spec 1705's every-copy rule, only if this feature scoped its last runtime containers. |
| A test program inside an installed Debian package? | Not scoped (FR-014); counted in C226 as `owned-by-os-package`. |

**Unchanged:** every document of a tree with no runner evidence, and every component another rule already scoped.
