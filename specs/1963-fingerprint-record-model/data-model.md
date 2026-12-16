# Data model: Fingerprint records (spec 1963)

Two parts:
- the tables the design note must fill, which are this investigation's data;
- the hypothesis the measurements test, which is the model the note proposes or corrects.

## The note's tables

### Case row (FR-002, SC-001)

| Field | Rule |
|---|---|
| case | one of the six: fork overlap, renamed private copy, vendored build, versions from symbols, per-format rules, static and stripped |
| covered | `yes`, `partly` (with what is missing) or `no` |
| measurement | path under `measurements/`, and run ID where it came from CI |
| inputs | each binary or package, with version and SHA-256 (or image digest) |
| finding | one sentence, the numbers it rests on |

### Discriminator row (FR-006)

Per discriminator and per input root:
- **present:** n of m binaries;
- **decisive:** k of n.

The discriminators are FR-006's six. Each maps to one or more discriminator kinds in H1:

| FR-006 discriminator | H1 kind(s) |
|---|---|
| version string | `string` |
| file name or soname | `file-name`, `soname` |
| symbols present or absent | `symbol-present`, `symbol-absent` |
| ELF symbol version | `symbol-version` |
| section contents | `section` |
| build ID | `build-id` (present only; research R8) |

"Decisive" is defined in research R8. One extra row states whether waybill reads the discriminator today; for ELF symbol versions it does not (R3).

### Disposition row (FR-005, SC-002)

| Field | Rule |
|---|---|
| field | one of: indicators (`symbol-set`, `rodata-literal`, `exact-hash`), `version_range`, `purl_aliases`, `cpe_candidates`, `architectures`, `abi`, `collision.look_alikes`, provenance tier, `suppress_when_self_identity_matches` |
| disposition | keep, change or drop |
| where | the library-entry field it becomes (keep, change), or why it goes (drop) |
| reason | the measurement or the decision behind it |

### Migration row (FR-009, SC-003)

| Field | Rule |
|---|---|
| item | each of the 29 records, each `--fingerprints-*` flag, the `libcurl`/`curl` slug, and the version-2 code |
| destination | the library entry it joins; the `--corpus-*` alias; retired; ported |
| identity change | `none`, or what changes in emitted documents |

### Version row (FR-007)

| Field | Rule |
|---|---|
| library | OpenSSL, zlib |
| ledger | source and tag |
| binaries | measured binaries with their known version |
| derived range | from the ledger |
| contains the true version | yes/no |
| narrow enough | the range names one release series |

## Hypothesis H1: the model the measurements test

H1 is a **prediction**. The note confirms or corrects each part, with the evidence.

A library entry (spec 1962) gains symbol evidence beside its banner or anchor:

```json
{
  "slug": "openssl",
  "names": ["openssl"],
  "banner": { "...": "unchanged" },
  "symbols": {
    "formats": ["elf", "macho", "pe"],
    "defined": ["SSL_CTX_new", "EVP_DigestInit_ex", "..."],
    "min_match": 8
  },
  "discriminators": [
    { "kind": "soname", "value": "libssl.so.3", "effect": "confirms" },
    { "kind": "symbol-version", "value": "OPENSSL_3.0.0", "effect": "confirms" },
    { "kind": "symbol-absent", "value": "OPENSSL_init_ssl", "effect": "excludes" }
  ],
  "versions": [
    { "range": ">=3.4,<3.5", "requires": ["..."], "absent": ["..."] }
  ],
  "evidence": { "...": "unchanged, plus observed builds for the symbols" }
}
```

- **The candidate set is derived, not declared (R7).** A binary's candidates are the entries whose `symbols` it satisfies. Discriminators then confirm or exclude, and the result follows clarification 1: one candidate left gives that identity, several give possible identities.
- **`versions` appears only on entries** whose ranges the measurements show decisive (clarification 4).
- **Kinds are closed sets in the engine** (spec Decision 5): evidence `banner`, `anchor`, `symbols`; discriminators `soname`, `file-name`, `symbol-present`, `symbol-absent`, `symbol-version`, `string`, `section`, `build-id`. A record carries values, never code.

### Questions H1 leaves to the measurements

- Does one `symbols` block per entry suffice, or do formats need separate symbol lists (Mach-O underscores, PE ordinals)?
- Do forks satisfy each other's `symbols` fully (then discriminators carry all the weight) or partly (then `min_match` narrows by itself)?
- Do private copies keep upstream's symbols? Renaming the file leaves the symbols in place; renaming the symbols defeats a symbol match.
