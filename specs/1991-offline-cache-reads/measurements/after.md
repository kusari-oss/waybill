# After: head against base (T009, T010, T013, T018)

Base `924b71e41`. Head is the branch's working tree. macOS arm64, go 1.27.5, 2026-12-23. `check.py` is this directory's (25 controls).

## T009: the deps.dev arms (US1)

`cache-probe.sh`'s deps.dev part on the head: an online warm-up, then `--offline` cold twice, warm, and warm with `--deps-dev-offline-cache` (the `-warm-flag` row), each inside the cache's one-hour bound.

| Arm | Head cold / cold | Head cold / warm (no flag) |
|---|---|---|
| `depsdev-express` | equal ×3 | **equal ×3** |
| `depsdev-flask` | equal ×3 | **equal ×3** |
| `depsdev-cobra` | equal ×3 | **equal ×3** |

On base, every cold / warm cell DIFFERS (`before.md`). **SC-001 holds.**

Base's warm document against head's warm-with-flag document, `check.py --pair`:

| Arm | CycloneDX | SPDX 2.3 | SPDX 3 | Notes per format, all C340 | Components base's warm cache gave a deps.dev match |
|---|---|---|---|---|---|
| `express` | equal | equal | equal | 738 | 369 |
| `flask` | equal | equal | equal | 210 | 105 |
| `cobra` | equal | equal | equal | 14 | 7 |

Each note count is twice the matched components: one note for the `deps-dev` element, one for C340's shape. So with the flag the document is base's warm document plus a C340 `deps-dev` element on every component the cache changed, and on no other. **SC-002 holds.**

## T010: the pinned caches and the identity corpus (US2)

The head probe (`cache-probe.sh <head>`), against `before.md`'s base run:

| Arm | Head cold / cold, cold / warm (3 formats) | Base cold vs head cold | Base warm vs head warm |
|---|---|---|---|
| `stack` | equal / DIFFERS ×3 | equal ×3 | equal ×3 |
| `nixpkgs-moat` | equal / DIFFERS ×3 | equal ×3 | equal ×3 |
| `nixpkgs-slackweb` | equal / equal ×3 | equal ×3 | equal ×3 |
| `identity` | equal / equal ×3 | differs ×3 | differs ×3 |

- **Stack and nixpkgs:** a warm pinned cache changes the document exactly as on base, and head's documents equal base's, cold and warm. **SC-003 holds.**
- **The identity arm** scans a directory holding the probe's own binary. Base's run scans `waybill-base` and head's scans `waybill-head`, so that one component's file name and hash differ (`cdxdiff.py`: one component replaced, its `waybill:source-files`, three dependency lists); nothing else does. Within each run, cold equals warm.
- **A pin the cache lacks:** the cold rows are exactly that case (an empty cache directory), and still record `offline` (`waybill:ghc-boot-libraries` `reason` `offline`; `waybill:haskell-version-unresolved-reason` `offline`), as on base.

## T013: the Go environment (US3)

- **The full suite:** 11,946 tests run, 11,946 passed, 63 skipped. No baseline file changed.
- **`go-opentelemetry`, `--offline`, interleaved, 3 runs each.** Seconds, min / median / max:

