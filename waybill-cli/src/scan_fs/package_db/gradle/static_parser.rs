//! Milestone 235 US3 — Gradle static parser.
//!
//! Regex-scoped DSL extractor for `build.gradle` (Groovy) +
//! `build.gradle.kts` (Kotlin) direct-dependency declarations.
//! Runs when neither US1 subprocess nor US2 cache produces
//! components — the lowest-value but always-available tier of the
//! ladder.
//!
//! MVP scope (Phase 5 core):
//! - Direct string coord patterns: `<config> "g:a:v"` and
//!   `<config>("g:a:v")`
//! - 10 recognized configurations mapped to lifecycle scopes
//! - Multi-subproject enumeration via `settings.gradle(.kts)`
//!   `include(...)` lines
//!
//! Deferred to Phase 5b follow-on:
//! - Version catalog resolution (`libs.foo.bar` → coord lookup via
//!   `gradle/libs.versions.toml`); the m122 kotlin_dsl reader has
//!   the resolver — this milestone will delegate once the
//!   visibility is promoted
//! - Platform BOM detection (`platform(...)`) — emits an annotation
//!   rather than a component
//! - Complex Groovy expressions (helper methods, dynamic `include`,
//!   Kotlin lambda-based dep declarations) — warn-and-skip
//!
//! See contracts/gradle-static-parser.md for the full contract.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;

use super::ladder::{EdgeScope, GradleResolvedGraph};
use super::tier::GradleResolutionTier;
use crate::scan_fs::package_db::PackageDbEntry;
use waybill_common::types::purl::{encode_purl_segment, Purl};

/// Lightweight direct-dep coordinate representation.
///
/// Shared with the US2 cache reader (which converts via
/// `impl From<&DirectCoord> for MavenCoord`) as its seed input.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct DirectCoord {
    pub group: String,
    pub artifact: String,
    pub version: String,
}

/// Failure modes for the static parser.
#[derive(Debug)]
pub enum GradleStaticError {
    /// No `build.gradle` / `build.gradle.kts` files found under the
    /// project tree — the ladder degrades to lockfile-only.
    NoSourceFiles,
}

/// Extract direct-dep coordinates from `build.gradle(.kts)` in the
/// given project directory (US2 seed input — coords only, no scope).
///
/// Covers ONLY the direct-string-coord patterns (skips version
/// catalog references, platform BOMs, project refs). Enough to seed
/// US2's cache lookup.
pub(super) fn extract_direct_coords(project_dir: &Path) -> Vec<DirectCoord> {
    extract_direct_coords_with_scope(project_dir)
        .into_iter()
        .map(|(coord, _scope)| coord)
        .collect()
}

/// Extract direct-dep coordinates paired with their EdgeScope (US3).
///
/// The scope is derived from the configuration name that declared
/// the dependency (per contracts/gradle-static-parser.md §step 8):
///
/// | Configuration | Scope |
/// |---|---|
/// | `implementation`, `api`, `runtimeOnly` | `Runtime` |
/// | `compileOnly` | `Optional`, C122 `gradle-compile-only` (spec 1983: not on the runtime classpath, as the lockfile reader classifies it) |
/// | `testImplementation`, `testRuntimeOnly`, `testCompileOnly` | `Test` |
/// | `annotationProcessor`, `kapt`, `ksp` | `Buildscript` |
///
/// **DSL scoping.** This function reads ONLY `build.gradle` (Groovy
/// DSL). `build.gradle.kts` (Kotlin DSL) is delegated to the m122
/// `kotlin_dsl` reader, which understands KMP source-set provenance
/// (`waybill:kmp-source-set`), workspace-root synthesis, and version
/// catalog resolution. Emitting Kotlin DSL deps from BOTH readers
/// would cause dedupe-order-dependent annotation loss (see
/// `us3_kmp_workspace_root_and_kmp_source_set_provenance_present`
/// test in `scan_kmp_polyglot.rs`).
pub(super) fn extract_direct_coords_with_scope(
    project_dir: &Path,
) -> Vec<(DirectCoord, EdgeScope)> {
    extract_in(project_dir, project_dir).coords.into_iter().map(|(c, s, _)| (c, s)).collect()
}

/// Spec 1978 (#2036): what one project's `build.gradle` declares, with
/// variable references resolved (`gradle::variables`).
#[derive(Debug, Default)]
pub(super) struct Extracted {
    /// Each coordinate, its scope, and the variable its version names when
    /// no literal defines it (the version is then empty).
    pub(super) coords: Vec<(DirectCoord, EdgeScope, Option<String>)>,
    /// Coordinates whose group or artifact is an unresolved variable.
    pub(super) unnamed: Vec<crate::scan_fs::package_db::identity_records::UnnamedDeclaration>,
}

