//! Tier 3: Pipfile.lock parser (Pipenv).
//!
//! JSON-structured with two top-level package maps: `default` (prod)
//! and `develop` (dev). Returns None when no `Pipfile.lock` exists or
//! the file is unparseable.

use std::path::Path;

use waybill_common::types::purl::Purl;

use waybill_catalog::entry::PackageDbEntry;
use super::build_pypi_purl_str;

pub(super) fn read_pipfile_lock(rootfs: &Path, include_dev: bool) -> Option<Vec<PackageDbEntry>> {
    let path = rootfs.join("Pipfile.lock");
    let text = std::fs::read_to_string(&path).ok()?;
    let parsed: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            tracing::debug!(target: "waybill::scan_fs::package_db::pip::pipfile", path = %path.display(), error = %e, "Pipfile.lock parse failed");
            return None;
        }
    };
    let source_path = path.to_string_lossy().into_owned();
    Some(parse_pipfile_lock(&parsed, &source_path, include_dev))
}

/// Spec 2012 (#2125, D4): a `Pipfile`'s declarations, design tier unless a
/// `==X` pins them, as `pyproject.toml`'s are. `[packages]` is runtime,
/// `[dev-packages]` development, any other category optional.
pub(super) fn pipfile_declared_deps(project_root: &Path) -> Vec<PackageDbEntry> {
    use waybill_common::resolution::LifecycleScope;
    let path = project_root.join("Pipfile");
    let Ok(text) = std::fs::read_to_string(&path) else { return Vec::new() };
    let parsed: toml::Value = match toml::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PIP, &path);
            tracing::warn!(target: "waybill::scan_fs::package_db::pip::pipfile", path = %path.display(), error = %e, "Pipfile parse failed; skipping");
            return Vec::new();
        }
    };
    let Some(table) = parsed.as_table() else { return Vec::new() };
    let reason = if project_root.join("Pipfile.lock").is_file() {
        "declared in Pipfile; not in Pipfile.lock"
    } else {
        "declared in Pipfile; no Pipfile.lock"
    };
    let source_path = format!("path+file://{}", project_root.display());
    let mut out: Vec<PackageDbEntry> = Vec::new();
    for (section, value) in table {
        let (scope, derivation) = match section.as_str() {
            "packages" => (LifecycleScope::Runtime, None),
            "dev-packages" => (LifecycleScope::Development, None),
            "source" | "requires" | "pipenv" | "scripts" => continue,
            other => (LifecycleScope::Optional, Some(format!("pipfile-category:{other}"))),
        };
        let Some(packages) = value.as_table() else { continue };
        for (name, spec) in packages {
            let (requirement, source) = pipfile_requirement(name, spec);
            let Some(mut entry) = super::declared_entry(&requirement, scope, derivation.as_deref(), &path, &source_path, reason) else {
                continue;
            };
            if let Some((url, kind)) = source {
                let url = waybill_catalog::identifiers::sanitize::sanitize_declared_url(&url, &path.display().to_string()).into_owned();
                entry.extra_annotations.insert("waybill:source-url".to_string(), serde_json::Value::String(url));
                entry.source_type = Some(kind.to_string());
            }
            // Runtime wins over another category's declaration of the name.
            match out.iter_mut().find(|e| e.name == entry.name) {
                Some(existing) if scope == LifecycleScope::Runtime && existing.lifecycle_scope != Some(LifecycleScope::Runtime) => *existing = entry,
                Some(_) => {}
                None => out.push(entry),
            }
        }
    }
    out
}

