# After: head against base (T022–T026)

Base `fd362827d`, head the branch's working tree. Measured 2026-12-22 on macOS (arm64), go 1.27.5, with this machine's warm `~/go/pkg/mod` and `~/.cargo`.

## T022: the probe

`go-host-probe.sh <binary> <out>` with each binary, all 21 rows. Head (`warn` = the stderr warning naming the flag):

| Row | Base C104 | Head C104 | Head `warn` |
|---|---|---|---|
| `cold` | partial | partial | no |
| `cold-no-go` | partial | partial | no |
| `warm-home` | **complete** | partial | yes |
| `warm-gomodcache` | **complete** | partial | yes |
| `warm-gopath` | partial | partial | yes |
| `warm-home-no-go` | **complete** | partial | yes |
| `online-cold` | partial | partial | no |
| `online-warm-home` | **complete** | partial | yes |
| `image-cold` | partial | partial | no |
| `image-warm-home` | **complete** | partial | no |
| `goenv-file` | partial | partial | yes |
| `flag-cold` | no document (no flag on base) | partial | no |
| `flag-warm-home` | no document | complete | no |
| `flag-warm-gomodcache` | no document | complete | no |
| `flag-warm-gopath` | no document | complete | no |
| `flag-online-warm-home` | no document | complete | no |
| `flag-image-warm-home` | no document | partial | no |
| `flag-goenv-file` | no document | complete | no |

**`check.py --pair`, head, whole documents, in all three formats** (paths masked):
- **Equal, no notes:**
  - `cold` against `warm-home`, `warm-gomodcache`, `warm-gopath`, `goenv-file` and `flag-cold`;
  - `cold-no-go` against `warm-home-no-go`;
  - `online-cold` against `online-warm-home`;
  - `image-cold` against `image-warm-home` and `flag-image-warm-home`.
- **Positive controls:** `cold` against `flag-warm-home` and against `flag-warm-gopath` DIFFER in all three formats (the warm graph and its C345 records). The comparison sees a change when there is one.
- **Base against head, the empty rows:** `cold`, `cold-no-go`, `online-cold` and `image-cold` are equal in all three formats. On an empty host the head gives base's documents.

The empty-`HOME` document differs with and without `go` on PATH only in C196 (`no-toolchain`), on base too, so the no-`go` rows are compared with `cold-no-go` (spec SC-001).

**cargo** (`optional_dep/cargo`, online):

| Row | Base | Head |
|---|---|---|
| `cargo-online-empty` | the five proc-macro crates required | the same (base and head documents equal) |
| `cargo-online-warm` | the five `excluded` / `build` | required; equal to `cargo-online-empty`; the warning on stderr |
| `cargo-online-warm-flag` | the five `excluded` / `build`, no record | the five `excluded` / `build`, each with C345 `{"source":"cargo-home","from":"cargo metadata","decided":["scope"]}` |

**Quickstart's checks:** all hold. With the flag, `warm-home`, `warm-gomodcache` and `warm-gopath` give C104 `complete`, `dep → indirect` and `unused` `not-needed`, so the `GOPATH` row now agrees with the others (FR-004). Each module carries its `.mod` C345 record, and `unused` carries `go mod why` / `build-inclusion`. The warning is printed without the flag and not with it. The image rows are unchanged.

## T023: the census

`census.sh` on the 60 committed Go and cargo fixture trees, `--offline`, with an empty `HOME` and with this machine's, through `check.py --pair` (run directories and `$HOME` masked):

| Pair | Equal | Differ |
|---|---|---|
| base empty vs base host | 57 | 3: `cbom_go/source`, `project_discovery/polyglot_nested_independent`, `split_modes/two_dir_polyglot/services/worker` |
| head empty vs head host | **60** | 0 |
| base empty vs head empty | **60** | 0 |
| base host vs head host | 57 | the same 3 |

As predicted (plan-time.md): the three host-dependent trees no longer depend on the host, and the head's empty run equals the base's.

## T024: the online cost

Whole online scans (`sbom scan --path … --no-deep-hash --no-deps-dev --no-clearly-defined --enrich-no-cache`), this machine's warm `HOME`, no flag, 3 runs per binary per target, run one after another. The time is the whole scan's, which bounds `go mod graph`'s own time. That is what `go_mod_graph_timeout` (30 s, `graph_resolver.rs`) is held against. Harness: `scratchpad t024.sh` (below).

