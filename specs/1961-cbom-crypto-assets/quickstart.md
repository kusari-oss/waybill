# Quickstart: a Go CBOM

```sh
waybill sbom scan --path . --cbom --format cyclonedx-json --output cbom.cdx.json
jq '[.components[] | select(.type == "cryptographic-asset") | {name, evidence: (.properties[] | select(.name == "waybill:crypto-evidence") | .value)}]' cbom.cdx.json
```

For a Go project that imports `crypto/sha256` and `crypto/tls`:
- an asset `SHA-256` (`imported`), provided by `pkg:golang/stdlib@v<version>`;
- a protocol asset `TLS` (`imported`).

For a Go binary that uses TLS, about 17 public crypto packages are linked; each algorithm is an asset with evidence `linked`. "Linked" means the code ships in the binary, not that it is called.

Algorithms broken by a quantum computer (RSA, ECDSA, ECDH, Ed25519, X25519, DSA) carry `nistQuantumSecurityLevel: 0` (NIST IR 8547). waybill states the fact; deciding what to migrate is yours.

The document's `waybill:crypto-coverage` says which detectors ran: this inventory covers Go source imports and Go binaries (Go 1.16 and later), nothing else.
