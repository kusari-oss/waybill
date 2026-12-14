# What the four sample readers put on an entry (T001, read from the code)

These predict the reader goldens (T009); the goldens are checked against this list when written.

| Reader | Fields set beyond identity (purl, name, version) | `source_path` |
|---|---|---|
| cargo (`cargo.rs::package_to_entry`, `Cargo.lock`) | `depends` (raw names from the lockfile), `sbom_tier` `source`; a main module adds `licenses`, `source_type` `workspace`, a `path+file://` source and internal markers (`waybill:manifest-dir`, `waybill:is-cargo-workspace-toplevel` when a workspace root) | the lockfile's absolute path; the main module's `path+file://<absolute dir>` |
| pip (`pip/requirements_txt.rs`) | `requirement_ranges` (the specifier), `source_type` for git/url/local requirements, `hashes` when pinned with `--hash`, `sbom_tier` (`design` unless pinned exactly), `waybill:version-constraint` and `waybill:unresolved-reason` annotations | the `requirements.txt` absolute path |
| dpkg (`dpkg.rs`) | `arch`, `maintainer`, `depends` (raw `Depends:` names), `licenses` from the copyright file when present, `sbom_tier` `deployed` | `var/lib/dpkg/status` absolute path (or the rootfs-relative path in an image) |
| binary tier (`binary/entry.rs`) | `sbom_tier` `analyzed`, `evidence_kind`, `confidence`, `parent_purl` for embedded findings, `hashes`, `binary_role`, `binary_class`, `linkage_kind`, internal markers (`waybill:names-files`, `waybill:compiled-source-dirs`) when the binary names files | the binary's absolute path (`path.to_string_lossy()`) |

**Paths:** every reader records absolute paths, under the root as the scan saw it (canonical: `ctx.root`). Main modules use `path+file://`. None of the four records a path outside the root on this tree; that is measured with the dump (T008a).
