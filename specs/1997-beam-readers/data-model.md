# Data model: spec 1997

- **`derive_workspace_root`**: `<dir>/src/<name>.app.src` → `<dir>`.
- **`LockEntry::Hex`**: gains `deps: Vec<(String, bool)>` (name, optional).
- **Pass 3**: with a lock, emits profile dependencies the lock lacks.
