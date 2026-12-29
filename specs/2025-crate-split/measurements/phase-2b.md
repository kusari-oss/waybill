# Phase 2b: waybill-os-packages (2026-12-29)

`WAYBILL_BASELINE_EDIT=waybill-os-packages/src/dpkg.rs baseline.sh`, on the same 18-core Mac, three runs each.

| Run | Time | Largest rustc |
|---|---|---|
| jobs3, run 1 | 84s | 5.01 GB |
| jobs3, run 2 | 85s | 4.49 GB |
| jobs3, run 3 | 87s | 4.71 GB |
| all-cores, run 1 | 65s | 5.85 GB |
| all-cores, run 2 | 61s | 5.85 GB |
| all-cores, run 3 | 61s | 5.74 GB |

**One-line dpkg edit:** 25s, 22s, 22s. It recompiles `waybill-os-packages` and then all of `waybill`, which depends on it.

| | main | 2a | 2b |
|---|---|---|---|
| Clean build, 3 jobs | 78–79 s | 82–84 s | 84–87 s |
| Clean build, all cores | 58–61 s | 62–63 s | 61–65 s |
| Largest rustc, 3 jobs | 5.45–5.77 GB | 4.85–5.26 GB | 4.49–5.01 GB |
| One-line dpkg edit | 19–21 s | 19–23 s | 22–25 s |

**Reading:**
- **SC-001 is not met: the edit is slower.** A reader crate's dependents recompile whenever it changes, and the binary still holds most of the program (about 300k lines). That rebuild costs what it did before, and the family crate adds its own compile ahead of it.
- **The largest compile shrinks.** It is down about 1 GB from main, still the binary's unit-test build. SC-002 (2.5 GB) needs that build split up too.
- **Clean builds are 4 to 8 s slower,** since each new crate compiles ahead of the binary.

A reader edit gets faster only once what depends on the readers is small: the scanner, the document writers, the features and the command line, each in its own crate. That is phases 3 to 5. Until then, each phase adds a serial step.
