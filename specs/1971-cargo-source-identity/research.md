# Research: Cargo crates not from crates.io (spec 1971, #2013)

Plan base: main `5db72c430`, the commit every measurement in `measurements/` was taken at (`origin/main` unchanged on 2026-12-17), so nothing needed re-deriving.

## R1. One rule decides whether a crate is a crates.io crate

**Decision.** A new `cargo::source` module holds:
- `LockSource::classify(Option<&str>)`, the lockfile classification: `CratesIo` (`registry+https://github.com/rust-lang/crates.io-index` or `sparse+https://index.crates.io/`), `Registry { index }` (any other `registry+` or `sparse+`, and an unknown scheme), `Git { url, commit }`, `Path`, `Workspace` (no source). It replaces `classify_source`, whose `Some(_) => Registry` arm counted every unknown scheme as crates.io.
- `from_crates_io(purl, source_type) -> bool`, the predicate every gate calls. True only for a `pkg:cargo` URL with no qualifiers and a `source_type` other than `workspace`, `path` or `git`.

**Rationale.** Every non-crates.io crate is told apart by what survives into the component:
- git crates and alternate-registry crates by their qualifier;
- a binary's `registry`, `git` and `local` crates by `?source=`;
- workspace and path crates by `source_type` (C1).

So no new field, and no annotation that a merge could drop. A predicate called by six gates is one definition; six copies would drift, as `classify_source`'s catch-all did.

**Kept crates.io by this rule, unchanged:**
- spec 1970's `.crate` files (`source_type` none, bare URL);
- deps.dev graph nodes (`declared-not-cached`), which come from a crates.io crate's graph.

**Alternatives.**
- An internal annotation stamped by each reader: rejected. A second signal that can disagree with the URL.
- Gating on `waybill:source-type` alone: rejected. Binary crates and alternate-registry crates carry none.

**Measured.** The crates.io spelling: cargo 1.98.1, whose default protocol is sparse, writes crates.io as the git-index URL 513 times in this repository's `Cargo.lock` (`measurements.md`). The sparse spelling is accepted as well, at no cost.

## R2. The git crate's `vcs_url`

**Decision.**
- **Value:** `git+<url>@<commit>`.
  - `<url>` is the source with `git+`, its query (`?rev=`, `?branch=`, `?tag=`) and its `#fragment` removed, and userinfo removed by `identifiers::sanitize::sanitize_declared_url` (spec 1640).
  - `<commit>` is the fragment. With no fragment the location names no revision.
  - `.git` is kept as written.
- **Construction:** the closure tier's `VcsSource { url, rev }` (`location()`), as spec 1675 does for Hackage overlay pins. The URL is built by `Purl::from_parts("cargo", name, Some(version), &[("vcs_url", location)])`, the one encoder (#1046).

**Rationale.**
- One source, one identity across tiers: spec 1675's rule.
- `from_parts` encodes the value with the reference serializer (`@` → `%40`). Spec 1046 measured OSV reading that form.
- The query names what was asked for. The fragment names what cargo resolved, and only that identifies the code.

