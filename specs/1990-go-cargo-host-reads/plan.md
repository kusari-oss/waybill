# Implementation Plan: A Go or cargo project's document depends only on its tree unless the operator opts in to the host's module or cargo caches; what a host cache contributes is recorded; and an image's modules are never described from the scanning host

**Branch**: `1990-go-cargo-host-reads` | **Date**: 2026-12-22 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1990-go-cargo-host-reads/spec.md`

## Summary

One flag, one exported decision, one scan-scoped module cache, one gated subprocess, and a record of what the host contributed (research R1–R6):

- **The gate (R1):** `--go-host-cache`. `scan_cmd` exports one decision, the flag on a directory scan, as `WAYBILL_GO_HOST_CACHE`. The reader reads it through `GoOptions`; the two sites that have no context read it through `host_cache::allowed()`.
- **waybill's walk (R2):** `GoModCache::discover` adds the host's cache only under the gate, found as `go` does: `go env GOMODCACHE` when `go` is on PATH, else `$GOMODCACHE`, `$GOPATH`, `$HOME`. Caches inside the scanned root are always read.
- **The `go` children (R3):** `GoScratch::apply`, the one place every `go mod graph`, `go mod why`, `go list` and `go mod download` child passes through, points `GOMODCACHE` and `GOPATH` at a scan-scoped directory, and sets `GOENV=off` so the host's Go configuration file is not read, unless the gate holds. It appends `-modcacherw` so the scan's cleanup can remove the cache.
- **`cargo metadata` (R4):** runs online only under `--cargo-host-cache`. Without it the reader takes the offline skip's branches, with a new C199 value, `absent-no-cargo-host-cache`.
- **The record (R5):** C345 gains `go-module-cache` and `cargo-home` sources, and the `build-inclusion` decision.
- **The warning (R6):** one stderr line when a host cache exists and was not read.

## Technical Context

- **Language/Version:** Rust stable, the workspace pin (`rust-toolchain.toml`). No `+toolchain` on the gate.
- **Primary Dependencies:** existing only. **Zero new Cargo dependencies.**
- **Storage:** none. The scan-scoped module cache lives under the existing per-scan scratch directory and is removed with it.
- **Testing:** `cargo nextest`.
  - **New suite:** `tests/go_cargo_host_reads.rs`. It builds the probe's module proxy, tree, warm cache and image at run time, and is skipped with a message when `go` is absent.
  - **Unit tests:** `discover`'s host resolution (each variable, `GOPATH` lists, in-root caches kept); `GoScratch::apply`'s environment with and without the gate; the C199 value; `add_management_records`' new order; `scan_cmd`'s exported value for path and image scans.
- **Target Platform:** the scanner on Linux, macOS and Windows (`split_paths` handles `GOPATH`'s separator).
- **Project Type:** CLI (`waybill-cli`).
- **Performance Goals:** none measurable offline. Online without the flag, `go mod graph` fetches into an empty cache, so the time is measured on the probe and on `go-cobra` at implement time, and recorded.
- **Constraints:**
  - documents change only as predicted, base binary against head, by a masked whole-document diff with controls in all three formats;
  - corpus goldens only through `public-corpus.yml` `regen_goldens`, dispatched with `-f branch=1990-go-cargo-host-reads`.
- **Scale/Scope:**
  - **Go:** `golang/legacy.rs` (`discover`, `GoOptions`, the cataloger), `golang/scratch.rs`, `golang/graph_resolver.rs`, a new `golang/host_cache.rs`.
  - **cargo:** `cargo.rs` (the `cargo metadata` branch, `NoEvidenceReason`).
  - **Shared:** `cli/scan_cmd.rs`, `catalog/context.rs`, `package_db/mod.rs` (`add_management_records`).
  - **Mapping:** rows C345 and C199.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies; `go` and `cargo` stay optional subprocesses | Pass |
| II/III. Trace mode | trace's cache-path classification is out of scope and untouched | N/A |
| IV. Type-driven, no production `.unwrap()` | the gate is a `bool`; the record reuses the typed C345 helper | Pass |
| V. Specification compliance | no format field is added; C345 and C199 are existing waybill rows, extended and documented | Pass |
| VI. Three-crate architecture | all in `waybill-cli` | Pass |
| VII. Test isolation | new tests set `HOME`, `GOMODCACHE`, `GOPATH` and `CARGO_HOME` explicitly. The scan's own `go` children no longer read the developer's cache, which strengthens isolation | Pass, strengthened |
| VIII. Completeness | no component removed. A default Go document on a warm host loses host-sourced edges and verdicts, which return under the opt-in with a record; the warning tells the operator | Pass |
| IX. Accuracy | an image's modules are no longer described from the scanning machine; a document no longer varies silently with the host | Pass, strengthened |
| X. Transparency | every host-sourced fact carries C345; the unread cache is named on stderr | Pass, strengthened |
| XII. External data sources | the network sources are unchanged; the host cache is read only with consent | Pass, strengthened |

Post-design re-check: unchanged, all pass. Two trade-offs are recorded:
- **Thinner default documents:** a default Go document on a warm host is thinner (R3), which the spec accepts (A1, A5).
- **C199:** it gains a value (R4).

## Project Structure

### Documentation (this feature)

```text
specs/1990-go-cargo-host-reads/
├── spec.md, plan.md, research.md (R1–R8), data-model.md, quickstart.md
├── contracts/go-cargo-host-reads.md
├── measurements/go-host-probe.sh, check.py, census.sh, census-diff.py, specify-time.md, plan-time.md
│                (to add: before/after, baselines, corpus-local, quality-bench, mutations)
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/src/cli/scan_cmd.rs                              # R1: --go-host-cache; WAYBILL_GO_HOST_CACHE; warning text in --warm-go-cache help
waybill-cli/src/scan_fs/catalog/context.rs                   # R1: GoOptions.host_cache from the environment
waybill-cli/src/scan_fs/package_db/golang/host_cache.rs      # NEW (R1, R2, R6): allowed(), host_module_cache(), the warning
waybill-cli/src/scan_fs/package_db/golang/legacy.rs          # R2: discover(rootfs, host); GoOptions; the cataloger's gate; R5: module-cache C345
waybill-cli/src/scan_fs/package_db/golang/graph_resolver.rs  # R2: WorkspaceContext.gomodcache; R5: go-mod-graph C345
waybill-cli/src/scan_fs/package_db/golang/scratch.rs         # R3: GOMODCACHE, GOPATH, -modcacherw unless allowed()
waybill-cli/src/scan_fs/package_db/mod.rs                    # R5: go mod why verdict C345; add_management_records order
waybill-cli/src/scan_fs/package_db/cargo.rs                  # R4: cargo metadata gate; NoEvidenceReason::NoHostCache; R5: cargo-home C345
waybill-cli/tests/go_cargo_host_reads.rs                     # NEW
docs/reference/sbom-format-mapping.md (C345, C199), docs/ecosystems.md (Go, cargo), CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision:**
- **One decision, computed once:** the directory-only condition is folded into the exported value in `scan_cmd`, where the scan mode is known (R1). The cataloger checks `ctx.scan_mode` too.
- **The children's environment changes in one place,** `GoScratch::apply`, which every resolving `go` child already passes through for spec 1975 (R3).

