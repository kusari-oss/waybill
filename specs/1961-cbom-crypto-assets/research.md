# Research: CBOM, cryptographic assets starting with Go

Read at `7aaf3423` (main `82995a0a` plus this spec). Re-checked by T001 at `9003126c`: no source had changed; the shared walker skips `vendor/`, `target/`, `dist/`, `build/` and `out/` by default (`project_roots::should_skip_default_descent`); `extract_go_imports` is at `golang/legacy.rs:2996`; `ScanArtifacts` is built once in production (`scan_cmd.rs`) and in five test helpers. Measurements in `measurements/`; the official CycloneDX examples were fetched from `CycloneDX/bom-examples` (`CBOM/Algorithm`, `CBOM/Example-With-Dependencies`, `CBOM/Protocol`, all `specVersion` 1.7) on 2026-12-15.

## R1. The shape consumers expect (measured: the official CBOM examples)

- **Provider:** a library component `provides` the algorithm (`dependencies[ref=library].provides`), and the application `dependsOn` the library. This is spec 1960's `provides`.
- **Identity:** bom-refs of the form `crypto/<assetType>/<name>[@<oid>]`: `crypto/algorithm/aes-256-gcm@2.16.840.1.101.3.4.1.46`, `crypto/protocol/tls@1.2`.
- **Algorithm properties used:** `algorithmFamily` (1.7), `primitive`, `parameterSetIdentifier`, `mode`, `ellipticCurve` (1.7), `cryptoFunctions`, `classicalSecurityLevel`, `nistQuantumSecurityLevel`, plus `oid`.

**Decision:** follow it.
- **Identity:** `crypto/<assetType>/<canonical name, lowercased>`, plus `@<oid>` when the table gives one (clarification 2). Deterministic, and stable across scans.
- **Provider:** the library component providing it (R7).

## R2. SPDX (measured: the vendored 2.3 and 3.0.1 schemas)

Neither defines a cryptographic type or field.

**Decision** (clarification 4):
- **Element:** each asset is an SPDX package. SPDX 2.3: `primaryPackagePurpose: OTHER`, `downloadLocation: NOASSERTION`, `filesAnalyzed: false`, no `externalRefs` purl. SPDX 3: `software_Package` with `software_primaryPurpose: other`.
- **Properties:** they travel in one component-scope row, C329 `waybill:crypto-asset`: `{id, cryptoProperties, occurrences}`, the same object CycloneDX carries natively.
- **Edges:** `provides` edges are `OTHER` / `other` with comment `provides` (spec 1960), to the asset's package.
- **Tracking:** #1993, for SPDX's native fields once they exist.

## R3. Go binaries (measured, `measurements/go-binaries.md`)

- **Where the names live:** function names are in Go's function table (`pclntab`), found by its header magic and checked by its fields. Found once in every binary, on ELF, Mach-O and PE.
- **Stripping:** identical stripped (`-s -w`) and unstripped.
- **Versions:** Go 1.16–1.17 (`0xFFFFFFFA`, no `textStart`), 1.18–1.19 (`0xFFFFFFF0`) and 1.20+ (`0xFFFFFFF1`) all hold a separate function-name table between `funcnameOffset` and `cuOffset`. Go 1.2–1.15 (`0xFFFFFFFB`) does not.

**Decision:** read the three layouts from Go's own `runtime/symtab.go` description.
- **Older binaries:** Go 1.2–1.15, and any binary whose table is not found, are counted in the coverage record (`binaries_unread`), not guessed.
- **Where it runs:** the Go-binary reader, which already opens every Go binary for its build information, also reads the table when `--cbom` is given. It returns the linked packages as an internal fact for the crypto cataloger (spec 1693 inputs). No second read of large files, and no change without `--cbom`.

## R4. Which packages count (measured)

- **The FIPS module:** any crypto use links Go's internal FIPS module (`crypto/internal/fips140/...`: AES, GCM, DRBG, HMAC, SHA-3, SHA-512), and runtime internals use `internal/` paths.
- **TLS:** it links every algorithm it supports, 17–18 public packages.

**Decision:**
- **Counted:** only public packages: `crypto/...`, `golang.org/x/crypto/...` and `vendor/golang.org/x/crypto/...`, excluding any path with an `internal` element.
- **TLS:** it counts what it links; that is what "linked" means, and why it ranks below "used".

## R5. Go source