/// A Pipfile entry as a PEP 508 requirement, and its non-index source.
fn pipfile_requirement(name: &str, spec: &toml::Value) -> (String, Option<(String, &'static str)>) {
    let version = |v: &str| match v.trim() {
        "" | "*" => name.to_string(),
        v => format!("{name}{v}"),
    };
    match spec {
        toml::Value::String(v) => (version(v), None),
        toml::Value::Table(t) => {
            let extras = t
                .get("extras")
                .and_then(|e| e.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(","))
                .filter(|e| !e.is_empty());
            let base = match &extras {
                Some(e) => format!("{name}[{e}]"),
                None => name.to_string(),
            };
            let req = match t.get("version").and_then(|v| v.as_str()) {
                Some(v) if !matches!(v.trim(), "" | "*") => format!("{base}{}", v.trim()),
                _ => base,
            };
            let source = if let Some(git) = t.get("git").and_then(|v| v.as_str()) {
                let r = t.get("ref").and_then(|v| v.as_str()).map(|r| format!("@{r}")).unwrap_or_default();
                Some((format!("{git}{r}"), "git"))
            } else if let Some(p) = t.get("path").or(t.get("file")).and_then(|v| v.as_str()) {
                Some((if p.contains("://") { p.to_string() } else { format!("file://{p}") }, if p.contains("://") { "url" } else { "local" }))
            } else {
                None
            };
            (req, source)
        }
        _ => (name.to_string(), None),
    }
}

/// Parse an already-deserialised `Pipfile.lock` JSON document.
/// Public-in-module for unit testing.
pub fn parse_pipfile_lock(
    root: &serde_json::Value,
    source_path: &str,
    include_dev: bool,
) -> Vec<PackageDbEntry> {
    let mut out = Vec::new();

    for (section, is_dev) in [("default", false), ("develop", true)] {
        if is_dev && !include_dev {
            continue;
        }
        let Some(packages) = root.get(section).and_then(|v| v.as_object()) else {
            continue;
        };
        // Sort keys for deterministic output (serde_json objects don't
        // preserve insertion order across builds / platforms).
        let mut names: Vec<&String> = packages.keys().collect();
        names.sort();
        for name in names {
            let entry = &packages[name];
            let version_raw = entry
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            // Pipfile.lock versions usually start with "==" — strip.
            let version = version_raw.trim_start_matches("==").trim();
            if version.is_empty() {
                continue;
            }

            let purl_str = build_pypi_purl_str(name, version);
            let Ok(purl) = Purl::new(&purl_str) else {
                continue;
            };

            out.push(PackageDbEntry {
                extra_source_paths: Vec::new(),
                depends_ecosystem: None,
                build_inclusion: None,
                purl,
                name: name.clone(),
                version: version.to_string(),
                arch: None,
                source_path: source_path.to_string(),
                depends: Vec::new(), // Pipfile.lock doesn't expose the dep graph
                maintainer: None,
                licenses: Vec::new(),
                lifecycle_scope: if is_dev { Some(waybill_common::resolution::LifecycleScope::Development) } else { Some(waybill_common::resolution::LifecycleScope::Runtime) },
                requirement_ranges: Vec::new(),
                source_type: None,
                buildinfo_status: None,
                evidence_kind: None,
                binary_class: None,
                binary_stripped: None,
                linkage_kind: None,
                detected_go: None,
                confidence: None,
                binary_packed: None,
                raw_version: None,
                parent_purl: None,
                npm_role: None,
                co_owned_by: None,
                hashes: Vec::new(),
                sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
                shade_relocation: None,
                // Spec 1986 (research R2): `Pipfile.lock` records no
                // package's own dependencies.
                extra_annotations: {
                    let mut a = std::collections::BTreeMap::new();
                    waybill_catalog::entry::DependenciesUnread::List.mark(&mut a);
                    a
                },
                binary_role: None,
            });
        }
    }

    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    #[test]
    fn pipfile_lock_default_only_by_default() {
        let src = serde_json::json!({
            "_meta": { "hash": "abc" },
            "default": {
                "requests": { "version": "==2.31.0", "hashes": ["sha256:..."] }
            },
            "develop": {
                "pytest": { "version": "==7.4.0", "hashes": ["sha256:..."] }
            }
        });
        let out = parse_pipfile_lock(&src, "/Pipfile.lock", false);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "requests");
        assert_eq!(out[0].version, "2.31.0"); // `==` prefix stripped
        assert_eq!(out[0].lifecycle_scope, Some(waybill_common::resolution::LifecycleScope::Runtime));
    }

    #[test]
    fn pipfile_lock_include_dev_surfaces_develop() {
        let src = serde_json::json!({
            "default": {
                "requests": { "version": "==2.31.0" }
            },
            "develop": {
                "pytest": { "version": "==7.4.0" }
            }
        });
        let out = parse_pipfile_lock(&src, "/Pipfile.lock", true);
        assert_eq!(out.len(), 2);
        let pyt = out.iter().find(|e| e.name == "pytest").unwrap();
        assert_eq!(pyt.lifecycle_scope, Some(waybill_common::resolution::LifecycleScope::Development));
        assert_eq!(pyt.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
    }

    #[test]
    fn pipfile_lock_skips_entries_without_version() {
        let src = serde_json::json!({
            "default": {
                "broken": { "markers": "python_version > '3'" }
            }
        });
        let out = parse_pipfile_lock(&src, "/Pipfile.lock", false);
        assert!(out.is_empty());
    }
}
