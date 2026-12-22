# Feature Specification: A Go or cargo project's document depends only on its tree unless the operator opts in to the host's module or cargo caches; what a host cache contributes is recorded; and an image's modules are never described from the scanning host (#2129, #2134)

**Feature Branch**: `1990-go-cargo-host-reads`
**Created**: 2026-12-22
**Status**: Draft
**Input**: User description: the host reads that remain after specs 1987 and 1988.
- **Go:** a scan reads the host's module cache by default, through waybill's own walk and through the `go` toolchain (`go mod why`, offline too; `go mod graph`, online). `--warm-go-cache` writes into it.
- **cargo:** an online cargo scan's `cargo metadata` resolves against the host's cargo home.

Out of scope: waybill's own caches (#2132), and trace mode's cache-path probes.

## Measured starting point (main `fd362827d`, 2026-12-22)

Run on main before this spec was written. The probe is `measurements/go-host-probe.sh`; its output is in `measurements/specify-time.md`, and two runs gave identical output. Re-derive at plan time. The probe needs no network:
- **a local module proxy** holds three synthetic modules: `example.invalid/waybill-fixture-dep` (which imports `-indirect`), `-indirect` and `-unused`;
- **a tree** whose main package imports `-dep`, and whose `go.mod` also requires `-unused`, which nothing imports;
- **a warm module cache**, filled from the proxy by the real `go` toolchain.

`--offline` unless the row says online:

| Row | C104 | `dep`: claim / edge source / edges | `unused`'s build inclusion |
|---|---|---|---|
| empty `HOME`, `go` on PATH | `partial` | `unknown` / `go-sum-fallback` / none | `unknown` |
| empty `HOME`, no `go` on PATH | `partial` | the same | `unknown` |
| warm `HOME/go/pkg/mod` | `complete` | `complete` / `module-cache` / `dep → indirect` | `not-needed` |
| warm `$GOMODCACHE`, empty `HOME` | `complete` | the same | `not-needed` |
| warm `$GOPATH/pkg/mod` only | `partial` | `unknown` / `go-sum-fallback` / none | `not-needed` |
| warm `HOME`, no `go` on PATH | `complete` | `complete` / `module-cache` | none recorded |
| online (`GOPROXY=off`), empty `HOME` | `partial` | `unknown` / `go-sum-fallback` | `unknown` |
| online (`GOPROXY=off`), warm `HOME` | `complete` | `complete` / `go-mod-graph` | `not-needed` |
| the tree as a `docker save` image, empty `HOME` | `partial` | `unknown` / `go-sum-fallback` | `unknown` |
| the same image, warm `HOME` | `complete` | `complete` / `module-cache` | `not-needed` |

