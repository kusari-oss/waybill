# Research: imports and plugins supply relationships, path claims and document facts

Read at `6240e6aa` (main at `b6bd935c` plus this spec).

## R1. Consuming a cataloger's relationships

**Measured** (`scan_fs/mod.rs`):
- **The guard.** After the package readers return, a `debug_assert!` (line ~641) checks that `catalog_components`, `catalog_relationships` and `catalog_facts` are empty ("…which scan_path does not consume yet (#1483)").
- **Where edges are built.** Edges derived from entries' dependency names are pushed into `relationships` between lines ~1299 and ~1450.
- **Where the passes start.** The components stage's declared passes start at line ~1512 (`component_passes::list()`).

**Decision:**
- **Where they join.** A cataloger's returned relationships join `relationships` right after the entry-derived edges and before the component passes, so every pass and check applies (FR-001).
- **The guard.** It keeps checking components and facts, which are still not consumed, and stops checking relationships.
- **Each end** must be the package URL of a component in the scan at that point. Otherwise the edge is dropped with a record (R8, clarification 1).
- **Provenance.** Kept edges carry `provenance` `{source: "cataloger:<id>", data_type: "relationship"}`.
- **Duplicates.** An edge equal to one already present (same ends, same type) is kept once.

## R2. `provides` in the three formats

**Measured** (vendored schemas under `waybill-cli/tests/fixtures/schemas/`):
- **CycloneDX 1.6.** `dependency` has `ref`, `dependsOn` and `provides`: "the bom-ref identifiers of the components or services that define a given specification or standard, which are provided or implemented by this dependency object". This is CBOM's form.
- **SPDX 2.3.** 45 relationship types. None means "provides": `PROVIDED_DEPENDENCY_OF` is the Maven "provided by the environment" scope, the opposite sense. `OTHER` exists, for relationships the list lacks, with a comment.
- **SPDX 3.0.1.** Likewise: `hasProvidedDependency` is the Maven sense; `other` exists.
- **waybill's precedent.** It already writes SPDX 3 `other` with a comment for an identifier type the vocabulary lacks (`v3_id_type_map.rs`: `original-scheme: image`).

**Decision:**
- **The type.** `RelationshipType::Provides` (serde `provides`).
- **CycloneDX.** The provider's `dependencies` object gains a `provides` array of bom-refs, sorted, absent when empty.
- **SPDX 2.3.** `relationshipType: OTHER`, `comment: "provides"`.
- **SPDX 3.** A `Relationship` with `relationshipType: other` and `comment: "provides"`.

These are each format's own mechanism for a relationship its list lacks (Principle V), so no `waybill:` annotation is needed. A catalog row of relationship scope, with three extractors, carries it.

**Alternative:** a `waybill:provides` annotation in SPDX. Rejected: both SPDX versions have a native `other`.

## R3. Which passes follow `provides`

**Measured:**
- `RelationshipType` is used in 37 files and 181 places.
- Exhaustive `match`es will not compile until they handle `Provides`, so the compiler lists them.
- Ten non-exhaustive checks (`matches!`, `==`, `!=`) are found only by reading: 8 in `scan_fs/mod.rs`, 1 in `nix/closure/contents.rs`, 1 in `resolve/boot_library_edges.rs`.

**Decision** (clarification 2):
- **Follow `provides`** (reachability): graph completeness's walk, orphan classification, and `--split`'s projection. A provided component belongs where its provider does.
- **Do not follow it** (dependency meaning): scope propagation, transitive development scope, lifecycle edge typing, test scope, and every pass that types or counts dependencies.
- **Emitters:** they write it per R2 and never as a dependency edge.

Each of the ten non-exhaustive sites gets a decision in the code, with a comment naming this spec.

## R4. Running order and entry order

**Measured** (`package_db/mod.rs`): pinned catalogers register at fixed positions, then unpinned catalogers in list order. The dispatcher finalizes in list order, and each claims reader sees the claims of catalogers finalized before it. `inputs::admit` rejects a claims reader with a claiming cataloger listed after it. Spec 1958 appends imported catalogers after `SCAN_CATALOGERS`; their entries land after every built-in entry.

**Decision** (clarification 3):
- **Running order:** imported catalogers go *first* in the dispatcher's list, so their claims are in the unions before any reader of claims. They have no walk, inputs or claims to read, so running first changes nothing else.
- **Entry order:** imported catalogers' entries are collected *last*, after every built-in cataloger's, exactly where spec 1958 put them. Built-in findings keep winning de-duplication ties.
- **Without imports:** nothing changes.

## R5. Path claims from an import

**Measured:**
- **Who reads claims:** the binary tier, Maven, the Go-binary reader and the licence-file reader (`reads_claims`).
- **The file tier is not a claims reader.** It skips a file that a component's location covers, or that another tier accounted for (C223, `ResolvedSet.accounted`). An imported entry whose `source_path` is a file already keeps the file tier from listing it. Spec 1958's example showed this: the manifest was not listed.
- **How a claim matches** (`binary::is_path_claimed`): by raw path, canonical path, and on Unix by inode.

