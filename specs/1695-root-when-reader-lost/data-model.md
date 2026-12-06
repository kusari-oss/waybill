# Data model

## Unseen project (computed, not stored)

| From | Location |
|---|---|
| `Loss::KnownGap`, record has a file | the file's parent directory; for `<archive>!/<member>`, the archive's parent directory |
| `Loss::KnownGap`, no file | anywhere |
| `Loss::Failure` | anywhere |
| `Loss::InputUnavailable` | (none) |

## own_directory(component) -> Option<String>  (`generate/root_selector.rs`)

Relative to the scan root, `/`-separated, `""` for the scan root. `None` when the reader's record does not locate the project.

Order: the internal cargo hint (below); else the first source file: a `path+file://<dir>` marker is the directory, any other path gives its parent.

## Internal annotations (never emitted)

| Key | On | Value |
|---|---|---|
| `waybill:root-uncontained-losses` | a main module that does not contain every unseen project | sorted JSON array of cataloger identifiers |
| `waybill:manifest-dir` | cargo main modules | the crate's `Cargo.toml` directory, relative to the scan root |

Both are added to `is_internal_emission_key`.

## mark_uncontained(components, failures)

For each main module: the lost readers whose unseen project it does not contain. Empty → no annotation. Does nothing when `failures` holds no known gap and no failure.

## RootSelectionResult

`+ lost_catalogers: Vec<String>`: non-empty only when a marked module was dropped and the result is a fallback.

## The root-selection record

`{"confidence": …, "heuristic": …}` → `{"confidence": …, "heuristic": …, "lost-catalogers": [...]}` when `lost_catalogers` is non-empty. Keys in the row's existing (sorted) order.

## Flow

```text
scan_path → archive::descend (failures final)
  → mark_uncontained(components, failures)        # once
  → every select_root(components, …)              # 11 consumers, unchanged signature
       root_candidates() skips marked modules
```
