# Data model: a component's closed values are typed

All types are in `waybill-common/src/types/vocab.rs` and are public, because `waybill-cli` and future plugins use them.

## The macro, `vocabulary!`

The macro takes:
- a type name;
- the catalog key it states, which also names the vocabulary in errors;
- a list of `Variant => "text"` pairs.

It generates:

| Item | Meaning |
|---|---|
| `enum T { … }` | `Copy`, `Clone`, `Debug`, `PartialEq`, `Eq`, `Hash`, `PartialOrd`, `Ord` |
| `T::KEY: &'static str` | the catalog key, for example `"waybill:evidence-kind"` |
| `T::ALL: &'static [T]` | every variant, in declaration order |
| `T::TEXTS: &'static [&'static str]` | every variant's text, in declaration order |
| `T::as_str(self) -> &'static str` | the only place each value's text is written |
| `impl FromStr for T` | an exact text match; any other text is `Err(UnknownValue { vocabulary: T::KEY, value })` |
| `impl Display for T` | `as_str` |
| `impl Serialize for T` | a string, `as_str` |
| `impl Deserialize for T` | a string through `FromStr`; the error message names `T::KEY` and the value |

## `UnknownValue`

| Field | Type | Meaning |
|---|---|---|
| `vocabulary` | `&'static str` | the catalog key |
| `value` | `String` | the text that matched no value |
| `expected` | `&'static [&'static str]` | the vocabulary's values, for the message (`T::TEXTS`, added at implementation) |

Its message is ``unknown value `<value>` for <vocabulary>; expected one of `a`, `b`, …``.

## The eight types

| Type | Key | Values | Extra methods |
|---|---|---|---|
| `EvidenceKind` | `waybill:evidence-kind` (C4) | 38: 8 binary, 30 package-database (research R4) | `is_binary()`, replacing `BINARY_EVIDENCE_KINDS` |
| `SbomTier` | `waybill:sbom-tier` (C5) | `analyzed`, `build`, `declared`, `deployed`, `design`, `image`, `source` | `cdx_phase() -> Option<&'static str>`; `spdx3_sbom_type() -> Option<&'static str>`; exhaustive |
| `BinaryClass` | `waybill:binary-class` (C10) | `elf`, `macho`, `pe`, `llvm-bitcode`, `clang-offload-bundle`, `archive`, `ar` | — |
| `LinkageKind` | `waybill:linkage-kind` (C12) | `dynamic`, `static`, `mixed` | — |
| `BuildinfoStatus` | `waybill:buildinfo-status` (C13) | `missing`, `unsupported` | — |
| `BinaryPacked` | `waybill:binary-packed` (C15) | `upx`, `none` (variant `NotPacked`, not `None`, which would read as `Option::None`) | — |
| `Confidence` | `waybill:confidence` (C16) | `heuristic`, `high` | — |
| `SourceMechanism` | `waybill:source-mechanism` (C55) | every value the code sets (research R5; listed in `inventory.md`) | — |

**The phase mappings** are kept exactly as `tier_to_phase` and `tier_to_spdx3_sbomtype_value` give them today:
- **CycloneDX phase:**
  - `build` → `build`;
  - `deployed` → `operations`;
  - `analyzed` → `post-build`;
  - `source` → `pre-build`;
  - `design` → `design`;
  - `declared` and `image` have none.
- **SPDX 3 SBOM type:**
  - `design`, `source`, `build`, `analyzed` and `deployed` map to themselves;
  - `declared` and `image` have none.
  - The string form's `runtime` arm stays for `sbom edit` (research R8).

## The component forms

| Field | Was | Now | On |
|---|---|---|---|
| `evidence_kind` | `Option<String>` | `Option<EvidenceKind>` | `ResolvedComponent`, `PackageDbEntry` |
| `sbom_tier` | `Option<String>` | `Option<SbomTier>` | both |
| `binary_class` | `Option<String>` | `Option<BinaryClass>` | both |
| `linkage_kind` | `Option<String>` | `Option<LinkageKind>` | both |
| `binary_packed` | `Option<String>` | `Option<BinaryPacked>` | both |
| `confidence` | `Option<String>` | `Option<Confidence>` | both |
| `buildinfo_status` | `Option<String>` | `Option<BuildinfoStatus>` | both |
| `extra_annotations` | `BTreeMap<String, Value>` | unchanged type; deserialised through a check of `waybill:source-mechanism`'s value | `ResolvedComponent` |

Serde attributes are unchanged (`default`, `skip_serializing_if = "Option::is_none"`).

**Source mechanism accessors** (`vocab.rs`):
- `set_source_mechanism(&mut BTreeMap<String, Value>, SourceMechanism)` writes the string value under the key.
- `source_mechanism(&BTreeMap<String, Value>) -> Option<SourceMechanism>` returns `None` when the key is absent, or when its value is not a known string. Only a deserialised component could carry such a value, and the boundary refuses that.

## Validation rules

1. A component whose serialised form holds an unknown value in any of the seven fields fails to deserialise. The error names the field's catalog key and the value.
2. A component whose `extra_annotations` holds `waybill:source-mechanism` with a value that is not a known string fails to deserialise in the same way.
3. Every other annotation key and value is accepted unchanged (FR-011).
4. An absent value stays absent: `None`, and not serialised.

## Catalog

Each of the eight rows (C4, C5, C10, C12, C13, C15, C16, C55) has one clause in its notes: `**Values:**` followed by backticked values, comma-separated, ending at the clause's full stop. A helper in `parity::catalog` returns that list for a row.

**Invariant:** for each type, the row's list equals the texts of `T::ALL`, compared as sets. The test names the row and every value found on one side only.
