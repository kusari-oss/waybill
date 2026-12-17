# Feature Specification: Cargo crates not from crates.io are not crates.io packages (#2013)

**Feature Branch**: `1971-cargo-source-identity`
**Created**: 2026-12-17
**Status**: Draft
**Input**: #2013. The cargo reader gives every crate in a `Cargo.lock` the package URL `pkg:cargo/<name>@<version>`, whatever its `source`. Everything downstream then treats that URL as crates.io's: a crates.io download URL and page, supplier `crates.io`, and deps.dev and ClearlyDefined lookups by name and version. For a crate from git, an alternate registry or the workspace, these are facts about a different package that shares its name, or about no package. The cargo-auditable binary path has the opposite defect: it qualifies real crates.io crates, so a tree holding a `Cargo.lock` and its built binary lists every crate twice. This spec makes a crate's identity, and every registry fact, follow its recorded source.

## Clarifications

### Session 2026-12-17 (design, before this spec)

- Q: What package URL does a git-sourced crate get? → A: `pkg:cargo/<name>@<version>?vcs_url=git+<url>@<commit>`, plus a native `vcs` reference at the commit. The commit is the lockfile's `#<commit>`, with userinfo removed as spec 1640 does. Matchers that ignore the qualifier keep matching by name (measured); that is the consumer's policy, and the identity is now true.
- Q: What package URL does a crate from an alternate registry get? → A: `repository_url` names the registry.
- Q: Which crates get crates.io facts (download URL, page, supplier `crates.io`, deps.dev and ClearlyDefined lookups, registry-cache authors)? → A: Only a crate whose source is crates.io. Workspace and path crates get none, because waybill cannot tell offline whether a workspace crate is published. rust-ripgrep's 10 correct pages go.
- Q: Is the cargo-auditable binary path part of this spec? → A: Yes. `crates.io` gives the bare package URL, so a binary's crates have the lockfile's identity. `registry`, `git` and `local` get `?source=<value>` and no crates.io facts.
- Q: How are edges resolved when two crates share a name and version? → A: By source. A dependency string that names a source resolves to the crate from that source, so the two stay two components.

### Session 2026-12-17 (specify)

- Q: Where does a git crate's licence come from once deps.dev no longer supplies it? → A: Nowhere in this spec. The crate carries no licence, which is true of what waybill read. Reading cargo's git checkout cache is #2023: it needs its own measurements (how often the cache is present, and what a scan on another host then reports).

### Implementation findings (2026-12-17, measured; see research.md R13–R17)

- **A binary's crate is nested, not merged:** the deduplicator keys on the container, so a crate a binary records is its own copy inside the binary. The change gives it the lockfile's identity, the same package URL with no `?source=crates.io` twin; CycloneDX nests that copy under the binary and SPDX holds one package. US3 and SC-003 say so (R13).
- **Two sources need the deduplicator:** it now keys cargo components on their URL's qualifiers. The main-module path's root dependencies resolve a sourced string too (R14).
- **Version 1 lockfiles** write a source on every dependency, so resolution by source applies only to a name and version two packages share (R15).
- **A checksum is the crate's own,** from any registry. It is not a crates.io fact (R16).
- **The deps.dev dependency graph seeds Maven only,** so it is not a gate (R5).
- **#1748's `publish = false` marker** had no reader left and was removed (R17).
- **SC-005 named two corpus targets; three changed.** `hpack-hs-temporal-sdk` pins four git crates whose URLs the harness keeps in CycloneDX `compositions` after filtering out the cargo components. Only those references changed (`measurements/after.md`).

## Context

**Measured** (2026-12-17, main `5db72c430`; to be re-derived at plan time).

**caliptra-sw** (`chipsalliance/caliptra-sw`, branch `caliptra-1.x` at `8a529ebc`, with submodules; online, with an empty deps.dev cache):
- **Git crates:** 19 in the root `Cargo.lock`, from 6 repositories at 8 pinned commits (`?rev=…#<commit>`). Each is `pkg:cargo/<name>@<version>` with no qualifier. Each has a crates.io `distribution` and `website` reference, and supplier `crates.io`. The git URL and commit appear nowhere.
- **deps.dev by name:** it matched 7 of the 19.
  - `crypto@0.1.0` (caliptra-dpe at `e63241ce`) gets licence `MIT` and `vcs` `RustCrypto/traits` from crates.io's unrelated `crypto`. Its own manifest at that commit declares no licence (read from cargo's git checkout cache).
  - The rust-openssl and ufmt forks get the upstream repository as `vcs`. Their licences happen to equal the forks' own manifests.
