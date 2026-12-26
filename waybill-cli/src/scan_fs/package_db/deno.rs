//! Spec 2015 (#2075): Deno's `deno.json` / `deno.jsonc`, its import map, and
//! its `deno.lock`.
//!
//! A directory with a config is a Deno project. Its lock (`deno.lock` beside
//! it, or the file the config's `lock` names) gives JSR packages
//! (`pkg:jsr/%40scope/name@version`, the maintainer's decision, purl-spec
//! #457), npm packages and remote modules, with the lock's edges. The lock is
//! read by its shape, not its version number (`specs/2015-deno-reader/spec.md`
//! D1–D7): versions 3 and 4 nest everything under `packages` (one census file
//! of version 4 does), versions 4 and 5 use the top level, and version 2 has
//! only `remote`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use waybill_common::types::hash::ContentHash;
use waybill_common::types::purl::{encode_purl_segment, Purl};

use super::PackageDbEntry;
use crate::scan_fs::catalog::losses;
use crate::scan_fs::walk_registry::{globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext};

const CONFIG_NAMES: [&str; 2] = ["deno.json", "deno.jsonc"];
const LOCK_NAME: &str = "deno.lock";

/// C151 reasons for a config import the lock does not resolve (D5).
pub(crate) const REASON_NOT_IN_LOCK: &str = "declared in deno.json; not in deno.lock";
pub(crate) const REASON_NO_LOCK: &str = "declared in deno.json; no deno.lock";
pub(crate) const REASON_LOCK_UNREAD: &str = "declared in deno.json; deno.lock not read";

#[derive(Default, Debug)]
pub(crate) struct DenoPaths {
    files: Vec<PathBuf>,
}

fn on_deno_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else { return };
    if !CONFIG_NAMES.contains(&name) && name != LOCK_NAME {
        return;
    }
    if let Some(state) = ctx.state::<Mutex<DenoPaths>>(ReaderId::DENO) {
        state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files.push(path.to_path_buf());
    }
}

/// Spec 2015: this reader as a cataloger.
pub(crate) struct DenoCataloger;

impl crate::scan_fs::catalog::Cataloger for DenoCataloger {
    fn tags(&self) -> &'static [crate::scan_fs::catalog::Tag] {
        use crate::scan_fs::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("jsr"), Ecosystem("npm"), Ecosystem("generic"), Tier("design"), Tier("source"), Evidence("lockfile"), Evidence("manifest")]
    }

    fn id(&self) -> crate::scan_fs::catalog::CatalogerId {
        ReaderId::DENO
    }

    fn covers(&self) -> &'static [&'static str] {
        &["jsr", "npm", "generic"]
    }

    fn registration(
        &self,
        _ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<ReaderRegistration> {
        Ok(ReaderRegistration {
            reader_id: ReaderId::DENO,
            state: Some(Arc::new(Mutex::new(DenoPaths::default()))),
            patterns: globset_from_patterns(&["**/deno.json", "**/deno.jsonc", "**/deno.lock"])?,
            on_file: Some(on_deno_file),
            on_dir: None,
            descend_into: None,
        })
    }

    fn finalize(
        &self,
        ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<crate::scan_fs::catalog::CatalogOutput, crate::scan_fs::catalog::CatalogError> {
        let files = registration
            .state
            .as_ref()
            .and_then(|s| s.downcast_ref::<Mutex<DenoPaths>>())
            .map(|m| std::mem::take(&mut m.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files))
            .unwrap_or_default();
        Ok(crate::scan_fs::catalog::CatalogOutput::from_entries(read(ctx.root, files)))
    }
}

/// A config's fields this reader reads.
#[derive(Default)]
struct Config {
    name: Option<String>,
    version: Option<String>,
    imports: BTreeMap<String, String>,
    /// `None`: `deno.lock` beside the config. `Some(None)`: `"lock": false`.
    lock: Option<Option<PathBuf>>,
    members: Vec<PathBuf>,
}

fn read_config(path: &Path, root: &Path) -> Option<Config> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => {
            losses::unreadable(ReaderId::DENO, path);
            return None;
        }
    };
    // Deno accepts comments and trailing commas in either file name.
    let Ok(v) = serde_json::from_str::<Value>(&super::npm::jsonc::strip_comments(&text)) else {
        losses::unreadable(ReaderId::DENO, path);
        return None;
    };
    let dir = path.parent().unwrap_or(root);
    let mut c = Config {
        name: v.get("name").and_then(Value::as_str).map(str::to_string),
        version: v.get("version").and_then(Value::as_str).map(str::to_string),
        ..Config::default()
    };
    if let Some(map) = v.get("imports").and_then(Value::as_object) {
        c.imports.extend(map.iter().filter_map(|(k, s)| Some((k.clone(), s.as_str()?.to_string()))));
    }
    if let Some(file) = v.get("importMap").and_then(Value::as_str) {
        match inside(root, &dir.join(file)) {
            Some(map_path) => {
                let parsed = std::fs::read_to_string(&map_path).ok().and_then(|t| serde_json::from_str::<Value>(&super::npm::jsonc::strip_comments(&t)).ok());
                match parsed.as_ref().and_then(|m| m.get("imports")).and_then(Value::as_object) {
                    Some(map) => c.imports.extend(map.iter().filter_map(|(k, s)| Some((k.clone(), s.as_str()?.to_string())))),
                    None => losses::unreadable(ReaderId::DENO, &map_path),
                }
            }
            None => losses::form_not_read(ReaderId::DENO, &format!("importMap: {file}"), path),
        }
    }
    c.lock = match v.get("lock") {
        Some(Value::Bool(false)) => Some(None),
        Some(Value::String(p)) => Some(inside(root, &dir.join(p))),
        Some(Value::Object(o)) => o.get("path").and_then(Value::as_str).map(|p| inside(root, &dir.join(p))),
        _ => None,
    };
    let members = match v.get("workspace") {
        Some(Value::Array(a)) => a.clone(),
        Some(Value::Object(o)) => o.get("members").and_then(Value::as_array).cloned().unwrap_or_default(),
        _ => Vec::new(),
    };
    c.members = members.iter().filter_map(Value::as_str).filter_map(|m| inside(root, &dir.join(m))).collect();
    Some(c)
}

