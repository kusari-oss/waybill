# Research: test and benchmark programs recognised by what is inside them

Read at `dee52f9a`. Nothing below is measured yet. Every claim about what a framework leaves in a binary is a **candidate to measure** (phase 1), not a fact the rule may rely on.

## R1. What the binary tier keeps today

`binary/scan.rs` (`BinaryScan`):
- **`symbol_names` / `defined_symbols`:** the symbols a file *defines*. On ELF that is `.dynsym` with undefined entries dropped; Mach-O globals; PE exports (spec 1688).
- **`anchor_symbols`:** defined symbols, plus defined `.symtab` entries matching curated anchors (spec 1647: liblzma only).
- **`imports`:** needed libraries (`DT_NEEDED`), not symbol names. **Imported symbol names are dropped.**
- **`string_region`:** the strings.

**Consequence.** A program linking `libgtest.so` dynamically imports googletest's runner, and that import is invisible today. A program with googletest compiled in defines it, but often only in `.symtab` (stripped away, or never read beyond anchors), or hides it.

Phase 1 measures which kind of evidence survives in the real trees:
- imported runner symbols;
- defined dynamic symbols;
- `.symtab`;
- framework strings;
- spec 1534's compiled-in framework tree.

The plan keeps the minimum that covers the payload. Adding the imported names of a fixed list of runner symbols is a small change to `scan.rs`, made only if the census needs it.

## R2. Candidate evidence per framework (to measure)

| framework | candidate runner evidence | candidate "the framework supplied `main`" evidence |
|---|---|---|
| googletest | `testing::UnitTest::Run` (`_ZN7testing8UnitTest3RunEv`), `testing::InitGoogleTest` | gtest_main's string `Running main() from` |
| Google Benchmark | `benchmark::RunSpecifiedBenchmarks`, `benchmark::Initialize` | benchmark_main |
| Catch2 | `Catch::Session::run` | Catch2's main |
| doctest | `doctest::Context::run` | `DOCTEST_CONFIG_IMPLEMENT_WITH_MAIN` |
| Boost.Test | `boost::unit_test::unit_test_main` | |
| cmocka | `_cmocka_run_group_tests` | |
| Unity | `UnityBegin`, `UnityEnd` | |
| GLib test | `g_test_run`, `g_test_init` | |

The candidate census (R3) can add frameworks. The census records, per file, each piece of evidence separately, so the rule can be chosen from the data. For example, "imports `UnitTest::Run` and is a program" may or may not separate a test program from a product with a self-test mode.

## R3. Where the non-ROCm trees come from

A candidate census in the fixture repository's CI, recorded in `measurements/candidates.md`. Names are used **only to find candidates**, never as evidence (FR-005):

1. **Ubuntu `Contents-amd64`** (24.04, pinned snapshot): packages installing programs under `/usr/libexec/installed-tests/` (GNOME's shipped-tests convention) or named `*-tests`. Download a sample, extract each (no package database, FR-014's note), and keep those whose programs carry R2 evidence.
2. **conda-forge `repodata.json`** (pinned date): packages whose names or files suggest shipped tests or benchmarks, sampled the same way.
3. **PyPI wheels** that ship native test or benchmark programs, found by listing wheel contents.
4. **Homebrew bottles,** the same, if any qualify.

At least four non-ROCm trees from at least three projects are kept (FR-002, SC-004).

**Mach-O and PE.** The census reads symbols through `readelf` and the Python standard library, so it reads ELF. Homebrew bottles (Mach-O) are used only to find candidates unless one is read through waybill's own document; otherwise the rule is adopted for ELF only, and the record says so.

**Controls** (products by construction):
- googletest built and installed from its release tarball;
- Ubuntu `libgtest-dev`, `libbenchmark-dev`, `libbenchmark-tools`, `catch2`, `doctest-dev`;
- product tools named like tests or benchmarks: coreutils' `test`, PostgreSQL's `pgbench`, `redis-benchmark`, `sysbench`, `fio`;
- any product the candidate census finds linking a framework for a self-test mode.

## R4. Where the rule runs

`scan_fs/test_scope.rs::apply`, beside spec 1533's rules: same pass, same output (scope, C42, C62, C226), same OS-ownership check (`os_owned`, FR-014). It is not gated on `installed_tree.path_rules()` (FR-013).

The evidence travels from the binary tier to the pass the way other per-binary facts do: an internal annotation on the file entry, read by `apply` and never emitted (`root_selector::is_internal_emission_key`).

## R5. Recording

- **C62:** two new values, `test-runner` and `benchmark-runner` (Clarification 3). Plus, only if US3 holds, one for a framework library (for example `test-runner-library`).
- **C226:** `scoped` gains the new rules' keys, and a new `runner-evidence` object holds the counts per framework, including candidates not scoped and why (for example `owned-by-os-package`, `library-without-signal`).
- No new row.

## R6. Generality guard

SC-004 is enforced in the measurement, and in the tests by fixtures from at least two framework families. A test fails if the rule's code contains a path, directory or file-name condition. That is a source check like the walker audit, scoped to the new module.

## R7. The split

One PR, predicted. If phase 1 finds no rule clean on the controls, the PR is the census, the C226 candidates and the record of why (FR-009).
