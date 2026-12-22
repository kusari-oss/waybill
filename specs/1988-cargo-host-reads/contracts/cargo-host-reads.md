# Contract: cargo host reads

What a second component can observe: the CLI, and the documents in all three formats.

## CLI

```text
waybill sbom scan --cargo-host-cache
```

- **Default off.** With it, a directory scan reads the host's cargo home (`$CARGO_HOME`, else `$HOME/.cargo`): the registry source cache for crates.io crates' authors, and the git checkout cache for git crates' licences.
- **Directory scans only:** an image scan ignores it.
- **No environment equivalent.**
- **Independent of:** `--offline`, `--cargo-build-args`, and the other ecosystems' host flags.
- **Help text,** in the form of `--gradle-host-cache`'s: off by default, without it waybill reads nothing from the host's cargo home, and what the cache gave is recorded in `waybill:host-cache-facts`. It does not claim more: an online scan's `cargo metadata` (research R9) still resolves through cargo.

## Invariants

1. **One document per commit (FR-001, FR-002).** Without `--cargo-host-cache`, the cargo reader itself reads nothing outside the scan root. Two `--offline` scans of one tree with different `HOME`s or `CARGO_HOME`s give equal documents, after masking serial numbers and timestamps. (An online scan's `cargo metadata` subprocess reads the host's cargo home; research R9, tracked separately.)
2. **Images (FR-006).** An image scan's document does not depend on the scanning host's cargo home, with or without the flag.
3. **Authors are not suppliers (FR-004).** A crates.io crate's supplier is `crates.io` with or without the flag. Under the flag, its cached manifest's authors appear only in the formats' author fields.
4. **Every host fact is recorded (FR-005).** A component that took a fact from the host's cargo home carries C340 naming the cache and the fields.

## Documents, under the flag

```json
{"type": "library", "name": "waybill-fixture-dep", "version": "1.0.0",
 "supplier": {"name": "crates.io"},
 "authors": [{"name": "Waybill Fixture Author"}],
 "properties": [{"name": "waybill:host-cache-facts", "value": "{\"cache\":\"cargo-registry-src\",\"fields\":[\"authors\"]}"}]}
```

- **SPDX 2.3:** `"supplier": "Organization: crates.io"`, `"originator": "Person: Waybill Fixture Author"`, and C340 as an annotation in the `MikebomAnnotationCommentV1` envelope.
- **SPDX 3:** `suppliedBy` the `crates.io` `Organization`, `originatedBy` a `Person` named `Waybill Fixture Author`, and C340 as an annotation.

The three formats carry the same C340 value (its parity extractor, `SymmetricEqual`) and the same first author (A5's).
