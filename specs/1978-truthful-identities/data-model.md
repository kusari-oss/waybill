# Data model: truthful identities (spec 1978)

## DirectReference (pip, `pip/direct_reference.rs`)

One requirements line that is not a registry requirement.

| Field | Type | Notes |
|---|---|---|
| `kind` | `Path { target } \| Archive { url } \| Vcs { url, ref_ }` | from the line's prefix: `.`, `/`, `file:` / `http(s)://` / `git+`, `hg+`, `svn+`, `bzr+` |
| `name` | `Option<String>` | from `#egg=` or `name @ …`, PEP 503 normalised for the purl |

**Naming** (R1–R3) gives one of:
- `Named(PackageDbEntry)`;
- `OwnProject`, dropped with no edge;
- `Unnamed(UnnamedDeclaration)`.

**Validation:**
- A path target must canonicalise under the scan root.
- An archive basename must parse as a wheel (5–6 dash-separated fields ending `.whl`) or an sdist (`.tar.gz` / `.zip` with a version segment).

## DistributionFilename (pip)

| Field | Type | Notes |
|---|---|---|
| `name` | `String` | the filename's own spelling. PEP 503 normalisation is applied for the purl. |
| `version` | `String` | as written |

## GradleVariables (`gradle/variables.rs`)

A per-scan cache keyed by build-file path.

| Field | Type | Notes |
|---|---|---|
| `file` | `HashMap<String, String>` | literal definitions in one build file, last wins |
| `properties` | `HashMap<String, String>` | one `gradle.properties` |
| `scope` | file → project properties → root properties → root build files | lookup order (R4; root order measured on Gradle 8.10.2) |

**Resolution:** `resolve(reference, &Scope) -> Result<String, Unresolved { variable }>`.

## Source (JavaScript, `npm/source.rs`)

```text
enum Source {
    Registry,
    Git { url: String, commit: String },       // url sanitised
    Local { target: PathBuf },                 // root-relative, under the scan root
    Tarball { url: String },                   // sanitised
    Patched { base_name: String, base_version: String },
}
```

**Naming,** by `name_entry(name, lock_version, &Source, root) -> Identity`:
- **Git:** `pkg:npm/<name>[@<lock version>]?vcs_url=git+<url>@<commit>`.
- **Local:** the target's `package.json` name and version, else the lock name, versionless.
- **Tarball:** `pkg:npm/<name>@<lock version>?download_url=<url>`.
- **Patched:** `pkg:npm/<base_name>@<base_version>`.
- **Never versions:** `0.0.0-use.local` and any specifier.

## Registry gate (`scan_fs/registry.rs`)

`from_public_registry(purl, source_type) -> bool` (R5):
- **Ecosystems:** cargo, npm, pypi, pub.
- **Qualifiers:** none of `vcs_url`, `download_url`, `repository_url`.
- **C1:** not one of `git`, `url`, `local`, `path`, `workspace`, `file`, `link`, `portal`.

**Callers:** `supplier_from_purl`, `external_refs_from_purl`, deps.dev key planning, ClearlyDefined coordinates. `cargo::from_crates_io` = cargo ∧ gate.

## TemplateManifest (`name_validation.rs`, `entry_passes.rs`)

| Field | Type | Notes |
|---|---|---|
| `file` | `String` | root-relative manifest path; a directory `source_path` stands for its manifest |
| `marker` | `&'static str` | `{{` or `<%` |
| `lockfiles` | `Vec<String>` | same-ecosystem lockfiles in its directory dropped with it |

## Document records

### C341 `waybill:unnamed-declarations` (document scope)

A JSON array, sorted, de-duplicated, absent when empty:

```json
[{"declaration": "./vendor/waybill-fixture-x", "file": "requirements.txt", "reason": "path-not-a-project"}]
```

`reason` ∈ {`path-not-a-project`, `path-outside-scan-root`, `url-not-a-distribution`, `gradle-variable-unresolved`}.

**Archive members** (`Across::Union`): `file` is rebased to `<archive>!/<file>`.

### C342 `waybill:template-manifests` (document scope)

A JSON array, sorted, absent when empty:

```json
[{"file": "templates/cargo/Cargo.toml", "lockfiles": [], "marker": "{{"}]
```

**Archive members:** same rule as C341.

## Component fields affected

| Field | Change |
|---|---|
| `purl` | may gain `vcs_url` / `download_url`; a version is never a variable, specifier, ref or `0.0.0-use.local` |
| `version` | the same rules |
| `supplier` | absent when the gate is false |
| external references | no registry `distribution`/`website` when the gate is false. `vcs`: from `vcs_url`, as spec 1971. Download location: an archive URL. |
| `waybill:unresolved-reason` (C151) | new values: Gradle variable unresolved; distribution name not in the requirement |
