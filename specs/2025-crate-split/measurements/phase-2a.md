# Phase 2a: waybill-catalog (2026-12-29)

`baseline.sh` on the same 18-core Mac as `baseline.md`, three runs each, at the head of this PR.

| Run | Time | Largest rustc |
|---|---|---|
| jobs3, run 1 | 83s | 5.26 GB |
| jobs3, run 2 | 84s | 4.99 GB |
| jobs3, run 3 | 82s | 4.85 GB |
| all-cores, run 1 | 62s | 6.02 GB |
| all-cores, run 2 | 63s | 6.13 GB |
| all-cores, run 3 | 63s | 6.05 GB |

**One-line dpkg edit:** 23s, 19s, 20s, against 19–21 s on main. It still recompiles all of `waybill`, because dpkg hasn't moved.

**Reading:**
- **Clean build:** about 4 s slower than main, with 3 jobs (82–84 s against 78–79 s) and with all cores (62–63 s against 58–61 s). `waybill-catalog` must finish before `waybill` starts.
- **Largest compile:** about 0.5 GB smaller (4.85–5.26 GB against 5.45–5.77 GB with 3 jobs). It is still `waybill`'s unit-test build.
- **Expected:** layer 6 is about 13k of 379k lines. The gain spec 2025 is after (SC-001, SC-002) needs readers compiling beside the scanner, which is phase 2b.

`rss-wrap.sh` records `waybill_catalog` from this PR on; it matched only `waybill`, `waybill_common`, `xtask` and `it` before, so it missed it.