/// [`extract_direct_coords_with_scope`], resolving variables in the scope
/// of `project_dir`'s build file under `scan_root`.
pub(super) fn extract_in(project_dir: &Path, scan_root: &Path) -> Extracted {
    let mut out = Extracted::default();
    // Groovy DSL only — Kotlin DSL is m122's responsibility.
    let path = project_dir.join("build.gradle");
    let Ok(content) = std::fs::read_to_string(&path) else {
        return out;
    };
    let scope = super::variables::Scope::for_build_file(&path, scan_root);
    let root = scan_root.canonicalize().unwrap_or_else(|_| scan_root.to_path_buf());
    let file = crate::scan_fs::package_db::go_crypto::relative(&path, &root);
    // Spec 1981 (#2072): every argument after a configuration name is read,
    // or recorded as not read; none is silently dropped.
    for cap in groovy_declaration_re().captures_iter(&content) {
        let config = &cap[1];
        let line = content[..cap.get(0).map(|m| m.start()).unwrap_or(0)].matches('\n').count() + 1;
        for arg in declaration_args(&cap["rest"]) {
            let coord_str = if let Some(s) = quoted(&arg) {
                s.to_string()
            } else if names_no_external(&arg) {
                continue;
            } else if let Some(s) = map_notation(&arg).or_else(|| scope.map_entry(&arg).map(str::to_string)) {
                s
            } else {
                tracing::warn!(
                    file = %file,
                    line,
                    declaration = %arg,
                    "gradle: dependency declaration not read (not a quoted coordinate or a map entry)"
                );
                out.unnamed.push(crate::scan_fs::package_db::identity_records::UnnamedDeclaration {
                    file: file.clone(),
                    declaration: arg.clone(),
                    reason: crate::scan_fs::package_db::identity_records::UnnamedReason::GradleNotationUnread,
                });
                continue;
            };
            let coord_str = coord_str.as_str();
            let unread = |out: &mut Extracted| {
                tracing::warn!(file = %file, line, declaration = %coord_str, "gradle: dependency coordinate not read");
                out.unnamed.push(crate::scan_fs::package_db::identity_records::UnnamedDeclaration {
                    file: file.clone(),
                    declaration: coord_str.to_string(),
                    reason: crate::scan_fs::package_db::identity_records::UnnamedReason::GradleNotationUnread,
                });
            };
            // Spec 1981: `g:a` without a version (a platform or plugin
            // manages it) names a package; it is versionless, not dropped.
            let mut parts = coord_str.splitn(3, ':');
            let (Some(g), Some(a)) = (parts.next(), parts.next()) else {
                unread(&mut out);
                continue;
            };
            let v = parts.next().unwrap_or("");
            let (group, artifact) = match (scope.expand(g.trim()), scope.expand(a.trim())) {
                (Ok(g), Ok(a)) => (g, a),
                (Err(_), _) | (_, Err(_)) => {
                    out.unnamed.push(crate::scan_fs::package_db::identity_records::UnnamedDeclaration {
                        file: file.clone(),
                        declaration: coord_str.to_string(),
                        reason: crate::scan_fs::package_db::identity_records::UnnamedReason::GradleVariableUnresolved,
                    });
                    continue;
                }
            };
            let (version, unresolved) = match scope.expand(v.trim()) {
                Ok(v) => (v, None),
                Err(var) => (String::new(), Some(var)),
            };
            if group.is_empty() || artifact.is_empty() {
                unread(&mut out);
                continue;
            }
            out.coords.push((DirectCoord { group, artifact, version }, config_to_scope(config), unresolved));
        }
    }
    out
}

/// Spec 1981: arguments that name no external coordinate. A project or
/// file dependency, and a BOM import (read separately, C150), are not
/// declarations this reader turns into Maven components. Spec 1983: the
/// Kotlin DSL reader ignores the same calls (`kotlin_dsl::build_script`).
pub(crate) const NOT_EXTERNAL: &[&str] =
    &["project(", "files(", "fileTree(", "platform(", "enforcedPlatform(", "gradleApi(", "localGroovy(", "gradleTestKit("];

/// Spec 1983: whether a dependency argument names no external coordinate:
/// one of [`NOT_EXTERNAL`], also inside `testFixtures(…)`. A project's test
/// fixtures, `testFixtures(project(':core'))`, were recorded as unread
/// (bitwarden: 12 of 12 Kotlin DSL records); `testFixtures('g:a:v')` names
/// an external module, and is still recorded.
pub(crate) fn names_no_external(arg: &str) -> bool {
    let mut a = arg.trim();
    while let Some(inner) = a.strip_prefix("testFixtures(").and_then(|r| r.strip_suffix(')')) {
        a = inner.trim();
    }
    NOT_EXTERNAL.iter().any(|c| a.starts_with(c))
}

/// Spec 1981 (#2072): one dependency declaration — a configuration name at
/// the start of a line (or after `{`/`;`) and the rest of that line.
fn groovy_declaration_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?m)(?:^|[{;])[ \t]*(implementation|api|runtimeOnly|compileOnly|testImplementation|testRuntimeOnly|testCompileOnly|annotationProcessor|kapt|ksp)\b(?P<rest>[^\n]*)"#).expect("valid regex")
    })
}

/// The arguments of one declaration: `config 'a', b.c`, `config('a')`, and
/// `config('a') { exclude … }`, split at top-level commas, without a trailing
/// `// comment`. Empty for a configuration block (`implementation { … }`)
/// or anything that is not a call.
fn declaration_args(rest: &str) -> Vec<String> {
    let rest = cut_unquoted(rest, &["//"]).trim();
    if rest.is_empty() || rest.starts_with(['{', '=', '.']) {
        return Vec::new();
    }
    let inner = match rest.strip_prefix('(') {
        Some(after) => matched(after, '(', ')'),
        None => cut_unquoted(rest, &["{", "}", ";"]),
    };
    let mut args = Vec::new();
    let (mut depth, mut quote, mut start) = (0usize, None::<char>, 0usize);
    for (i, ch) in inner.char_indices() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(ch),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth = depth.saturating_sub(1),
            (None, ',') if depth == 0 => {
                args.push(inner[start..i].trim().to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    args.push(inner[start..].trim().to_string());
    // `group: 'g', name: 'a', version: 'v'` is one coordinate, not three.
    if args.iter().any(|a| a.starts_with("group:")) && args.iter().any(|a| a.starts_with("name:")) {
        return vec![args.join(", ")];
    }
    args.retain(|a| !a.is_empty());
    args
}

/// `s` up to the first unquoted occurrence of any of `stops`.
fn cut_unquoted<'a>(s: &'a str, stops: &[&str]) -> &'a str {
    let mut quote: Option<char> = None;
    for (i, ch) in s.char_indices() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if stops.iter().any(|stop| s[i..].starts_with(stop)) => return &s[..i],
            None => {}
        }
    }
    s
}