**Measured:**
- **An existing scanner:** `golang/legacy.rs::extract_go_imports` already finds import paths. It searches the whole file for `import`, so an `import` inside a comment or string can match.
- **The shared walker** skips `vendor/` by default.

**Decision:**
- **Bounded scan:** a bounded import scanner. Only the import declarations after the `package` clause count, stopping at the first other top-level declaration. Comments and strings before it are skipped. Tests include the comment and string cases (SC-001: no false positives).
- **File discovery:** source files come through the shared walker (`*.go`), so exclusions (`--exclude-path`) apply.
- **Test files:** a `_test.go` file's imports are test-only, as waybill's Go scope rules already treat them.
- **Vendored code:** `vendor/` is not read. The project's own imports of x/crypto are what count, and the vendored copy's internal imports would double-count.

## R6. The model: a parallel inventory, not a component without a package URL

**Measured:** every component pass, the resolver, de-duplication, the reconciler, orphan reasons, graph completeness, root selection and the emitters key on `ResolvedComponent.purl: Purl` (a required field).

**Decision:** a cryptographic asset is its own type (`CryptoAsset`), carried beside the components (`ScanArtifacts.crypto_assets`), not a `ResolvedComponent`.
- **Isolation:** no pass that keys on package URLs ever sees one, so each "explicitly skips" it by construction (FR-002). The only code that reads assets is new: the crypto cataloger, the provider pass (R7), the emitters, `--split`, the archive merge and the document.
- **De-duplication:** by identity. Occurrences are unioned (by path and symbol), providers unioned, and the evidence level is the strongest.

**Alternative rejected:** an optional package URL on `ResolvedComponent`. It touches every pass, and a mistake there corrupts ordinary SBOMs.

## R7. Providers

