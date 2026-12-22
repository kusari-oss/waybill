# Feature Specification: A cargo project's document depends only on its tree, unless the operator opts in to the host's cargo caches; what a cache contributes is recorded as the host's; and an image's crates are never described from the scanning host's caches (#2130, #2023)

**Feature Branch**: `1988-cargo-host-reads`
**Created**: 2026-12-21
**Status**: Draft
**Input**: User description: the cargo reader reads two of the host's caches by default. The registry source cache gives crates.io packages' `authors` as their `supplier`, with no record, ignoring `$CARGO_HOME`, on image scans too. The git checkout cache gives git crates' licences, recorded (C340) and on directory scans only (#2130, #2023). Scope: those two reads. Go's module cache (#2129) and waybill's own caches (#2132) are separate.

## Measured starting point (main `32bbb97`, 2026-12-21, `--offline`)

Run on main before this spec was written, on a synthetic `waybill-fixture-*` tree (`measurements/cargo-host-probe.sh`; output in `measurements/specify-time.md`). Re-derive at plan time.

One tree whose `Cargo.lock` has `waybill-fixture-dep 1.0.0` from crates.io and `waybill-fixture-git 1.0.0` from a git source pinned to a commit. The warm cargo home holds `dep`'s registry manifest (`authors = ["Waybill Fixture Author"]`) and `git`'s checkout at the pinned commit (`license = "MIT"`):

| Row | `dep`'s supplier | `git`'s licence | `git`'s C340 |
|---|---|---|---|
| `HOME` empty | `crates.io` | none | — |
| warm `HOME/.cargo` | `Waybill Fixture Author` | `MIT` | `{"cache":"cargo-git-checkout","fields":["licenses"]}` |
| warm `CARGO_HOME`, `HOME` empty | `crates.io` | `MIT` | the same |
| the tree as a `docker save` image, warm `HOME` | `Waybill Fixture Author` | none | — |

- **The registry read** (`cargo.rs::registry_cache_authors`): called for every crates.io package on every scan with a `Cargo.lock`. It reads `$HOME` (else `%USERPROFILE%`)`/.cargo/registry/src/*/<crate>-<version>/Cargo.toml`, and the manifest's `authors` become the component's `supplier`.
  - no flag gates it, and nothing in the document records it;
  - it ignores `$CARGO_HOME`, which cargo honours;
  - it runs on image scans, so an image's crate is described from the machine that scanned it.
- **The checkout read** (`cargo/git_checkout.rs`, spec 1977 for #2023): on directory scans only, a git crate with no licence takes the licence its own manifest declares in `$CARGO_HOME/git/checkouts` (else `~/.cargo/git/checkouts`), at the commit `Cargo.lock` pins. Each such licence carries C340 `waybill:host-cache-facts`. No flag gates it. (#2130 says this read "records nothing"; that is wrong. It is recorded and directory-only; what stands is that it is read by default.)
- **A committed golden already depends on a host:** in `public_corpus/rust-ripgrep/cdx.json`, 50 of 61 `pkg:cargo` components have supplier `crates.io`, 10 have none, and `shlex@1.3.0` has six authors' names. The SPDX 2.3 golden says `Supplier: Organization: comex <…>, …`. waybill's own `Cargo.lock` pins `shlex 1.3.0`, so a host that has built waybill holds that manifest. That the CI runner which wrote the golden held it is inference; its cache was not inspected.
- **Authors are not a supplier:** a manifest's `authors` are the people who wrote the crate; the registry it was fetched from supplies it. The SPDX writer's own comment (`generate/spdx/packages.rs::supplier_string`) says cargo `authors` belong in `originator`, "when we wire authors in". Today they reach `supplier`, written as an `Organization:`.

## Clarifications

### Session 2026-12-21

- Q: How does an operator opt in to the host's cargo caches? → A: One flag, `--cargo-host-cache`, off by default, covering both the registry source cache and the git checkout cache, reading `$CARGO_HOME` else `$HOME/.cargo`, on directory scans only (A1).
- Q: Under the opt-in, where do a crate's manifest `authors` go? → A: Into its authors (CycloneDX component `authors[]`, SPDX 2.3 `originator` as `Person:`, SPDX 3's corresponding field at plan time); the supplier stays `crates.io` (A2).
- Q: How is a fact from a host cargo cache recorded? → A: In C340, extended: the registry read records `{"cache":"cargo-registry-src","fields":["authors"]}` beside the existing `cargo-git-checkout` record (A3).
- Q: Does this spec close #2023? → A: Yes; the PR closes #2130 and #2023 (A4).
- Q: An online (non-`--offline`) scan runs `cargo metadata`, which resolves against the host's cargo home (research R9). Does it join this spec? → A: No; it is tracked separately. This spec's guarantees cover waybill's own reads of the cargo home, and `--offline` scans entirely (analyze C1).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A default cargo scan gives one document per commit, on every host (Priority: P1)

An operator scans a Rust project on a laptop that has built other Rust code, and again in CI, and gets two documents: on the laptop some crates.io crates name their authors as supplier, in CI they say `crates.io`, and a git crate has a licence on one and not the other. Nothing says which host was read for the supplier. The committed `rust-ripgrep` golden is such a document.

**Why this priority**: the document is a record of the commit scanned. The registry read changes a field on every crates.io crate whose manifest is cached, silently, on every scan.

**Independent Test**: `cargo-host-probe.sh` without the opt-in: the four rows give the same document, whole-document masked, in every format.

**Acceptance Scenarios**:

1. **Given** the probe's tree and a warm `HOME`, **When** it is scanned without the opt-in, **Then** the document equals the empty-`HOME` document in every format: `dep`'s supplier `crates.io`, `git` with no licence, no C340.
2. **Given** the same with a warm `CARGO_HOME` instead, **Then** the same.
3. **Given** a directory scan with the opt-in (A1), **Then** the document is the no-opt-in document plus what the caches add, each addition recorded (User Story 2).

---

### User Story 2 - What a cargo cache contributes is recorded as the host's, in the right field (Priority: P1)

With the opt-in, an operator accepts a document that uses the host's cargo caches. Its reader still needs to know which facts came from the host, and a crate's authors must not be presented as its supplier.

**Why this priority**: an opt-in without a record is the same host dependence, silent. The git checkout read already records (C340); the registry read must too.

**Independent Test**: `cargo-host-probe.sh` with the opt-in, in a directory scan.

**Acceptance Scenarios**:

1. **Given** the warm tree scanned with the opt-in, **Then** `dep` keeps supplier `crates.io`, and its authors appear as its authors (A2). It carries C340 naming the registry cache and the field it gave (A3).
2. **Given** the same, **Then** `git` has licence `MIT` and its C340 `cargo-git-checkout` record, as today.
3. **Given** a warm `CARGO_HOME` and an empty `HOME` with the opt-in, **Then** both caches are read from `CARGO_HOME`.

---

### User Story 3 - An image's crates are never described from the scanning host (Priority: P1)

An operator scans a container image on a build machine. A crate inside the image is given authors from the build machine's registry cache, which has nothing to do with the image.

**Why this priority**: a fact about the scanning machine presented as a fact about the image is a false statement about the artifact, with or without an opt-in.

**Independent Test**: the probe's image row, with and without the opt-in.

**Acceptance Scenarios**:

1. **Given** the probe's tree as a `docker save` image and a warm `HOME`, **When** it is scanned, with or without the opt-in, **Then** `dep`'s supplier is `crates.io`, it has no authors from the host, and `git` has no licence from the host.

---

### Edge Cases

- **A crate's own manifest inside the scan root** (a vendored `vendor/<crate>/Cargo.toml`, or a path dependency): read as today; not a host read.
- **A cargo home inside the scan root,** for example an image's `/root/.cargo`: not read today, and it stays unread. Reading it would be reading more, and is out of scope.
- **The opt-in with no cache present:** nothing is added, with no record.
- **A registry manifest with no `authors`** (current cargo no longer writes it by default): nothing is added, and the supplier stays `crates.io`.
- **Several registry indexes under `registry/src/`** (crates.io's sparse and git index directories): the read covers each, as today, and a crates.io package is matched only in crates.io's index directories, `index.crates.io-*` and `github.com-1ecc6299db9ec823` (research R3).
- **A directory holding `.crate` archives:** an ordinary directory scan. Its `Cargo.lock`, if any, is read as in US1 and US2; the archives' own contents are the tree's, not the host's.

## Requirements *(mandatory)*

### Functional Requirements

**The gate (User Story 1)**
- **FR-001**: A scan MUST NOT read the host's cargo registry source cache or git checkout cache unless the operator passes the opt-in (A1).
- **FR-002**: Without the opt-in, a cargo project's document MUST NOT depend on the scanning host's cargo home through waybill's own reads. An `--offline` scan of the same tree gives the same document, whole-document masked, with an empty cargo home, a warm `HOME/.cargo`, and a warm `CARGO_HOME` (online scans: research R9).
- **FR-003**: Under the opt-in, both reads MUST find the cargo home as cargo does: `$CARGO_HOME`, else `$HOME/.cargo` (else `%USERPROFILE%\.cargo`).

**The record and the field (User Story 2)**
- **FR-004**: Under the opt-in, a crate's manifest `authors` MUST NOT become its supplier. They are its authors (A2), and its supplier stays what the scan gives without the opt-in.
- **FR-005**: Under the opt-in, every component that takes a fact from a host cargo cache MUST carry C340 naming the cache and the fields it gave (A3), in all three formats, with no absolute host path.

**Images (User Story 3)**
- **FR-006**: An image scan MUST NOT read the scanning host's cargo caches, with or without the opt-in.

**Scope and predictions**
- **FR-007**: Every committed document, corpus golden, invariant declaration, quality-corpus band and bench number that changes MUST be predicted before the change, from the base binary's output against the head's, and verified by a whole-document comparison in every format. This covers every quality-corpus target, not only the cargo ones.

### Key Entities

- **The opt-in:** the operator's permission for a directory scan to read the host's cargo home (A1). It mirrors `--gradle-host-cache` and `--maven-host-repository`.
- **The cargo home:** `$CARGO_HOME`, else `$HOME/.cargo`. Two of its caches are read: `registry/src` (crates.io packages' manifests) and `git/checkouts` (git crates' trees at a commit).
- **A host-cache record:** C340 `waybill:host-cache-facts`, `{cache, fields}`. `cache` is `cargo-git-checkout` today, and gains the registry cache's value (A3).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `cargo-host-probe.sh` (`--offline`) without the opt-in: its empty, warm-`HOME` and warm-`CARGO_HOME` directory rows give identical masked documents, and its image row equals an empty-`HOME` scan of the same image, in all three formats.
- **SC-002**: With the opt-in, in a directory scan: `dep`'s supplier is `crates.io`, `Waybill Fixture Author` is its author (A2), and it carries the registry cache's C340 record. `git` has `MIT` and its `cargo-git-checkout` record, from a warm `HOME` and from a warm `CARGO_HOME`.
- **SC-003**: With the opt-in, the image row gives the same document as without it.
- **SC-004**: `rust-ripgrep` and every other cargo target of the public and quality corpora, scanned `--offline` without the opt-in (as their harnesses scan), give identical masked documents with an empty `HOME` and with this machine's warm `~/.cargo`.
- **SC-005**: Every changed committed document, corpus golden, invariant declaration, quality band and bench number was predicted, and a whole-document diff in every format shows nothing else.

## Assumptions

Defaults for the input's questions, all confirmed in clarify (2026-12-21):

- **A1 (the opt-in; confirmed in clarify):** one new flag, `--cargo-host-cache`, off by default, covering both caches. It reads `$CARGO_HOME`, else `$HOME/.cargo`, on directory scans only.
  - **One flag, not two:** both caches are under one cargo home, which an operator either trusts to describe the commit or does not. `--gradle-host-cache` and `--maven-host-repository` are likewise one flag per package manager.
  - **Not removing the registry read:** with the opt-in and the field corrected (A2), it is the only offline source of a crates.io crate's authors.
- **A2 (`authors`; confirmed in clarify):** under the opt-in, a crate's manifest `authors` are emitted as its authors: CycloneDX component `authors[]` (specVersion 1.6), SPDX 2.3 `originator` (`Person:`), and SPDX 3 `originatedBy` (research R4). The supplier stays `crates.io`. SPDX 2.3 has one `originator` per package, so it carries the first author; CycloneDX and SPDX 3 carry all of them (R4). This is the mapping `generate/spdx/packages.rs::supplier_string` already names.
- **A3 (the record; confirmed in clarify):** C340, extended. The registry read gets `cache` `cargo-registry-src` with `fields` `["authors"]`, beside `cargo-git-checkout`. C340 is already the record of a fact taken from a host cache, per component, with its parity extractor; C345 records which source decided a dependency's version, scope, hashes or edges, which these facts are not.
- **A4 (#2023; confirmed in clarify):** this spec closes #2023. Spec 1977 answered its questions on locating a checkout (by commit), workspace inheritance and image scans; this spec answers host dependence (A1) and recording (A3).

## Out of Scope

- **Go's module cache (#2129) and waybill's own caches (#2132).**
- **Reading crate metadata from the network** (crates.io, deps.dev).
- **cargo-auditable data in binaries,** which is the scanned artifact's own.
- **Reading a cargo home inside the scan root,** for example an image's `/root/.cargo`.
- **cargo's own resolver on online scans** (`cargo metadata`, milestone 205; research R9): it reads the host's cargo home through cargo, and is skipped under `--offline`. Tracked separately.

## Constraints

- Zero new Cargo dependencies.
- Synthetic `waybill-fixture-*` names in new fixtures.
- Without the opt-in, the cargo reader itself reads nothing outside the scan root, and an `--offline` scan's document depends only on the tree: one document per commit on every host. An image scan never reads the scanning host's cargo caches. (An online scan's `cargo metadata` subprocess resolves against the host's cargo home; research R9, tracked separately.)
- Documents change only as predicted, verified by a whole-document masked diff with controls, in every format.
- Corpus goldens only through `public-corpus.yml` `regen_goldens` (dispatched with `-f branch`), then a final read-only run with the PR. Dispatch `quality-corpus.yml` and `bench.yml` on the branch before opening the PR.

## Measure before changing

- The probe on main and the head, every control row unchanged.
- **The committed documents** whose expected output names a host-sourced cargo value: `git grep -l host-cache-facts` (0 under `tests/fixtures` at specify time), and every committed `pkg:cargo` component whose supplier is neither `crates.io` nor absent, by file (count with `wc -l`).
- **The corpora's cargo targets:** `rust-ripgrep`, any other public-corpus target with a `Cargo.lock`, and the quality corpus's, each with an empty `HOME` and with this machine's warm `~/.cargo`, so the spec states which goldens and bands move.
- **What CI's runners hold** in `~/.cargo/registry/src` and `~/.cargo/git/checkouts` when the corpus, the quality corpus and the bench scan (they build waybill first).
- **Predictions from the base binary against the head:**
  - the full test suite (the census of byte-compared baselines);
  - `scripts/corpus-diff-local.sh` (whole documents, and both runs' failing tests);
  - **every** quality-corpus target;
  - the bench, with the local harness.

## Iteration

- **Per step:** a build-time subset, plus `cargo clippy --workspace --all-targets`.
- **Per user story:** one full `cargo nextest run --workspace`, which is also the baseline census.
- **Before the PR:** `scripts/corpus-diff-local.sh`, and every quality-corpus target base against head.
- **At the end:** the gate, once.
- **The PR** opens with the corpus dispatch ("Closes #2130, #2023", per A4).
- **Mutations** only on the decision points, after the PR opens:
  - the gate, for each cache;
  - the image-scan exclusion, for each cache;
  - `$CARGO_HOME` honoured under the opt-in;
  - the record, and the field `authors` maps to.
