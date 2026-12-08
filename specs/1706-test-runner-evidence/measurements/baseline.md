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

### First run: [48065391254](https://github.com/kusari-sandbox/waybill-fixture-therock-sdk/actions/runs/48065391254)

The `frameworks` job failed: the Catch2 examples are not under `examples/` in its build tree. `postgresql-16` was not downloadable. The `rocm` and `debs` jobs completed.

| tree | held / failed | measured |
|---|---|---|
| ROCm SDK | **failed:** far more evidence than predicted | 1,708 ELF files; **579 programs** with evidence. googletest: `.symtab` 442, framework string 444, gtest_main's string 379, `.dynsym` 23, imported 2. Google Benchmark: 78 (`.symtab` and string). Catch2: 57. So the SDK's programs keep a `.symtab`, unlike Debian's packages. |
| GLib `-tests` packages | held | dbus 48/83, fwupd 30/30, gtk-4 144/149, glib 304/331, libsoup 39/42 import GLib's test functions |
| `librocprim-tests` | held | 51 of 52, googletest's main string and framework string |
| `librocthrust-tests` | **failed** | 0 of 160 even with framework strings: stripped, static, own `main`, no googletest text |
| controls | **failed: one false positive** | `libgtk-4-bin`: **`gtk4-encode-symbolic-svg` (a GTK build tool, product) imports one of `g_test_init` / `g_test_run`**. Every other control program has none. `libgtest-dev`, `libbenchmark-dev`, `libbenchmark-tools`, `catch2`, `doctest-dev` ship no ELF file (archives and headers). |

**Consequence.** The table mixed **runner** functions (what runs the tests: `g_test_run`, `testing::UnitTest::Run`, `Catch::Session::run`, `benchmark::RunSpecifiedBenchmarks`) with **init and helper** functions (`g_test_init`, `InitGoogleTest`). A product can call an init or helper function, as the GTK tool shows. The census now records each separately (`imported-runner`, `imported-init`, `symtab-runner`, …) and is run again. Prediction for the rerun: `gtk4-encode-symbolic-svg` carries `imported-init` only.

### Rerun: [48069459902](https://github.com/kusari-sandbox/waybill-fixture-therock-sdk/actions/runs/48069459902), all three jobs succeeded

| tree | held / failed | measured |
|---|---|---|
| `gtk4-encode-symbolic-svg` | **held** | `imported-init` only |
| gtest samples | **failed** for shared | static: `.symtab` runner and strings (10/10); stripped: strings only (10/10); **shared: 2 of 10** (the 8 using the shared `libgtest_main` import no runner) |
| benchmark program | held | static: runner and `benchmark_list_tests`; stripped: the string |
| Catch2 / doctest | partly held | Catch2: runner and `Catch2 v`, stripped keeps the string. doctest: runner in `.symtab`; **stripped: nothing** (the candidate string is absent) |
| framework installs | held | libraries only (`googletest-install-shared`: 4 libraries with evidence, 0 programs); the static installs and Ubuntu packages ship no ELF |
| `postgresql-16`, `postgresql-client-16` | — | not downloadable on the runner (`pgbench` is not measured) |

The rule chosen from this run is in `rule.md`.
