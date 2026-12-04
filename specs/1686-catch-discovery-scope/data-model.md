# Data model: spec 1686

All state is in process for one scan.

## `ctest::Parsed` (changed, `installed_lib/ctest.rs`)

| Field | Change |
|---|---|
| `tests: Vec<Vec<String>>` | unchanged |
| `includes` | `usize` → `Vec<Vec<String>>`: each `include()`'s words, in file order. The count spec 1533 used is `includes.len()`. |

## `DiscoveryScript` (new, `installed_lib/discovery.rs`)

`recognise(script_text) -> Option<String>` returns the executable `<name>` when the text matches research R3, and `None` otherwise. There is no partial result: the function either recognises the shape or it doesn't.

## Resolution of one `include()` (research R4)

| Outcome | Condition | C226 `locations` |
|---|---|---|
| resolved | recognised, and `<C>/<name>` is a regular file in the root | `resolved` +1; the file is declared with `TestRule::CtestDiscoveryScript` |
| not shipped | recognised, and `<C>/<name>` is absent | `not-shipped` +1 |
| outside root | the `include()` path, or `<real script dir>/..`, climbs above the root lexically | `outside-root` +1 |
| (link leaving the root) | the script: can't be read, so `unresolved`; the executable: `not-shipped`, as for `add_test` (`resolve_in_root` returns nothing for either) | see those rows |
| unresolved | the `include()` argument isn't one plain relative word, the script is missing, or it isn't recognised | `unresolved` +1, as before |

## `TestRule` (changed, `scan_fs/test_scope.rs`)

The variants in order, where earlier is stronger:
1. `ExportedTargetsTestPackage`
2. `CtestDeclaration`
3. **`CtestDiscoveryScript`** (new; C62 `ctest-discovery-script`)
4. `TestDirectory`

`ALL` has 4 entries. C226's `scoped` object has one key per entry.
