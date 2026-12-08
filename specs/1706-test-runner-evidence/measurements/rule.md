# T007: the rule

Measured by run [48069459902](https://github.com/kusari-sandbox/waybill-fixture-therock-sdk/actions/runs/48069459902), at waybill `dee52f9a`, fixture `fe6674f`. Coverage and false positives are counted against provenance labels only (FR-003); `unknown` counts toward neither.

## Candidate evidence, and what it separates

| evidence | where it survives | in a product? |
|---|---|---|
| a framework's **runner** imported (`g_test_run`, `testing::UnitTest::Run`) | dynamically linked frameworks: every GLib test package; googletest programs with their own `main` linked to `libgtest.so` | none of the controls |
| a framework's **init** only (`g_test_init`, `InitGoogleTest`) | — | **yes**: GTK's `gtk4-encode-symbolic-svg`, a shipped build tool, imports `g_test_init` and not the runner. **Rejected as evidence.** |
| a runner **defined** (`.dynsym` or `.symtab`) | statically linked, unstripped: the ROCm SDK (googletest 442, Google Benchmark 78, Catch2 57), the framework builds | the frameworks' own libraries (`libgtest.so` and the rest): **libraries**, never programs |
| a **framework string** (googletest's flag help, Google Benchmark's `benchmark_list_tests`, Catch2's `Catch2 v`) | statically linked, **including stripped**: googletest's own-`main` program stripped still carries googletest's help text | the frameworks' own libraries only |
| googletest's **own `main`** string (`Running main() from`) | `gtest_main` linked statically: 379 SDK programs, Debian's rocPRIM tests | `libgtest_main.so` itself (a library) |

## The rule

**A program (not a library) carrying a test or benchmark framework's runner symbol (imported or defined), its framework string, or its own `main` string is test payload:**
- C62 `test-runner` when a test framework's evidence is present;
- C62 `benchmark-runner` when only a benchmark framework's is.

An init function alone is not evidence. Libraries are never scoped by this rule (FR-006: no library signal is adopted; see below).

## Coverage and false positives

| tree | programs labelled test or benchmark | covered | false positives |
|---|---|---|---|
| `libglib2.0-tests` (glib) | 321 | 303 | 0 |
| `gtk-4-tests` (gtk) | 149 | 143 | 0 |
| `dbus-tests` (dbus) | 82 | 48 | 0 |
| `libsoup-3.0-tests` (libsoup) | 40 | 39 | 0 |
| `fwupd-tests` (fwupd) | 30 | 30 | 0 |
| googletest samples, static / static stripped | 10 / 10 | 10 / 10 | 0 |
| googletest samples, shared | 10 | **2** | 0 |
| googletest with its own `main`, static / stripped | 1 / 1 | 1 / 1 | 0 |
| Google Benchmark program / stripped | 1 / 1 | 1 / 1 | 0 |
| Catch2 program / stripped | 1 / 1 | 1 / 1 | 0 |
| doctest program / stripped | 1 / 1 | 1 / **0** | 0 |
| `librocprim-tests` (ROCm, built by Debian) | 52 | 51 | 0 |
| `librocthrust-tests` (ROCm, built by Debian) | 160 | **0** | 0 |
| ROCm SDK (labelled by spec 1533's declarations) | 516 | 472 | 0 |
| **controls**: coreutils, fio, redis-tools, sysbench, `libglib2.0-bin`, `libgtk-4-bin`, and the four frameworks' installs and Ubuntu packages | — | — | **0** (the GTK tool carries init only) |

**SC-004:** the rule holds on five non-ROCm projects from the distribution (glib, gtk, dbus, libsoup, fwupd) and on four frameworks' upstream builds. None is ROCm.

**ROCm SDK, #1896's programs:** `hipblaslt-test`, `hipfft-test`, `rocfft-test`, `rccl-UnitTests`, `rocblas-bench`, `rocblas-gemm-tune` and `hipsparse-bench` carry googletest's runner (`.symtab`) and framework string; `rdctst` imports the runner. **All 8 programs are covered.** rdctst's `libgtest.so` and `libgtest_main.so` are libraries: not scoped.

## What the rule does not cover (gaps, recorded)

1. **Programs linked to the shared `libgtest_main`** (8 of 10 upstream samples in shared mode). Their runner and `main` are in the library; the program only registers tests. Covering them needs evidence from the library they link, which no adopted rule uses yet.
2. **Stripped doctest programs:** the candidate string is not in them; doctest's real output strings were not measured.
3. **Debian's rocThrust tests (160):** stripped, static, their own `main`, and no googletest text at all. No evidence survives.
4. **A real product that statically links a test framework,** for example for a self-test mode, **was not found** in any measured tree. Such a product would carry the same evidence as a test program, so the rule is unverified against it. That case is covered only by a synthetic fixture (T009), and the PR says so.

## Framework libraries (US3, FR-006)

**No library signal is adopted.** rdctst's `libgtest.so` and `libgtest_main.so` are linked only by rdctst. But that signal, "linked only by programs the rule scopes", was not measured on any control: no control ships a framework library used only by its own test programs. They stay unscoped, and C226 counts them as `library`.