What each Go host read does:
- **waybill's own walk** (`golang/legacy.rs::GoModCache::discover`, the resolver's step 2): it reads `$GOMODCACHE` and `$HOME/go/pkg/mod` on every scan, offline and image scans included, and gives modules their transitive edges.
  - **`$GOPATH` is ignored,** though Go's default cache is `$GOPATH/pkg/mod`.
  - **Caches inside the scanned root** (an image's `/root/go/pkg/mod`, `/home/*/go/pkg/mod`) are also read. They are the artifact's own.
- **`go mod why`** (`golang/mod_why.rs`): runs whenever `go` is on PATH, offline too, with `GOPROXY=off`. So `go` resolves against the host's module cache (honouring `$GOPATH`), and its verdicts set `waybill:build-inclusion`. On the `GOPATH`-only row, `go` read the cache that waybill's walk did not.
- **`go mod graph`** (the resolver's step 1): runs online only, against the host's cache and the network.
- **`--warm-go-cache=per-workspace`** (opt-in, online): writes `go mod download`'s results into the host's cache.
- **Images:** the last row describes an image's modules from the scanning machine's cache.
- **No record:** nothing in any row says that a value came from the host.

On real trees (this machine's cached corpus clones, `--offline`, an empty `HOME` against this machine's warm `~/go/pkg/mod`):
- **`go-cobra`:** C104 goes from `partial` to `complete`.
- **`go-opentelemetry`:** edges go from 277 to 1,555, 298 of 302 modules move from `go-sum-fallback` to `module-cache`, and 38 move from `unknown` to `not-needed`.
- **The committed goldens** of `go-cobra`, `go-opentelemetry` and `pants-example-golang` match the empty-cache profile. That CI's runner holds no Go module cache is inference from this.

**cargo (#2134):** on an online scan, `cargo.rs::resolve_activated_deps_via_cargo_metadata` runs `cargo metadata --offline --locked` against the host's cargo home. On the committed fixture `optional_dep/cargo`, online:
- **with an empty `HOME`:** `proc-macro2`, `quote`, `serde_derive`, `syn` and `unicode-ident` are required;
- **with this machine's `HOME`:** the same five are `excluded`, with lifecycle scope `build`;
- **with `--offline`:** the subprocess is skipped, and they are required.

C104 is `complete` in every case. Spec 1988 gated waybill's own cargo-home reads behind `--cargo-host-cache` and left this read out.

**The harnesses:**
- **The quality corpus** isolates `HOME`, `GOMODCACHE` and `GOPATH`, and scans `--offline`.
- **The public corpus and the bench** scan `--offline` with the runner's `HOME`.

## Clarifications

### Session 2026-12-22

- Q: How is a Go scan's use of the host's module cache gated? → A: One flag, `--go-host-cache`, off by default, directory scans only. Without it, waybill reads no host module cache, and every `go` subprocess (`go mod why`, `go mod graph`, `--warm-go-cache`'s `go mod download`) runs with a scan-scoped empty module cache, so the host's cache is neither read nor written (A1).
- Q: When does an online cargo scan run `cargo metadata`? → A: Only with `--cargo-host-cache`; without it, an online scan skips it as an offline scan does, so default online and offline cargo documents agree, except that C199 names the reason where it is emitted (`absent-no-cargo-host-cache` online, `absent-offline` offline; analyze I1) (A2).
- Q: How is a fact taken from the host recorded under an opt-in? → A: C345 `waybill:management-source` `{source, from, decided}`: `source` `go-module-cache` or `cargo-home`, `from` cache-relative, `decided` `dependencies` (the module cache; C345's word for a dependency list and so its edges, recorded at plan time for `edges`), `build-inclusion` (`go mod why`) or `scope` (`cargo metadata`) (A3).
- Q: How is the operator told that a host module cache went unread? → A: A warning on stderr naming `--go-host-cache` when a host module cache exists and was not read; nothing in the document (A5).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A default Go scan gives one document per commit (Priority: P1)

An operator scans a Go project on a laptop that has built Go code, and again in CI. On the laptop the document claims a complete graph with hundreds more edges, and marks some modules not needed. In CI it says partial. Nothing says the laptop's module cache made the difference.

**Why this priority**: The module cache is read on every Go scan, by waybill and by the `go` toolchain. It changes the graph, the claims and the build inclusion, and nothing records that it did.

**Independent Test**: The probe's directory rows without the opt-in: every one gives the empty-`HOME` document, whole-document masked, in every format.

**Acceptance Scenarios**:

1. **Given** the probe's tree and a warm cache in `HOME`, in `$GOMODCACHE` or in `$GOPATH`, **When** it is scanned `--offline` without the opt-in, **Then** the document equals the empty-`HOME` document with the same toolchain on PATH (with `go`, and without it; see SC-001 on C196).
2. **Given** the same, scanned online, **Then** the document equals the online empty-`HOME` document.
3. **Given** `--warm-go-cache=per-workspace` without the opt-in, **Then** the host's module cache is not written (A1).

---

### User Story 2 - An image's modules are never described from the scanning host (Priority: P1)

An operator scans a container image on a build machine. The image's Go modules get edges and claims from the build machine's module cache, which has nothing to do with the image.

**Why this priority**: A fact about the scanning machine presented as a fact about the image is a false statement about the artifact, with or without an opt-in.

**Independent Test**: The probe's image rows, with and without the opt-in.

**Acceptance Scenarios**:

1. **Given** the image and a warm host cache, **When** it is scanned with or without the opt-in, **Then** the document equals the image's empty-`HOME` document.
2. **Given** an image that holds a module cache of its own (`/root/go/pkg/mod`), **Then** that cache is still read, as the artifact's own.

---

### User Story 3 - An online cargo scan gives one document per commit (Priority: P1)

An operator scans a Rust project online on a machine that has built Rust code. Proc-macro crates are marked build-only. On a fresh machine the same commit gives them as required.

**Why this priority**: Spec 1988 made a cargo document host-independent only for `--offline` scans. The default online scan still varies with the host.

**Independent Test**: `optional_dep/cargo`, online, with an empty and a warm `HOME`, without the opt-in.

**Acceptance Scenarios**:

1. **Given** the fixture and a warm cargo home, **When** it is scanned online without `--cargo-host-cache`, **Then** the document equals the empty-`HOME` document (A2).
2. **Given** `--cargo-host-cache`, **Then** `cargo metadata` runs against the host's cargo home as today, and what it decided is recorded (A3).

---

### User Story 4 - Under the opt-in, the host's contribution is recorded (Priority: P2)

With the opt-in, an operator accepts a document that uses the host's module cache. A reader of the document still needs to know which facts came from the host.

**Why this priority**: An opt-in without a record is the same host dependence, silent.

**Independent Test**: The probe's warm rows with the opt-in.

**Acceptance Scenarios**:

1. **Given** a warm cache in `HOME`, `$GOMODCACHE` or `$GOPATH`, **When** scanned with the opt-in, **Then**:
   - the graph is today's warm graph, with `$GOPATH` honoured too (FR-004);
   - every module whose edges came from the host's cache, and every build-inclusion verdict that came from `go` against it, carries the record (A3).
2. **Given** the opt-in with an empty host cache, **Then** the document equals the no-opt-in document.

---

### Edge Cases

- **`go` not on PATH:** without the opt-in, the same document as with it (US1). With the opt-in, waybill's walk still reads the cache.
- **An online scan without the opt-in:** `go mod graph` and `--warm-go-cache` may use the network, which is not the host. They must not read or write the host's module cache (A1).
- **A module cache inside the scanned root:** read as the artifact's own, in directory and image scans alike. It is not a host read.
- **`$GOMODCACHE` set and empty, or `$GOPATH` with several entries:** found as `go` finds it, the first `$GOPATH` entry (A4).
- **A cache or proxy set in Go's configuration file** (`go env -w GOMODCACHE=…`): under the opt-in, found through `go env` when `go` is on PATH. Without it, the `go` children run with `GOENV=off`, so the file is not read (FR-001).
- **A host with a warm cache and no opt-in:** the document is thinner than today's. Whether the operator is told is A5. Whatever tells them must not be in the document, which would make it host-dependent again.
- **cargo `--offline`:** unchanged; the subprocess is skipped, as today.

## Requirements *(mandatory)*

### Functional Requirements

**Go: the gate (US1)**
- **FR-001**: Without the Go opt-in (A1), a scan MUST NOT read the host's module cache: neither through waybill's walk nor through any `go` subprocess. No `go` subprocess reads the host's Go configuration file (`go env -w`, `$GOENV`) either, since it can set the cache, the proxy or `GOFLAGS` (analyze U1).
- **FR-002**: Without the opt-in, a Go project's document MUST NOT depend on the scanning host's module cache. A scan of the same tree, offline or online, gives the same document with an empty cache and with a warm `HOME`, `$GOMODCACHE` or `$GOPATH`.
- **FR-003**: Without the opt-in, `--warm-go-cache` MUST NOT write into the host's module cache (A1).
- **FR-004**: Under the opt-in, waybill MUST find the host's module cache as `go` does: `go env GOMODCACHE` when `go` is on PATH (which honours the Go configuration file), else `$GOMODCACHE`, else the first `$GOPATH` entry's `pkg/mod`, else `$HOME/go/pkg/mod` (A4).

**Images (US2)**
- **FR-005**: An image scan MUST NOT read the scanning host's module cache, with or without the opt-in. A module cache inside the image is still read.

**cargo (US3)**
- **FR-006**: An online scan MUST NOT run `cargo metadata` against the host's cargo home unless `--cargo-host-cache` is given (A2). A declared-optional dependency that then has no activation evidence MUST carry C199 `waybill:cargo-activation-evidence` `absent-no-cargo-host-cache`, not `absent-offline`.

**The record (US4)**
- **FR-007**: Under an opt-in, every component that takes a fact from the host's module cache or cargo home MUST carry C345 `waybill:management-source` naming the source, its cache-relative path and what it decided (A3), in all three formats, with no absolute host path.

**Scope and predictions**
- **FR-008**: Every committed document, corpus golden, invariant declaration, quality-corpus band and bench number that changes MUST be predicted before the change, from the base binary's output against the head's, and verified by a whole-document comparison in every format. This covers every quality-corpus target.

**The operator (A5)**
- **FR-009**: Without the opt-in, when the host has a module cache that was not read, the scan MUST warn on stderr, naming `--go-host-cache`. The document MUST NOT say so (FR-002).

### Key Entities

- **The Go opt-in:** the operator's permission for a directory scan to use the host's module cache (A1).
- **The host's module cache:** `$GOMODCACHE`, else `$GOPATH/pkg/mod`, else `$HOME/go/pkg/mod`. It is distinct from a cache inside the scanned root.
- **A scan-scoped module cache:** a cache that belongs to one scan, which `go` uses without the opt-in (A1).
- **A host-cache record:** the per-component record of a fact taken from the host (A3).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The probe's directory rows without the opt-in (empty, warm `HOME`, warm `$GOMODCACHE`, warm `$GOPATH`) give identical masked documents in all three formats, with `go` on PATH and, separately, without it. So do its online rows. (With and without `go`, the documents differ only in C196 `waybill:go-mod-why-reason`, which records the toolchain's absence, `no-toolchain`, on main too; the toolchain is not the module cache, and is out of scope; found at implement time.)
- **SC-002**: The probe's image rows give identical documents with and without a warm host cache, with and without the opt-in.
- **SC-003**: `optional_dep/cargo`, scanned online without `--cargo-host-cache`, gives identical documents with an empty and a warm `HOME`.
- **SC-004**: With the opt-in, the probe's warm rows give today's warm graph, the `$GOPATH` row included, and every host-sourced fact carries its record.
- **SC-005**: Every changed committed document, corpus golden, quality band and bench number was predicted, and a whole-document diff in every format shows nothing else. The Go and cargo goldens are predicted unchanged.

## Assumptions

Defaults for the input's questions. A1, A2, A3 and A5 were confirmed in clarify (2026-12-22); A4 follows from FR-004, and A6 from the scope.

- **A1 (the Go opt-in; confirmed in clarify):** one flag, `--go-host-cache`, off by default, on directory scans only.
  - **With it:** waybill's walk reads the host's module cache, and the `go` subprocesses run as today.
  - **Without it:** waybill reads no host cache, and every `go` subprocess runs with a scan-scoped empty module cache. Offline, `go mod why` then cannot resolve, as on an empty host. Online, `go mod graph` and `--warm-go-cache` fetch from the network into that cache. So the host's cache is neither read nor written.
  - **Why one flag:** it mirrors `--gradle-host-cache` and `--cargo-host-cache`. An operator trusts the host's module cache to describe the commit, or does not, whichever reader uses it.
- **A2 (`cargo metadata`; confirmed in clarify):** it runs on an online scan only with `--cargo-host-cache`, the flag that already covers the host's cargo home. Without it the reader falls back as it does offline today. That is the empty-`HOME` profile, so default online and offline cargo documents agree, except for C199's value where it is emitted: C199 names why there was no activation evidence, and an online scan is not offline (analyze I1).
- **A3 (the record; confirmed in clarify):** C345 `waybill:management-source` `{source, from, decided}`, as spec 1987 did for Gradle's cache edges:
  - `source` is `go-module-cache` or `cargo-home`;
  - `from` is cache-relative;
  - `decided` lists what the host decided: `dependencies` from the module cache (C345's existing word for a dependency list, and so its edges), `build-inclusion` from `go mod why`, `scope` from `cargo metadata`.

  C345 already records which source decided a dependency's edges or scope. C340 records a fact read from a cached manifest file.
- **A4 (`$GOPATH`):** under the opt-in, the host's cache is found as `go` finds it (FR-004), which fixes the `GOPATH` row's disagreement between waybill and `go`.
- **A5 (telling the operator; confirmed in clarify):** a warning on stderr when the host has a module cache that was not read for lack of the flag. Nothing goes in the document, which must not depend on the host.
- **A6 (issues):** closes #2129 and #2134.

## Out of Scope

- **waybill's own caches** (#2132).
- **Trace mode's cache-path classification** (`resolve/resolvers/cache_probe`).
- **Network sources:** the module proxy (step 3), and deps.dev.
- **A module cache inside the scanned root,** which stays read as the artifact's own.

## Constraints

- **Zero new Cargo dependencies.**
- **Fixtures:** synthetic `waybill-fixture-*` names in new fixtures.
- **No host reads by default:** without the opt-ins, a Go or cargo scan reads nothing from the host's module cache or cargo home, through waybill or through a subprocess. An image scan never reads them, with or without.
- **What changes:** documents change only as predicted, verified by a whole-document masked diff, with controls, in every format.
- **Corpus goldens** change only through `public-corpus.yml` `regen_goldens` (dispatched with `-f branch`), followed by a final read-only run with the PR.
- **Dispatch `quality-corpus.yml` and `bench.yml`** on the branch before opening the PR.

## Measure before changing

- **The probe,** on main and on the head, every control row unchanged.
- **Committed documents** whose expected output depends on a host Go cache or a host cargo home: the full suite with a fake `HOME`, and with this machine's, base against head.
- **The corpora's Go targets:** `go-cobra`, `go-opentelemetry` and `pants-example-golang`, and the quality corpus's `go-cobra` and `go-kubernetes`, each with an empty `HOME` and with this machine's. Also any cargo target scanned online (none at specify time).
- **The bench's `go-module-medium` and `cargo-workspace-medium`:** with an empty and a warm `HOME`.
- **What CI's runners hold** in `~/go/pkg/mod` when the corpus and the bench scan.
- **Predictions from the base binary against the head:**
  - the full test suite;
  - `scripts/corpus-diff-local.sh`;
  - every quality-corpus target;
  - the bench, with the local harness.

## Iteration

- **Per step:** a build-time subset, plus `cargo clippy --workspace --all-targets`.
- **Per user story:** one full `cargo nextest run --workspace`, which is also the baseline census.
- **Before the PR:** `scripts/corpus-diff-local.sh`, and every quality-corpus target, base against head.
- **At the end:** the gate, once.
- **The PR:** opens with the corpus dispatch ("Closes #2129", "Closes #2134").
- **Mutations,** only on the decision points, after the PR opens:
  - each gate: waybill's walk, each subprocess's cache, `--warm-go-cache`'s destination, `cargo metadata`;
  - the image exclusion;
  - `$GOPATH` and `$GOMODCACHE` honoured under the opt-in;
  - the record.
