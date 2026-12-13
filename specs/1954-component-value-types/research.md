# Research: a component's closed values are typed

Measured at `7481bc27`. Counts from `grep` are labelled approximate. The exact list of sites comes from the compiler when each field's type changes (R1).

## R1. How the sites are found

**Decision:** grep only for the counts recorded in `measurements/inventory.md`. When a field's type changes, the compiler lists every place that sets or reads it. *(Corrected at implementation: true for the seven fields, not for the source mechanism. It lives in an open map, so any string compiles. Its writes were found by reading every use of the key, and a guard test now holds them to the setter: R5.)*

**Rationale:** each field appears on 120–150 lines, most of them `field: None` in struct literals, which need no change. A hand-written probe that tells the real sites from the rest is the kind of script that has produced false findings before. The compiler's error list is exact and complete.

**Approximate counts** (lines that are not `field: None` or the declaration; waybill-cli and waybill-common):
- `evidence_kind` 107;
- `sbom_tier` 399, most of them tests' `Some("source".to_string())`;
- `binary_class` 39;
- `linkage_kind` 6;
- `binary_packed` 6;
- `buildinfo_status` 12;
- `confidence`: not measurable by grep, because numeric confidences share the name;
- the source mechanism's key: 121 lines in 41 files.

## R2. Where the types live, and how they are written

**Decision:** a new module `waybill-common/src/types/vocab.rs`, holding eight types made by one declarative macro, `vocabulary!`. For each type it generates:
- the enum, one variant per value;
- `ALL`, every variant in order;
- `as_str`, the only place each value's text is written;
- `FromStr`, whose error `UnknownValue { vocabulary, value }` names the catalog key (for example `waybill:evidence-kind`) and the value;
- `Display`;
- `Serialize` and `Deserialize`, through `as_str` and `FromStr`.

**Rationale:**
- `ResolvedComponent` is in `waybill-common`, and its deserialisation is the boundary (spec FR-003), so the types must be there.
- One text per value, used by serialisation, display and parsing, means the wire form and the code cannot disagree.
- The error names the vocabulary, which serde's default unknown-variant error does not.

**Alternatives considered:**
- **`#[serde(rename = "…")]` on each variant, plus a separate `as_str`:** two copies of every text, free to drift.
- **`strum`:** a dependency of `waybill-cli` only. Adding it to `waybill-common` would add a direct dependency (FR-010).

## R3. The fields