| Run | Base | Head | `HOME` afterwards |
|---|---|---|---|
| base and head each with a fresh `HOME` (both build caches cold) | 1.50 / 1.52 / 1.84 | 1.47 / 1.47 / 1.62 | base 1,372 files; **head 0** |
| base with a primed, reused `HOME` (the user's warm build cache) | 1.21 / 1.21 / 1.21 | 1.47 / 1.47 / 1.51 | — |

  The cost of a scan-scoped build cache, against a user whose cache is warm, is **+21%** (0.26 s) at the median; plan time measured +29% on base alone. Against a cold user cache there is none. Documents: base's and head's equal (`check.py --pair`).

## T018: the final head against base

**The probe, all arms, on the final head binary** (`compare-arms.sh`; cells are cold / cold and cold / warm, CycloneDX, SPDX 2.3, SPDX 3):

| Arm | CycloneDX | SPDX 2.3 | SPDX 3 |
|---|---|---|---|
| stack | equal / DIFFERS | equal / DIFFERS | equal / DIFFERS |
| nixpkgs-moat | equal / DIFFERS | equal / DIFFERS | equal / DIFFERS |
| nixpkgs-slackweb | equal / equal | equal / equal | equal / equal |
| depsdev-express | equal / equal | equal / equal | equal / equal |
| depsdev-flask | equal / equal | equal / equal | equal / equal |
| depsdev-cobra | equal / equal | equal / equal | equal / equal |
| identity | equal / equal | equal / equal | equal / equal |

Base against the final head, `check.py --pair` (note counts in parentheses):

- **deps.dev warm vs warm with the flag:** express, flask and cobra are equal in all three formats, with 738, 210 and 14 notes. That is two per component base's cache matched, as in T009.
- **Stack and nixpkgs:** `stack`, `nixpkgs-moat` and `nixpkgs-slackweb`, cold and warm, are equal with 0 notes in all three formats.

**The Go home checks** (`go-home-check.sh`): `HOME` and `XDG_CONFIG_HOME` start empty; the probe tree's `--offline` rows use `GOPROXY=off` through the scan, and the online rows use the default proxy:

```text
probe-head-tree offline base: HOME files=62 go-build=59 telemetry=3
probe-head-tree offline head: HOME files=0 go-build=0 telemetry=0
probe-head-tree offline: base vs head document: equal
probe-head-tree online base: HOME files=62 go-build=59 telemetry=3
probe-head-tree online head: HOME files=3 go-build=0 telemetry=3
probe-head-tree online: base vs head document: equal
a655097faf7d54f78933a815984b9919d51a05d2-repo offline base: HOME files=3 go-build=0 telemetry=3
a655097faf7d54f78933a815984b9919d51a05d2-repo offline head: HOME files=0 go-build=0 telemetry=0
a655097faf7d54f78933a815984b9919d51a05d2-repo offline: base vs head document: equal
a655097faf7d54f78933a815984b9919d51a05d2-repo online base: HOME files=698 go-build=695 telemetry=3
a655097faf7d54f78933a815984b9919d51a05d2-repo online head: HOME files=3 go-build=0 telemetry=3
a655097faf7d54f78933a815984b9919d51a05d2-repo online: base vs head document: equal
55899e389dcbc559393069a2a46dac41a88b0772-repo offline base: HOME files=1372 go-build=1369 telemetry=3
55899e389dcbc559393069a2a46dac41a88b0772-repo offline head: HOME files=0 go-build=0 telemetry=0
55899e389dcbc559393069a2a46dac41a88b0772-repo offline: base vs head document: equal
55899e389dcbc559393069a2a46dac41a88b0772-repo online base: HOME files=2100 go-build=2097 telemetry=3
55899e389dcbc559393069a2a46dac41a88b0772-repo online head: HOME files=3 go-build=0 telemetry=3
55899e389dcbc559393069a2a46dac41a88b0772-repo online: base vs head document: equal
```

- **Offline:** head leaves nothing under `HOME` on all three trees; base left 3 to 1,372 files.
- **Online:** head leaves only Go's 3 telemetry files, written by the fetchers that keep the user's `HOME`, and no build cache; base left 62 to 2,100 files.
- **Documents:** every base / head pair is equal (`a655097…` is `go-cobra`, `55899e3…` is `go-opentelemetry`).

**SC-004 holds.** Every quickstart check holds.

## T024: close-out (CI on the branch)

- **The corpus regeneration** (`public-corpus.yml`, `regen_goldens`, `-f branch=1991-offline-cache-reads`, run 51218781832): it scanned `ee3c09b40` and regenerated 28 of 28 targets. The log shows 84 goldens `unchanged`, none `CHANGED` or `CREATED`. The artifact's 88 files are byte-identical to the committed goldens. As predicted, no golden changes, and the six targets this machine could not scan are covered.
- **The quality corpus** (run 51218686563): success.
- **The bench** (run 51218690472): success. On spec 1990's branch it failed on `debian-slim`'s wall clock; this run's pass is consistent with #2142, that timing being noise.
- **The PR's checks:** 30 pass, 2 skipped (the eBPF lane, which runs only when dispatched, and one other).
- **The new tests ran on CI's Linux lanes** (run 51218786609, `ee3c09b40`).
  - **Linux:** the three `go`-gated tests took 0.26–0.31 s, against a skip's ~6 ms: `us3_an_offline_go_scan_writes_nothing_under_home`, `us3_an_online_go_scan_writes_no_build_cache_under_home` and `us4_repo_report_leaves_no_scratch_directory`. So on Linux an offline scan, with `XDG_CONFIG_HOME` set to a watched directory, left both it and `HOME` empty (analyze U1). That Go *would* write under `XDG_CONFIG_HOME` on Linux without the isolation remains inference from Go's documentation; CI shows the isolated result only.
  - **macOS:** those three took 0.035–0.043 s, so they skipped (no usable `go`, as in spec 1990). The logging-`go` test and the six deps.dev tests ran on both.

**Success criteria:**
- **SC-001, SC-002:** T009 and T018: the deps.dev arms without the flag equal cold; with it, base's warm plus C340 on exactly the components the cache changed.
- **SC-003:** T010 and T018: the Stack and nixpkgs arms equal base, cold and warm.
- **SC-004:** T018: offline, `HOME` stays empty; online, no build cache under it; documents equal base's.
- **SC-005:** T015: 0 new scratch roots in each of three full runs.
- **SC-006:** every change was predicted: three `assert_eq!` brackets and `truthful_licences`' flag; corpus, quality and bench unchanged.
