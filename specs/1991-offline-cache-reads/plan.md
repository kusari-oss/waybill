# Implementation Plan: An offline scan's document depends only on the tree and on what the tree pins, unless the operator opts in to a cache whose answers the tree does not pin; what a cache contributes is recorded; and an offline scan writes nothing of Go's into the scanning user's home directory

**Branch**: `1991-offline-cache-reads` | **Date**: 2026-12-22 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1991-offline-cache-reads/spec.md`

## Summary

One flag, one wire-row change, two environment settings and a test guard (research R1–R6):

- **The deps.dev gate (R1):** `--deps-dev-offline-cache`. Offline without it, the deps.dev source has no disk cache, so its existing early return applies, which gives exactly the empty-cache document (measured).
- **The record (R2):** under the flag, each component that took a cached answer gains a C340 element `{"cache": "deps-dev", "fields": [...], "fetched": "<RFC 3339>"}`. C340 becomes an array, which is allowed because it is in no release.
- **Pinned caches and the identity corpus (R3, R4):** unchanged.
- **Go's other stores (R5):** without `--go-host-cache`, every `go` child gets a scan-scoped `GOCACHE`. Each child that cannot use the network gets a scan-scoped `HOME`, because Go's telemetry follows `HOME` and ignores every environment variable that claims to control it (measured).
- **Test hygiene (R6):** measure which unit tests create the scratch root, then give each a `ScratchRootGuard`.

## Technical Context

- **Language/Version:** Rust stable, the workspace pin (`rust-toolchain.toml`). No `+toolchain` on the gate.
- **Primary Dependencies:** existing only (`chrono` for RFC 3339). **Zero new Cargo dependencies.**
- **Storage:** none new. The scan-scoped build cache and `HOME` live under the existing per-scan scratch root and are removed with it.
- **Testing:** `cargo nextest`.
  - **New suite:** `tests/offline_cache_reads.rs`.
    - **deps.dev:** a disk cache seeded with entries written at run time in the cache's own format, so no network is needed. The `fetched_at` is now, and the bound one hour.
    - **Go:** spec 1990's synthetic module proxy, for the `HOME` checks, skipped with a message when `go` is absent.
  - **Unit tests:** the C340 helper (array, sort, merge, earliest `fetched`); `DepsDevDiskCache::get` returning `fetched_at`; the field list; `GoScratch`'s environment with and without the gate; the gate's construction in `scan_cmd`.
- **Target Platform:** Linux, macOS, Windows. On Windows the user's config directory is `%AppData%`, not `HOME`; the `go`-gated tests are `#![cfg(unix)]`.
- **Project Type:** CLI (`waybill-cli`).
- **Performance Goals:** none to meet. The cost of a scan-scoped build cache is measured (+29% on `go-opentelemetry` offline) and re-measured at implement time.
- **Constraints:**
  - documents change only as predicted, base binary against head, by masked whole-document diffs with controls in all three formats;
  - corpus goldens only through `public-corpus.yml` `regen_goldens` with `-f branch=1991-offline-cache-reads`.
- **Scale/Scope:**
  - **deps.dev:** `scan_cmd.rs` (the flag, the gate), `enrich/deps_dev_disk_cache.rs` (`get` returns `fetched_at`), `enrich/depsdev_source.rs` (carry `fetched_at`; the C340 element after `apply_version_info`).
  - **C340:** a shared helper (moved from `cargo/git_checkout.rs`), used by `git_checkout.rs`, `cargo/host_cache.rs::registry_src` and deps.dev.
  - **Go:** `golang/scratch.rs`, `go_mod_graph.rs`, `mod_why.rs`, `warm_cache.rs`, `golang/host_cache.rs`.
  - **Tests:** the unit tests R6 finds.
  - **Docs:** mapping row C340, `docs/ecosystems.md` (Go, deps.dev), `CHANGELOG.md`, `docs/development/spec-notes.md`.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies; `go` stays an optional subprocess | Pass |
| II/III. Trace mode | out of scope | N/A |
| IV. Type-driven, no production `.unwrap()` | the gate is a `bool`; the record is typed and goes through one helper | Pass |
| V. Specification compliance | no format field added; C340 is a waybill row, changed before any release and documented | Pass |
| VI. Three-crate architecture | all in `waybill-cli`; `waybill-common`'s key table is unchanged (C340's key exists) | Pass |
| VII. Test isolation | the unit tests stop leaking scratch roots; the new suite sets `HOME` and the cache variables explicitly | Pass, strengthened |
| VIII. Completeness | no component removed by default except deps.dev facts an offline scan could not otherwise have; they return under the flag, recorded | Pass |
| IX. Accuracy | an offline document no longer carries a host's earlier answers as if they were the tree's | Pass, strengthened |
| X. Transparency | every cached answer used carries C340 with its fetch date | Pass, strengthened |
| XI/XII. Enrichment, external sources | deps.dev online unchanged; offline use of its answers needs consent and is recorded | Pass, strengthened |