**Decision:** `Option<String>` becomes `Option<T>` on both component forms, `ResolvedComponent` and `PackageDbEntry`, with the same serde attributes. Emitters write `value.as_str()` where they wrote the string. The `PackageDbEntry` → `ResolvedComponent` conversion (`scan_fs/mod.rs`, the nix closure's `contents.rs`) copies the value.

**Rationale:** documents are built by the emitters from the fields, never from the component's own serde form. That form appears only in two `waybill-common` round-trip tests. Writing `as_str()` gives the same bytes.

## R4. The vocabularies

| Type | Values | Catalog row |
|---|---|---|
| `EvidenceKind` | the 39 the builder accepts, minus `rpmdb-bdb` (R6): 38 | C4 |
| `SbomTier` | `analyzed`, `build`, `declared`, `deployed`, `design`, `image`, `source` | C5 |
| `BinaryClass` | `elf`, `macho`, `pe`, `llvm-bitcode`, `clang-offload-bundle`, `archive`, `ar` | C10 |
| `LinkageKind` | `dynamic`, `static`, `mixed` | C12 |
| `BuildinfoStatus` | `missing`, `unsupported` | C13 |
| `BinaryPacked` | `upx`, `none` | C15 |
| `Confidence` | `heuristic`, `high` | C16 |
| `SourceMechanism` | C55's values together with every value the code sets (R5) | C55 |

**Evidence kind, by group:**
- **Binary (8):** `cargo-auditable`, `dynamic-linkage`, `elf-note-package`, `embedded-source-path`, `embedded-version-string`, `jdk-runtime-collapsed`, `python-stdlib-collapsed`, `symbol-fingerprint`.
- **Package database (30):** the builder's hand list without `rpmdb-bdb`.

The enum records the group (`EvidenceKind::is_binary`), replacing `BINARY_EVIDENCE_KINDS`.

## R5. The source mechanism inside the annotation map

**Decision:** on the wire it stays a string under `waybill:source-mechanism` (FR-004).
- **Setting it:** readers call `set_source_mechanism(&mut map, SourceMechanism::…)`.
- **Reading it:** passes that branch on it call `source_mechanism(&map) -> Option<SourceMechanism>` and match on the result.
- **Copying it:** `waybill:also-detected-via` copies the raw string, unchanged. That is a transfer, not a branch, and its tests use synthetic values.
- **The boundary:** `extra_annotations` gains `#[serde(deserialize_with = …)]`. That deserialises the map as before, then requires the one key's value, if present, to be a string in the vocabulary. Every other key passes untouched, so custom keys survive (FR-011).

*(Corrected at implementation: the mechanism is not the C/C++ readers' alone. 33 values are produced across most readers, 15 of them missing from C55, and 5 of C55's are produced by nothing; `inventory.md` lists them. Since the compiler cannot see map inserts, `scan_fs/source_mechanism_guard.rs` fails when production code writes the key other than through `set_source_mechanism`.)*

**The inventory (implementation step 1):**
- **C55's prose holds 24 backticked tokens.** At least two of them, `dataset` (C160) and `not-declared` (C197), are other rows' values quoted in the prose.
- **The code sets the value through literals,** among them `cmake-project` and `pkg-config`, **and through constants** (`therock-manifest`, `therock-sysdeps`, `git-submodule`, …).
- **The vocabulary is the union of what the code sets,** found when the setter takes the type. C55 is rewritten to list exactly that (R11).

**Alternative considered:** a typed field beside the map. It would change the serialised component's shape, and the emitters' row source, for no gain at the wire.

## R6. `rpmdb-bdb`

**Decision:** dropped from the vocabulary.

**Rationale:** nothing produces it, because its reader was deleted in spec 1697 (#1863). The vocabulary is what waybill produces; a later spec adds a value when something produces it. No document changes, because no document carries it.

**Alternative considered:** keep it for a hypothetical plugin with a Berkeley DB reader. Rejected for now; adding a value is a one-line change plus its catalog entry.

## R7. The debug-only checks and drift tests

**Decision:**
- **The builder's five `debug_assert!`s go,** for evidence kind, confidence, binary class, linkage and packing; the types make them true by construction.
- **`BINARY_EVIDENCE_KINDS` becomes `EvidenceKind::is_binary`, and `BINARY_CONFIDENCE_VALUES` goes.**
- **`binary_kind_technique`** becomes an exhaustive match.
- **The drift tests that scan reader source for `evidence_kind: Some("…")` literals go:** with the type, no such literal can exist, so they would check nothing.
- **A drift test that checks something the type does not** stays. One example is that every binary kind maps to a technique; the exhaustive match makes that a compile error too. Each test's fate is recorded at implementation.

## R8. Tiers, lifecycle phases and `sbom edit`

**Measured:**
- `tier_to_phase` maps `build`, `deployed`, `analyzed`, `source` and `design`. So `declared` and `image` have no phase. *(Corrects #1835 and the first spec draft, which said `build` and `image`.)*
- `tier_to_spdx3_sbomtype_value` also maps `runtime`, which no reader produces.
- `sbom edit` (`edit/mod.rs`) calls the string forms with tiers read from documents, which may come from any producer.

**Decision:**
- **Component code paths:** `SbomTier::cdx_phase()` and `SbomTier::spdx3_sbom_type()`, each an exhaustive match.
- **The string functions stay for `sbom edit`,** defined as "parse, then map". The SPDX 3 one keeps its explicit `runtime` arm. Behaviour on every input is unchanged, unknown tiers included.

## R9. `--tier=source-and-binary` looks for a tier no reader produces

**Measured:**
- `tier_matches` keeps a component whose tier is `source` or `binary`.
- No reader produces `binary`: binary components are `analyzed` (`binary/entry.rs`), and file-tier components have no tier.
- So `--tier=source-and-binary` drops every binary component. Its integration test is named `…_keeps_source_only_when_no_binary`, and a unit test builds components tiered `binary`.

**Decision:**
- **Behaviour is unchanged,** byte-identical (FR-009). With the type, the `binary` comparison cannot be written, so the mode matches `Source` alone, which is what it does on every real scan.
- **The unit test** that builds `binary`-tier components changes to the real tiers.
- **An issue is filed,** confirmed by a scan of a tree holding a binary (implementation step 7). Fixing the mode, which would mean keeping `analyzed`, changes documents, and belongs to its own change.

## R10. Values set from variables

The sites below are found by the compiler (R1).
- **Evidence kind:** Helm, Haskell, Composer and CocoaPods pass it as a `String` or `&str` parameter, and `library_identity` holds two constants. Each becomes the type.
- **Tier:** about 20 sites set it from a variable. Each becomes `SbomTier`.

**Text parsed at runtime:** none is known among the eight fields. If the compiler finds a site that parses text into one of them, the conversion's error is handled there, never with a silent default.

## R11. The catalog's value lists

**Decision:**
- **Each of the eight rows' notes gains one parseable clause,** `**Values:**` followed by backticked values, comma-separated, ending at the clause's full stop. History prose may stay around it.
- **A unit test in `waybill-cli`** parses each clause (a helper beside spec 1723's catalog parser) and compares it with `T::ALL`. It fails in either direction, naming the row and the value.

**The rows:**
- **C4** is rewritten: five values the builder rejects go, and the 38 are listed.
- **C5, C12, C13, C15 and C16** gain lists.
- **C10 and C55** are restated in the clause form.

## R12. Tests

**`waybill-common` unit tests (`vocab.rs`):**
- every value of every type round-trips through serde and `FromStr`;
- an unknown value is refused with the vocabulary's key in the error;
- a serialised `ResolvedComponent`:
  - with an unknown value in each of the eight, it is refused, one case each (SC-003);
  - with known values, it round-trips byte-identically;
  - with a custom key (`"acme_corp_owner": "Bill"`), it deserialises and round-trips (FR-011).

**Release build:** the refusal is ordinary code with no `debug_assert`. The deserialisation tests are also run once with `cargo test --release -p waybill-common`, recorded in the PR. This costs little, because the crate is small.

**Catalog:** one unit test (R11).

**Documents:** no new baselines. Every one of the eight rows already appears in committed documents under `waybill-cli/tests/fixtures`:

| Key | Files |
|---|---|
| `waybill:evidence-kind` | 108 |
| `waybill:sbom-tier` | 368 |
| `waybill:binary-class` | 161 |
| `waybill:linkage-kind` | 131 |
| `waybill:buildinfo-status` | 4 |
| `waybill:binary-packed` | 132 |
| `waybill:confidence` | 21 |
| `waybill:source-mechanism` | 144 |

Mutations cover new logic only.

## R13. Order and iteration

Each batch changes types, fixes what the compiler reports, then runs the targeted test subset. The full suite runs once per batch:
1. the binary group: class, linkage, packing, confidence, `buildinfo_status`;
2. evidence kind;
3. tier;
4. source mechanism.

The gate runs before the PR, and the corpus on the branch head, dispatched with `-f branch=`.
