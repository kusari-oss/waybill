# Data model: A crate's document holds what its artifact links

Nothing here is persisted beyond the emitted documents. Everything is in-process for one scan.

## Member sections (cargo reader, new)

Per workspace member manifest: `MemberSections { normal: BTreeSet<String>, build: BTreeSet<String>, dev: BTreeSet<String> }`.
- **Contents:** dependency package names, after `package = …` renames, from the plain and `[target.<cfg>.*]` tables.
- **Keyed by** the member's `(name, version)` from `[package]`.
- **The union stays:** the existing `WorkspaceSections` union is kept for its other uses (the m205 optional classification, C199).

## Dependency kind (internal annotation, new)

`waybill:cargo-dependency-kinds` on a cargo member's lockfile entry: a JSON object `{"<dependency string as in depends>": "build" | "dev"}`.
- Normal dependencies are not listed.
- A dependency in several sections takes the strongest kind (normal > build > dev).
- Below members, an entry lists a dependency as `build` where `cargo metadata`'s `dep_kinds` for that pair are all `build`.
- `KeyKind::Internal`: consumed by the edge loop, never emitted.

## Proc-macro mark (internal annotation, new)

`waybill:cargo-proc-macro` = `true` on a cargo entry that cargo's metadata (`targets[].kind` ∋ `proc-macro`) or an in-tree manifest (`[lib] proc-macro = true`) names as a proc-macro. `KeyKind::Internal`.

## Typed relationships (existing types)

`RelationshipType::{DependsOn, BuildDependsOn, DevDependsOn}` from the dependency kind.
- **`provenance.source`** (existing) is the declaring entry's `source_path`: the lockfile, for a lock entry. It is the edge's **lockfile context**.
- **`provenance.data_type`** stays `package-database-depends`.

## Build configuration (new)

`CargoBuildConfig`, parsed from one `--cargo-build-args` value:

| Field | Type | From |
|---|---|---|
| `package` | `String` | `-p`/`--package`, exactly once |
| `target` | `Option<String>` | `--target`, at most once, not `all` |
| `features` | `BTreeSet<String>` | `-F`/`--features`, repeatable, comma-separated |
| `no_default_features` | `bool` | `--no-default-features` |
| `all_features` | `bool` | `--all-features` |
| `args` | `String` | the value as given, for the record |

**Validation** (at parse, exit 2):
- an unknown argument;
- a missing or repeated `-p`, or a repeated `--target`;
- `--target all`;
- an empty feature;
- a package, target or feature holding characters outside `[A-Za-z0-9_.+/:-]`.

## Configured reach (new, internal fact from the cargo reader)

`CargoConfiguredReach`, per configuration per matching crate:
- `config` (index into the configurations);
- `crate_purl: Purl`;
- `image`, `proc_macro`, `build`, `dev`: `BTreeSet<Purl>` (R1's set differences), plus `unmatched: usize` (R3);
- or a `NotApplied { reason }`.

`NotAppliedReason` is a closed enum:

| Variant | Wire value | When |
|---|---|---|
| `CargoNotFound` | `cargo-not-found` | `cargo --version` fails to start |
| `ToolchainNotInstalled` | `toolchain-not-installed` | rustup: "toolchain … is not installed" (R2) |
| `CacheIncomplete` | `cache-incomplete` | cargo: "failed to download" / "--offline was specified" |
| `PackageNotFound` | `package-not-found` | no cargo crate of that name in the scan |
| `TimedOut` | `timed-out` | the m205 timeout elapsed |
| `CargoFailed` | `cargo-failed` | any other non-zero exit |

## Derived scope (per document)

`cargo_scope::derive(roots, components, relationships, configured) -> DerivedScopes` (R5):
- **`scope: HashMap<Purl, LifecycleScope>`**, Runtime, Build or Development, for every `pkg:cargo` component the walk reaches.
- **`proc_macro: HashSet<Purl>`**: Build only because of a proc-macro.
- **`outside_configuration: HashSet<Purl>`**: reached without the configuration, not with it.

## Records (document output)

| Row | Key | Scope | Value |
|---|---|---|---|
| C338 (new) | `waybill:cargo-build-configurations` | document | array, one per configuration given (`contracts/configuration-record.md`) |
| C60 (existing) | `waybill:build-inclusion` | component | `not-needed` for a crate outside the configuration |
| C61 (existing, new value) | `waybill:build-inclusion-derivation` | component | `cargo-configuration` |
| C62 (existing, new value) | `waybill:lifecycle-scope-derivation` | component | `proc-macro` |
| C42 (existing) | `waybill:lifecycle-scope` | component | `build` / `development` as derived |
