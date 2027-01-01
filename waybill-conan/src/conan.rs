//! Conan recipe reader (milestone 102 US3).
//!
//! Parses `conanfile.txt` (INI-style sections) and `conanfile.py` (Python
//! recipe — heuristic regex over literal `requires = [...]` and
//! `tool_requires = [...]` assignments). Each `<name>/<version>` token
//! becomes one `pkg:conan/<name>@<version>` component. `[tool_requires]`
//! / `tool_requires =` entries get `LifecycleScope::Build` per
//! Constitution Principle V (standards-native scope mapping). Per spec
//! FR-008 + FR-009 + Contract 8.
//!
//! Parse failures emit `tracing::warn!` and return zero components per
//! FR-015. Cross-platform (no `#[cfg(unix)]` per FR-013).
//!
//! No new Cargo deps — uses workspace `regex` + std.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use waybill_common::resolution::LifecycleScope;
use waybill_common::types::purl::{encode_purl_segment, Purl};
use regex::Regex;

use waybill_catalog::entry::PackageDbEntry;

// Milestone 664 US2 T054: shared-walker marker-detect registration.
use waybill_catalog::walk_registry::{
    globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext,
};

const CONANFILE_TXT: &str = "conanfile.txt";
const CONANFILE_PY: &str = "conanfile.py";
/// Spec 1981 (#2047): the lock a `conan lock create` writes beside the recipe.
const CONAN_LOCK: &str = "conan.lock";
/// C151 reason for a recipe declaration no lock pins (design tier).
const UNPINNED_REASON: &str = "declared in conanfile; no conan.lock pins it";

/// Milestone 664 US2 T054: marker-detect state, recording every
/// `conanfile.txt` / `conanfile.py` the shared walker dispatched. Until
/// #1521 only the flag was kept and only the scan root's files were read.
#[derive(Default, Debug)]
pub struct ConanMarkerState {
    pub seen: bool,
    pub paths: BTreeSet<PathBuf>,
}

fn on_conan_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return;
    };
    if name != CONANFILE_TXT && name != CONANFILE_PY && name != CONAN_LOCK {
        return;
    }
    let Some(state) = ctx.state::<Mutex<ConanMarkerState>>(ReaderId::CONAN) else {
        return;
    };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.seen = true;
    guard.paths.insert(path.to_path_buf());
}

/// Spec 1689: this reader as a cataloger. The one way it is run.
pub struct ConanCataloger;

impl waybill_catalog::catalog::Cataloger for ConanCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("conan"), Tier("design"), Tier("source"), Evidence("lockfile"), Evidence("manifest")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        waybill_catalog::walk_registry::ReaderId::CONAN
    }

    fn covers(&self) -> &'static [&'static str] {
        &["conan"]
    }

    fn registration(
        &self,
        _ctx: &waybill_catalog::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<waybill_catalog::walk_registry::ReaderRegistration> {
        registration()
    }

    fn finalize(
        &self,
        ctx: &waybill_catalog::catalog::CatalogContext<'_>,
        registration: &waybill_catalog::walk_registry::ReaderRegistration,
    ) -> Result<waybill_catalog::catalog::CatalogOutput, waybill_catalog::catalog::CatalogError> {
        let (entries, unread) = finalize(extract_marker(registration), ctx.root);
        let output = waybill_catalog::catalog::CatalogOutput::from_entries(entries);
        Ok(if unread.is_empty() {
            output
        } else {
            output.with_fact(&waybill_catalog::identity_records::UNNAMED_DECLARATIONS, unread)
        })
    }
}

fn registration() -> anyhow::Result<ReaderRegistration> {
    let patterns = globset_from_patterns(&["**/conanfile.txt", "**/conanfile.py", "**/conan.lock"])?;
    Ok(ReaderRegistration {
        reader_id: ReaderId::CONAN,
        state: Some(Arc::new(Mutex::new(ConanMarkerState::default()))),
        patterns,
        on_file: Some(on_conan_file),
        on_dir: None,
        descend_into: None,
    })
}