- **Workspace crates:** 69.
  - 66 have a crates.io `website`, 1 a `distribution` (`caliptra-coverage`), and all 69 supplier `crates.io`.
  - Of the 66 pages, 64 are 404 on crates.io. The other 2 (`xtask`, `example`) are unrelated crates.io crates.
  - deps.dev matched both. The `xtask` main module gets licence `Apache-2.0 OR MIT` and `vcs` `arcboxlabs/xtask`; its manifest declares no licence.
- **crates.io crates:** 550, outside this spec.

**Consumers** (OSV API and osv-scanner 2.7.1; `measurements/osv_qualifier_probe.sh`):
- `pkg:cargo/openssl@0.10.72` matches 16 advisories whether it has no qualifier, `?vcs_url=`, `?repository_url=` or `?download_url=`.
- `pkg:generic/openssl@0.10.72?vcs_url=…` matches none.
- osv-scanner reads `pkg:github/…` as the GitHub Actions ecosystem.

**cargo-auditable binaries:**
- **Upstream:** its `Source` type (`auditable-serde` at `74ae2874`) writes `crates.io` for crates.io, `registry` for an alternate registry, and `git` and `local` with no URL.
- **waybill** leaves `registry` unqualified and gives every other source `?source=<value>`. So real crates.io crates are `pkg:cargo/<name>@<v>?source=crates.io`.
- **Duplicates:** a tree holding a `Cargo.lock` and its binary, built with cargo-auditable 0.7.7, gave `pkg:cargo/anyhow@1.0.102` and `pkg:cargo/anyhow@1.0.102?source=crates.io`. The app came out twice too: `@0.1.0` as a workspace main module, and `?source=local` with a crates.io `distribution` and `website`.
- **The binary's `vcs` reference** (row C273) is fed by a `git+https://` parse that has nothing to read, since upstream writes `git` with no URL.

**Two sources, one coordinate** (synthetic: one member depends on registry `x 0.1.0`, another on git `x 0.1.0`): the scan gives one component labelled `git`, the registry checksum is lost, and both edges point to it.