/// `path`, canonical, when it is inside the scan root; never a path outside it.
fn inside(root: &Path, path: &Path) -> Option<PathBuf> {
    let root = std::fs::canonicalize(root).ok()?;
    let p = std::fs::canonicalize(path).ok()?;
    p.starts_with(&root).then_some(p)
}

/// One package or module the lock names, before its edges are resolved.
struct Locked {
    entry: PackageDbEntry,
    /// Its dependencies as the lock writes them (specifiers or npm names).
    wants: Vec<String>,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Jsr,
    Npm,
    Remote,
}

/// A lock, read: its packages by package URL, and how its specifiers and
/// names resolve.
#[derive(Default)]
struct Lock {
    packages: Vec<Locked>,
    /// `jsr:…` / `npm:…` specifier → package URL.
    specifiers: BTreeMap<String, String>,
    /// npm name → its package URLs (one per version the lock holds).
    npm_by_name: BTreeMap<String, Vec<String>>,
    /// `name@version` (npm) → package URL.
    npm_by_key: BTreeMap<String, String>,
    /// The project's direct specifiers (`workspace.dependencies`).
    direct: Option<Vec<String>>,
    /// Members' direct specifiers, by member directory (relative, `/`).
    members: BTreeMap<String, Vec<String>>,
    /// The remote modules' package URLs.
    remote: Vec<String>,
}

fn split_at_version(key: &str) -> Option<(&str, &str)> {
    let at = key[1..].find('@')? + 1;
    let (name, version) = (&key[..at], &key[at + 1..]);
    (!name.is_empty() && !version.is_empty()).then_some((name, version))
}

fn jsr_purl(name: &str, version: &str) -> Option<Purl> {
    let (scope, pkg) = name.split_once('/')?;
    if !scope.starts_with('@') || scope.len() < 2 || pkg.is_empty() {
        return None;
    }
    // `@` written as `%40`, as npm's scopes are: `encode_purl_segment` only
    // encodes `+`, and a literal `@` would read as the version separator.
    let mut s = format!("pkg:jsr/%40{}/{}", encode_purl_segment(&scope[1..]), encode_purl_segment(pkg));
    if !version.is_empty() {
        s.push('@');
        s.push_str(&encode_purl_segment(version));
    }
    Purl::new(&s).ok()
}