fn extract_marker(registration: &ReaderRegistration) -> ConanMarkerState {
    let Some(state_arc) = registration.state.as_ref() else {
        return ConanMarkerState::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<ConanMarkerState>>() else {
        return ConanMarkerState::default();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    std::mem::take(&mut *guard)
}

/// Post-walker entry — gates the O(1) fixed-root read on marker
/// presence + defensive fs-existence fallback (preserves FR-006
/// byte-identity when the walker missed the marker via exclusion or
/// symlink resolution).
fn finalize(
    marker: ConanMarkerState,
    scan_root: &Path,
) -> (Vec<PackageDbEntry>, Vec<waybill_catalog::identity_records::UnnamedDeclaration>) {
    let mut paths = marker.paths;
    paths.extend(root_conanfiles(scan_root));
    read_project_dirs(paths, scan_root)
}

fn root_conanfiles(scan_root: &Path) -> Vec<PathBuf> {
    [CONANFILE_TXT, CONANFILE_PY, CONAN_LOCK]
        .iter()
        .map(|n| scan_root.join(n))
        .filter(|p| p.is_file())
        .collect()
}

/// Spec 1981 (#2047, FR-004–FR-008): read each directory's recipes and its
/// `conan.lock` together.
///
/// - A lock (format `0.5`) gives each package it names: its locked version,
///   its recipe revision as the purl's `rrev` qualifier (plus `user` and
///   `channel`), source tier. A recipe entry for the same name merges into
///   it, so the component cites both files.
/// - A recipe entry no lock pins is design tier, versionless when its version
///   is a range (`[>=1.2 <2]`), with the range recorded; its ecosystem's
///   transitive packages are unknown, which graph completeness then says.
/// - A lock in another format is not read: it becomes a C341 record and one
///   unread conan declaration, and the recipe is read alone.
fn read_project_dirs(
    paths: impl IntoIterator<Item = PathBuf>,
    scan_root: &Path,
) -> (Vec<PackageDbEntry>, Vec<waybill_catalog::identity_records::UnnamedDeclaration>) {
    let unique: BTreeSet<PathBuf> = paths
        .into_iter()
        .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
        .collect();
    let mut dirs: std::collections::BTreeMap<PathBuf, (Vec<PathBuf>, Option<PathBuf>)> = Default::default();
    for path in unique {
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let slot = dirs.entry(dir).or_default();
        if path.file_name().and_then(|s| s.to_str()) == Some(CONAN_LOCK) {
            slot.1 = Some(path);
        } else {
            slot.0.push(path);
        }
    }
    let root = scan_root.canonicalize().unwrap_or_else(|_| scan_root.to_path_buf());
    let mut entries = Vec::new();
    let mut unread = Vec::new();
    for (_dir, (recipes, lock)) in dirs {
        let recipe_entries = read_conanfiles(recipes);
        let locked = match lock.as_deref().map(|l| (l, read_lock(l))) {
            Some((_, Lock::Read(refs))) => Some((lock.clone().unwrap_or_default(), refs)),
            Some((path, Lock::Unread(what))) => {
                tracing::warn!(target: "waybill::scan_fs::package_db::conan", path = %path.display(), %what, "conan: lock not read; reading the recipe alone");
                unread.push(waybill_catalog::identity_records::UnnamedDeclaration {
                    file: waybill_catalog::root_path::portable_relative(path, &root),
                    declaration: format!("conan.lock {what}"),
                    reason: waybill_catalog::identity_records::UnnamedReason::ConanLockUnsupported,
                });
                None
            }
            None => None,
        };
        let Some((lock_path, refs)) = locked else {
            entries.extend(recipe_entries.into_iter().map(unpinned));
            continue;
        };
        let lock_source = lock_path.to_string_lossy().to_string();
        let mut from_lock: Vec<PackageDbEntry> =
            refs.into_iter().filter_map(|(r, scope)| lock_entry(&r, &lock_source, scope)).collect();
        // Spec 1986 (research R2): Conan 2's `conan.lock` lists references,
        // not what each depends on.
        for e in &mut from_lock {
            waybill_catalog::entry::DependenciesUnread::List.mark(&mut e.extra_annotations);
        }
        for recipe in recipe_entries {
            match from_lock.iter_mut().find(|e| e.name == recipe.name) {
                Some(e) => {
                    if !e.extra_source_paths.contains(&recipe.source_path) {
                        e.extra_source_paths.push(recipe.source_path.clone());
                    }
                    // The recipe's own scope (test, optional) is the finer one.
                    if recipe.lifecycle_scope.is_some() {
                        e.lifecycle_scope = recipe.lifecycle_scope;
                    }
                }
                None => {
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::conan",
                        name = %recipe.name,
                        lock = %lock_source,
                        "conan: a recipe requirement is absent from conan.lock (stale lock); kept as the recipe declares it"
                    );
                    entries.push(unpinned(recipe));
                }
            }
        }
        entries.extend(from_lock);
    }
    (entries, unread)
}

/// Spec 1981: a recipe declaration no lock pins — design tier; a range is
/// a range (FR-006), never a version or part of the purl.
fn unpinned(mut e: PackageDbEntry) -> PackageDbEntry {
    if e.version.starts_with('[') {
        e.requirement_ranges = vec![std::mem::take(&mut e.version)];
        if let Ok(purl) = Purl::from_parts("conan", &e.name, None, &[]) {
            e.purl = purl;
        }
    }
    e.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Design);
    e.extra_annotations.insert(
        "waybill:unresolved-reason".to_string(),
        serde_json::Value::String(UNPINNED_REASON.to_string()),
    );
    e
}

