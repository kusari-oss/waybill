# Feature Specification: CBOM: inventory cryptographic assets, starting with Go (#1810)

**Feature Branch**: `1961-cbom-crypto-assets`
**Created**: 2026-12-15
**Status**: Draft
**Input**: #1810. Follows #1990 (spec 1960), which let imported documents and plugins supply relationships (including `provides`), path claims and facts. Spec 1960 was designed against a CBOM-shaped document but added no cryptographic components.

## Context

**A Cryptographic Bill of Materials (CBOM) inventories the cryptography software uses or ships:** algorithms, certificates and keys, protocols, and related material. People need it to answer questions like "where do we use SHA-1?" or "what must change for post-quantum migration?". waybill emits no cryptographic content today.

**CycloneDX models a CBOM natively; SPDX does not.** waybill writes all three formats, so the SPDX side needs a decision rather than a mapping.

**Measured at `82995a0a`** (re-derived at plan time):
1. **CycloneDX 1.6 and 1.7 need no package URL.**
   - A component requires only `type` and `name`, and `cryptographic-asset` is a component type.
   - Its `cryptoProperties` requires `assetType`: `algorithm`, `certificate`, `protocol` or `related-crypto-material`. Each has its own group of properties, plus an `oid`.
   - 1.7 adds `algorithmFamily` and `ellipticCurve`, from its `cryptography-defs` vocabulary, and the primitive `key-wrap`.
2. **SPDX 2.3 and SPDX 3.0.1 model no cryptography at all.** The vendored schemas have no cryptographic type or field.
3. **waybill keys everything on package URLs.** An entry requires one, and identity, de-duplication, relationships (`provides` included, spec 1960) and the graph passes all use them. An algorithm has no package URL. This is the main design risk.
4. **waybill's Go readers do not see cryptography today.**
   - The Go source reader keeps imports only as module paths, for scope, so standard-library `crypto/*` imports are invisible to it.
   - The Go-binary reader reads the modules recorded in a binary's build information.
   - The binary tier reads ELF symbol tables, not the Go function table.

## Decisions already made (2026-12-15)

- **Go is the first language.** The model and emission are language-neutral; the first detector is for Go.
- **Native CycloneDX cryptographic-asset components are this spec's**, and so are #1810's questions:
  - which asset types come first;
  - the SPDX forms (a Principle V audit);
  - never emitting secrets;
  - what a finding establishes;
  - how a document states the coverage of its crypto inventory (spec 1677).
- **Plugins stay trusted.** Every doc that mentions them keeps the trust warning.
- **No built-in cataloger moves to a plugin.** That was about migrating existing readers. The new Go detector is a built-in cataloger (clarification 1).

## Clarifications

### Session 2026-12-15

