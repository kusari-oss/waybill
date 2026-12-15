# Cryptographic inventory (CBOM)

`sbom scan --cbom` adds the cryptography the scanned software uses or ships to
the SBOM, as a Cryptographic Bill of Materials. It is opt-in: without `--cbom`,
every document is exactly what it was before (spec 1961, #1810).

```sh
waybill sbom scan --path . --cbom --format cyclonedx-json --output app.cdx.json
```

`WAYBILL_CBOM=1` does the same. `--cbom` cannot be combined with
`--no-package-db`, because crypto detection runs with the package readers.

## What is inventoried

Algorithms and protocols, starting with Go. Certificates, keys and other
related material come in a later spec.

- **Go source:** the import declarations of every `*.go` file the scan reaches
  (`vendor/` and the other directories the walk skips are not read). Comments
  and strings are not imports, so `"crypto/des"` in a string names nothing.
- **Go binaries:** the packages a Go binary links, read from Go's function
  table, which survives stripping (`-s -w`) on ELF, Mach-O and PE. Go 1.16 and
  later; an older binary, or one whose table cannot be found, is listed as
  unread (see [Coverage](#coverage)).

Each public crypto package maps to the assets it provides through a committed
table (`waybill-cli/src/scan_fs/package_db/go_crypto/packages.tsv`):
`crypto/sha256` to SHA-224 and SHA-256, `crypto/tls` to TLS,
`golang.org/x/crypto/argon2` to Argon2, and so on. A package with no algorithm
meaning, such as `crypto/rand` or `crypto/cipher`, gives none. Internal
packages (`crypto/internal/...`) never count: any crypto use links them.

One asset stands for one algorithm or protocol across the whole scan. Its id
is `crypto/<type>/<name, lowercased>`, with `@<oid>` when an OID names exactly
that algorithm: `crypto/algorithm/sha-256@2.16.840.1.101.3.4.2.1`. Each place
it was seen is an occurrence.

## What a finding establishes

Each occurrence records what it established, on a ladder:

| Level | Means |
|---|---|
| `imported` | Go source imports the package. |
| `linked` | A Go binary contains the package's code. It ships; it is not necessarily called. |
| `used` | Something stated the algorithm is used: an imported document or a plugin. waybill's own detectors do not establish it yet. |

An asset carries its strongest level (`waybill:crypto-evidence`, C330); each
occurrence keeps its own. An occurrence in a `_test.go` file is marked test;
an asset seen only in tests has CycloneDX `scope: excluded`.

A module dependency alone creates no asset: requiring `golang.org/x/crypto` is
not using any of it.

## Providers

The component that provides an asset points at it with `provides`: the
`pkg:golang/stdlib` component for a standard-library package (and the standard
library's own copy of x/crypto), the `pkg:golang/golang.org/x/crypto`
component for x/crypto. In source, it is the one belonging to the Go module
that encloses the file; in a binary, the one read from that binary.

## Security levels

Where a source fixes it whatever the parameters, an asset carries CycloneDX's
`nistQuantumSecurityLevel`. Every level the table states is 0, for the RSA
schemes, DSA, ECDSA, Ed25519, ECDH and X25519, from NIST IR 8547 (*Transition to
Post-Quantum Cryptography Standards*). OIDs come from the NIST Computer
Security Objects Register and RFC 3279, 8017, 8018 and 8410. The table's
`source` column cites each row.

waybill attaches no verdict: nothing says an algorithm is weak, deprecated or
must be migrated. MD5, SHA-1 and DES are reported like any other asset;
judging them is the consumer's.

**No key material, ever.** waybill never reads key material into a document,
and an import holding any is refused.

## Coverage

With `--cbom`, every document carries `waybill:crypto-coverage` (C331), even
when no asset was found, so an empty inventory says what was looked for, not
that the software uses no cryptography:

```json
{
  "binaries_unread": [{"path": "bin/old-tool", "reason": "go-before-1.16"}],
  "detectors": ["go_crypto"],
  "evidence": ["imported", "linked"],
  "packages_unmapped": [],
  "providers_unresolved": 0
}
```

- `detectors`: the catalogers that looked for cryptography, or supplied assets.
- `evidence`: the levels they could establish.
- `binaries_unread`: Go binaries whose function table was not read
  (`no-table`, `go-before-1.16`).
- `packages_unmapped`: public crypto packages the table does not know, from a
  newer Go release.
- `providers_unresolved`: occurrences whose providing component was not found.

In CycloneDX the assets also form a composition with `aggregate: incomplete`:
the inventory covers only what the detectors detect. Cryptography in C or
other code a Go binary links through cgo is not read by the Go detector; the
binary readers already report such a library.

## In each format

- **CycloneDX** (1.6 and 1.7): native. Each asset is a `cryptographic-asset`
  component with `cryptoProperties` and `evidence.occurrences`; each provider's
  `dependencies[]` entry lists it under `provides`. 1.7's `algorithmFamily` and
  `ellipticCurve` appear only with `--cyclonedx-version 1.7`; 1.6 writes the
  `key-wrap` primitive as `other`.
- **SPDX 2.3 and SPDX 3** have no cryptography model. Each asset is a package
  with purpose `OTHER` / `other` and no package URL, carrying
  `waybill:crypto-asset` (C329: its id, properties and occurrences) and C330 as
  annotations; providers point at it with `OTHER` / `other` and the comment
  `provides`. [#1993](https://github.com/kusari-oss/waybill/issues/1993) tracks
  native SPDX fields.

The three formats agree asset by asset (catalog rows B6, C329, C330, C331 in
the [format mapping](reference/sbom-format-mapping.md)). With `--split`, an
asset goes into each document holding one of its providers; one with no
provider in the scan goes into every document.

## From other tools

A cataloger document can carry cryptographic assets in its `crypto_assets`
section, so a tool for another language can supply them through an import or
a plugin. Read [Trust](reference/cataloger-documents.md#trust) first: the
plugin system is not stabilized, and a plugin is arbitrary code that runs with
your permissions. See
[What an import may supply](reference/cataloger-documents.md#what-an-import-may-supply-besides-entries).