/// The text before the `close` matching an `open` just read, quotes respected.
fn matched(after: &str, open: char, close: char) -> &str {
    let (mut depth, mut quote) = (1usize, None::<char>);
    for (i, ch) in after.char_indices() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == open => depth += 1,
            None if ch == close => {
                depth -= 1;
                if depth == 0 {
                    return &after[..i];
                }
            }
            None => {}
        }
    }
    after
}

/// The content of a whole quoted string argument, `'x'` or `"x"`.
fn quoted(arg: &str) -> Option<&str> {
    let q = arg.chars().next().filter(|c| *c == '\'' || *c == '"')?;
    let inner = arg.strip_prefix(q)?.strip_suffix(q)?;
    (!inner.contains(q)).then_some(inner)
}

/// Spec 1981: Gradle's map notation, `group: 'g', name: 'a', version: 'v'`,
/// as the coordinate string `g:a:v` (version empty when absent).
fn map_notation(arg: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r#"\b(group|name|version)\s*:\s*['"]([^'"]*)['"]"#).expect("valid regex"));
    let mut parts: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();
    for c in re.captures_iter(arg) {
        if let (Some(k), Some(v)) = (c.get(1), c.get(2)) {
            parts.insert(k.as_str(), v.as_str());
        }
    }
    let (g, a) = (parts.get("group")?, parts.get("name")?);
    Some(format!("{g}:{a}:{}", parts.get("version").copied().unwrap_or("")))
}

/// Map a Gradle configuration name to the corresponding EdgeScope.
///
/// Unknown configs default to `Runtime` (defensive — new configs
/// added by the Gradle ecosystem are more often runtime-like than
/// test-like).
fn config_to_scope(config: &str) -> EdgeScope {
    match config {
        // Spec 1983 (R4): compiled against, not on the runtime classpath.
        "compileOnly" => EdgeScope::Optional,
        "testImplementation" | "testRuntimeOnly" | "testCompileOnly" => EdgeScope::Test,
        "annotationProcessor" | "kapt" | "ksp" => EdgeScope::Buildscript,
        _ => EdgeScope::Runtime,
    }
}

fn parse_coord_str(s: &str) -> Option<DirectCoord> {
    let mut parts = s.splitn(3, ':');
    let group = parts.next()?.trim().to_string();
    let artifact = parts.next()?.trim().to_string();
    let version = parts.next()?.trim().to_string();
    if group.is_empty() || artifact.is_empty() || version.is_empty() {
        return None;
    }
    Some(DirectCoord { group, artifact, version })
}

// C150: `implementation platform('g:a:v')` / `api(platform("g:a:v"))` etc.
// BOM imports don't produce a component — they're constraint-only
// declarations. But we DO surface them as a component-scope
// annotation so operators can trace which BOMs govern the emitted
// dep set.
//
// Captures: [1] = coord string (`g:a:v`).
fn groovy_platform_import_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?m)^\s*(?:implementation|api|runtimeOnly|compileOnly|testImplementation|testRuntimeOnly|testCompileOnly|annotationProcessor|kapt|ksp)\s*\(?\s*(?:enforcedPlatform|platform)\s*\(\s*['"]([^'"]+)['"]\s*\)"#).expect("valid regex")
    })
}

/// Extract the `platform(...)` / `enforcedPlatform(...)` BOM coord
/// imports declared in the project's `build.gradle`. These are
/// version-constraint declarations that don't contribute a component
/// but DO appear as C150 per-component annotations on every US3
/// component emitted from this project.
///
/// Returns sorted, deduplicated `g:a:v` strings. Empty when no BOM
/// import is declared. Groovy DSL only (Kotlin DSL is m122's turf).
pub(super) fn extract_platform_imports(project_dir: &Path) -> Vec<String> {
    let path = project_dir.join("build.gradle");
    let Ok(content) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let mut out: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for cap in groovy_platform_import_re().captures_iter(&content) {
        let coord_str = &cap[1];
        if parse_coord_str(coord_str).is_some() {
            out.insert(coord_str.to_string());
        }
    }
    out.into_iter().collect()
}

// Kotlin: `implementation("g:a:v")`.
// Captures: [1] = config name, [2] = coord string.
fn kotlin_string_coord_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?m)^\s*(implementation|api|runtimeOnly|compileOnly|testImplementation|testRuntimeOnly|testCompileOnly|annotationProcessor|kapt|ksp)\s*\(\s*"([^"]+)"\s*\)"#).expect("valid regex")
    })
}