fn entry(purl: Purl, name: &str, version: &str, lock: &Path) -> PackageDbEntry {
    PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: name.to_string(),
        version: version.to_string(),
        arch: None,
        source_path: lock.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: Vec::new(),
        lifecycle_scope: None,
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
        extra_annotations: BTreeMap::new(),
        binary_role: None,
    }
}

/// D6: a remote module's URL as `(name, version, base URL)`, for the hosts
/// this reader names; `None` for any other.
fn remote_module(url: &str) -> Option<(String, String, String)> {
    let rest = url.strip_prefix("https://deno.land/")?;
    let (prefix, tail) = if let Some(t) = rest.strip_prefix("x/") { ("x/", t) } else { ("", rest) };
    let segment = tail.split('/').next()?;
    let (name, version) = segment.split_once('@')?;
    if name.is_empty() || version.is_empty() || (prefix.is_empty() && name != "std") {
        return None;
    }
    Some((name.to_string(), version.to_string(), format!("https://deno.land/{prefix}{name}@{version}")))
}

/// The C341 group of an unnamed remote URL: its host and first path segment.
fn remote_group(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let mut parts = rest.splitn(3, '/');
    let host = parts.next().unwrap_or_default();
    match parts.next() {
        Some(first) if !first.is_empty() => format!("{host}/{first}"),
        _ => host.to_string(),
    }
}

fn read_lock(path: &Path) -> Option<Lock> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => {
            losses::unreadable(ReaderId::DENO, path);
            return None;
        }
    };
    let Ok(doc) = serde_json::from_str::<Value>(&text) else {
        losses::unreadable(ReaderId::DENO, path);
        return None;
    };
    let version = doc.get("version").and_then(Value::as_str).unwrap_or_default();
    if !matches!(version, "2" | "3" | "4" | "5") {
        losses::lost(ReaderId::DENO, path, losses::Lost::UnsupportedVersion);
        return None;
    }
    let mut lock = Lock::default();
    // D7: versions 3 and 4 may nest the packages; version 2 has none.
    let packages = doc.get("packages").unwrap_or(&doc);
    for (key, e) in packages.get("jsr").and_then(Value::as_object).into_iter().flatten() {
        let Some((name, ver)) = split_at_version(key) else {
            losses::unnamed(ReaderId::DENO, key, path);
            continue;
        };
        let Some(purl) = jsr_purl(name, ver) else {
            losses::unnamed(ReaderId::DENO, key, path);
            continue;
        };
        let mut en = entry(purl, name, ver, path);
        if let Some(h) = e.get("integrity").and_then(Value::as_str).and_then(|h| ContentHash::sha256(h).ok()) {
            en.hashes.push(h);
        }
        let wants = e.get("dependencies").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        lock.specifiers.insert(format!("jsr:{key}"), en.purl.as_str().to_string());
        lock.packages.push(Locked { entry: en, wants, kind: Kind::Jsr });
    }
    for (key, e) in packages.get("npm").and_then(Value::as_object).into_iter().flatten() {
        // A peer suffix (`_react@18.2.0`) is not part of the identity.
        let Some((name, raw)) = split_at_version(key) else {
            losses::unnamed(ReaderId::DENO, key, path);
            continue;
        };
        let ver = raw.split('_').next().unwrap_or(raw);
        let Some(purl) = super::npm::build_npm_purl(name, ver) else {
            losses::unnamed(ReaderId::DENO, key, path);
            continue;
        };
        let mut en = entry(purl, name, ver, path);
        if let Some(h) = e.get("integrity").and_then(Value::as_str).and_then(super::npm::NpmIntegrity::parse).and_then(|i| i.to_content_hash()) {
            en.hashes.push(h);
        }
        // Versions 4 and 5 list names; versions 3 (and nested 4) map a name to `name@version`.
        let wants = match e.get("dependencies") {
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(|d| format!("npm-dep:{d}")).collect(),
            Some(Value::Object(o)) => o.values().filter_map(Value::as_str).map(|d| format!("npm-dep:{d}")).collect(),
            _ => Vec::new(),
        };
        let p = en.purl.as_str().to_string();
        lock.npm_by_name.entry(name.to_string()).or_default().push(p.clone());
        lock.npm_by_key.insert(key.clone(), p.clone());
        lock.npm_by_key.insert(format!("{name}@{ver}"), p.clone());
        lock.specifiers.insert(format!("npm:{key}"), p);
        lock.packages.push(Locked { entry: en, wants, kind: Kind::Npm });
    }
    // Specifiers: `jsr:@a/b@^1` → `1.2.0` (version 5) or `jsr:@a/b@1.2.0` (3, 4).
    for (spec, to) in packages.get("specifiers").and_then(Value::as_object).into_iter().flatten() {
        let Some(to) = to.as_str() else { continue };
        let Some((kind, rest)) = spec.split_once(':') else { continue };
        let target = if to.starts_with("jsr:") || to.starts_with("npm:") {
            to.to_string()
        } else {
            let name = split_at_version(rest).map_or(rest, |(n, _)| n);
            format!("{kind}:{name}@{to}")
        };
        if let Some(p) = lock.specifiers.get(&target).cloned() {
            lock.specifiers.insert(spec.clone(), p);
        }
    }
    // D6: remote modules, one per module version; other hosts recorded.
    let mut modules: BTreeMap<String, (String, String, String)> = BTreeMap::new();
    let mut unnamed: BTreeSet<String> = BTreeSet::new();
    for url in doc.get("remote").and_then(Value::as_object).into_iter().flatten().map(|(u, _)| u) {
        match remote_module(url) {
            Some((name, ver, base)) => {
                modules.insert(base.clone(), (name, ver, base));
            }
            None => {
                unnamed.insert(remote_group(url));
            }
        }
    }
    for group in unnamed {
        losses::form_not_read(ReaderId::DENO, &group, path);
    }
    for (_, (name, ver, base)) in modules {
        let s = format!("pkg:generic/{}@{}?download_url={}", encode_purl_segment(&name), encode_purl_segment(&ver), encode_purl_segment(&base));
        let Ok(purl) = Purl::new(&s) else {
            losses::unnamed(ReaderId::DENO, &base, path);
            continue;
        };
        let mut en = entry(purl, &name, &ver, path);
        // The lock names the module's files, not what the module depends on.
        crate::scan_fs::package_db::DependenciesUnread::List.mark(&mut en.extra_annotations);
        lock.remote.push(en.purl.as_str().to_string());
        lock.packages.push(Locked { entry: en, wants: Vec::new(), kind: Kind::Remote });
    }
    let ws = doc.get("workspace");
    lock.direct = ws.and_then(|w| w.get("dependencies")).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect());
    for (dir, m) in ws.and_then(|w| w.get("members")).and_then(Value::as_object).into_iter().flatten() {
        let deps = m.get("dependencies").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        lock.members.insert(dir.trim_start_matches("./").trim_end_matches('/').to_string(), deps);
    }
    Some(lock)
}