/// One `conan.lock` reference: `name/version[@user/channel][#rrev[%time]]`.
#[derive(Debug, PartialEq, Eq)]
struct LockRef {
    name: String,
    version: String,
    user: Option<String>,
    channel: Option<String>,
    rrev: Option<String>,
}

fn parse_lock_ref(s: &str) -> Option<LockRef> {
    let (head, rrev) = match s.split_once('#') {
        Some((h, r)) => (h, r.split('%').next().filter(|r| !r.is_empty()).map(str::to_string)),
        None => (s, None),
    };
    let (name_version, user_channel) = match head.split_once('@') {
        Some((a, b)) => (a, Some(b)),
        None => (head, None),
    };
    let (name, version) = name_version.split_once('/')?;
    if name.is_empty() || version.is_empty() {
        return None;
    }
    let (user, channel) = match user_channel.and_then(|uc| uc.split_once('/')) {
        Some((u, c)) => (Some(u.to_string()), Some(c.to_string())),
        None => (None, None),
    };
    Some(LockRef { name: name.to_string(), version: version.to_string(), user, channel, rrev })
}

enum Lock {
    /// Each reference, with the scope its section gives.
    Read(Vec<(LockRef, Option<LifecycleScope>)>),
    /// Not read, and why (`version 0.4`, `not JSON`).
    Unread(String),
}

/// Read a Conan 2 lock (`"version": "0.5"`). Other formats are not read
/// (FR-004a, clarify Q5).
fn read_lock(path: &Path) -> Lock {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => return Lock::Unread(format!("unreadable: {e}")),
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Lock::Unread("not JSON".to_string());
    };
    match v["version"].as_str() {
        Some("0.5") => {}
        other => return Lock::Unread(format!("version {}", other.unwrap_or("absent"))),
    }
    let mut refs = Vec::new();
    for (section, scope) in [
        ("requires", None),
        ("build_requires", Some(LifecycleScope::Build)),
        ("python_requires", Some(LifecycleScope::Build)),
    ] {
        for s in v[section].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
            if let Some(r) = parse_lock_ref(s) {
                refs.push((r, scope));
            }
        }
    }
    Lock::Read(refs)
}