/// Enumerate subprojects declared in `settings.gradle(.kts)`
/// `include(...)` lines.
///
/// Recognized patterns:
/// - Groovy: `include 'app', 'core'`, `include ":app"`
/// - Kotlin: `include("app", "core")`, `include(":app")`
///
/// Returns absolute paths of subproject directories. Empty when no
/// `settings.gradle(.kts)` present or `include(...)` has no
/// recognized args.
pub(super) fn enumerate_subprojects_static(project_dir: &Path) -> Vec<PathBuf> {
    included_project_paths(project_dir)
        .into_iter()
        .map(|n| project_dir.join(n.replace(':', "/")))
        .filter(|p| p.is_dir())
        .collect()
}

/// Spec 1983 (#2089): the project paths `settings.gradle(.kts)` in
/// `project_dir` includes, `a` and `a:b`, without a leading `:`.
pub(super) fn included_project_paths(project_dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in ["settings.gradle", "settings.gradle.kts"] {
        let path = project_dir.join(name);
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        for cap in include_line_re().captures_iter(&content) {
            let args = &cap[1];
            for token in args.split(',') {
                let raw = token.trim();
                // Strip surrounding quotes.
                let unquoted = raw
                    .trim_start_matches('\'')
                    .trim_end_matches('\'')
                    .trim_start_matches('"')
                    .trim_end_matches('"')
                    .trim_start_matches(':')
                    .trim();
                if !unquoted.is_empty() && !unquoted.contains(char::is_whitespace) {
                    names.push(unquoted.to_string());
                }
            }
        }
    }
    names
}

/// Spec 1983 (A1): what a project's build gives it for its package URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ProjectCoords {
    pub(super) name: String,
    pub(super) group: Option<String>,
    pub(super) version: Option<String>,
}

fn root_project_name_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"rootProject\.name\s*=\s*(?:"(?P<dq>[^"]+)"|'(?P<sq>[^']+)')"#).expect("valid regex")
    })
}

fn group_version_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?m)(?:^|[\s;{])(?:project\.)?(?P<key>group|version)\s*=\s*(?:"(?P<dq>[^"]*)"|'(?P<sq>[^']*)')"#)
            .expect("valid regex")
    })
}

fn block_open_re(block: &str) -> Regex {
    Regex::new(&format!(r"(?:^|[^\w.]){block}\s*\{{")).expect("valid regex")
}

/// The bodies of every `block { … }` in `content`.
fn block_bodies<'a>(content: &'a str, block: &str) -> Vec<&'a str> {
    block_open_re(block)
        .find_iter(content)
        .map(|m| super::variables::balanced_body(&content[m.end()..]))
        .collect()
}

/// `content` without the bodies of its `allprojects` and `subprojects`
/// blocks: what the file sets on its own project.
fn outside_project_blocks(content: &str) -> String {
    let mut out = content.to_string();
    for block in ["allprojects", "subprojects"] {
        for body in block_bodies(content, block) {
            out = out.replacen(body, "", 1);
        }
    }
    out
}

/// The last `group` or `version` assignment in `text`, a single-quoted value
/// as written and a double-quoted one expanded through `scope`. `None` when
/// absent, unexpandable, empty or Gradle's `unspecified`.
fn assigned(text: &str, key: &str, scope: &super::variables::Scope) -> Option<String> {
    let c = group_version_re().captures_iter(text).filter(|c| &c["key"] == key).last()?;
    let value = match (c.name("dq"), c.name("sq")) {
        (Some(dq), _) => scope.expand(dq.as_str()).ok()?,
        (_, Some(sq)) => sq.as_str().to_string(),
        _ => return None,
    };
    Some(value).filter(|v| !v.is_empty() && v != "unspecified")
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Spec 1983 (A1): a project's name, group and version, as its build gives
/// them, nearest first: the project's own `build.gradle` (outside
/// `allprojects`/`subprojects` blocks), the root's `allprojects` block (and
/// `subprojects`, for a subproject), then the project's and the root's
/// `gradle.properties`. The root's name is `rootProject.name`, else its
/// directory's; a subproject's is its directory's.
pub(super) fn project_coords(project_dir: &Path, scan_root: &Path) -> ProjectCoords {
    let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
    let root = super::variables::root_project(project_dir, scan_root).unwrap_or_else(|| project_dir.to_path_buf());
    let is_root = same_dir(&root, project_dir);
    let dir_name = project_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name = if is_root {
        ["settings.gradle", "settings.gradle.kts"]
            .iter()
            .find_map(|s| {
                let content = read(&project_dir.join(s));
                root_project_name_re()
                    .captures(&content)
                    .and_then(|c| c.name("dq").or_else(|| c.name("sq")).map(|m| m.as_str().to_string()))
            })
            .unwrap_or(dir_name)
    } else {
        dir_name
    };
    let build = project_dir.join("build.gradle");
    let scope = super::variables::Scope::for_build_file(&build, scan_root);
    let own = outside_project_blocks(&read(&build));
    let root_build = read(&root.join("build.gradle"));
    let mut blocks = block_bodies(&root_build, "allprojects");
    if !is_root {
        blocks.extend(block_bodies(&root_build, "subprojects"));
    }
    let properties: Vec<std::collections::HashMap<String, String>> =
        [project_dir.join("gradle.properties"), root.join("gradle.properties")]
            .iter()
            .map(|p| super::variables::properties(&read(p)))
            .collect();
    let find = |key: &str| {
        assigned(&own, key, &scope)
            .or_else(|| blocks.iter().rev().find_map(|b| assigned(b, key, &scope)))
            .or_else(|| properties.iter().find_map(|p| p.get(key).cloned()))
            .filter(|v| !v.is_empty() && v != "unspecified")
    };
    ProjectCoords { name, group: find("group"), version: find("version") }
}

fn project_reference_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?m)^\s*[A-Za-z]\w*\s*\(?\s*project\s*\(\s*(?:path\s*:\s*)?(?:"(?P<dq>[^"]+)"|'(?P<sq>[^']+)')\s*\)"#)
            .expect("valid regex")
    })
}