impl Lock {
    /// A dependency as the lock writes it, as a package URL.
    fn resolve(&self, want: &str) -> Option<String> {
        if let Some(npm) = want.strip_prefix("npm-dep:") {
            if let Some(p) = self.npm_by_key.get(npm) {
                return Some(p.clone());
            }
            // A bare name resolves only when the lock holds one version of it.
            return match self.npm_by_name.get(npm).map(Vec::as_slice) {
                Some([only]) => Some(only.clone()),
                _ => None,
            };
        }
        self.specifiers.get(want).cloned()
    }

    /// The packages' entries with their edges; an entry with a dependency the
    /// lock does not resolve keeps its list claimed unread.
    fn entries(mut self) -> Vec<PackageDbEntry> {
        let packages = std::mem::take(&mut self.packages);
        let mut out = Vec::new();
        for Locked { mut entry, wants, kind } in packages {
            let mut unresolved = false;
            for w in &wants {
                match self.resolve(w) {
                    Some(p) if !entry.depends.contains(&p) && p != entry.purl.as_str() => entry.depends.push(p),
                    Some(_) => {}
                    None => unresolved = true,
                }
            }
            if unresolved && kind != Kind::Remote {
                crate::scan_fs::package_db::DependenciesUnread::List.mark(&mut entry.extra_annotations);
            }
            out.push(entry);
        }
        out
    }
}