/// A locked package: its locked version, `rrev` (and `user`/`channel`) as
/// purl qualifiers per purl-spec's conan type, source tier.
fn lock_entry(r: &LockRef, source_path: &str, scope: Option<LifecycleScope>) -> Option<PackageDbEntry> {
    let mut qualifiers: Vec<(&str, &str)> = Vec::new();
    if let Some(rrev) = &r.rrev {
        qualifiers.push(("rrev", rrev));
    }
    if let (Some(u), Some(c)) = (&r.user, &r.channel) {
        qualifiers.push(("user", u));
        qualifiers.push(("channel", c));
    }
    let purl = Purl::from_parts("conan", &r.name, Some(&r.version), &qualifiers).ok()?;
    let mut e = parse_dep_token(&format!("{}/{}", r.name, r.version), source_path, scope)?;
    e.purl = purl;
    Some(e)
}

/// Read each conanfile once, in path order. Paths are canonicalized so a
/// root file reached both by the walker and by the root fallback is read
/// once.
fn read_conanfiles(paths: impl IntoIterator<Item = PathBuf>) -> Vec<PackageDbEntry> {
    let unique: BTreeSet<PathBuf> = paths
        .into_iter()
        .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
        .collect();
    let mut entries = Vec::new();
    for path in unique {
        match path.file_name().and_then(|s| s.to_str()) {
            Some(CONANFILE_TXT) => entries.extend(parse_conanfile_txt(&path)),
            Some(CONANFILE_PY) => entries.extend(parse_conanfile_py(&path)),
            _ => {}
        }
    }
    entries
}

/// Read only the scan root's conanfile.txt and conanfile.py (test helper;
/// a scan reads every conanfile the walker dispatched, via `finalize`).
/// `[tool_requires]` lines (txt) and `tool_requires =` (py) emit with
/// `LifecycleScope::Build` per FR-008.
#[cfg(test)]
pub fn read(scan_root: &Path) -> Vec<PackageDbEntry> {
    read_conanfiles(root_conanfiles(scan_root))
}

/// Parse a conanfile.txt — INI-style section headers (`[requires]`,
/// `[tool_requires]`, `[options]`, …) with `<name>/<version>` lines
/// inside each section. Comments (`#`) and blank lines are skipped.
fn parse_conanfile_txt(path: &Path) -> Vec<PackageDbEntry> {
    let content = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!(
                target: "waybill::scan_fs::package_db::conan",
                path = %path.display(),
                error = %e,
                "failed to read conanfile.txt (FR-015)"
            );
            return Vec::new();
        }
    };
    let source_path = path.to_string_lossy().to_string();
    let mut entries = Vec::new();
    let mut current_section: Section = Section::Other;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(header) = trimmed
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
        {
            current_section = match header.trim() {
                "requires" => Section::Requires,
                "tool_requires" | "build_requires" => Section::ToolRequires,
                "test_requires" => Section::TestRequires,
                _ => Section::Other,
            };
            continue;
        }
        let scope = match current_section {
            Section::Requires => None,
            Section::ToolRequires => Some(LifecycleScope::Build),
            Section::TestRequires => Some(LifecycleScope::Test),
            Section::Other => continue,
        };
        // Strip inline `# comment` if present.
        let token = trimmed.split('#').next().unwrap_or("").trim();
        if let Some(entry) = parse_dep_token(token, &source_path, scope) {
            entries.push(entry);
        }
    }
    entries
}

#[derive(Copy, Clone)]
enum Section {
    Requires,
    ToolRequires,
    /// Spec 1984 (#2090): `[test_requires]`, test scope.
    TestRequires,
    Other,
}

/// Spec 1984 (#2090): the quoted elements of a Python list literal whose
/// opening `[` came just before `rest`, read to the `]` that closes it
/// outside quotes. Each element is returned whole, spaces and brackets
/// included.
fn list_elements(rest: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut quote: Option<char> = None;
    let mut current = String::new();
    for ch in rest.chars() {
        match quote {
            Some(q) if ch == q => {
                out.push(std::mem::take(&mut current));
                quote = None;
            }
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == ']' => break,
            None => {}
        }
    }
    out
}