/// Spec 1983 (FR-002): the project paths a `build.gradle` declares a
/// dependency on, `implementation project(':core')`, without the leading `:`.
pub(super) fn project_references(project_dir: &Path) -> Vec<String> {
    let content = std::fs::read_to_string(project_dir.join("build.gradle")).unwrap_or_default();
    project_reference_re()
        .captures_iter(&content)
        .filter_map(|c| c.name("dq").or_else(|| c.name("sq")).map(|m| m.as_str().trim_start_matches(':').to_string()))
        .filter(|p| !p.is_empty())
        .collect()
}

/// Spec 1983 (#2089, A1): the component that stands for a Gradle project:
/// `pkg:maven/<group>/<name>@<version>` when both resolve, else a versionless
/// `pkg:generic/<name>`. It cites its directory (through the `path+file://`
/// marker, `.` for the root in documents) and its build file, which is what
/// names its build system to the orphan classifier. `depends` names its
/// declarations and the projects it depends on by package URL, which
/// resolves exactly whatever the two components' types (spec 1530).
///
/// It carries no `waybill:component-role`, so it is no candidate for the
/// document's subject (spec 1983, decided at implement time). As `main-module`
/// the root project became the subject and lost what the placeholder subject
/// reached: on solr, whose `build.gradle` files declare through the version
/// catalog, 1,195 of 1,241 components (`measurements/subject.md`).
pub(super) fn project_component(
    project_dir: &Path,
    coords: &ProjectCoords,
    depends: Vec<String>,
) -> Option<PackageDbEntry> {
    let (purl, version) = match (&coords.group, &coords.version) {
        (Some(g), Some(v)) => (
            Purl::new(&format!(
                "pkg:maven/{}/{}@{}",
                encode_purl_segment(g),
                encode_purl_segment(&coords.name),
                encode_purl_segment(v)
            ))
            .ok()?,
            v.clone(),
        ),
        _ => (Purl::new(&format!("pkg:generic/{}", encode_purl_segment(&coords.name))).ok()?, String::new()),
    };
    Some(PackageDbEntry {
        extra_source_paths: vec![project_dir.join("build.gradle").to_string_lossy().into_owned()],
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: coords.name.clone(),
        version,
        arch: None,
        source_path: format!("path+file://{}", project_dir.display()),
        depends,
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
        extra_annotations: Default::default(),
        binary_role: None,
    })
}

// Matches `include(...)` or `include ...` — captures the arg tuple/list.
fn include_line_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        // Groovy: `include 'a', 'b'` or Kotlin: `include("a", "b")`.
        // Non-greedy inner match to stay on one line.
        Regex::new(r#"(?m)^\s*include\s*\(?\s*(['"][^\n]+?)\s*\)?\s*$"#)
            .expect("valid regex")
    })
}

/// Top-level US3 entry point — parses ONLY the project_dir's own
/// `build.gradle(.kts)`.
///
/// The multi-subproject case is handled by the outer walker
/// (`gradle::read` visits each subproject directory in turn), NOT
/// by recursing into subprojects here. The `enumerate_subprojects_static`
/// function is kept for the future US4 per-subproject annotation
/// emitter — it isn't invoked from this entry point.
///
/// Returns `Err(NoSourceFiles)` when no `build.gradle(.kts)` is
/// found in `project_dir` so the ladder falls through to
/// lockfile-only. `Ok(graph)` with an empty component list is a
/// valid outcome (build file exists but declares no direct deps)
/// — the tier annotation still emits `static`.
pub fn resolve_via_static_parse(
    project_dir: &Path,
) -> Result<GradleResolvedGraph, GradleStaticError> {
    resolve_via_static_parse_in(project_dir, project_dir)
}

/// [`resolve_via_static_parse`], resolving variables up to the root project
/// within `scan_root` (spec 1978).
pub(super) fn resolve_via_static_parse_in(
    project_dir: &Path,
    scan_root: &Path,
) -> Result<GradleResolvedGraph, GradleStaticError> {
    // Groovy DSL only. Kotlin `.kts` files are delegated to the m122
    // `kotlin_dsl` reader (see `extract_direct_coords_with_scope`'s
    // docstring for the rationale).
    let has_groovy_build = project_dir.join("build.gradle").is_file();
    if !has_groovy_build {
        return Err(GradleStaticError::NoSourceFiles);
    }

    let extracted = extract_in(project_dir, scan_root);
    let pairs = extracted.coords;
    // Spec 1983 (#1843): the build file that declares it.
    let source_path = super::declaring_build_file(project_dir).to_string_lossy().to_string();
    // C150: sorted, comma-joined `g:a:v` list of BOM imports for this
    // project. Empty (→ None) when no platform imports.
    let platform_imports = extract_platform_imports(project_dir);
    let platform_import_value = if platform_imports.is_empty() {
        None
    } else {
        Some(platform_imports.join(","))
    };
    let components: Vec<PackageDbEntry> = pairs
        .into_iter()
        .filter_map(|(coord, scope, unresolved)| build_entry_with(&coord, &source_path, scope, unresolved.as_deref()))
        .map(|mut entry| {
            if let Some(ref v) = platform_import_value {
                entry.extra_annotations.insert(
                    "waybill:gradle-platform-import".to_string(),
                    serde_json::Value::String(v.clone()),
                );
            }
            entry
        })
        .collect();

    // US3 emits COMPONENTS ONLY — no transitive edges (that's the
    // domain of US1 subprocess + US2 cache reader). `edges` is
    // intentionally empty.
    Ok(GradleResolvedGraph {
        components,
        edges: Vec::new(),
        tier: GradleResolutionTier::Static,
        fallback_history: Vec::new(),
        unnamed: extracted.unnamed,
    })
}