/// The project node: a named config's main module, or a synthesized
/// `pkg:generic/<directory>` workspace root (D2), so a project without a name
/// still reaches the subject in a tree that holds other projects.
fn project_entry(c: &Config, config: &Path, dir: &Path, root: &Path) -> Option<PackageDbEntry> {
    if let Some(name) = c.name.as_deref() {
        let version = c.version.as_deref().unwrap_or("0.0.0-unknown");
        let purl = jsr_purl(name, version)?;
        let mut e = entry(purl, name, version, config);
        e.source_path = format!("path+file://{}", dir.display());
        e.extra_annotations.insert("waybill:component-role".to_string(), Value::String("main-module".to_string()));
        return Some(e);
    }
    let label = if std::fs::canonicalize(dir).ok() == std::fs::canonicalize(root).ok() {
        dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "deno-project".to_string())
    } else {
        dir.strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| "deno-project".to_string())
    };
    super::workspace::synthesize_workspace_root(&label, config)
}

/// D5: the design-tier declaration of an import the lock does not resolve.
fn declaration(spec: &str, config: &Path, reason: &str) -> Option<PackageDbEntry> {
    let (kind, rest) = spec.split_once(':')?;
    let (name, range) = match split_at_version(rest) {
        Some((n, r)) => (n, r),
        None => (rest, ""),
    };
    let purl = match kind {
        "jsr" => jsr_purl(name, "")?,
        "npm" => super::npm::build_npm_purl(name, "")?,
        _ => return None,
    };
    let mut e = entry(purl, name, "", config);
    e.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Design);
    if !range.is_empty() {
        e.requirement_ranges = vec![range.to_string()];
    }
    e.extra_annotations.insert("waybill:unresolved-reason".to_string(), Value::String(reason.to_string()));
    Some(e)
}

