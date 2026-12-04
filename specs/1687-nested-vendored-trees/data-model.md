# Data model: spec 1687

All state is in process for one scan.

## `EmbeddedPathFinding` (unchanged shape, `binary/embedded_paths.rs`)

| Field | Change |
|---|---|
| `bundled: BTreeSet<String>` | Now **every** kept tree in every vendored chain, not only the first per path (R2). These are directory names, lowercased. |
| `bundled_excluded: BTreeSet<String>` | Every excluded tree, at any position. |
| others | unchanged |

## `BUNDLED_ALIASES` (new const, `binary/embedded_paths.rs`)

`&[(&str, &str)]`: directory name → component name. It grows only with a measurement, cited per entry.

| Directory | Component name | Measurement |
|---|---|---|
| `boringssl-with-bazel` | `boringssl` | `census-nested` run 47251519529 (the `BoringSSL` string in `bin/rdcd`, `lib/librdc_client.so.1.3`) |

## The bundled component (changed, `binary/entry.rs::bundled_tree_to_entry`)

| Field | Value |
|---|---|
| purl | `pkg:generic/<component name>`: the alias if there is one, else the directory name |
| name | the component name |
| version | empty (FR-005) |
| evidence kind | `embedded-source-path`, unchanged |
| C254 `waybill:bundled-tree-directory` | **new**, only when an alias applied: the directory name, or a sorted array of them when several alias to one name in the same binary |

**One component per binary and component name.** Two directory names with the same alias in one binary give one component.

## C228 `waybill:bundled-source-trees` (meaning extended)

- **`components`:** counts bundled components after aliasing, so it now includes nested trees.
- **`binaries`:** counts binaries naming at least one tree, so it is unchanged for a binary that already had a top-level tree.
- **`excluded`:** counts excluded names at any position.