| Target | Base min / median / max (s) | Head min / median / max (s) | C104, both | Edge sources, base → head | Edges, base = head |
|---|---|---|---|---|---|
| the probe's tree (`file://` proxy) | 0.10 / 0.10 / 0.11 | 0.11 / 0.11 / 0.12 | `complete` | `go-mod-graph` ×3 → the same | — |
| `go-cobra` (default `GOPROXY`) | 0.16 / 0.16 / 0.18 | 0.37 / 0.37 / 0.39 | `complete` | `go-mod-graph` 2, `module-cache` 4 → `go-mod-graph` 2, `proxy-fetch` 4 | 7 |
| `go-opentelemetry` (default `GOPROXY`) | 2.00 / 2.01 / 2.49 | 10.97 / 11.62 / 17.66 | `partial` (an orphan, and pypi edges) | `go-mod-graph` 220, `module-cache` 78, `proxy-fetch` 4 → `go-mod-graph` 220, `proxy-fetch` 82 | 1,564 |

- **No run fell back** (C104 and its reason are the same on head and base), and the head documents have base's components and edges. The modules base read from the host's cache come from `GOPROXY` on the head (C108 `proxy-fetch`).
- **The cost is the network:** about 2.3× on `go-cobra` and 5.8× on `go-opentelemetry` (medians). The slowest head scan, 17.7 s, is the first, filling the proxy's HTTP path. It is within the 30 s timeout, which therefore stays (research R3).
- **Three runs, not a load test:** the network's variance is wider than three runs show.

```sh
# t024.sh S: for each target and binary, three times:
env [GOPROXY=file://… GOSUMDB=off GOFLAGS=-mod=mod for the probe] WAYBILL_DEPS_DEV_NO_CACHE=1 \
  $S/waybill-{base,head} sbom scan --path <tree> --no-deep-hash --no-deps-dev --no-clearly-defined --enrich-no-cache --output <o>
```

## T030: close-out (CI on the branch)

- **The corpus regeneration** (`public-corpus.yml`, `regen_goldens`, `-f branch=1990-go-cargo-host-reads`, run 51158381070): it scanned `fa4f22944` (the checkout's and the summary's `SCANNED_SHA`) and regenerated 28 of 28 targets. The log shows 84 goldens `unchanged` and none `CHANGED` or `CREATED`. The artifact's 88 files are byte-identical to the committed goldens (compared file by file). As predicted, no golden changes and nothing to commit. That covers the six targets this machine could not scan (`corpus-local.md`).
- **The quality corpus** (run 51158188305, scanned `fa4f22944`): success, no violations. On the 17 targets measured both locally and in CI, every metric equals the local head run's (`quality-bench.md`); sbomqs is excluded, CI's v2.0.6 against local v2.1.1. `cmake-nlohmann-json`, unmeasurable locally, was measured in CI.
- **The bench** (run 51158194834) failed: `debian-slim` wall clock +31.6%, +27.2% and +26.0% (Default, NoDeepHash, TripleFormat) against the baseline (`07be8bf`), past the 25% threshold.
  - **Not this branch:** a control dispatch on main (`fd362827d`, run 51162323037) fails the same way, +27.3%, +27.1% and +26.0%.
  - The branch's `debian-slim` output bytes equal main's in all three modes (1,169,321, 1,778,969 and 3,468,524).
  - Locally, 7 interleaved runs of each binary give medians of 6.971 s (base) and 6.994 s (head), and equal documents.
  - Main is past the threshold on that image fixture already; that's a follow-up for the bench baseline, not for this PR.
- **The `go` tests ran on CI's Linux lane** (run 51162209417, `68f1f8518`): each took 0.47–2.2 s, against a skip's ~6 ms. On the macOS lanes they took 13–56 ms, so they skipped: `go` is not usable there. Windows does not build the file (`#![cfg(unix)]`). The two local-only cargo tests skipped everywhere (no `WAYBILL_TEST_CARGO_HOME`), as designed.
- **The PR's checks:** 30 pass, 2 skipped (the eBPF lane, which runs only when dispatched, and one other).

**Success criteria:**
- **SC-001:** the probe's no-flag directory and online rows equal their empty rows in all three formats, with and without `go` (T022). US1's test checks each warm source with and without `go`.
- **SC-002:** the image rows are equal with and without a warm host and the flag (T022, US2's tests).
- **SC-003:** `optional_dep/cargo` online, empty against warm `HOME`, is equal (T022, US3's test).
- **SC-004:** with the flag, the probe's warm rows equal base's warm documents in all three formats. The only difference, which `check.py` reports as notes, is each module's C345 record. The `$GOPATH` row now agrees with the others.
- **SC-005:** every change was predicted, verified by whole-document diffs in every format:
  - committed documents: `read_only_scan`'s baselines, C345 additions only (T019, T020);
  - corpus goldens: none (above);
  - quality: none;
  - bench bytes: none.
  The bench's time failure reproduces on main.