**Alternatives.**
- A hand-built string, as the dart, cocoapods and composer readers do: rejected (#1046).
- Keeping `?branch=`: rejected. A branch moves.

## R3. The alternate registry's `repository_url`

**Decision.**
- The value is the index URL without its `registry+` or `sparse+` prefix, with userinfo removed. An unknown scheme keeps the source as written.
- The URL is built by `Purl::from_parts` with `("repository_url", value)`.

**Rationale.** purl-spec Annex B.3.4 names `repository_url` for a type whose ecosystem has several repositories. The prefix names cargo's transport, not the registry.

**Alternatives.** Keeping the prefix: rejected. Two spellings of one registry would give two identities.

**Tested only synthetically.** No measured tree has an alternate registry.

## R4. The git crate's `vcs` reference

**Decision.**
- `waybill-common`'s `Purl` gains `qualifier(&self, key) -> Option<String>`, parsed through `packageurl` and decoded.
- `external_refs_from_purl` emits a `vcs` reference with the `vcs_url` value for a cargo URL carrying one.
- Each format places it as row A10 says: CycloneDX `externalReferences[type=vcs]`, SPDX 2.3 `externalRefs` `OTHER`/`vcs`, SPDX 3 `software_sourceInfo`.

**Rationale.** The location lives in one place, the package URL, and the reference is derived from it. That is how every other derived reference works there.

**Alternatives.** An internal annotation like TheRock's `waybill:therock-source-vcs`: rejected. A second copy of the location.

**Unchanged:**
- SPDX 2.3 `downloadLocation` stays `NOASSERTION`, as for every component today, the Nix tier's git sources included.
- SPDX 3 `software_downloadLocation` comes from a `distribution` reference, which a git crate no longer has.

## R5. Where each crates.io fact is decided, and its gate

Read on main. Each gate calls R1's predicate.

| Fact | Where | Gate |
|---|---|---|
| `distribution` | `scan_fs/mod.rs::external_refs_from_purl`, cargo arm | the predicate |
| `website` | the same function, cargo arm (today gated on `publish = false` only) | the predicate; the `publish` rule becomes redundant for cargo and stays for its reader |
| supplier `crates.io` | `scan_fs/mod.rs::supplier_from_purl` | the predicate |
| deps.dev licences and references | `enrich/depsdev_source.rs` key planning (`:879`) | the predicate, before `EnrichmentKey::from_purl_parts` |
| ClearlyDefined | `enrich/clearly_defined_coord.rs::cd_coord_for`, cargo arm | the predicate |
| registry-cache authors | `cargo.rs::package_to_entry` (`registry_cache_authors` for `Registry`) | `LockSource::CratesIo` only |

**Not a gate:** the deps.dev dependency graph (`enrich/deps_dev_graph.rs`) seeds Maven only (`SUPPORTED_ECOSYSTEMS = ["maven"]`), so it never looks up a cargo crate. Found at T009, when the planned gate's test saw no request at all, not even for the crates.io control.

**Callers and signatures:**
- `external_refs_from_purl` and `supplier_from_purl` gain the component's `source_type`.
- Each has two production callers, the scan's conversion (`scan_fs/mod.rs:1243`, `:1274`) and the closure contents' (`nix/closure/contents.rs::component_from_entry`), and both have the entry's `source_type` in hand.
- The two closure deps.dev confirmations in `scan_cmd` (`:5783`, `:5894`) confirm a closure member's own identity, not a crate's registry facts. They are not gates.

**Out of these gates, unchanged and recorded:**
- **spec 1970's `.crate` files:** treated as crates.io crates.
- **The trace-mode artifact resolvers** (`resolve/path_resolver.rs`, `cache_probe/cargo.rs`, `url_resolver.rs`): they identify `.crate` downloads by registry path or URL, so a cache directory of another registry is still read as crates.io.

## R6. C191 says why a crate was not looked up

**Decision.**
- New value `not-queried:source-not-indexed`, recorded under the same condition as `not-queried:incomplete-coordinate`: deps.dev enabled and not offline.
- C192 counts it.
- Row C191's closed set gains the value.

**Rationale.**
- C191's contract is to name "why deps.dev did not enrich a component in one of its six ecosystems". A workspace or git crate is in one, and is not enriched by design.
- Principle X: a consumer seeing no licence should be able to tell "not asked" from "deps.dev has none".
- The value names the reason (deps.dev indexes the registry, not this crate's source) rather than the ecosystem, so a later npm or pypi private-registry rule (#909) can use it.

**Alternative.** Silence: rejected for the reason above. Offline scans and the corpus (`--no-deps-dev`) record nothing, as for the existing `not-queried:` value, so no committed document gains it.

## R7. The cargo-auditable binary path

**Decision.**
- **`cargo_auditable_packages_to_entries`:** `crates.io` gives the bare `pkg:cargo/<name>@<version>`. Every other value, `registry` included, gives `?source=<value>` (built with `Purl::from_parts`, sanitised as today).
- **C272 `waybill:cargo-auditable-source`:** written when the URL is qualified, absent for `crates.io`. Today it is absent for `registry`.
- The entry sort key's default becomes `crates.io`.
- C272's row text follows.
- `waybill:license-source` `registry-required` is unchanged: true of any registry.

**Rationale.**
- Upstream writes `crates.io` for crates.io and `registry` for another registry (measured, `auditable-serde` at `74ae2874`). waybill had them the other way round.
- C272 stays "absent for the default", and the default is now the right one.

**C273** (the `git+https://` parse) is left as it is. Upstream writes `git` with no URL, so it never fires on upstream's data, but a binary from another writer could carry one.

## R8. Edges follow the named source

**Decision.**
- When a `Cargo.lock` dependency string carries `(source)`, the reader resolves it within that lockfile to the exact package URL of the package with that name, version and source, and puts that URL in `depends`.
- The edge pass already takes an exact URL (`resolve_exact_purl_dep`, `scan_fs/mod.rs:253`).
- A string without a source is left as written, and the name indexes now return the qualified URL of a git or alternate-registry crate, since they map to each entry's own URL.

**Rationale.**
- Cargo writes `name version (source)` exactly when two packages share a name and version, so only those strings need it. The other strings resolve as today: the measured caliptra-sw graph has none.
- `lock_scope::first_in_lockfile` keeps one entry per URL per lockfile. With two URLs, both entries stay, each with its checksum.

**Alternative.** Resolving every dependency string to an exact URL in the reader: rejected. It changes the input of `mark_lockfile_roots` and the edge pass for every cargo scan, for nothing measured.

## R9. Fixtures

**Decision.**
- **cargo-auditable:** binaries are built in-test with the existing synthetic ELF writer (`tests/binary_tier_cataloger.rs::cargo_auditable_elf`, a `.dep-v0` section), given upstream's own source values per crate. No toolchain at test time, the same bytes on every host.
- **Lockfiles:** written by the test (git with `?rev=` and `?branch=`, an alternate `registry+` and a `sparse+` index, two sources for one coordinate, a workspace member named like a crates.io crate).
- **deps.dev:** the existing mock server (wiremock), counting requests per package.
- **The nix-built binary** stays a measurement (`auditable_tree.sh`), re-run at the end.

**Alternative.** Committing a real cargo-auditable binary: rejected. A binary blob in fixtures, rebuilt by hand when the format changes.

## R10. Predicted document changes

Per component, applied to the base document by a check script that reports any other difference (controls: an unpredicted change, a missing predicted change):

- **Git crate:**
  - the URL gains `vcs_url`, and every reference to it follows: CycloneDX `bom-ref` and `dependencies`, SPDX identifiers;
  - gains a `vcs` reference;
  - loses `distribution`, `website` and supplier.
- **Workspace or path crate:** loses `distribution`, `website` and supplier (supplier `crates.io` only; a supplier from authors is never set for these).
- **Binary `crates.io` crate:**
  - the URL loses `?source=crates.io`, and references follow;
  - loses C272;
  - merges with a lockfile copy where one exists (none in a committed document).
- **Binary `local` crate:** loses `distribution`, `website` and supplier.
- **SPDX 2.3:** the `supplier` key is absent when a component has no supplier (`packages.rs:646`).

**Documents:**
- the 24 CycloneDX documents in `measurements/committed_documents_before.tsv` and their SPDX siblings;
- the cargo format goldens (fixture repository `cargo/lockfile-v3`);
- two corpus goldens, through `regen_goldens`:
  - `rust-ripgrep`: 10 workspace crates;
  - `nix-closure-slacklinker`: 529 bare, 11 local.

## R11. caliptra-sw predictions (to check against the branch)

- **The 19 git crates:**
  - URL `pkg:cargo/<name>@<version>?vcs_url=git%2Bhttps://github.com/<owner>/<repo>.git%40<commit>`, in the form R2's encoder writes;
  - a `vcs` reference;
  - no `distribution`, `website` or supplier;
  - no licence, `vcs`, `documentation` or deps.dev match from deps.dev;
  - C191 `not-queried:source-not-indexed`.
- **The 69 workspace crates:** the same losses and C191; the `xtask` main module without `Apache-2.0 OR MIT`.
- **The 550 crates.io crates:** unchanged.
- **Edges:** count unchanged, targets renamed where they name a git crate.
- **deps.dev:** `attempted` 730 → 642.

## R12. Not changed by this spec

- Cargo CPE synthesis.
- The `.crate` and trace-mode resolvers (R5).
- C273.
- SPDX 2.3 `downloadLocation`.
- A git crate's manifest facts (#2023).
- Merging a binary's `git` or `local` crate with its lockfile counterpart.

## Found at implementation

### R13. A binary's crate is the lockfile's package, nested under the binary

- **The claim:** US3 and SC-003 said a binary's `crates.io` crate "merges with the lockfile's".
- **What happens:** the deduplicator keys on the container (`parent_purl`), so a crate a binary records is always its own copy, inside the binary. CycloneDX nests it with `bom-ref` `<url>#<binary bom-ref>`, as for every binary's contents (spec 1536). SPDX writes one package per URL.
- **So what the change gives** is one identity: the same package URL in both places, no `?source=crates.io` twin, one SPDX package. It does not give one CycloneDX entry. Measured on the real cargo-auditable tree (`after.md`).

### R14. Two sources for one coordinate also needs the deduplicator

- **The cause:** R8's edges were not enough. The deduplicator groups by ecosystem, name, version, container, Pants namespace and file hash, deliberately not by the whole URL (deb `?arch=` variants must merge). So the git and registry crates still merged, labelled `git`, with the checksum lost.
- **The fix:** its key gains the cargo URL's qualifiers (`cargo_source_qualifiers`), for cargo only.
- **The root dependencies:** the main-module path also re-reads the lockfile's sourceless packages' dependencies with their sources stripped (milestone 065). It now resolves a sourced string the same way (`sourced_dependency`). Without that, the member depending on the git crate also gained an edge to the registry crate.

### R15. Version 1 lockfiles write a source on every dependency

- **The claim:** R8 said cargo writes `name version (source)` only for an ambiguous name. That holds for version 2 and later lockfiles.
- **The fact:** version 1 writes the source on every dependency (`parses_v1_root_dependencies_and_metadata_checksums`).
- **The fix:** resolution by source applies only when two packages in the lockfile share the name and version, so a version 1 lockfile's `depends` keep their `name version` form.

### R16. A checksum is the crate's own, from any registry

- **The mistake:** T010 first kept a lockfile checksum as a hash for crates.io only.
- **The fact:** the checksum is the SHA-256 of the `.crate` its registry served, true of an alternate registry's crate too. It is not one of FR-005's crates.io facts. `legacy_metadata_does_not_override_inline_checksum_or_invent_hashes` (an alternate registry's inline checksum) caught it.
- **Now:** every registry source keeps its checksum. Only registry-cache authors are crates.io-only.

### R17. The `publish = false` marker is gone

- **The old rule:** #1748's internal `waybill:cargo-unpublished` existed only to withhold a main module's crates.io page.
- **Why it can go:** FR-006 withholds every workspace crate's page whatever `publish` says, so nothing reads the marker.
- **Removed:**
  - the marker and its key registration;
  - `[workspace.package].publish` collection;
  - its entry in the internal-key test list.
- **The suite:** `tests/cargo_main_module_website.rs` now asserts the new rule, and checks A9 parity on a crates.io dependency.