**Decision:**
- **What an import may claim.** It may fill the document's `claims.other`; a non-empty `claims.os` is refused (FR-008).
- **How a claim is built.** Each path passes spec 1958's path rules, is joined onto the root, and is added with its canonical form, and on Unix its inode when the file exists.
- **Its kind.** `ImportedCataloger::claims()` returns `ClaimKind::Other` when the document claims anything, otherwise `None`.
- **A missing path.** It matches nothing, so the claim is harmless; it is accepted with a WARN naming it, since it is likely a mistake.

**Spec amended:** US2 had the file tier as the reader of a certificate claim. A plugin's *entry* for a file is what keeps the file tier from listing it. A claim keeps the claims readers (above all the binary tier) from reporting the file. The CBOM fixture therefore:
- reports the certificate as an entry;
- claims the crypto library's shared object, which the binary tier would otherwise list as its own file component.

## R6. Plugin document facts

**Decision** (clarification 4):
- **In the document:** `facts: [{id, value}]`, the shape the dump already writes.
  - For an import, `id` is the key: bare, emitted as `<cataloger>:<id>`, or `<cataloger>:<name>` as written.
  - `waybill:` and other prefixes are refused, as for annotation keys (spec 1958).
  - The value is any JSON.
- **In the SBOM:** one document-scope row per key, in all three formats. In CycloneDX it is a `metadata.properties` entry (a string as itself, anything else compact JSON, as `Row::cdx_value` does). In SPDX 2.3 and SPDX 3 it is a document annotation through the existing `push` helpers, keyed by its own name.
- **Where they come from:** they travel with `ImportedDocument` and are written beside C326. They are not `DocumentFact`s: their keys are not static, and they have no catalog rows.
- **Ordering:** rows are sorted by key.

## R7. The format version

**Decision:** v1 stands.
- **Claims and facts:** the dump already writes them in this shape, and imports now accept them.
- **Relationships:** no v1 document has ever held one: no built-in cataloger returns any, and imports refused them. This spec defines the item for the first time as `{from, to, type}`, a wire type of its own (`provides` and the five dependency types). Waybill's internal `Relationship` with its `provenance` is no longer serialised directly.
- **The schema:** gains the relationship item and its `type` enum. No v1 document changes, and no golden changes.

## R8. What the SBOM records about imported edges

**Decision:** two document-scope catalog rows, each a sorted JSON array of `{cataloger, from, to, type}`:
- **C327 `waybill:imported-relationships`:** every edge an import or plugin supplied that the scan kept (FR-004).
- **C328 `waybill:imported-relationships-dropped`:** every one it left out because an end is not in the scan (FR-005, clarification 1). Each also gets a WARN line.

Both are absent when empty, with three extractors each. A per-component form was rejected: the edge may start at a built-in component, which is not the import's.

## R9. The dump

**Decision:** `Captured::of` already captures relationships, claims and facts from a cataloger's output.
- **Relationships and claims** reach the output (R1, R5), so they reach the dump.
- **Plugin facts** are not typed `FactDecl`s. The imported cataloger's output carries them in a new list of `(key, value)` pairs, and `Captured::of` writes them as `FactRow`s.
- **Without imports**, no built-in cataloger's dump changes.

## R10. Validation, extending spec 1958's checks

- **Relationships:** `from` and `to` must be valid package URLs, and `type` one of the six; otherwise the parse refuses it.
- **Claims:** `os` must be empty; each `other` path passes the path rules.
- **Facts:** each key passes the key rules.

Every refusal names the file or plugin and the item: `relationships[i]`, `claims.other[i]`, `facts[i]`.

## R11. The CBOM-shaped fixture

Synthetic names. The same document is imported as a file and printed by a `#!/bin/sh` plugin:
- **a crypto library:** `pkg:generic/waybill-fixture-cryptolib@3.1.0`, `source_path` `lib/libwaybill-fixture-crypto.so.3`;
- **an interface it implements:** `pkg:generic/waybill-fixture-crypto-api@1.0`. This is synthetic: no convention for algorithms is implied, and the docs say so;
- **a certificate file:** the entry `pkg:generic/waybill-fixture-server.crt?file-sha256=<digest>`, in waybill's existing form for files, with `source_path` `certs/waybill-fixture-server.crt`;
- **the edge:** `cryptolib provides crypto-api`;
- **the claim:** `lib/libwaybill-fixture-crypto.so.3` (a real ELF in the tree);
- **the fact:** `waybill-fixture-cbom:inventory-coverage`, an object.

**Checked in all three formats:**
- the `provides` edge;
- C327;
- the fact;
- the binary tier does not list the claimed `.so` (control: without the plugin it does);
- the file tier does not list the certificate (control: without the plugin it does);
- `crypto-api` is not an orphan and has no dependency scope.

## R12. Iteration

As spec 1959:
- a build-time subset per step;
- the gate as the only full suite;
- push, corpus dispatch and PR together;
- mutations of new logic only;
- tests leave no process behind (`exec` long commands; check the summary for "leaky").
