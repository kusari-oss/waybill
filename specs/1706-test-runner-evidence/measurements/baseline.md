# T006: evidence at the base, predicted then measured

`census-1706.yml`, stage `evidence`, waybill `dee52f9a`. Three jobs:
- **rocm:** the pinned SDK, as in spec 1705.
- **debs:** the T005 test packages and the controls, extracted with no package database.
- **frameworks:** googletest 1.15.2, Google Benchmark 1.9.1, Catch2 3.7.1 and doctest 2.4.11, built from their release tarballs (sha256 recorded by this run). Their installs are controls (label `product`); googletest's samples, Catch2's and doctest's examples are labelled `test` and a minimal `BENCHMARK_MAIN` program `benchmark`, by construction. Each is built shared and static, with stripped copies.

Labels come only from provenance (FR-003): spec 1533's declarations, `installed-tests` directories, `*-tests` packages, the framework builds' own samples, and controls as product. What waybill scopes is recorded separately.

## Predictions (guesses, written before the run)

| tree | prediction |
|---|---|
| ROCm SDK, #1896's 10 | `hipblaslt-test`, `hipfft-test`, `rocfft-test`, `rccl-UnitTests` and `rdctst`: googletest string evidence (framework string, or gtest_main's) and no symbols (stripped). `rocblas-bench`, `rocblas-gemm-tune`, `hipsparse-bench`: **no evidence** (their own drivers, not a framework). rdctst's `libgtest.so` / `libgtest_main.so`: libraries defining googletest's runner in `.dynsym`. |
| ROCm SDK, programs already test-scoped by spec 1533 | most carry googletest string evidence |
| GLib `-tests` packages | ≥ 90% of programs import `g_test_*`; labelled test |
| `librocprim-tests` | 51 of 52 programs, googletest main string (as in the candidate run) |
| `librocthrust-tests` | with framework strings added: most of 160 programs carry googletest's flag-help string |
| controls (Ubuntu) | **0 programs with evidence.** `libgtest-dev` and `libbenchmark-dev` ship archives (not ELF) and headers; `libglib2.0-bin` and `libgtk-4-bin` products do not import `g_test_*`; `test`, `pgbench`, `redis-benchmark`, `sysbench`, `fio`: none |
| framework installs | libraries only: `libgtest.so`, `libgtest_main.so` (shared builds) and `libbenchmark.so` (if built shared) define runners. **No program** with evidence |
| gtest samples | shared: imported runner and main string; static: `.symtab` runner and strings; stripped: strings only |
| benchmark program | static: `.symtab` runner and `benchmark_list_tests`; stripped: the string only |
| Catch2 / doctest examples | runner defined (`.symtab`); strings uncertain (`Catch2 v` and doctest's version line may not be compiled in) |
| candidate rule "a **program** carrying any runner evidence" | 0 false positives; coverage of labelled test and benchmark programs ≥ 90% outside the no-evidence cases |
| the same rule over **libraries** too | false positives: the framework installs' libraries |

## Measured

(run ID, per tree, held or failed)
