//! Spec 1978 (#2038): a template manifest is not a project
//! (contracts/templates.md).
//!
//! Measured: a template manifest became the document's subject in five
//! readers (cargo-generate's `{{project-name}}`, an npm starter's
//! `{{name}}`, a Go template's `{{.ModulePath}}`, an ERB gemspec's
//! `<%= name %>`, a templated Podfile's `{{app.name}}_iOS`). One pass over
//! every reader's entries finds names holding a marker
//! (`name_validation::template_marker`), sets aside the template's manifest,
//! everything read only from it, and the same-ecosystem lockfile in its
//! directory, and lists them in C342.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::identity_records::TemplateManifest;
use super::name_validation::template_marker;
use super::PackageDbEntry;

/// The file an entry's source path names: a directory marker
/// (`path+file://<dir>`) or a plain path.
fn source_file(p: &str) -> PathBuf {
    PathBuf::from(p.strip_prefix("path+file://").unwrap_or(p))
}

/// The manifest a template directory holds, by ecosystem. A directory can
/// hold several gemspecs; the template's is the one whose text holds the
/// marker, so a real gemspec beside it is never named in C342.
fn manifest_in(dir: &Path, ecosystem: &str, marker: &str) -> PathBuf {
    let names: &[&str] = match ecosystem {
        "npm" => &["package.json"],
        "cargo" => &["Cargo.toml"],
        "golang" => &["go.mod"],
        "pypi" => &["pyproject.toml"],
        "cocoapods" => &["Podfile"],
        "maven" => &["pom.xml", "build.gradle", "build.gradle.kts"],
        "composer" => &["composer.json"],
        "pub" => &["pubspec.yaml"],
        _ => &[],
    };
    if let Some(found) = names.iter().map(|n| dir.join(n)).find(|p| p.is_file()) {
        return found;
    }
    if ecosystem == "gem" {
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut specs: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "gemspec")).collect();
            specs.sort();
            let holds_marker = |p: &PathBuf| std::fs::read_to_string(p).is_ok_and(|t| t.contains(marker));
            if let Some(found) = specs.iter().find(|p| holds_marker(p)).or(specs.first()) {
                return found.clone();
            }
        }
    }
    dir.to_path_buf()
}

/// Set aside every template the entries show, and return what was set aside.
pub fn set_aside(entries: &mut Vec<PackageDbEntry>, root: &Path) -> Vec<TemplateManifest> {
    // (directory, ecosystem) → (manifest, marker).
    let mut templates: Vec<(PathBuf, String, PathBuf, &'static str)> = Vec::new();
    for e in entries.iter() {
        let marker = template_marker(&e.name).or_else(|| e.purl.namespace().and_then(template_marker));
        let Some(marker) = marker else { continue };
        let src = source_file(&e.source_path);
        let (dir, manifest) = if src.is_dir() {
            let m = manifest_in(&src, e.purl.ecosystem(), marker);
            (src, m)
        } else {
            (src.parent().map(Path::to_path_buf).unwrap_or_default(), src.clone())
        };
        let eco = e.purl.ecosystem().to_string();
        if !templates.iter().any(|(d, ec, _, _)| *d == dir && *ec == eco) {
            templates.push((dir, eco, manifest, marker));
        }
    }
    if templates.is_empty() {
        return Vec::new();
    }
    let is_main = |e: &PackageDbEntry| {
        e.extra_annotations.get("waybill:component-role").and_then(|v| v.as_str()) == Some("main-module")
    };
    // A directory where a real (unmarked) main module of the ecosystem also
    // lives is no pure template: only the marked entries go there. (A gem
    // or npm main module records its directory, not its file, so matching
    // sources by directory there would take the real project too.)
    let real_dirs: BTreeSet<(PathBuf, String)> = entries
        .iter()
        .filter(|e| is_main(e) && template_marker(&e.name).is_none())
        .map(|e| {
            let s = source_file(&e.source_path);
            let d = if s.is_dir() { s } else { s.parent().map(Path::to_path_buf).unwrap_or_default() };
            (d, e.purl.ecosystem().to_string())
        })
        .collect();
    let mut lockfiles: Vec<BTreeSet<PathBuf>> = vec![BTreeSet::new(); templates.len()];
    entries.retain(|e| {
        if template_marker(&e.name).is_some() || e.purl.namespace().and_then(template_marker).is_some() {
            return false;
        }
        let sources: Vec<PathBuf> = std::iter::once(&e.source_path).chain(&e.extra_source_paths).map(|s| source_file(s)).collect();
        for (i, (dir, eco, manifest, _)) in templates.iter().enumerate() {
            if e.purl.ecosystem() != eco || real_dirs.contains(&(dir.clone(), eco.clone())) {
                continue;
            }
            let in_template = |s: &PathBuf| {
                s == dir
                    || s == manifest
                    || (s.parent() == Some(dir.as_path()) && crate::scan_fs::lock_scope::is_lockfile(&s.to_string_lossy()))
            };
            if sources.iter().all(in_template) {
                for s in &sources {
                    if s != dir && s != manifest {
                        lockfiles[i].insert(s.clone());
                    }
                }
                return false;
            }
        }
        true
    });
    let rel = |p: &Path| {
        let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let p = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        waybill_catalog::root_path::portable_relative(&p, &root)
    };
    let mut out = Vec::new();
    for ((_, _, manifest, marker), locks) in templates.iter().zip(lockfiles) {
        tracing::warn!(target: "waybill::scan_fs::package_db::templates", manifest = %manifest.display(), marker, "template manifest set aside: its names hold a template placeholder");
        out.push(TemplateManifest { file: rel(manifest), lockfiles: locks.iter().map(|l| rel(l)).collect(), marker });
    }
    out
}