- Q: Where does the Go crypto detector live? → A: A built-in cataloger, reading Go source imports and the function table of Go binaries, with no Go toolchain at scan time. If that proves impractical, the plan may instead run an existing Go CBOM tool or library as a plugin (for example PQCA's CBOMkit, which now supports Go), decided from measurement.
- Q: What counts as one cryptographic asset? → A: One asset per algorithm or protocol across the whole scan, keyed by its asset type, canonical name and whatever parameters the evidence establishes, with a deterministic identity. Every place it was seen is an occurrence of that asset; every package that provides it has a `provides` edge to it. Without parameters (at import level) the asset is the bare algorithm, such as "AES".
- Q: Which evidence levels are reported? → A: An ordered ladder that grows over time: package imported, package linked into a binary (stronger: Go's linker drops unreachable code), and algorithm used (from a plugin or import today; from deeper source scanning in a later spec). Each occurrence states its level and the asset states its strongest. A module that is only a dependency creates no asset. The first slice can say "this project imports an algorithm that offers no post-quantum security"; later levels can say "it uses RSA with a weak key size".
- Q: How do SPDX 2.3 and SPDX 3 carry crypto assets? → A: Each asset is an SPDX package with purpose `OTHER` / `other`, its crypto properties in one `waybill:` row, so the three formats carry every asset and `provides` edges have a target. Neither SPDX version models cryptography; #1993 tracks moving to SPDX's native fields once it defines them.
- Q: Which asset types does this spec cover? → A: Algorithms and protocols, which is what the Go detector finds. Certificate and key files come in the next spec: they are not Go-specific and carry their own secret-handling risk. The never-emit-secrets rule applies here regardless.

### Decided at plan (2026-12-15)

- Q: Does the Go crypto cataloger run on every scan? → A: No: opt-in with `sbom scan --cbom`, as `--nix-closure` is. Measured: a Go binary that uses TLS links ~17 public crypto packages, so on by default every such SBOM would gain ~15–20 assets unasked. Without `--cbom` no document changes.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The cryptography a Go project's source uses (Priority: P1)

A security engineer scans a Go project and gets cryptographic-asset components for the cryptography its code imports: standard-library `crypto/*` and `golang.org/x/crypto/*`. Each component is linked to the package or module that provides it, and says what was established.

**Why this priority:** source is the common case, and an import is unambiguous evidence.

**Independent test:** scan a contrived Go module that imports `crypto/sha256`, `crypto/aes`, `crypto/tls` and a `golang.org/x/crypto` package, and find one cryptographic asset for each in CycloneDX, each provided by its package and carrying its evidence level.

**Acceptance scenarios:**
1. **Given** a Go module whose production code imports `crypto/sha256`, **when** it is scanned, **then** the CycloneDX document holds a `cryptographic-asset` component with `assetType: algorithm` naming SHA-256, a `provides` edge from what provides it, and the evidence level that was established.
2. **Given** a module importing `crypto/tls`, **when** it is scanned, **then** a protocol asset for TLS is reported.
3. **Given** a crypto package imported only from `_test.go` files, **when** it is scanned, **then** the asset is marked test-only (CycloneDX's native `scope: excluded`; each occurrence names its level and `test`), by the scope rules waybill already applies to Go test imports. An asset with any non-test occurrence is not marked.
4. **Given** the same algorithm imported from several packages of the project, **when** it is scanned, **then** it is one asset, with an occurrence for each place it was seen and a `provides` edge from each package that provides it (clarification 2).
5. **Given** a module with no cryptographic imports, **when** it is scanned, **then** the documents are byte-identical to today's.

---

### User Story 2 - The cryptography a Go binary contains (Priority: P1)

The same engineer scans a built Go binary, or an image containing one. The scan reports the cryptographic packages linked into it, including from a stripped binary.

**Why this priority:** what ships is the binary; source is not always available.

**Independent test:** build a contrived Go program twice, stripped and unstripped, and get the same crypto assets from both.

**Acceptance scenarios:**
1. **Given** a Go binary that links `crypto/aes`, **when** it is scanned, **then** an AES asset is reported, its evidence level saying the code is linked (not that it is called).
2. **Given** the same program stripped, **when** it is scanned, **then** the same assets are reported.
3. **Given** a non-Go binary, **when** it is scanned, **then** no Go crypto detection applies, and nothing changes.

---

### User Story 3 - What a finding established, and what the scan did not look for (Priority: P2)

A reviewer reading the CBOM must not mistake "a library is present" for "an algorithm is used", or "no findings" for "no cryptography".

**Why this priority:** a CBOM that overclaims is worse than none for migration planning.

**Independent test:** read each finding's evidence level and the document's coverage statement on a fixture scan, and check both against what the fixture holds.

**Acceptance scenarios:**
1. **Given** any cryptographic asset, **when** the document is read, **then** it states its strongest evidence level (imported, linked or used), and each occurrence states its own.
2. **Given** a scan, **when** the document is read, **then** it says which crypto detectors ran, and that the inventory covers only what they detect (in line with spec 1677's coverage decision).
3. **Given** a scan with no crypto detector for an ecosystem it found (a Python package, say), **when** the document is read, **then** it does not claim that ecosystem's cryptography is complete.

---

### User Story 4 - Secrets never reach a document (Priority: P1)

A project contains a private key file and a hard-coded key in source. The scan's documents carry no key material, in any form.

**Why this priority:** an SBOM is shared; a leaked key is an incident.

**Independent test:** scan a fixture holding a PEM private key, a hard-coded key literal and a keystore, then search every output for any of their bytes (raw, base64, hex).

**Acceptance scenarios:**
1. **Given** a private key file anywhere in the tree, **when** it is scanned, **then** no output holds its key material, raw or encoded. Key files are not inventoried in this spec (clarification 5), so they give no asset at all.
2. **Given** a key literal in Go source, **when** it is scanned, **then** no output holds it.

---

### User Story 5 - SPDX documents say what they can (Priority: P2)

A team that consumes SPDX 2.3 or SPDX 3 gets the same crypto inventory as CycloneDX, in the closest form SPDX allows.

**Why this priority:** waybill's three formats agree, or say where they do not.

**Independent test:** scan a fixture in all three formats and compare what each carries against the parity decision.

**Acceptance scenarios:**
1. **Given** a scan with crypto findings, **when** it is written as SPDX 2.3 and SPDX 3, **then** each asset is a package with purpose `OTHER` / `other` carrying its crypto properties in a `waybill:` row, with the `provides` edges pointing at it.
2. **Given** the three documents, **when** compared, **then** they agree on every asset and every `provides` edge.

---

### User Story 6 - A plugin or import supplies cryptographic assets (Priority: P2)

A plugin for another language, or a dedicated crypto tool, writes a cataloger document holding cryptographic assets that have no package URL. waybill emits them like its own.

**Why this priority:** #1810 expects most detectors to be plugins; the document must be able to carry what the Go detector finds.

**Independent test:** import a document holding an algorithm asset and a `provides` edge to it from an entry, and find both in the output.

**Acceptance scenarios:**
1. **Given** an imported document with a cryptographic asset and a `provides` edge from one of its entries, **when** it is imported, **then** the asset and edge appear as they would from a built-in detector.
2. **Given** a document whose asset carries key material, **when** it is imported, **then** it is refused, naming the item.

---

### Edge Cases

- **Vendored `golang.org/x/crypto`** (a `vendor/` copy): the same assets as a module dependency, with no double count.
- **Build tags and generated code:** imports behind a build tag still count as imported. Whether the tag is set is not decided at scan time; the evidence level says "imported".
- **`crypto/rand` and other non-algorithm packages:** a package with no algorithm meaning gives no asset, by the plan's table. For example `crypto/rand`, which reads the operating system's random source, and `crypto/cipher`, a toolkit of modes.
- **Deprecated or weak algorithms** (MD5, SHA-1, DES, RC4): reported like any other. No verdict is attached: waybill states facts, scanners judge (no vulnerability work in waybill).
- **A binary built with cgo that links OpenSSL:** out of scope for the Go detector; the existing binary readers already report the library.
- **Archives and images:** detection applies inside image layers as for any Go binary; inside archive members as other readers do.
- **`--split`:** an asset goes with what provides it.
- **The same asset from a plugin and from the built-in detector:** de-duplicated by its identity. The built-in finding's name and properties win, as built-in entries do (spec 1960); occurrences and providers are unioned, and the level is the strongest.

## Requirements *(mandatory)*

### Functional Requirements

**The model**
- **FR-001**: waybill MUST be able to represent a cryptographic asset that has no package URL. It has a deterministic identity, an asset type, and the properties its type defines. One asset stands for one algorithm or protocol across the whole scan, keyed by asset type, canonical name and the parameters the evidence establishes (clarification 2); the places it was seen are its occurrences.
- **FR-002**: A cryptographic asset MUST join the scan like other components: de-duplication by its identity, the graph (a `provides` edge can name it), and `--split`. Every pass that assumes a package URL MUST be reviewed, and each MUST handle a cryptographic asset or explicitly skip it.
- **FR-003**: Each occurrence MUST state its evidence level on an ordered ladder: package imported < package linked < algorithm used (clarification 3). The asset states the strongest of its occurrences. The ladder is extensible: a later level (a call site with parameters, such as an RSA key size) is added above the others without changing what existing levels mean. A module that is only a dependency creates no asset; it is already a component.

**Emission**
- **FR-004**: CycloneDX MUST write each asset as a `cryptographic-asset` component with `cryptoProperties`, natively, in 1.6 and 1.7. Fields only 1.7 defines are written only when 1.7 is requested.
- **FR-005**: SPDX 2.3 and SPDX 3 MUST carry each asset as a package with purpose `OTHER` / `other`, with its crypto properties in one `waybill:` row (clarification 4), the target of its `provides` edges. Neither format models cryptography (measured); #1993 tracks moving to native fields when SPDX defines them.
- **FR-006**: Every new `waybill:` key MUST have a catalog row and parity extractors, as for every other row.

**Detecting Go cryptography**
- **FR-007**: A built-in Go crypto cataloger, needing no Go toolchain (clarification 1), MUST find, in a scan of Go source, imports of standard-library cryptographic packages and of `golang.org/x/crypto` packages, honouring waybill's existing Go scope rules (test-only, vendored, excluded paths).
- **FR-008**: A scan of a Go binary MUST find the cryptographic packages linked into it, from stripped binaries too, when the plan's measurement shows the evidence survives stripping.
- **FR-009**: Each package found MUST be mapped to assets by a table the plan writes from Go's own documentation (package to algorithm or protocol, with primitive and, where it applies, parameters). Where a published source states them, the table also gives each algorithm's security levels in CycloneDX's own fields (`classicalSecurityLevel`, `nistQuantumSecurityLevel`), so a consumer can tell that an imported algorithm offers no post-quantum security. A package not in the table gives no asset, and is counted.

**Secrets**
- **FR-010**: No output MUST ever contain key material, in any encoding, whatever the source: a file, a source literal, an imported document. An imported document whose asset carries key material MUST be refused, naming the item.

**Coverage**
- **FR-011**: The document MUST state which crypto detectors ran, and that the crypto inventory covers only what they detect. A scan that found no cryptography MUST NOT claim the project uses none.

**Documents and plugins**
- **FR-012**: The cataloger document MUST be able to carry cryptographic assets, so a plugin or import can supply them (User Story 6). Whether its version changes is decided at plan.
- **FR-013**: Every doc that mentions plugins MUST keep or link the trust warning.

**Scope**
- **FR-014**: Without `--cbom`, every SBOM MUST be byte-identical to today's. With it, a tree with no Go cryptography gains only the coverage record (FR-011).
- **FR-016**: Crypto detection MUST run only when asked (`sbom scan --cbom`); otherwise the crypto cataloger is kept out, as `--nix-closure` keeps the closure reader out.
- **FR-015**: No policy verdict (such as "weak", "deprecated" or "must migrate") is attached to any asset. Security levels are algorithm facts from a cited source, written in CycloneDX's native fields (FR-009); judging them is the consumer's.

### Key Entities

- **Cryptographic asset**: something cryptographic the software uses or ships: an algorithm, protocol, certificate or related material. It has an identity (asset type, canonical name, known parameters), the properties of that type, an evidence level, and its occurrences.
- **Finding**: one observation of an asset: where it was seen (a source file and package, a binary), and what it established. Findings of one asset become its occurrences.
- **Provider**: the package or module that provides an asset, the start of its `provides` edge.
- **Crypto coverage record**: the document's statement of which detectors ran and what the inventory covers.
- **Package-to-asset table**: the mapping from a Go package to the assets it provides.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every cryptographic import in the fixture Go module is reported, and nothing it does not import: 100% recall, no false positives on the fixture.
- **SC-002**: A stripped and an unstripped build of the same program give the same assets (when FR-008's measurement holds).
- **SC-003**: No byte of key material from the fixture's key file, source literal or keystore appears in any output, raw, base64 or hex.
- **SC-004**: Every committed SBOM baseline, all scanned without `--cbom`, is byte-identical (FR-014).
- **SC-005**: Every CycloneDX document with assets validates against the 1.6 and 1.7 schemas.
- **SC-006**: The three formats agree on every asset and every `provides` edge.
- **SC-007**: Every mutation of the new logic is caught by a test.
- **SC-008**: No new Cargo dependency, unless the plan shows one is unavoidable.

## Assumptions

- Plugins are trusted; validation catches mistakes.
- Go's own documentation is the source for what each crypto package provides; the mapping table is reviewed by hand.
- The asset identity scheme is new to waybill and may later be shared by other languages and #1667's identity data.
- No Go toolchain is assumed at scan time (clarification 1). Evidence from Go's type checker (call sites, parameters) is out of reach of a built-in cataloger; if needed later it comes from a plugin.
- Fallback (clarification 1): if reading Go imports and binaries in a built-in cataloger proves impractical, the plan may run an existing Go CBOM tool or library as a plugin instead. Measured, not assumed.

## Out of scope

- Languages other than Go.
- Certificate and key files as assets (the next spec, clarification 5).
- Marking FIPS 140 or BoringCrypto builds. Measured: Go's FIPS module is linked by any crypto use, so only a binary's build settings (`GOFIPS140`, `GOEXPERIMENT=boringcrypto`) could say it; a later spec.
- Policy: weakness, deprecation or migration verdicts (scanners judge; waybill states facts, including an algorithm's published security levels).
- Evidence above "package linked" from waybill's own detectors: call sites and parameters (a later spec; until then only plugins and imports supply "algorithm used").
- Inferring algorithm use from configuration files.
- Cryptography in non-Go binaries (OpenSSL, BoringSSL and similar), beyond what existing readers report as libraries.
- Moving any built-in cataloger to a plugin.
