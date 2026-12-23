# Feature Specification: An offline scan's document depends only on the tree and on what the tree pins, unless the operator opts in to a cache whose answers the tree does not pin; what a cache contributes is recorded; and an offline scan writes nothing of Go's into the scanning user's home directory (#2132, #2141, #2140)

**Feature Branch**: `1991-offline-cache-reads`
**Created**: 2026-12-22
**Status**: Draft
**Input**: User description: the host state that remains after specs 1987–1990.
- **waybill's own caches,** read by `--offline` scans (#2132): Haskell Stack snapshots, nixpkgs Haskell package sets, the deps.dev disk cache, and the identity corpus.
- **Go's other per-user stores** (#2141): the build cache and the telemetry directory, both written by the `go` children waybill runs.
- **Test hygiene** (#2140): unit tests that run a `go` child leave the per-scan scratch directory behind.

Out of scope: online scans' use of these caches, where a fresh answer is fetched and the cache only saves time (a separate freshness question); ClearlyDefined, which returns before any lookup offline; trace mode.

## Measured starting point (main `924b71e41`, 2026-12-22)

Run on main before this spec was written. The probe is `measurements/cache-probe.sh`, its output is in `measurements/specify-time.md`, and its tree paths name this machine's cached corpus clones (re-derive at plan time).

Each arm scans one tree `--offline`, with every one of waybill's cache locations pinned to an empty directory except the one under test. Each arm runs cold twice, then warm, and whole documents are compared in all three formats. Every cold pair was equal.

| Cache | Pinned by the tree? | Arm | Cold vs warm | What the warm cache changes |
|---|---|---|---|---|
| Stack snapshots | yes: `stack.yaml.lock` names the snapshot's URL, sha256 and size, and the body is checked against them | `serokell/lootbox` | **differs** | the compiler (`ghc-9.0.2`) and its boot libraries: 8 components replaced, 20 dependency lists. The boot-library record goes from reason `offline` to evidence `stack.yaml.lock` |
| nixpkgs Haskell package sets | yes: `flake.lock` pins the nixpkgs revision, and the cache is keyed by it | `MercuryTechnologies/moat` | **differs** | 44 components added, 12 removed, 57 dependency lists: versions resolved from the pinned package set. The reason changes from `offline` on 7 |
| | | `slack-web` | equal | — |
| | | `haskell/aeson` | equal | — (it never reads the cache: a vacuous arm, replaced by `moat`) |
| deps.dev answers | **no:** an answer has an age, and deps.dev can change it | `expressjs/express` | **differs** | a deps.dev match and external references on 369 components, one licence |
| | | `pallets/flask` | **differs** | matches on 105, references on 101, licences on 79 |
| | | `spf13/cobra` | **differs** | matches on 7, licences on 6, references on 4, and a licence disagreement on the root |
| Identity corpus | no, but the commit used is recorded (C332 `waybill:identity-corpus`) | a directory holding a binary | equal | — (the cache held the embedded commit) |

What this shows:
- **The Stack and nixpkgs caches** hold only what the tree pins, verified against the pin, so a warm cache gives exactly what an online scan gives. The cold document records why it has less (`offline`).
- **The deps.dev cache** gives an offline scan whatever answers an earlier online scan on that host received, **within each answer's freshness bound**. Nothing in the document says the answer came from a cache, or how old it is.
  - **The bound:** each entry stores when it was fetched and deps.dev's own `Cache-Control: max-age` (3600 s, one hour), or the operator's `--enrich-cache-max-age` when they wrote it. A lookup past the bound is a miss.
  - **Measured, found in clarify:** the three deps.dev arms above were scanned minutes after the online scan. Rescanned 62 minutes later with the same caches (entries 3,712 s old), `cobra` and `flask` offline equal their cold documents.
  - **So the host dependence lasts** for an hour after an online scan by default, and for as long as the operator chose with `--enrich-cache-max-age`.
- **The identity corpus** is what `waybill corpus update` last stored, else the copy embedded in the binary; C332 names the commit.

**Go's other stores (#2141):** since spec 1990, each `go` child waybill runs gets a scan-scoped module cache. Its build cache and telemetry directory are still the scanning user's.
- **Writes:** a scan with an empty `HOME` leaves 59 build-cache files and a telemetry directory (an `upload.token`, a counter file) under it.
- **Effect on documents:** `go-opentelemetry` offline, with a fresh build cache against a warm one, gives equal documents.
- **Cost:** with a fresh build cache, the scan takes a median 1.72 s against 1.33 s warm (3 runs each, +29%).

**Test hygiene (#2140):** only the scan command holds the guard that removes the per-scan scratch directory. In one full test-suite run, unit tests that run a `go` child left 29 scratch directories behind, 13 of them holding a module cache (up to 252 KB). 313 empty ones were already there from earlier runs.

**The harnesses:**
- **The public corpus** deliberately pre-fetches every Stack snapshot and nixpkgs revision its targets pin, into caches it owns, "so the offline scan reads what an online one would". The goldens depend on those reads.
- **The test suite** (the corpus included) runs with the deps.dev disk cache off and a project-local identity cache.
- **The quality corpus** isolates `HOME`.
- **No CI workflow** restores waybill's caches between runs.

## Clarifications

### Session 2026-12-22

- Q: Should an offline scan keep reading the Stack snapshot and nixpkgs caches, which hold only what the tree's lock pins, verified against it? → A: Yes, and record nothing new: the cold document already records `offline`, and a warm one gives what an online scan gives (A1).
- Q: May an offline scan use cached deps.dev answers, which the tree does not pin? → A: Only under a new opt-in flag; each cached answer it uses records that it came from the cache and its age. Without the flag, an offline scan leaves every deps.dev lookup unqueried (A2).
- Q: How does a document record a property taken from a cached deps.dev answer? → A: C340 `waybill:host-cache-facts`, the row spec 1988 uses for facts from a host cache: `{"cache": "deps-dev", "fields": [...], "fetched": "<date>"}` per component. The disk cache stores each entry's `fetched_at` (A2).
- Q: Given that cached answers are served offline only within their freshness bound (one hour by default, longer under `--enrich-cache-max-age`), keep the opt-in? → A: Yes: within the bound, two hosts still give different documents for one commit with no record, and the operator can stretch the bound to days (A2).
- Q: Go's build cache and telemetry? → A: Without `--go-host-cache`, every `go` child gets a scan-scoped build cache, removed with the scan (+29% measured on `go-opentelemetry` offline); telemetry is off with or without the flag, since a scan is not the user's Go session (A4).
- Q (plan time, after measuring that no environment variable stops Go's telemetry): how is telemetry kept out of the user's home? → A: A `go` child that cannot use the network (the offline `go list` and `go mod why`, and the `go version` and `go env` probes) gets a scan-scoped `HOME`. The online fetchers (`go mod graph`, `go mod download`) keep the user's `HOME`, so private-module credentials (`~/.netrc`, git) still work; an online Go scan may still write telemetry. This supersedes the previous answer's "telemetry off with or without the flag" (A4).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - An offline scan does not depend on answers the tree does not pin (Priority: P1)

An operator scans a project online once on a laptop, then scans the same commit `--offline` on the laptop and on an air-gapped build host. The laptop's document has licences, references and deps.dev matches that the build host's does not. Nothing in either says the laptop's came from a cache of earlier answers, or how old they are.

**Why this priority**: An offline scan exists to depend on the tree and nothing else. A cached answer from a network source is a fact about the host's history, and deps.dev can change the answer.

**Independent Test**: The probe's three deps.dev arms without the opt-in: the warm document equals the cold one, whole-document, in every format.

**Acceptance Scenarios**:

1. **Given** a tree and a deps.dev cache filled by an earlier online scan, **When** it is scanned `--offline` without the opt-in (A2), **Then** the document equals the empty-cache document.
2. **Given** the opt-in, **Then** the cached answers are used, and each records that it came from the cache, with its age (A2).
3. **Given** an online scan, **Then** nothing changes (out of scope).

---

### User Story 2 - What the tree pins is read offline, as an online scan reads it (Priority: P1)

An operator scans a Haskell project `--offline` whose lock pins a Stack snapshot or a nixpkgs revision. When the pinned artifact is in waybill's cache, the document has the compiler, the boot libraries and the resolved versions an online scan would give. When it is not, the document says so.

**Why this priority**: These caches answer exactly what the tree pins, checked against the pin. Refusing them offline would make offline documents thinner for no gain in truthfulness, and the public corpus depends on them.

**Independent Test**: The probe's Stack and nixpkgs arms: the warm document equals the online document for the same pin, and the cold document records `offline` (A1).

**Acceptance Scenarios**:

1. **Given** a tree whose lock pins a snapshot or revision the cache holds, **When** it is scanned `--offline`, **Then** the document gives what that pin names, as an online scan does (A1).
2. **Given** a cached artifact whose content does not match the pin, **Then** it is not used, as today.
3. **Given** a pin the cache does not hold, **Then** the document records `offline` as the reason, as today.

---

### User Story 3 - An offline Go scan writes nothing of Go's into the user's home directory (Priority: P2)

An operator scans a Go project on a shared or locked-down host. Afterwards their home directory holds Go's build cache and telemetry counters they did not ask for.

**Why this priority**: A scan should not write into the scanning user's home. Spec 1990 stopped the module cache; the build cache and telemetry remain.

**Independent Test**: An `--offline` Go scan with an empty `HOME`, without `--go-host-cache`, leaves `HOME` empty; an online one leaves no build cache there.

**Acceptance Scenarios**:

1. **Given** a Go tree and an empty `HOME`, **When** it is scanned `--offline` without `--go-host-cache`, **Then** nothing is written under `HOME` (A4).
2. **Given** an online scan without `--go-host-cache`, **Then** the build cache is still the scan's own, and only the online fetchers (`go mod graph`, `go mod download`), which keep the user's `HOME` for credentials, may write Go telemetry there (A4).
3. **Given** `--go-host-cache`, **Then** the `go` children use the user's build cache and `HOME` as today (A4).
4. **Given** any of these, **Then** the document equals today's (the build cache does not change documents; measured).

---

### User Story 4 - The test suite leaves nothing behind (Priority: P3)

A developer runs the test suite repeatedly. The temporary directory fills with scratch directories, some holding module caches.

**Why this priority**: Test hygiene only, but it compounds: every run leaves more.

**Independent Test**: A full test-suite run adds no scratch directory to the temporary directory.

**Acceptance Scenarios**:

1. **Given** a full test-suite run, **Then** no `waybill-scratch-*` directory is added to the temporary directory (A5).

---

### Edge Cases

- **A deps.dev cache filled under the opt-in, then an offline scan without it:** the cache is not read (US1).
- **A deps.dev answer cached long ago, under the opt-in:** used, with its age recorded. An age limit is out of scope.
- **An identity corpus updated by `waybill corpus update`:** scans use it, and C332 names its commit, as today (A3).
- **A Stack snapshot or nixpkgs set cached by a different pin:** not used; the cache is keyed by the pin.
- **The public corpus's pre-fetched caches:** still read, so its goldens are unchanged (A1).
- **A Go scan without `go` on PATH:** no child runs, so nothing is written (US3).
- **An image scan:** the same rules; no host cache that the tree does not pin is read offline.

## Requirements *(mandatory)*

### Functional Requirements

**Unpinned caches (US1)**
- **FR-001**: Without the deps.dev opt-in (A2), an `--offline` scan MUST NOT read the deps.dev disk cache. Its document MUST be the same with an empty cache and with a cache filled by earlier online scans.
- **FR-002**: Under the opt-in, each component property taken from a cached deps.dev answer MUST be recorded in C340 `waybill:host-cache-facts` as `{"cache": "deps-dev", "fields": [...], "fetched": "<date>"}` (A2), in all three formats, with no host path.
- **FR-003**: An online scan's use of the deps.dev disk cache MUST NOT change.

**Pinned caches (US2)**
- **FR-004**: An `--offline` scan MUST keep reading a Stack snapshot or nixpkgs package set from waybill's cache only when the tree pins it and the cached content matches the pin (A1). A pin the cache does not hold MUST keep recording `offline` as the reason.

**The identity corpus**
- **FR-005**: The identity corpus a scan uses MUST stay named by C332 (A3).

**Go's other stores (US3)**
- **FR-006**: Without `--go-host-cache`, every `go` child's build cache MUST be scan-scoped and removed with the scan. Every child that cannot use the network MUST run with a scan-scoped `HOME`, so an `--offline` Go scan writes nothing into the scanning user's home directory. The online fetchers keep the user's `HOME` for credentials (A4).
- **FR-007**: With `--go-host-cache`, the children MUST use the user's build cache and `HOME` as today (A4).

**Test hygiene (US4)**
- **FR-008**: A unit test that runs a `go` child MUST remove the scratch directory it caused (A5). So MUST every command, not only `sbom scan`: `repo report` left one in `$TMPDIR` on every Go tree (found at implement time, T015).

**Scope and predictions**
- **FR-009**: Every committed document, corpus golden, quality-corpus band and bench number that changes MUST be predicted before the change, from the base binary's output against the head's, and verified by a whole-document comparison in every format.

### Key Entities

- **A pinned cache:** a cache of artifacts the tree names by content or revision: Stack snapshots, nixpkgs package sets. Its answer is the pin's.
- **An unpinned cache:** a cache of answers a network source gave earlier, which the tree does not name: the deps.dev disk cache.
- **The deps.dev opt-in:** the operator's permission for an offline scan to use cached deps.dev answers (A2).
- **A cached-answer record:** a C340 element naming the deps.dev cache, the fields it supplied and when the answer was fetched (A2).
- **Go's per-user stores:** the module cache (spec 1990), the build cache and the telemetry directory.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The probe's deps.dev arms, `--offline` without the opt-in, give identical masked documents with an empty and a warm cache, in all three formats.
- **SC-002**: Under the opt-in, every component the warm deps.dev cache changes carries the cached-answer record, and no other component does.
- **SC-003**: The probe's Stack and nixpkgs arms give the same documents as today, cold and warm.
- **SC-004**: An `--offline` Go scan with an empty `HOME` and no `--go-host-cache` leaves `HOME` empty. An online one leaves no build cache under it. Both documents equal today's.
- **SC-005**: A full test-suite run adds no scratch directory to the temporary directory.
- **SC-006**: Every changed committed document, corpus golden, quality band and bench number was predicted, and a whole-document diff in every format shows nothing else. The corpus goldens are predicted unchanged.

## Assumptions

Defaults for the input's questions. A1, A2 (with its record) and A4 were confirmed in clarify (2026-12-22); A3 and A5 stay defaults (A5's placement is a plan detail).

- **A1 (Stack snapshots and nixpkgs package sets; confirmed in clarify):** keep reading them offline. A warm cache gives exactly what the tree pins, verified against it, so the document still depends only on the tree and its pins. Whether a cache or the network supplied a pinned artifact is availability, like the network itself, and the cold document already records `offline`. No new record. The public corpus is unchanged.
- **A2 (deps.dev offline; confirmed in clarify):** read the disk cache offline only under a new opt-in flag (name settled at plan time), as `--gradle-host-cache` and `--go-host-cache` do for other caches. Under it, each property taken from a cached answer records that the answer came from the cache and its age, in C340 `waybill:host-cache-facts` (`{"cache": "deps-dev", "fields": [...], "fetched": "<date>"}`), which gains a `fetched` key. The cache's freshness bound is unchanged: an answer past it is a miss. Without it, an offline scan leaves every deps.dev lookup unqueried, as on a host that never ran online.
- **A3 (the identity corpus):** unchanged. It is updated only by an explicit `waybill corpus update`, and C332 names the commit a scan used. Two hosts with the same commit give the same answers whether it was embedded or cached.
- **A4 (`GOCACHE` and telemetry; confirmed in clarify, revised at plan time):** without `--go-host-cache`, every `go` child gets a scan-scoped build cache (+29% measured on `go-opentelemetry`'s offline scan), and every child that cannot use the network gets a scan-scoped `HOME`.
  - **Why `HOME`:** measured with go 1.27.5 on macOS, Go writes telemetry under `os.UserConfigDir()`, which is `$HOME/Library/Application Support` there. `GOTELEMETRY=off`, `GOTELEMETRYDIR` and `XDG_CONFIG_HOME` in the environment do not stop or move it: `go version` still wrote 3 files under `HOME` with each.
  - **Why not every child:** a child that may reach the network keeps the user's `HOME`, which holds the credentials for private modules (`~/.netrc`, git). Those are `go mod graph` and `go mod download`, and, on an online scan, `go list` and `go mod why`, which fetch modules too (found at implement time; offline they run with `GOPROXY=off`).
  - **Telemetry off in the scan's own home (found at implement time):** with a fresh home, Go's telemetry uploader, a process that outlives the `go` command, could recreate files after the scan removed its scratch root (2 roots in one full test run). So the scan's home carries Go's own telemetry mode file set to `off`, as `go telemetry off` writes it, in the scan's directory, never the user's. Measured: with it, `go version`, `go env` and `go list` write nothing.
  - **No `go env` without the gate (found at implement time):** spec 1990's warning found the host's cache through `go env GOMODCACHE`. With the scan's home, `go` would report a cache under the scan's directory, and with the user's it would write telemetry. So without the gate the warning finds the cache from the environment alone, and no child runs for it. A cache named only in Go's configuration file no longer prompts the warning; it is stderr only.
  - **Other platforms (analyze U1):** Go's telemetry directory is `os.UserConfigDir()`. On Linux and other Unixes that is `$XDG_CONFIG_HOME` when set, else `$HOME/.config`; on Windows it is `%AppData%`. So the offline children's isolation also sets `XDG_CONFIG_HOME` on Unix, and `APPDATA` and `LOCALAPPDATA` on Windows. The Linux behaviour is inference from Go's documented `os.UserConfigDir`, checked on CI's Linux lane at close-out; Windows is not tested (the `go` tests are Unix only).
  - **With the flag:** the children use the user's build cache and `HOME` as today.
- **A5 (test hygiene):** a test that runs a `go` child holds the scratch guard for its duration (where, settled at plan time).
- **A6 (issues):** closes #2132, #2141 and #2140.

## Out of Scope

- **Online scans' use of the caches,** including the deps.dev disk cache's freshness online.
- **An age limit on cached deps.dev answers.**
- **ClearlyDefined,** which returns before any lookup offline.
- **Trace mode.**
- **The bench's `debian-slim` timing** (#2142).

## Constraints

- **Zero new Cargo dependencies.**
- **Fixtures:** synthetic `waybill-fixture-*` names in new fixtures.
- **What changes:** documents change only as predicted, verified by a whole-document masked diff, with controls, in every format.
- **Corpus goldens** change only through `public-corpus.yml` `regen_goldens` (dispatched with `-f branch`), followed by a final read-only run with the PR.
- **Dispatch `quality-corpus.yml` and `bench.yml`** on the branch before opening the PR. #2142: `debian-slim`'s wall clock already fails the bench on main.
- **Iteration:**
  - **per step:** a build-time subset plus clippy;
  - **per user story:** one full test-suite run, which is also the baseline census;
  - **before the PR:** the local corpus diff and every quality-corpus target, base against head;
  - **at the end:** the gate, once.
- **Mutations,** after the PR opens, only on the decision points: the deps.dev gate, the cached-answer record, the build cache and telemetry settings, and the test guard.