/// Build a `PackageDbEntry` from a resolved Maven coord.
///
/// Field set mirrors the m106 lockfile reader + m235 US1/US2 entry
/// construction. Scope determines the `LifecycleScope` value on the
/// emitted component; scan_fs's downstream emission path maps this
/// to CDX `scope` and SPDX relationship types.
fn build_entry(
    coord: &DirectCoord,
    source_path: &str,
    scope: EdgeScope,
) -> Option<PackageDbEntry> {
    build_entry_with(coord, source_path, scope, None)
}

/// [`build_entry`]; `unresolved` names the variable an empty version came
/// from (spec 1978, FR-008): the component is versionless, and its C151
/// says which variable has no literal definition.
fn build_entry_with(
    coord: &DirectCoord,
    source_path: &str,
    scope: EdgeScope,
    unresolved: Option<&str>,
) -> Option<PackageDbEntry> {
    // Spec 1984 (#2091): only an exact version is the package URL's version
    // (`1.4.0!!` gives `1.4.0`); a range, `1.+` or `latest.release` gives a
    // versionless package URL, kept as written in `requirement_ranges`.
    let exact = if coord.version.is_empty() { None } else { crate::scan_fs::package_db::version_requirement::exact(crate::scan_fs::package_db::version_requirement::Grammar::Maven, &coord.version) };
    let ranges: Vec<String> = if exact.is_none() && !coord.version.is_empty() { vec![coord.version.clone()] } else { Vec::new() };
    let version = exact.as_deref().map(|v| format!("@{}", encode_purl_segment(v))).unwrap_or_default();
    let purl = Purl::new(&format!(
        "pkg:maven/{}/{}{version}",
        encode_purl_segment(&coord.group),
        encode_purl_segment(&coord.artifact),
    ))
    .ok()?;
    let reason = match unresolved {
        Some(var) => format!("Gradle variable {var} has no literal definition"),
        None => "declared in build.gradle; US2 cache reader had no matching seed".to_string(),
    };
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        // Spec 1968 (#2007): the artifact, as the pom and `gradle.lockfile`
        // readers and the package URL name it. `group:artifact` kept a
        // package found by Gradle and a pom from ever merging. Dependency
        // names stay `group:artifact`; they resolve through the edge
        // index's `<namespace>:<name>` key.
        name: coord.artifact.clone(),
        version: exact.unwrap_or_default(),
        arch: None,
        source_path: source_path.to_string(),
        depends: Vec::new(),
        maintainer: None,
        licenses: Vec::new(),
        lifecycle_scope: Some(scope.into()),
        requirement_ranges: ranges,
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
        // "design" tier — US3 static-parse output is manifest-only
        // (no resolution took place); mirrors m106 lockfile-tier
        // semantics for the design/source distinction.
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Design),
        shade_relocation: None,
        // Milestone 236 (C151): US3 static parser emits design-tier
        // when the m235 US2 cache reader didn't hit for these seeds.
        extra_annotations: {
            let mut m: std::collections::BTreeMap<String, serde_json::Value> =
                Default::default();
            m.insert("waybill:unresolved-reason".to_string(), serde_json::Value::String(reason));
            // Spec 1983 (R4): why it is optional, as `gradle/lockfile.rs`
            // says for a compile-only lock entry.
            if scope == EdgeScope::Optional {
                m.insert(
                    "waybill:optional-derivation".to_string(),
                    serde_json::Value::String("gradle-compile-only".to_string()),
                );
            }
            m
        },
        binary_role: None,
    })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    /// Spec 1983: a project's test fixtures name no external coordinate, in
    /// either reader; an external module's test fixtures do.
    #[test]
    fn spec1983_test_fixtures_of_a_project_name_no_external() {
        assert!(names_no_external("testFixtures(project(':core'))"));
        assert!(names_no_external("project(':core')"));
        assert!(!names_no_external("testFixtures('org.x:y:1.0')"));
        assert!(!names_no_external("kotlin(\"stdlib\")"));
    }

    /// Spec 1983 (A1): a project's group and version, from its own build
    /// file, the root's `allprojects`/`subprojects` blocks, or
    /// `gradle.properties`, nearest first; and its name.
    #[test]
    fn spec1983_project_coords_from_each_place() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let w = |rel: &str, s: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, s).unwrap();
        };
        w("settings.gradle", "rootProject.name = 'waybill-fixture-root'\ninclude 'svc', 'bare'\n");
        w("build.gradle", "allprojects {\n    group = 'org.waybill.fixture'\n}\nsubprojects {\n    version = '3.0.0'\n}\n");
        w("gradle.properties", "version=1.0.0\n");
        w("svc/build.gradle", "version = '2.0.0'\n");
        w("bare/build.gradle", "plugins { id 'java' }\n");
        let c = |rel: &str| project_coords(&root.join(rel), root);
        let some = |s: &str| Some(s.to_string());
        assert_eq!(c("."), ProjectCoords { name: "waybill-fixture-root".into(), group: some("org.waybill.fixture"), version: some("1.0.0") });
        assert_eq!(c("svc"), ProjectCoords { name: "svc".into(), group: some("org.waybill.fixture"), version: some("2.0.0") }, "its own assignment wins");
        assert_eq!(c("bare"), ProjectCoords { name: "bare".into(), group: some("org.waybill.fixture"), version: some("3.0.0") }, "the root's subprojects block");

        let lone = TempDir::new().unwrap();
        std::fs::write(lone.path().join("build.gradle"), "version = 'unspecified'\n").unwrap();
        let coords = project_coords(lone.path(), lone.path());
        assert_eq!((coords.group, coords.version), (None, None), "nothing given, and `unspecified` is nothing");

        // The same from `gradle.properties` (mutation P02).
        let props = TempDir::new().unwrap();
        std::fs::write(props.path().join("build.gradle"), "plugins { id 'java' }\n").unwrap();
        std::fs::write(props.path().join("gradle.properties"), "group=org.x\nversion=unspecified\n").unwrap();
        let coords = project_coords(props.path(), props.path());
        assert_eq!((coords.group.as_deref(), coords.version), (Some("org.x"), None));
    }

    /// Spec 1983 (A1): with a group and version, a `pkg:maven` project; with
    /// neither, a versionless `pkg:generic` one.
    #[test]
    fn spec1983_project_component_identity() {
        let dir = TempDir::new().unwrap();
        let some = |s: &str| Some(s.to_string());
        let maven = project_component(dir.path(), &ProjectCoords { name: "app".into(), group: some("org.x"), version: some("1.0") }, vec![]).unwrap();
        assert_eq!(maven.purl.as_str(), "pkg:maven/org.x/app@1.0");
        let generic = project_component(dir.path(), &ProjectCoords { name: "app".into(), group: None, version: some("1.0") }, vec![]).unwrap();
        assert_eq!(generic.purl.as_str(), "pkg:generic/app");
        assert_eq!(generic.extra_annotations.get("waybill:component-role"), None, "no subject candidate");
        assert!(generic.source_path.starts_with("path+file://"));
    }

    /// Spec 1968 (#2007): a Maven component is named by its artifact, as the
    /// package URL and the pom reader name it.
    #[test]
    fn s1968_component_named_by_artifact() {
        let coord = DirectCoord {
            group: "waybill-fixture.group".into(),
            artifact: "waybill-fixture-lib".into(),
            version: "1.0".into(),
        };
        let entry = build_entry(&coord, "build.gradle", EdgeScope::Runtime).unwrap();
        assert_eq!(entry.name, "waybill-fixture-lib");
        assert_eq!(entry.name, entry.purl.name());
    }

    fn write_file(dir: &Path, name: &str, content: &str) {
        let path = dir.join(name);
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(content.as_bytes()).unwrap();
    }

    #[test]
    fn extract_groovy_direct_string_coord() {
        let td = TempDir::new().unwrap();
        write_file(
            td.path(),
            "build.gradle",
            r#"
dependencies {
    implementation 'com.example:foo:1.0.0'
    api "com.example:bar:2.0.0"
    testImplementation 'com.example:baz:3.0.0'
}
"#,
        );
        let coords = extract_direct_coords(td.path());
        assert_eq!(coords.len(), 3);
        assert!(coords.iter().any(|c| c.artifact == "foo" && c.version == "1.0.0"));
        assert!(coords.iter().any(|c| c.artifact == "bar" && c.version == "2.0.0"));
        assert!(coords.iter().any(|c| c.artifact == "baz" && c.version == "3.0.0"));
    }

    #[test]
    fn kotlin_dsl_delegated_to_m122_reader() {
        // US3 static parser is Groovy-DSL-only. Kotlin `.kts` files
        // are delegated to the m122 `kotlin_dsl` reader. This test
        // verifies that a project with ONLY a `build.gradle.kts`
        // (no Groovy sibling) returns zero coords from US3 — m122
        // handles those separately when `--include-declared-deps` is
        // set. See `extract_direct_coords_with_scope` docstring.
        let td = TempDir::new().unwrap();
        write_file(
            td.path(),
            "build.gradle.kts",
            r#"
dependencies {
    implementation("com.example:foo:1.0.0")
    testImplementation("com.example:bar:2.0.0")
}
"#,
        );
        let coords = extract_direct_coords(td.path());
        assert!(
            coords.is_empty(),
            ".kts extraction is delegated to m122; got: {coords:?}"
        );
    }

    #[test]
    fn empty_when_no_build_files() {
        let td = TempDir::new().unwrap();
        assert!(extract_direct_coords(td.path()).is_empty());
    }

    #[test]
    fn config_to_scope_maps_test_configs_to_test_scope() {
        let td = TempDir::new().unwrap();
        write_file(
            td.path(),
            "build.gradle",
            r#"
dependencies {
    implementation 'com.example:runtime-dep:1.0.0'
    testImplementation 'com.example:test-dep:2.0.0'
    annotationProcessor 'com.example:proc-dep:3.0.0'
    compileOnly 'com.example:compile-dep:4.0.0'
}
"#,
        );
        let pairs = extract_direct_coords_with_scope(td.path());
        assert_eq!(pairs.len(), 4);
        // Spec 1983 (R4): compile-only is optional.
        let compile = pairs.iter().find(|(c, _)| c.artifact == "compile-dep").expect("compile-only dep");
        assert_eq!(compile.1, EdgeScope::Optional);
        let runtime = pairs
            .iter()
            .find(|(c, _)| c.artifact == "runtime-dep")
            .expect("runtime dep");
        assert_eq!(runtime.1, EdgeScope::Runtime);
        let test = pairs
            .iter()
            .find(|(c, _)| c.artifact == "test-dep")
            .expect("test dep");
        assert_eq!(test.1, EdgeScope::Test);
        let proc = pairs
            .iter()
            .find(|(c, _)| c.artifact == "proc-dep")
            .expect("proc dep");
        assert_eq!(proc.1, EdgeScope::Buildscript);
    }

    #[test]
    fn enumerate_subprojects_from_kotlin_include() {
        let td = TempDir::new().unwrap();
        write_file(
            td.path(),
            "settings.gradle.kts",
            r#"
rootProject.name = "myapp"
include("app")
include(":core")
"#,
        );
        // Create the subproject dirs so is_dir() filter passes.
        std::fs::create_dir(td.path().join("app")).unwrap();
        std::fs::create_dir(td.path().join("core")).unwrap();
        let subs = enumerate_subprojects_static(td.path());
        assert_eq!(subs.len(), 2);
        assert!(subs.iter().any(|p| p.ends_with("app")));
        assert!(subs.iter().any(|p| p.ends_with("core")));
    }

    #[test]
    fn resolve_via_static_parse_single_project() {
        let td = TempDir::new().unwrap();
        write_file(
            td.path(),
            "build.gradle",
            r#"
plugins { id 'java' }
dependencies {
    implementation 'com.example:root-dep:1.0.0'
    testImplementation 'com.example:root-test-dep:2.0.0'
}
"#,
        );
        let graph = resolve_via_static_parse(td.path()).expect("single-project static parse");
        assert_eq!(graph.tier, GradleResolutionTier::Static);
        assert!(graph.edges.is_empty(), "US3 emits no transitive edges");
        assert_eq!(graph.components.len(), 2);
    }

    #[test]
    fn resolve_via_static_parse_no_source_files_errors() {
        let td = TempDir::new().unwrap();
        assert!(matches!(
            resolve_via_static_parse(td.path()),
            Err(GradleStaticError::NoSourceFiles)
        ));
    }

    #[test]
    fn extract_platform_imports_matches_platform_and_enforced_platform() {
        let td = TempDir::new().unwrap();
        let build = td.path().join("build.gradle");
        std::fs::write(
            &build,
            r#"
plugins { id 'java' }
dependencies {
    implementation platform('com.example.waybillfixture:bom-a:1.0.0')
    implementation platform("com.example.waybillfixture:bom-b:2.0.0")
    api(enforcedPlatform('com.example.waybillfixture:bom-c:3.0.0'))
    implementation 'com.example.waybillfixture:app-dep:4.0.0'
}
"#,
        )
        .unwrap();
        let mut got = extract_platform_imports(td.path());
        got.sort();
        assert_eq!(
            got,
            vec![
                "com.example.waybillfixture:bom-a:1.0.0".to_string(),
                "com.example.waybillfixture:bom-b:2.0.0".to_string(),
                "com.example.waybillfixture:bom-c:3.0.0".to_string(),
            ],
            "expected 3 BOM imports from platform() + enforcedPlatform(); regular dep NOT included"
        );
    }

    #[test]
    fn m236_gradle_static_design_tier_carries_unresolved_reason() {
        // Milestone 236 (C151): every gradle US3 static component
        // carries the reason string.
        let td = TempDir::new().unwrap();
        std::fs::write(
            td.path().join("build.gradle"),
            r#"
plugins { id 'java' }
dependencies {
    implementation 'com.example.waybillfixture:app-dep:1.0.0'
}
"#,
        )
        .unwrap();
        let graph = resolve_via_static_parse(td.path()).expect("static parse");
        assert!(!graph.components.is_empty());
        for entry in &graph.components {
            assert_eq!(entry.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Design));
            let reason = entry
                .extra_annotations
                .get("waybill:unresolved-reason")
                .expect("C151 annotation present");
            assert_eq!(
                reason.as_str().unwrap(),
                "declared in build.gradle; US2 cache reader had no matching seed",
            );
        }
    }

    #[test]
    fn resolve_via_static_parse_tags_components_with_platform_import() {
        let td = TempDir::new().unwrap();
        std::fs::write(
            td.path().join("build.gradle"),
            r#"
plugins { id 'java' }
dependencies {
    implementation platform('com.example.waybillfixture:bom-parent:1.0.0')
    implementation 'com.example.waybillfixture:app-dep:2.0.0'
}
"#,
        )
        .unwrap();
        let graph = resolve_via_static_parse(td.path()).expect("static parse");
        assert_eq!(graph.components.len(), 1, "BOM MUST NOT appear as a component");
        let entry = &graph.components[0];
        let annotation = entry
            .extra_annotations
            .get("waybill:gradle-platform-import")
            .expect("C150 annotation present");
        assert_eq!(
            annotation.as_str().unwrap(),
            "com.example.waybillfixture:bom-parent:1.0.0",
        );
    }
}