## Iteration and verification

- **Before any change:**
  - the probe and the census on the base binary (done: `specify-time.md`, `plan-time.md`);
  - `check.py` with `BASE = "fd362827d"`, taught this spec's change kinds: C345's new values, C199's new value, a Go module's edges moving between `module-cache` and `go-sum-fallback`, and build inclusion changing;
  - the probe gains `--go-host-cache` rows, and a cargo row for each `HOME` and flag combination.
- **Per step:**
  - red tests first, from the probe's tree, then the change;
  - a build-time subset (`--lib --bins --test go_cargo_host_reads`, plus the touched suites) and `cargo clippy --workspace --all-targets`.
- **Per user story:** one full `cargo nextest run --workspace --no-fail-fast`, the census of byte-compared baselines. Predicted: none change. A test that warms a module cache on purpose gets `--go-host-cache`; any baseline that moves is explained by a masked whole-document diff, base against head.
- **Before the PR:**
  - **the probe** (all rows) and **the census** (60 trees, empty and host `HOME`), base against head. Predicted: every head row without the flag equals the base's empty row, and the census's 3 host-dependent trees become host-independent;
  - **`scripts/corpus-diff-local.sh fd362827d`,** whole documents and both logs' `FAILED` lists. On this machine the base run reads the warm `~/go/pkg/mod`, so the local diff shows the Go targets moving from the warm to the empty profile. CI, whose goldens hold the empty profile, is predicted unchanged;
  - **every quality-corpus target** with the local harness. Predicted: no metric changes (isolated);
  - **the bench fixtures.** Predicted: identical;
  - **the online cost:** `go mod graph` on `go-cobra` without the flag, timed (3 runs);
  - **then** `quality-corpus.yml` and `bench.yml`, dispatched on the branch.
- **At the end:** the gate, once.
- **The PR:**
  - opens with the `regen_goldens` dispatch (`-f branch=1990-go-cargo-host-reads`). Predicted: no golden changes;
  - "Closes #2129", "Closes #2134";
  - then mutations, the close-out, and the final read-only corpus run. No commit after it.

**Mutations** (decision points only, after the PR opens):
- **the gate:** always allowed; the directory-only condition dropped from `scan_cmd`; the cataloger's own scan-mode check dropped;
- **waybill's walk:** the host added without the gate; `$GOPATH` ignored under the gate;
- **the children:** `GOMODCACHE` not set without the gate; `GOPATH` not set; `GOENV=off` not set (the configuration-file test then fails); `-modcacherw` dropped (the scratch removal then leaves files behind);
- **`cargo metadata`:** run online without the flag; the C199 value `absent-offline` instead of the new one;
- **the record:** C345 missing for module-cache edges, for a `go mod why` verdict, and for `cargo metadata`;
- **the warning:** emitted with the flag, or not emitted without it.

## Complexity Tracking

No constitution violations. The only structural change is the new `golang/host_cache.rs` helper module.