/// Every Deno project and lock the walker found.
fn read(root: &Path, mut files: Vec<PathBuf>) -> Vec<PackageDbEntry> {
    files.sort();
    files.dedup();
    let mut configs: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    let mut locks: BTreeSet<PathBuf> = BTreeSet::new();
    for f in &files {
        let Some(dir) = f.parent().and_then(|d| inside(root, d)) else { continue };
        match f.file_name().and_then(|n| n.to_str()) {
            // `deno.json` wins over `deno.jsonc` in one directory, as Deno's does.
            Some("deno.json") => {
                configs.insert(dir, f.clone());
            }
            Some("deno.jsonc") => {
                configs.entry(dir).or_insert_with(|| f.clone());
            }
            Some(LOCK_NAME) => {
                if let Some(l) = inside(root, f) {
                    locks.insert(l);
                }
            }
            _ => {}
        }
    }
    let parsed: BTreeMap<PathBuf, Config> =
        configs.iter().filter_map(|(dir, path)| Some((dir.clone(), read_config(path, root)?))).collect();
    // A member reads its workspace's lock.
    let mut member_of: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    for (dir, c) in &parsed {
        for m in &c.members {
            member_of.insert(m.clone(), dir.clone());
        }
    }
    let lock_of = |dir: &Path| -> Option<PathBuf> {
        match parsed.get(dir).and_then(|c| c.lock.clone()) {
            Some(explicit) => explicit,
            None => {
                let beside = dir.join(LOCK_NAME);
                locks.contains(&beside).then_some(beside)
            }
        }
    };
    let mut read_locks: BTreeMap<PathBuf, Option<Lock>> = BTreeMap::new();
    let mut out = Vec::new();
    let mut used: BTreeSet<PathBuf> = BTreeSet::new();
    let mut projects: Vec<(PathBuf, PackageDbEntry)> = Vec::new();
    // `"lock": false`: the `deno.lock` beside the config is not its lock, and
    // is not read as a lock of its own either.
    for (dir, c) in &parsed {
        if matches!(c.lock, Some(None)) {
            used.insert(dir.join(LOCK_NAME));
        }
    }
    for (dir, c) in &parsed {
        let workspace = member_of.get(dir);
        let lock_path = match workspace {
            Some(ws) => lock_of(ws),
            None => lock_of(dir),
        };
        if let Some(l) = &lock_path {
            used.insert(l.clone());
            read_locks.entry(l.clone()).or_insert_with(|| read_lock(l));
        }
        let lock = lock_path.as_ref().and_then(|l| read_locks.get(l)).and_then(Option::as_ref);
        let Some(mut project) = project_entry(c, &configs[dir], dir, root) else { continue };
        let direct: Vec<String> = match (lock, workspace) {
            (Some(l), Some(ws)) => {
                let rel = dir.strip_prefix(ws).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
                l.members.get(&rel).cloned().unwrap_or_default()
            }
            (Some(l), None) => l.direct.clone().unwrap_or_else(|| c.imports.values().cloned().collect()),
            (None, _) => Vec::new(),
        };
        for spec in &direct {
            if let Some(p) = lock.and_then(|l| l.resolve(spec)) {
                if !project.depends.contains(&p) {
                    project.depends.push(p);
                }
            }
        }
        if let Some(l) = lock.filter(|_| workspace.is_none()) {
            for p in &l.remote {
                if !project.depends.contains(p) {
                    project.depends.push(p.clone());
                }
            }
        }
        // D5: imports the lock does not resolve, or every import with no lock.
        let reason = match (lock, &lock_path) {
            (Some(_), _) => REASON_NOT_IN_LOCK,
            (None, Some(_)) => REASON_LOCK_UNREAD,
            (None, None) => REASON_NO_LOCK,
        };
        for spec in c.imports.values().filter(|s| s.starts_with("jsr:") || s.starts_with("npm:")) {
            if lock.and_then(|l| l.resolve(spec)).is_none() {
                if let Some(d) = declaration(spec, &configs[dir], reason) {
                    if !project.depends.contains(&d.purl.as_str().to_string()) {
                        project.depends.push(d.purl.as_str().to_string());
                    }
                    out.push(d);
                }
            }
        }
        projects.push((dir.clone(), project));
    }
    // A workspace's project depends on its members' projects.
    let purl_of: BTreeMap<PathBuf, String> = projects.iter().map(|(d, p)| (d.clone(), p.purl.as_str().to_string())).collect();
    for (dir, project) in &mut projects {
        if let Some(c) = parsed.get(dir) {
            for m in &c.members {
                if let Some(p) = purl_of.get(m) {
                    if !project.depends.contains(p) {
                        project.depends.push(p.clone());
                    }
                }
            }
        }
    }
    // A lock no config claims is its directory's (D1).
    for l in &locks {
        if used.contains(l) {
            continue;
        }
        let dir = l.parent().unwrap_or(root).to_path_buf();
        if let Some(lock) = read_lock(l) {
            if let Some(mut project) = project_entry(&Config::default(), l, &dir, root) {
                for spec in lock.direct.clone().unwrap_or_default() {
                    if let Some(p) = lock.resolve(&spec) {
                        project.depends.push(p);
                    }
                }
                project.depends.extend(lock.remote.iter().cloned());
                projects.push((dir, project));
            }
            out.extend(lock.entries());
        }
    }
    for (_, lock) in read_locks.into_iter() {
        if let Some(lock) = lock {
            out.extend(lock.entries());
        }
    }
    out.extend(projects.into_iter().map(|(_, p)| p));
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn keys_split_at_the_version() {
        assert_eq!(split_at_version("@waybill-fixture/a@1.2.0"), Some(("@waybill-fixture/a", "1.2.0")));
        assert_eq!(split_at_version("waybill-fixture-n@2.0.0_peer@1.0.0"), Some(("waybill-fixture-n", "2.0.0_peer@1.0.0")));
        assert_eq!(split_at_version("noversion"), None);
    }

    #[test]
    fn jsr_names_are_scoped() {
        assert_eq!(jsr_purl("@waybill-fixture/a", "1.2.0").unwrap().as_str(), "pkg:jsr/%40waybill-fixture/a@1.2.0");
        assert!(jsr_purl("unscoped", "1.0.0").is_none());
    }

    #[test]
    fn remote_modules_are_named_by_deno_land_paths() {
        assert_eq!(remote_module("https://deno.land/std@0.200.0/path/mod.ts").unwrap().2, "https://deno.land/std@0.200.0");
        assert_eq!(remote_module("https://deno.land/x/waybill_fixture_x@v1.4.0/mod.ts").unwrap().0, "waybill_fixture_x");
        assert!(remote_module("https://deno.land/other@1.0.0/a.ts").is_none());
        assert!(remote_module("https://esm.sh/waybill-fixture-e@3.0.0/index.js").is_none());
        assert_eq!(remote_group("https://esm.sh/waybill-fixture-e@3.0.0/index.js"), "esm.sh/waybill-fixture-e@3.0.0");
    }
}
