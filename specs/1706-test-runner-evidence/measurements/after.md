# After: SC-001 to SC-004

Run [48076143923](https://github.com/kusari-sandbox/waybill-fixture-therock-sdk/actions/runs/48076143923): waybill `7bff3ef5` (the rule; later commits add tests and documents only) against the base `dee52f9a`, fixture `fe6674f`. Labels from provenance only; "scoped" is what waybill emitted.

| tree | programs labelled test or benchmark | scoped by `test-runner` / `benchmark-runner` | labelled product programs scoped | libraries scoped |
|---|---|---|---|---|
| `libglib2.0-tests` (glib) | 331 | 303 | 0 | 0 |
| `gtk-4-tests` (gtk) | 149 | 143 | 0 | 0 |
| `dbus-tests` (dbus) | 83 | 48 | 0 | 0 |
| `libsoup-3.0-tests` (libsoup) | 42 | 39 | 0 | 0 |
| `fwupd-tests` (fwupd) | 30 | 30 | 0 | 0 |
| googletest samples: static / static stripped / shared | 10 / 10 / 10 | 10 / 10 / **2** | 0 | 0 |
| googletest, own `main`: static / stripped | 1 / 1 | 1 / 1 | 0 | 0 |
| Google Benchmark / stripped | 1 / 1 | 1 / 1 | 0 | 0 |
| Catch2 / stripped | 1 / 1 | 1 / 1 | 0 | 0 |
| doctest / stripped | 1 / 1 | 1 / **0** | 0 | 0 |
| `librocprim-tests` (ROCm, Debian-built) | 52 | 50 | 0 | 0 |
| `librocthrust-tests` (ROCm, Debian-built) | 160 | **0** | 0 | 0 |
| controls (coreutils, fio, redis-tools, sysbench, `libglib2.0-bin`, `libgtk-4-bin`, the four frameworks' installs and packages) | — | — | **0** | **0** |

**SC-001** (labelled programs scoped): held, except the recorded gaps (`rule.md`):
- programs linked to the shared `libgtest_main`;
- stripped doctest;
- Debian's rocThrust tests;
- GLib-package programs carrying no runner (helpers and services in `-tests` packages: dbus 35, glib 28, …).

**SC-002** (0 products scoped): **held**, on every control and candidate tree.

**SC-004** (two non-ROCm projects): **held**. Five GLib projects and four frameworks' own builds, none of them ROCm.

## ROCm SDK (SC-003)

**Programs scoped, base → branch:** `test-runner` 0 → **10**, `benchmark-runner` 0 → **78**. These are the 88 programs carrying runner evidence that spec 1533's declarations did not reach. The 516 already declared keep their derivations.

**#1896's programs:**
- **Scoped `test-runner` (8):** `hipblaslt-test`, `hipfft-test`, `rocfft-test`, `rccl-UnitTests`, `rocblas-bench`, `rocblas-gemm-tune`, `hipsparse-bench`, `rdctst`.
- **Not scoped:** rdctst's `libgtest.so.1.14.0` and `libgtest_main.so.1.14.0`, which are libraries (no library signal adopted, US3).

**googletest itself** (spec 1705's census at this branch, run [48079621775](https://github.com/kusari-sandbox/waybill-fixture-therock-sdk/actions/runs/48079621775), base `dee52f9a` against `7bff3ef5`):

| bundled copy | base: test / runtime containers | branch: test / runtime containers |
|---|---|---|
| googletest | 435 / 10 | 443 / **2** |
| fmt | 14 / 14 | 15 / 13 |
| abseil-cpp, ptl | unchanged | unchanged |

- **googletest:** the 8 runtime containers that became test-scoped are #1896's 8 programs. The 2 left are rdctst's `libgtest.so` and `libgtest_main.so`, which are libraries. So googletest stays unscoped under the every-copy rule, **as predicted**. Scoping it needs a library signal (US3), which was not adopted.
- **fmt:** one copy's container is among the 88 newly scoped programs. Not predicted; it changes no fmt scope (13 runtime containers remain).
- Components nested in a test-scoped container went from 480 to 489.