/// Parse a conanfile.py — best-effort regex over LITERAL list
/// assignments. Non-literal cases (`requires = base + ["zlib/1.2.13"]`)
/// are documented out-of-scope per SC-005's 80% heuristic ceiling.
fn parse_conanfile_py(path: &Path) -> Vec<PackageDbEntry> {
    let content = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!(
                target: "waybill::scan_fs::package_db::conan",
                path = %path.display(),
                error = %e,
                "failed to read conanfile.py (FR-015)"
            );
            return Vec::new();
        }
    };
    let source_path = path.to_string_lossy().to_string();
    let mut entries = Vec::new();

    // A `requires`, `tool_requires`, `build_requires` or `test_requires`
    // literal-list assignment. Spec 1984 (#2090): the list is read to the
    // `]` that closes it outside quotes, so a range's own `]`
    // (`"r/[>=1.0 <2]"`) no longer ends it, and each quoted element is one
    // requirement, spaces included (`list_elements`). `test_requires` is test
    // scope; it was not read at all.
    let assign_re = match Regex::new(
        r"(?m)^\s*(requires|tool_requires|build_requires|test_requires)\s*=\s*\[",
    ) {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!(target: "waybill::scan_fs::package_db::conan", error = %e, "failed to compile conanfile.py regex");
            return Vec::new();
        }
    };

    for cap in assign_re.captures_iter(&content) {
        let kind = cap.get(1).map(|m| m.as_str()).unwrap_or_default();
        let rest = cap.get(0).map(|m| &content[m.end()..]).unwrap_or_default();
        let scope = match kind {
            "tool_requires" | "build_requires" => Some(LifecycleScope::Build),
            "test_requires" => Some(LifecycleScope::Test),
            _ => None,
        };
        for element in list_elements(rest) {
            if element.contains('/') {
                if let Some(entry) = parse_dep_token(element.trim(), &source_path, scope) {
                    entries.push(entry);
                }
            }
        }
    }
    entries.extend(parse_requires_method_calls(&content, &source_path));
    entries
}

/// #1521: the Conan 2 method form, `self.requires("name/version")` and its
/// `tool_requires` / `build_requires` / `test_requires` siblings, with a
/// literal first argument. An f-string or variable argument is skipped.
/// A runtime `requires` nested under a conditional or loop depends on
/// options, so it is marked optional (C122 `conan-conditional-requires`).
fn parse_requires_method_calls(content: &str, source_path: &str) -> Vec<PackageDbEntry> {
    static RE: std::sync::OnceLock<Option<Regex>> = std::sync::OnceLock::new();
    let Some(re) = RE
        .get_or_init(|| {
            Regex::new(r#"^(\s*)self\.(requires|tool_requires|build_requires|test_requires)\(\s*["']([^"']+)["']"#).ok()
        })
        .as_ref()
    else {
        return Vec::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(c) = re.captures(line) else {
            continue;
        };
        let conditional = c[2] == *"requires" && under_conditional(&lines, i, c[1].len());
        let scope = match &c[2] {
            "tool_requires" | "build_requires" => Some(LifecycleScope::Build),
            "test_requires" => Some(LifecycleScope::Test),
            _ if conditional => Some(LifecycleScope::Optional),
            _ => None,
        };
        if let Some(mut entry) = parse_dep_token(&c[3], source_path, scope) {
            if conditional {
                entry.extra_annotations.insert(
                    "waybill:optional-derivation".to_string(),
                    serde_json::json!("conan-conditional-requires"),
                );
            }
            out.push(entry);
        }
    }
    out
}

/// Whether the line at `idx`, indented `indent` columns, sits inside an
/// `if` / `elif` / `else` / `for` / `while` block rather than directly in
/// its method body: the nearest less-indented line above opens the block.
fn under_conditional(lines: &[&str], idx: usize, indent: usize) -> bool {
    for line in lines[..idx].iter().rev() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if line.len() - trimmed.len() < indent {
            return ["if ", "elif ", "else", "for ", "while "]
                .iter()
                .any(|k| trimmed.starts_with(k));
        }
    }
    false
}