**Committed documents with a non-crates.io cargo crate:** 24 CycloneDX documents and their SPDX siblings. Among them:
- the cargo format goldens (the fixture repository's `cargo/lockfile-v3`, with git crate `my-fork` from `?branch=main#abcdef12…`);
- `binary_tier_cataloger/rust-binary` (2 `?source=crates.io`);
- the corpus golden `rust-ripgrep`: 10 workspace crates, all of them published, each with a correct crates.io page;
- the corpus golden `nix-closure-slacklinker`: 529 `?source=crates.io`, and 11 `?source=local` with crates.io download URLs.

Alternate registries: none in caliptra-sw, the 28 corpus targets, the fixture repository or the committed fixtures.

**Precedent:**
- The dart, cocoapods and composer readers keep their type and add `vcs_url` for git sources.
- The Nix closure tier writes `git+<url>@<rev>` as both the `vcs_url` value and the `vcs` reference (row A10).
- purl-spec's Annex B recommends `vcs_url` (`<vcs>+<transport>://<host>/<path>@<revision>`) and `repository_url` across types. The cargo type's default repository is `https://crates.io/`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A git crate names the code that was built (Priority: P1)

A team builds firmware whose `Cargo.lock` pins crates to commits of git repositories, some of them forks of crates.io crates and some unrelated projects that share a crates.io name. Each git crate's identity names its repository and commit. No licence, repository or download link is taken from a crates.io crate of the same name.

**Why this priority**: today the document states another project's licence and repository as declared facts about this code (`crypto` gets `MIT` from an unrelated crate), and drops the one fact that identifies the code, its commit.

**Independent Test**: scan a tree whose lockfile holds a git crate named like a crates.io crate. Its package URL carries `vcs_url` with the lockfile's commit; it has a `vcs` reference at that commit; it has no crates.io reference, no supplier `crates.io`, and nothing from deps.dev or ClearlyDefined.

**Acceptance Scenarios**:

1. **Given** a `Cargo.lock` entry `crypto 0.1.0` with `source = "git+https://github.com/chipsalliance/caliptra-dpe.git?rev=e63241ce…#e63241ce…"`, **When** the tree is scanned online, **Then** the component is `pkg:cargo/crypto@0.1.0?vcs_url=git+https://github.com/chipsalliance/caliptra-dpe.git@e63241ce…`, with a `vcs` reference to the same location, no licence, and no `distribution`, `website` or supplier from crates.io.
2. **Given** a git crate whose source names a branch (`?branch=main#<commit>`), **When** the tree is scanned, **Then** the `vcs_url` names the commit, not the branch.
3. **Given** a member depending on registry `x 0.1.0` and another on git `x 0.1.0`, **When** the tree is scanned, **Then** there are two components, the registry one keeps its checksum, and each member's edge goes to the crate of the source it named.
4. **Given** any of the above, **When** the scan writes CycloneDX, SPDX 2.3 and SPDX 3, **Then** the three formats agree on the package URL, the `vcs` reference and the absence of crates.io facts.

---

### User Story 2 - The project's own crates claim nothing about crates.io (Priority: P1)

A team scans its own Rust workspace. Its crates are not on crates.io, or some are and waybill cannot tell which. None of them gets a crates.io page, download URL or supplier, and none is looked up on deps.dev by name.

**Why this priority**: 64 of caliptra-sw's 66 crates.io pages are dead links, and its `xtask` main module carries an unrelated crate's licence. The workspace is the document's subject, so these errors sit on the components a reader looks at first.

**Independent Test**: scan a workspace whose member shares its name with an unrelated crates.io crate. The member has no crates.io reference, no supplier `crates.io`, and no licence or reference from deps.dev.

**Acceptance Scenarios**:

1. **Given** a workspace with a member `xtask 0.1.0` that declares no licence, **When** the tree is scanned online, **Then** `pkg:cargo/xtask@0.1.0` has no licence, no `vcs` reference and no crates.io reference, and deps.dev was not asked about it.
2. **Given** a workspace member whose manifest does not say `publish = false`, **When** the tree is scanned, **Then** it still has no crates.io `website`.
3. **Given** rust-ripgrep's workspace, **When** it is scanned, **Then** its 10 workspace crates lose their crates.io pages and supplier, and nothing else about them changes.

---

### User Story 3 - A crate in a built binary is the crate in its lockfile (Priority: P2)

A team scans a release tree holding a Rust binary built with cargo-auditable, and the `Cargo.lock` it was built from. Each crates.io crate has one identity, found in both places: CycloneDX lists the binary's copy nested under the binary, as it does every binary's contents, and SPDX holds one package. A crate the binary records as local, git or from another registry gets no crates.io facts.

**Why this priority**: today every crate in such a tree has two identities (`?source=crates.io` beside the bare URL), and the binary's copy of the project's own crate carries a crates.io download URL.

**Independent Test**: scan a tree holding a `Cargo.lock` and a cargo-auditable binary built from it. Each crates.io crate has one package URL and one SPDX package; the binary's `local` crate has no crates.io reference.

**Acceptance Scenarios**:

1. **Given** a cargo-auditable binary recording `anyhow 1.0.102` from `crates.io`, and the `Cargo.lock` it was built from, **When** the tree is scanned, **Then** every component for that crate is `pkg:cargo/anyhow@1.0.102`, with no qualifier (the binary's copy nested under the binary in CycloneDX), and SPDX holds one such package.
2. **Given** a binary recording its own crate as `local`, **When** the tree is scanned, **Then** that component has no crates.io `distribution` or `website` and no supplier `crates.io`.
3. **Given** a binary recording a crate from `registry` (an alternate registry), **When** the tree is scanned, **Then** its package URL is qualified (`?source=registry`) and it has no crates.io facts.

---

### User Story 4 - A crate from another registry names that registry (Priority: P3)

A team builds against a private Cargo registry. Its crates' identities name the registry, and nothing is taken from a crates.io crate of the same name.

**Why this priority**: the same name collision as git crates, for private registries (the cargo counterpart of #909). Not found in any measured tree, so it is tested with a synthetic fixture only.

**Independent Test**: scan a lockfile holding a crate from `registry+https://<other index>`. Its package URL carries `repository_url`, it has no crates.io facts, and it is not looked up.

**Acceptance Scenarios**:

1. **Given** a crate with `source = "registry+https://waybill-fixture.example/index"`, **When** the tree is scanned, **Then** the component's package URL carries `repository_url` naming that registry, and it has no crates.io reference, supplier or deps.dev data.
2. **Given** a crate from a `sparse+https://…` registry, **When** the tree is scanned, **Then** the same holds.

---

### Edge Cases

- **A git URL with userinfo** (`git+https://user:token@host/…`, `git+ssh://git@host/…`): the userinfo is removed from the `vcs_url` and the `vcs` reference, as spec 1640 does for other declared URLs.
- **A git source with no `#<commit>`:** cargo always records the resolved commit; if one is missing, the location names no revision rather than a branch or tag.
- **A source with an unknown scheme** (none of `registry+`, `sparse+`, `git+`, `path+`): it is not crates.io, so it gets no crates.io facts; its package URL carries the source as `repository_url`.
- **crates.io named by its sparse index** (`sparse+https://index.crates.io/`): crates.io, as when named by its git index.
- **A git crate also recorded by a binary** (`?source=git`, no URL): two components, as today. The binary carries no URL to match on.
- **The project's own crate in its binary** (`?source=local`) and in its lockfile (a workspace crate): two components, as today. This spec decides only that the `local` one gets no crates.io facts.
- **deps.dev offline, or with a disk cache:** a crate that is not from crates.io is neither sent nor served from the cache.
- **A workspace crate that really is on crates.io** (rust-ripgrep): it loses its crates.io page. waybill cannot tell offline which workspace crates are published.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Each `Cargo.lock` entry MUST be classified by its recorded source: crates.io (its git or sparse index), another registry (any other `registry+` or `sparse+` index, or an unknown scheme), git (`git+`), path (`path+`), or workspace (no source).
- **FR-002**: A git crate's package URL MUST be `pkg:cargo/<name>@<version>?vcs_url=git+<url>@<commit>`: the source's URL without its `git+` prefix, query and fragment, with userinfo removed, and the commit from its fragment.
- **FR-003**: A git crate MUST carry a native `vcs` reference with the same location as its `vcs_url`, in all three formats, as row A10 does for the Nix closure tier.
- **FR-004**: A crate from another registry MUST carry `repository_url` naming that registry in its package URL.
- **FR-005**: The crates.io facts MUST be given only to a crate whose source is crates.io: the `distribution` and `website` references, supplier `crates.io`, deps.dev lookups (licences and references), ClearlyDefined lookups, and authors read from the local registry cache. This applies to lockfile and binary components alike. (The deps.dev dependency graph seeds Maven only and never looks up a cargo crate, research R5. A lockfile checksum is the crate's own, kept for any registry, research R16.)
- **FR-006**: Workspace and path crates MUST get none of FR-005's facts, whatever their manifest's `publish` says.
- **FR-007**: For a cargo-auditable binary, a crate recorded as `crates.io` MUST get the bare package URL `pkg:cargo/<name>@<version>`. A crate recorded as `registry`, `git`, `local` or anything else MUST get `?source=<value>` and none of FR-005's facts. C272 `waybill:cargo-auditable-source` MUST be written exactly when the URL is qualified.
- **FR-008**: A dependency string that names a source MUST resolve to the crate from that source when two packages in its lockfile share that name and version. Two crates sharing a name and version from different sources MUST be two components, each keeping its own hash and source (research R14, R15).
- **FR-009**: Nothing MUST be sent to deps.dev or ClearlyDefined for a crate that is not from crates.io, online or offline, and no cached answer MUST be applied to it.
- **FR-010**: A lockfile's crates.io crates MUST be unchanged. A binary's crates.io crates MUST change only by losing `?source=crates.io` and C272, so they share the lockfile's identity.
- **FR-011**: A git crate MUST carry no licence or other manifest fact that waybill did not read from its lockfile entry. In particular, cargo's git checkout cache (`~/.cargo/git/checkouts/…`) is not read.
- **FR-012**: Every document change MUST be predicted per component before regeneration, and verified by a masked diff with controls.
- **FR-013**: A crate FR-005 keeps from deps.dev MUST carry C191 `waybill:deps-dev-outcome` `not-queried:source-not-indexed` when deps.dev ran online, and nothing offline, as for the existing `not-queried:` value (research R6).

### Key Entities

- **Crate source**: where a crate came from, as its lockfile or binary records it: crates.io, another registry (with its index URL), git (with its URL and commit), path, workspace, or, from a binary, `local`. It decides the package URL's qualifier and which registry facts the crate may carry.
- **crates.io facts**: everything waybill states about a crate because crates.io publishes a crate of that name and version: the download URL, the crates.io page, supplier `crates.io`, and what deps.dev, ClearlyDefined and the local registry cache say about it.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On caliptra-sw, none of the 19 git crates or 69 workspace crates carries a crates.io reference, supplier `crates.io`, or data from deps.dev (before: all 88 carried a crates.io reference or supplier, 9 carried deps.dev data). All 19 git crates name their lockfile commit. The 550 crates.io crates are unchanged.
- **SC-002**: On caliptra-sw, the number of deps.dev requests falls by exactly the git and workspace crates sent at main (730 requests at main), and no crates.io crate's request changes.
- **SC-003**: A tree holding a `Cargo.lock` and its cargo-auditable binary gives one package URL and one SPDX package per crates.io crate (before: two each).
- **SC-004**: A lockfile holding one name and version from two sources gives two components, each with its own edges, and the registry crate keeps its checksum (before: one component, checksum lost).
- **SC-005**: No committed document changes except as predicted, and of the corpus goldens only `rust-ripgrep` and `nix-closure-slacklinker` change.

## Assumptions

- **The lockfile's source is authoritative** for where a crate came from: it is what cargo itself resolved.
- **cargo-auditable's `Source` values are as upstream writes them** (`crates.io`, `registry`, `git`, `local`, or another string); older binaries that wrote something else keep `?source=<value>` and get no crates.io facts.
- **Advisory matching is the consumer's.** A matcher that ignores `vcs_url` keeps matching a git crate by name; this spec makes the identity true, not the match.
- **crates.io is recorded by its git index** (`registry+https://github.com/rust-lang/crates.io-index`) in lockfiles, including for crates fetched through the sparse protocol; its sparse index URL is accepted too, in case a lockfile records it. Measured at plan time: cargo 1.98.1, whose default protocol is sparse, wrote the git-index spelling 513 times in this repository's lockfile.

## Out of Scope

- CPE synthesis for cargo crates. Every crate, crates.io's included, gets `cpe:2.3:a:<name>:<name>:<version>`, so caliptra-sw's openssl fork gets `cpe:2.3:a:openssl:openssl:0.10.72`.
- Name-keyed enrichment of other ecosystems' unpublished or private packages (#909).
- Cargo target and scope selection (#2020, #2021).
- Merging a binary's `git` or `local` crate with its lockfile counterpart.
- Reading a git crate's own manifest from cargo's git checkout cache (#2023).
- Spec 1970's `.crate` files and the trace-mode `.crate` resolvers: they stay crates.io crates, so a cached crate from another registry is still read as crates.io (research R5).

## Constraints

- Zero new Cargo dependencies.
- Synthetic `waybill-fixture-*` names in new fixtures. The plan says how a cargo-auditable fixture binary is built reproducibly.
- Documents change only as predicted, verified by a masked diff with controls.
- Corpus goldens only through `public-corpus.yml` `regen_goldens`, one dispatch, then a final read-only run with the PR.
- Iteration: build-time subset per step, the gate as the only full suite, the PR opened with the corpus dispatch ("Closes #2013").
- Mutations only on the decision points, after the PR opens:
  - classifying each source: crates.io, another registry, git, path and workspace, and the binary's four values;
  - the `vcs_url` and `repository_url` values;
  - each crates.io fact's gate: distribution, website, supplier, deps.dev, ClearlyDefined, registry-cache authors;
  - the binary path's `crates.io` → bare package URL;
  - resolving edges by source.

## Decided at plan time

- A crate that is no longer looked up says so in C191 (FR-013, research R6).
- The cargo-auditable fixture binary is the synthetic `.dep-v0` ELF writer, now in `tests/common/cargo_auditable.rs` (research R9).