**Decision:** a pass after the components exist resolves each finding's provider to a component.
- **Standard library (`crypto/...`, `vendor/golang.org/x/crypto/...`):**
  - from a binary, the `pkg:golang/stdlib@v<version>` component whose source path is that binary (the Go-binary reader emits it so);
  - from source, the stdlib component of the nearest enclosing `go.mod` (the Go reader's).
- **`golang.org/x/crypto/...`:** the `pkg:golang/golang.org/x/crypto@<version>` component, matched the same way.
- **None found:** the asset is still emitted, with no `provides` edge, and counted in the coverage record (`providers_unresolved`).
- **Where it runs** (analysis U3): a declared component pass after de-duplication. Crypto assets are a resource of `ComponentPassState`, so the pass sees components and assets together. An archive member's scan resolves its own providers before the merge rebases its paths.

## R8. Evidence levels (clarification 3)

**Decision:** per occurrence, `imported` (source) or `linked` (binary); `used` only from imports and plugins.
- **CycloneDX:** `evidence.occurrences[]`, with `location` (the relative path), `symbol` (the Go package path) and `additionalContext` (the level). The asset's strongest level is C330 `waybill:crypto-evidence`; CycloneDX has no ladder vocabulary.
- **SPDX:** inside C329's object, and C330.
- **Test-only** (analysis U1): an asset whose occurrences are all `test_only` carries CycloneDX's native `scope: "excluded"`. Each test-only occurrence's `additionalContext` reads `<level>, test`; SPDX keeps `test_only` per occurrence in C329.

## R9. The package-to-asset table

**Decision:** a committed data file, embedded at build time like milestone 966's boot table. One row per (package, asset): package path, asset type, canonical name, algorithm family, primitive, `oid` where defined, and `nistQuantumSecurityLevel` where a cited source fixes it independently of parameters. It covers:
- **Go 1.27's public crypto packages** (measured list, `measurements/go-binaries.md`);
- **the `golang.org/x/crypto` packages** that implement an algorithm or protocol.

Rules:
- **No asset:** generic packages (`crypto`, `crypto/cipher`, `crypto/subtle`, `crypto/fips140`, `crypto/elliptic`, `crypto/rand`, `crypto/x509`, `crypto/x509/pkix`, `crypto/mlkem/mlkemtest`, `golang.org/x/crypto/cryptobyte`) map to none, by name.
- **Unknown packages:** a crypto package in neither list (a newer Go release) gives no asset and is listed in the coverage record (`packages_unmapped`).
- **Several algorithms:** a package that provides several (for example `crypto/sha512`) maps to each.
- **Security levels** (FR-009, FR-015):
  - `nistQuantumSecurityLevel: 0` for families broken by Shor's algorithm (RSA, DSA, ECDSA, ECDH, Ed25519, X25519). Source: NIST IR 8547.
  - The ML-KEM and ML-DSA categories only where the parameter set is fixed. Sources: FIPS 203, FIPS 204.
  - `classicalSecurityLevel` and symmetric or hash quantum levels are omitted: they depend on key sizes and parameters that import and link evidence cannot establish.
  - The table cites its source on every row that states a level.

## R10. Opt-in (decided at plan, 2026-12-15)

**Measured:** a TLS-using Go binary would gain ~15–20 assets; the fixture `hello` binaries do (5 test files); `go-opentelemetry` imports crypto in source.

**Decision:** `sbom scan --cbom` (environment `WAYBILL_CBOM`).
- **Without it:** the crypto cataloger is kept out (`FlagState::kept_out_by`, as `--nix-closure` keeps `nix_closure` out), the Go-binary reader does not read function tables, and every document is byte-identical (FR-014).
- **With it on a tree with no Go cryptography:** the coverage record is still written (FR-011).

## R11. Coverage (FR-011)

**Decision:**
- **The record:** C331 `waybill:crypto-coverage` (document): `{detectors: ["go_crypto"], evidence: ["imported", "linked"], binaries_unread, packages_unmapped, providers_unresolved}`, written whenever `--cbom` is given.
- **CycloneDX:** the assets also form a composition with `aggregate: incomplete`, so every component is in a composition (invariant I15).
- **SPDX:** only C331 carries it.

## R12. Secrets (FR-010)

**Measured:** CycloneDX's `relatedCryptoMaterialProperties.value` holds "the associated value of the cryptographic material".

**Decision:**
- **The detector** reads only import paths and function names, never literals or key files.
- **No writer of `value`:** waybill never writes `value`.
- **Imports:** an imported asset may be only an `algorithm` or a `protocol` in this spec. Certificates and related material are refused, naming the item, until the next spec designs them.
- **The test:** scans a fixture with a PEM private key, a key literal in Go source and a keystore, then searches every output for their bytes (raw, base64, hex).

## R13. The cataloger document (FR-012)

**Decision:** a `crypto_assets` section, added to v1 as spec 1960 added relationships (no v1 document holds one). Items: `{id, asset_type, name, crypto_properties, providers: [purl], occurrences: [{path, symbol?, level}]}`.

Import checks:
- `id` matches the identity form;
- `asset_type` is `algorithm` or `protocol`;
- `crypto_properties` is an object without `relatedCryptoMaterialProperties` or `value`;
- providers are valid package URLs;
- occurrence paths obey spec 1958's path rules;
- `level` is one of the three.

The dump writes the section.

## R14. CycloneDX 1.6 and 1.7

**Measured:** 1.7 adds `algorithmFamily`, `ellipticCurve` and the `key-wrap` primitive.

**Decision:** the table stores 1.7's fields. Writing 1.6 drops `algorithmFamily` and `ellipticCurve`, and maps `key-wrap` to `other`. Both outputs are validated against their schemas in tests (SC-005).

## R15. Catalog rows

| Row | Key or form | Scope | Formats |
|---|---|---|---|
| B6 | crypto `provides` edge (CycloneDX `provides` to a crypto bom-ref; SPDX `OTHER`/`other` to the asset's package) | relationship | three |
| C329 | `waybill:crypto-asset` | component | CycloneDX native (`cryptographic-asset` + `cryptoProperties` + occurrences); SPDX via the row |
| C330 | `waybill:crypto-evidence` | component | three |
| C331 | `waybill:crypto-coverage` | document | three |

All carry extractors, keyed by asset id (analysis U2): B6 as `<provider purl>-><asset id>`, C329 and C330 as `<asset id>=<value>`. The existing component-scope extractor (`cdx_property_values`) collects a set of values across components, which would let two assets with swapped levels agree. Both keys are listed in `annotation_keys.rs` (analysis I2).

## R16. Iteration

As spec 1960:
- a build-time subset per step;
- the gate as the only full suite;
- push, corpus dispatch and PR together;
- mutations of new logic only;
- tests leave no process behind.

Go fixture binaries are built from committed sources only where a test needs one; the fixture repository's `go/binaries/*` serve the linked cases.