Post-design re-check: unchanged, all pass. Two trade-offs are recorded:
- **deps.dev offline:** an offline scan on a host that ran online within the hour loses deps.dev facts by default (A2).
- **Go:** an offline Go scan is about 29% slower on a large module (A4).

## Project Structure

### Documentation (this feature)

```text
specs/1991-offline-cache-reads/
├── spec.md, plan.md, research.md (R1–R7), data-model.md, quickstart.md
├── contracts/offline-cache-reads.md
├── measurements/cache-probe.sh, cdxdiff.py, gocache-times.txt, specify-time.md, plan-time.md
│                (to add: before/after, baselines, corpus-local, quality-bench, mutations)
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/src/cli/scan_cmd.rs                          # R1: --deps-dev-offline-cache; the gate at with_disk_cache
waybill-cli/src/enrich/deps_dev_disk_cache.rs            # R2: get returns fetched_at
waybill-cli/src/enrich/depsdev_source.rs                 # R2: carry fetched_at through both caches; C340 after apply_version_info
waybill-cli/src/scan_fs/package_db/host_cache_facts.rs   # NEW (R2): the C340 helper (array, sort, merge)
waybill-cli/src/scan_fs/package_db/cargo/git_checkout.rs # R2: uses the helper
waybill-cli/src/scan_fs/package_db/cargo/host_cache.rs   # R2: uses the helper
waybill-cli/src/scan_fs/package_db/golang/scratch.rs     # R5: GOCACHE; isolate_home
waybill-cli/src/scan_fs/package_db/golang/{go_mod_graph,mod_why,warm_cache,host_cache}.rs  # R5: the offline children get HOME
waybill-cli/tests/offline_cache_reads.rs                 # NEW
docs/reference/sbom-format-mapping.md (C340), docs/ecosystems.md, CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision:**
- **The deps.dev gate lives where the source is built (R1),** so offline without the flag never reaches a disk read.
- **C340 gets one writer,** the new helper, so its three caches cannot disagree on shape.
- **Each `go` call site says whether it can reach the network (R5):** `GoScratch` sets what every child gets, and the call site adds `HOME` for its offline children.

## Iteration and verification

- **Before any change:**
  - the probe, on main, into `measurements/before.md`; its deps.dev arms are compared within the hour;
  - the R6 marker run (which tests create a scratch root);
  - `check.py` gains this spec's note kinds: C340 elements with `cache` `deps-dev`, and C340's object-to-array change (a note, not a difference, where the elements are equal).
- **Per step:**
  - red tests first, then the change;
  - a build-time subset (`--lib --bins --test offline_cache_reads` plus the touched suites) and `cargo clippy --workspace --all-targets`.
- **Per user story:** one full `cargo nextest run --workspace --no-fail-fast`, the census of byte-compared baselines.
  - **Predicted:** only C340's array form changes, in `cargo_host_reads` and `repository_document`.
  - **Explained:** any other moved baseline, by a masked whole-document diff, base against head.
- **Before the PR:**
  - **the probe,** all arms, base against head:
    - deps.dev warm without the flag equals cold;
    - with the flag, equal to base's warm plus C340;
    - Stack and nixpkgs unchanged;
  - **the Go home checks:** the probe tree, `go-cobra` and `go-opentelemetry`, offline and online with an empty `HOME`, plus `HOME`'s effect on documents (predicted none), and the timing again (3 runs);
  - **`scripts/corpus-diff-local.sh 924b71e41`**, whole documents and both logs' `FAILED` lists. Predicted: no golden changes;
  - **every quality-corpus target and the bench fixtures,** base against head. Predicted: identical;
  - **then** `quality-corpus.yml` and `bench.yml`, dispatched on the branch (#2142: `debian-slim` already fails on main).
- **At the end:** the gate, once.
- **The PR:**
  - opens with the `regen_goldens` dispatch (`-f branch=1991-offline-cache-reads`). Predicted: no golden changes;
  - "Closes #2132", "Closes #2141", "Closes #2140";
  - then mutations, the close-out, and the final read-only corpus run. No commit after it.

**Mutations** (decision points only, after the PR opens):
- **the deps.dev gate:** always enabled offline; ignored flag; `--enrich-no-cache` no longer wins;
- **the record:** missing; `fetched` from the scan time instead of the entry; a field missing from `fields`; the second pass losing `fetched_at`; C340 an object again;
- **Go:** `GOCACHE` not set; `HOME` not set for an offline child; `HOME` set for an online fetcher (credentials); either set under the gate;
- **test hygiene:** a guard removed.

## Complexity Tracking

No constitution violations. The one structural addition is the shared C340 helper module.