/// Parse a `<name>/<version>` Conan dep token into a `PackageDbEntry`.
/// Returns None on malformed tokens (no `/`, empty halves).
fn parse_dep_token(
    token: &str,
    source_path: &str,
    scope: Option<LifecycleScope>,
) -> Option<PackageDbEntry> {
    let token = token.trim();
    // Conan supports `name/version@user/channel` and `name/version` —
    // strip the optional `@user/channel` suffix.
    let core = token.split('@').next()?;
    let mut parts = core.splitn(2, '/');
    let name = parts.next()?.trim();
    let version = parts.next()?.trim();
    if name.is_empty() || version.is_empty() {
        return None;
    }
    let purl = Purl::new(&format!(
        "pkg:conan/{}@{}",
        encode_purl_segment(name),
        encode_purl_segment(version)
    ))
    .ok()?;
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: name.to_string(),
        version: version.to_string(),
        arch: None,
        source_path: source_path.to_string(),
        depends: Vec::new(),
        maintainer: None,
        licenses: Vec::new(),
        lifecycle_scope: scope,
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
        extra_annotations: {
            // C/C++ provenance: explicit source-mechanism annotation
            // (closed-enum value `conan-recipe`). See cmake.rs for
            // the full rationale + enum docs.
            let mut a: std::collections::BTreeMap<String, serde_json::Value> =
                Default::default();
            waybill_common::types::vocab::set_source_mechanism(&mut a, waybill_common::types::vocab::SourceMechanism::ConanRecipe);
            a
        },
        binary_role: None,
    })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// Spec 1984 (#2090, A8): a list's quoted elements, whole.
    #[test]
    fn spec1984_list_elements() {
        assert_eq!(
            list_elements(r#""a/1.0.0", "r/[>=1.0 <2]"]\nother = ["x/1"]"#),
            ["a/1.0.0", "r/[>=1.0 <2]"]
        );
        assert_eq!(list_elements("'a/1.0', 'b/[~2]' ]"), ["a/1.0", "b/[~2]"]);
        assert_eq!(list_elements(r#"
            "a/1.0.0",
            "t/[>1 <3]",
        ]"#), ["a/1.0.0", "t/[>1 <3]"]);
    }

    #[test]
    fn empty_when_no_files() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(read(tmp.path()).is_empty());
    }

    #[test]
    fn conanfile_txt_requires_emits_runtime_scope() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("conanfile.txt"),
            "[requires]\nzlib/1.2.13\nopenssl/3.0.0\n",
        )
        .unwrap();
        let entries = read(tmp.path());
        assert_eq!(entries.len(), 2);
        assert!(entries
            .iter()
            .any(|e| e.purl.as_str() == "pkg:conan/zlib@1.2.13"
                && e.lifecycle_scope.is_none()));
        assert!(entries
            .iter()
            .any(|e| e.purl.as_str() == "pkg:conan/openssl@3.0.0"
                && e.lifecycle_scope.is_none()));
    }

    #[test]
    fn conanfile_txt_tool_requires_emits_build_scope() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("conanfile.txt"),
            "[tool_requires]\ncmake/3.27.0\n",
        )
        .unwrap();
        let entries = read(tmp.path());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].purl.as_str(), "pkg:conan/cmake@3.27.0");
        assert_eq!(entries[0].lifecycle_scope, Some(LifecycleScope::Build));
    }

    #[test]
    fn conanfile_py_literal_list_emits_components() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("conanfile.py"),
            "from conan import ConanFile\nclass T(ConanFile):\n    requires = [\"zlib/1.2.13\", \"openssl/3.0.0\"]\n",
        )
        .unwrap();
        let entries = read(tmp.path());
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().any(|e| e.purl.as_str() == "pkg:conan/zlib@1.2.13"));
        assert!(entries.iter().any(|e| e.purl.as_str() == "pkg:conan/openssl@3.0.0"));
    }

    #[test]
    fn conanfile_py_tool_requires_emits_build_scope() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("conanfile.py"),
            "class T:\n    tool_requires = [\"cmake/3.27.0\"]\n",
        )
        .unwrap();
        let entries = read(tmp.path());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].lifecycle_scope, Some(LifecycleScope::Build));
    }

    #[test]
    fn conanfile_txt_skips_comments_and_blanks() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("conanfile.txt"),
            "# header comment\n\n[requires]\n# inline note\nzlib/1.2.13\n\n",
        )
        .unwrap();
        let entries = read(tmp.path());
        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn malformed_token_in_txt_skipped() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("conanfile.txt"),
            "[requires]\nzlib_no_slash\nopenssl/3.0.0\n",
        )
        .unwrap();
        let entries = read(tmp.path());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].purl.as_str(), "pkg:conan/openssl@3.0.0");
    }

    #[test]
    fn source_mechanism_annotation_conan_recipe() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("conanfile.txt"),
            "[requires]\nzlib/1.3.1\nopenssl/3.0.0\n",
        )
        .unwrap();
        let entries = read(tmp.path());
        assert_eq!(entries.len(), 2);
        for e in &entries {
            assert_eq!(
                e.extra_annotations
                    .get("waybill:source-mechanism")
                    .and_then(|v| v.as_str()),
                Some("conan-recipe"),
                "every conan entry should carry source-mechanism: conan-recipe; got: {:?}",
                e.extra_annotations.get("waybill:source-mechanism"),
            );
        }
    }

    fn s1521_marker(paths: &[&Path]) -> ConanMarkerState {
        ConanMarkerState {
            seen: !paths.is_empty(),
            paths: paths.iter().map(|p| p.to_path_buf()).collect(),
        }
    }

    fn s1521_purls(entries: &[PackageDbEntry]) -> Vec<String> {
        let mut v: Vec<String> = entries.iter().map(|e| e.purl.as_str().to_string()).collect();
        v.sort();
        v
    }

    /// #1521: the issue's repro — a nested conanfile the walker dispatched
    /// is read, not only the one at the scan root.
    #[test]
    fn s1521_nested_conanfile_is_read() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("conanfile.py");
        let nested = tmp.path().join("libs/a/conanfile.py");
        std::fs::create_dir_all(nested.parent().unwrap()).unwrap();
        std::fs::write(&root, "requires = [\"waybill-fixture-root/1.0.0\"]\n").unwrap();
        std::fs::write(&nested, "requires = [\"waybill-fixture-nested-literal/2.0.0\"]\n").unwrap();
        let (out, _unread) = finalize(s1521_marker(&[&root, &nested]), tmp.path());
        assert_eq!(
            s1521_purls(&out),
            ["pkg:conan/waybill-fixture-nested-literal@2.0.0", "pkg:conan/waybill-fixture-root@1.0.0"]
        );
    }

    /// #1521: the Conan 2 method form, with scopes, and a call under a
    /// conditional marked optional (C122 `conan-conditional-requires`).
    #[test]
    fn s1521_self_requires_method_calls() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("conanfile.py"),
            "from conan import ConanFile\n\n\
             class Recipe(ConanFile):\n    \
                 options = {\"with_x\": [True, False]}\n\n    \
                 def requirements(self):\n        \
                     self.requires(\"waybill-fixture-method/3.0.0\")\n        \
                     self.requires('waybill-fixture-single/1.1', transitive_headers=True)\n        \
                     if self.options.with_x:\n            \
                         self.requires(\"waybill-fixture-cond/4.0.0\")\n        \
                     self.requires(f\"waybill-fixture-fstring/{self.version}\")\n\n    \
                 def build_requirements(self):\n        \
                     self.tool_requires(\"waybill-fixture-tool/5.0.0\")\n        \
                     self.test_requires(\"waybill-fixture-test/6.0.0\")\n",
        )
        .unwrap();
        let out = read(tmp.path());
        let mut got: Vec<(String, Option<LifecycleScope>, Option<String>)> = out
            .iter()
            .map(|e| {
                (
                    e.purl.as_str().to_string(),
                    e.lifecycle_scope,
                    e.extra_annotations
                        .get("waybill:optional-derivation")
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                )
            })
            .collect();
        got.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            got,
            vec![
                ("pkg:conan/waybill-fixture-cond@4.0.0".to_string(), Some(LifecycleScope::Optional), Some("conan-conditional-requires".to_string())),
                ("pkg:conan/waybill-fixture-method@3.0.0".to_string(), None, None),
                ("pkg:conan/waybill-fixture-single@1.1".to_string(), None, None),
                ("pkg:conan/waybill-fixture-test@6.0.0".to_string(), Some(LifecycleScope::Test), None),
                ("pkg:conan/waybill-fixture-tool@5.0.0".to_string(), Some(LifecycleScope::Build), None),
            ]
        );
    }

    /// Spec 1981: a locked package keeps the scope its recipe gives it. A
    /// lock lists a `test_requires` among `requires`, so only the recipe
    /// says it is a test dependency.
    #[test]
    fn spec1981_a_locked_package_keeps_its_recipe_scope() {
        let tmp = tempfile::tempdir().unwrap();
        let recipe = tmp.path().join("conanfile.py");
        let lock = tmp.path().join("conan.lock");
        std::fs::write(
            &recipe,
            "from conan import ConanFile\n\n\
             class Recipe(ConanFile):\n    \
                 def requirements(self):\n        \
                     self.requires(\"waybill-fixture-direct/1.0.0\")\n\n    \
                 def build_requirements(self):\n        \
                     self.test_requires(\"waybill-fixture-check/2.0.0\")\n",
        )
        .unwrap();
        std::fs::write(
            &lock,
            r#"{"version": "0.5", "requires": ["waybill-fixture-direct/1.0.0#aa", "waybill-fixture-check/2.0.0#bb"], "build_requires": [], "python_requires": []}"#,
        )
        .unwrap();
        let (out, unread) = finalize(s1521_marker(&[&recipe, &lock]), tmp.path());
        assert!(unread.is_empty());
        let scope = |name: &str| out.iter().find(|e| e.name == name).map(|e| e.lifecycle_scope);
        assert_eq!(scope("waybill-fixture-check"), Some(Some(LifecycleScope::Test)));
        assert_eq!(scope("waybill-fixture-direct"), Some(None));
    }


    /// Spec 1981 (FR-008, contracts/identities.md): a lock reference's user,
    /// channel and recipe revision are purl qualifiers; the `%timestamp` is
    /// dropped.
    #[test]
    fn spec1981_a_lock_reference_gives_its_qualifiers() {
        let r = parse_lock_ref("x/1.0@acme/stable#abcd%1700000000.0").unwrap();
        assert_eq!((r.user.as_deref(), r.channel.as_deref(), r.rrev.as_deref()), (Some("acme"), Some("stable"), Some("abcd")));
        let e = lock_entry(&r, "conan.lock", None).unwrap();
        assert_eq!(e.purl.as_str(), "pkg:conan/x@1.0?channel=stable&rrev=abcd&user=acme");
        assert_eq!(e.version, "1.0");
        let plain = lock_entry(&parse_lock_ref("y/2.0#ef%1.5").unwrap(), "conan.lock", None).unwrap();
        assert_eq!(plain.purl.as_str(), "pkg:conan/y@2.0?rrev=ef");
        let bare = lock_entry(&parse_lock_ref("z/3.0").unwrap(), "conan.lock", None).unwrap();
        assert_eq!(bare.purl.as_str(), "pkg:conan/z@3.0");
        assert!(parse_lock_ref("/1.0").is_none() && parse_lock_ref("w/").is_none());
    }

}
