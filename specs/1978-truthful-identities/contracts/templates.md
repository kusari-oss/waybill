# Contract: template manifests (#2038)

**Marker test** (`name_validation::template_marker`): a name or namespace containing both `{{` and `}}`, or both `<%` and `%>`. `${` and markers in versions do not count (R7).

**`pass:template-manifests`**, first in `ENTRY_PASSES`:
1. **Find the templates:** each entry whose name or namespace has a marker marks its `source_path` as a template manifest. A directory `source_path` stands for the manifest in it.
2. **Drop:** every entry whose source paths all lie in a template manifest, a template directory, or a lockfile (`lock_scope::is_lockfile`) of the same ecosystem in a template directory.
3. **Keep:** an entry with any other source path, and a lockfile a non-template main module in the same directory also reads.
4. **Record:**
   - one WARN per template: `template manifest set aside: <file> (<marker>)`;
   - the C342 items.

**pip:** spec 677's rejection of a templated `pyproject.toml` name reports the manifest through `name_validation::REJECTED_TEMPLATES` (an internal fact), which joins C342.

**Measured expectations:**
- **wasm-pack-template:** the subject is not `{{project-name}}`; C342 lists `Cargo.toml`.
- **tauri:** the 3 placeholder components are gone; C342 lists `crates/tauri-cli/templates/mobile/ios/Podfile` and `crates/tauri-cli/templates/plugin/package.json`.
- **No real package is rejected:** 0 of the 42,344 committed names (R0).
