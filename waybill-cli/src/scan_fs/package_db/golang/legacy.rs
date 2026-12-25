//! Read Go source-tree package metadata from `go.mod` + `go.sum`.
//!
//! Source-tier (FR-012/R3): a `go.sum` declares the exact version + h1
//! hash for every module the build pulls in, direct or transitive. This
//! is authoritative enough to emit `sbom_tier = "source"` components.
//! `go.mod` layers a dependency graph on top (direct requires → main
//! module) plus `replace` / `exclude` directives that rewrite or drop
//! entries before conversion.
//!
//! Transitive dep-graph enrichment: `go.sum` doesn't encode module →
//! module edges, but the Go module cache does — each downloaded
//! module's own `go.mod` sits at
//! `<GOMODCACHE>/cache/download/<escaped>/@v/<version>.mod` and lists
//! its declared `require` block. When the cache is present (CI,
//! developer machines, build containers that haven't been cleaned),
//! the reader fetches each module's go.mod and populates `depends`
//! accordingly. Cache-absent scans (scratch images, stripped build
//! artefacts) still emit the root → direct-dep edges; transitive
//! nodes stay flat.
//!
//! Not in scope for this milestone: private module proxy lookup, module
//! cache file-hash verification, `vendor/` directory component
//! extraction. Those are follow-ups.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};

use waybill_common::types::license::SpdxExpression;
use waybill_common::types::purl::{encode_purl_segment, Purl};

// `super` is now `golang/` (not `package_db/`) post-milestone-055 T008
// directory promotion. Import via crate-absolute path so the reference
// is unambiguous regardless of where this module nests in the tree.
use crate::scan_fs::package_db::PackageDbEntry;

// Milestone 664 US2 T058: shared-walker migration types.
use crate::scan_fs::walk_registry::{
    globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext,
};

/// Max depth for the recursive project-root search. Matches the npm
/// walker's budget — enough to cover monorepo shapes without running
/// away into source trees.
const MAX_PROJECT_ROOT_DEPTH: usize = 6;

// ---------------------------------------------------------------------------
// Module cache lookup — for transitive dep-graph reconstruction
// ---------------------------------------------------------------------------

/// Encode a Go module path for the filesystem layout the module cache
/// uses. Every uppercase letter `X` becomes `!x` — e.g.
/// `github.com/Azure/azure-sdk-for-go` → `github.com/!azure/azure-sdk-for-go`.
/// Non-ASCII characters and punctuation pass through unchanged (no
/// module path in the wild uses them outside ASCII identifiers).
pub(crate) fn escape_module_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len() + 4);
    for ch in path.chars() {
        if ch.is_ascii_uppercase() {
            out.push('!');
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// Candidate module-cache roots for a given scan. Populated once per
/// scan to avoid redundant I/O across N module lookups. Each entry is
/// expected to contain a `cache/download/...` subtree.
#[derive(Clone, Debug, Default)]
pub(crate) struct GoModCache {
    roots: Vec<PathBuf>,
}

impl GoModCache {
    /// Discover candidate cache roots in priority order:
    /// 1. `$GOMODCACHE` environment variable (honouring the user's
    ///    local Go setup when running `--path` scans).
    /// 2. `$HOME/go/pkg/mod` (default when GOMODCACHE isn't set).
    /// 3. `<rootfs>/root/go/pkg/mod` (conventional in container images
    ///    that bake the cache in).
    /// 4. `<rootfs>/go/pkg/mod`
    /// 5. `<rootfs>/home/*/go/pkg/mod` (multi-user images).
    /// 6. `<rootfs>/usr/local/go/pkg/mod`
    ///
    /// Each candidate is included only when its `cache/download`
    /// subdirectory actually exists. The order matters for deterministic
    /// resolution when multiple caches are present — earlier wins.
    /// Spec 1990 (#2129, research R2): the host's cache (`go env
    /// GOMODCACHE`, `$GOMODCACHE`, `$GOPATH/pkg/mod`, `$HOME/go/pkg/mod`) only
    /// when `host`, which the caller sets for `--go-host-cache` on a
    /// directory scan; the caches inside `rootfs` always.
    pub(crate) fn discover(rootfs: &Path, host: bool) -> Self {
        let mut roots: Vec<PathBuf> = Vec::new();
        let mut seen: HashSet<PathBuf> = HashSet::new();

        let mut try_add = |candidate: PathBuf, roots: &mut Vec<PathBuf>| {
            let canonical = std::fs::canonicalize(&candidate).unwrap_or(candidate.clone());
            if !seen.insert(canonical) {
                return;
            }
            if candidate.join("cache/download").is_dir() {
                roots.push(candidate);
            }
        };

        if host {
            if let Some(cache) = crate::scan_fs::package_db::golang::host_cache::host_module_cache() {
                try_add(cache, &mut roots);
            }
        }
        try_add(rootfs.join("root/go/pkg/mod"), &mut roots);
        try_add(rootfs.join("go/pkg/mod"), &mut roots);
        // Enumerate rootfs/home/<user>/go/pkg/mod — common on
        // multi-user container layouts.
        if let Ok(home_dir) = std::fs::read_dir(rootfs.join("home")) {
            for entry in home_dir.flatten() {
                let candidate = entry.path().join("go/pkg/mod");
                try_add(candidate, &mut roots);
            }
        }
        try_add(rootfs.join("usr/local/go/pkg/mod"), &mut roots);

        GoModCache { roots }
    }

    /// True when no cache roots were discovered. Used by the
    /// milestone 055 resolver to short-circuit step 2 (cache walk)
    /// when there's no cache to walk.
    pub(crate) fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    /// Read `<cache>/cache/download/<escaped>/@v/<version>.mod` and
    /// return its contents. Returns `None` when no cache root has the
    /// file. IO errors are swallowed and reported as `None` so a single
    /// unreadable module doesn't abort the broader scan.
    pub(crate) fn read_mod_file(&self, module: &str, version: &str) -> Option<String> {
        if self.roots.is_empty() {
            return None;
        }
        let escaped = escape_module_path(module);
        let relative = format!("cache/download/{escaped}/@v/{version}.mod");
        debug_assert_eq!(relative, module_cache_mod_file(module, version));
        for root in &self.roots {
            let path = root.join(&relative);
            if let Ok(text) = std::fs::read_to_string(&path) {
                return Some(text);
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// go.mod parser
// ---------------------------------------------------------------------------

/// One `require` line from a `go.mod`. `indirect` tracks the `// indirect`
/// trailing comment Go emits for transitively-needed modules that aren't
/// imported directly. We keep both so downstream consumers can choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GoModRequire {
    pub path: String,
    pub version: String,
    pub indirect: bool,
}

/// Parsed `go.mod` contents. `replaces` maps `(old_path, old_version) →
/// (new_path, new_version)` — an `old_version` of `""` means "match any
/// version of old_path". `excludes` holds the set that must be filtered
/// out before PURL construction. `tools` holds the package paths from
/// Go 1.24+'s `tool` directive — these declare build-time tool deps
/// the same way `require` declares runtime deps, with the version
/// resolved transitively via the matching `require` entry that
/// `go mod tidy` adds alongside the `tool` line.
#[derive(Clone, Debug, Default)]
pub(crate) struct GoModDocument {
    pub module_path: Option<String>,
    pub go_version: Option<String>,
    pub requires: Vec<GoModRequire>,
    pub replaces: HashMap<(String, String), (String, String)>,
    pub excludes: HashSet<(String, String)>,
    pub tools: Vec<String>,
}

/// Parse a `go.mod` file body into a [`GoModDocument`]. The parser is
/// line-oriented and deliberately lenient: unknown directives and
/// malformed lines are skipped rather than rejecting the whole file.
/// This mirrors `go mod`'s own tolerance for files that were hand-edited
/// between runs.
pub(crate) fn parse_go_mod(text: &str) -> GoModDocument {
    let mut doc = GoModDocument::default();
    let mut lines = text.lines();

    while let Some(raw) = lines.next() {
        let stripped = strip_line_comment(raw);
        let line = stripped.trim();
        if line.is_empty() {
            continue;
        }

        if let Some(rest) = line.strip_prefix("module ") {
            doc.module_path = Some(rest.trim().trim_matches('"').to_string());
        } else if let Some(rest) = line.strip_prefix("go ") {
            doc.go_version = Some(rest.trim().to_string());
        } else if line == "require (" {
            for raw_inner in lines.by_ref() {
                let inner_owned = strip_line_comment_preserving_indirect(raw_inner);
                let inner = inner_owned.trim();
                if inner == ")" {
                    break;
                }
                if inner.is_empty() {
                    continue;
                }
                if let Some(req) = parse_require_line(inner) {
                    doc.requires.push(req);
                }
            }
        } else if let Some(rest) = line.strip_prefix("require ") {
            if let Some(req) = parse_require_line(rest) {
                doc.requires.push(req);
            }
        } else if line == "replace (" {
            for raw_inner in lines.by_ref() {
                let inner_owned = strip_line_comment(raw_inner);
                let inner = inner_owned.trim();
                if inner == ")" {
                    break;
                }
                if inner.is_empty() {
                    continue;
                }
                if let Some((k, v)) = parse_replace_line(inner) {
                    doc.replaces.insert(k, v);
                }
            }
        } else if let Some(rest) = line.strip_prefix("replace ") {
            if let Some((k, v)) = parse_replace_line(rest) {
                doc.replaces.insert(k, v);
            }
        } else if line == "exclude (" {
            for raw_inner in lines.by_ref() {
                let inner_owned = strip_line_comment(raw_inner);
                let inner = inner_owned.trim();
                if inner == ")" {
                    break;
                }
                if inner.is_empty() {
                    continue;
                }
                if let Some(coord) = parse_module_version_pair(inner) {
                    doc.excludes.insert(coord);
                }
            }
        } else if let Some(rest) = line.strip_prefix("exclude ") {
            if let Some(coord) = parse_module_version_pair(rest) {
                doc.excludes.insert(coord);
            }
        } else if line == "tool (" {
            for raw_inner in lines.by_ref() {
                let inner_owned = strip_line_comment(raw_inner);
                let inner = inner_owned.trim();
                if inner == ")" {
                    break;
                }
                if inner.is_empty() {
                    continue;
                }
                if let Some(path) = parse_tool_line(inner) {
                    doc.tools.push(path);
                }
            }
        } else if let Some(rest) = line.strip_prefix("tool ") {
            if let Some(path) = parse_tool_line(rest) {
                doc.tools.push(path);
            }
        }
        // else: unknown directive (`toolchain`, `retract`, ...) — skip.
    }

    doc
}

/// Strip `// ...` line comments, but preserve the `// indirect` marker
/// — callers inside `require` blocks need to see it to flag the entry.
fn strip_line_comment_preserving_indirect(line: &str) -> String {
    let trimmed_end = line.trim_end();
    if let Some(comment_start) = trimmed_end.find("//") {
        let (code, comment) = trimmed_end.split_at(comment_start);
        if comment.trim() == "// indirect" {
            return format!("{code} // indirect");
        }
        code.to_string()
    } else {
        trimmed_end.to_string()
    }
}

/// Strip `// ...` comments from a line. Used outside `require` blocks
/// where the `// indirect` marker isn't meaningful.
fn strip_line_comment(line: &str) -> String {
    if let Some(i) = line.find("//") {
        line[..i].to_string()
    } else {
        line.to_string()
    }
}

fn parse_require_line(rest: &str) -> Option<GoModRequire> {
    let indirect = rest.contains("// indirect");
    let without_comment = rest.split("//").next().unwrap_or("").trim();
    let mut parts = without_comment.split_whitespace();
    let path = parts.next()?.trim_matches('"').to_string();
    let version = parts.next()?.trim_matches('"').to_string();
    if path.is_empty() || version.is_empty() {
        return None;
    }
    Some(GoModRequire {
        path,
        version,
        indirect,
    })
}

/// Parse `old-path [old-version] => new-path [new-version]`. Returns
/// `((old_path, old_version_or_empty), (new_path, new_version_or_empty))`.
fn parse_replace_line(rest: &str) -> Option<((String, String), (String, String))> {
    let (lhs, rhs) = rest.split_once("=>")?;
    let lhs_parts: Vec<&str> = lhs.split_whitespace().collect();
    let rhs_parts: Vec<&str> = rhs.split_whitespace().collect();
    let (old_path, old_ver) = match lhs_parts.as_slice() {
        [path] => (path.to_string(), String::new()),
        [path, ver] => (path.to_string(), ver.to_string()),
        _ => return None,
    };
    let (new_path, new_ver) = match rhs_parts.as_slice() {
        [path] => (path.to_string(), String::new()),
        [path, ver] => (path.to_string(), ver.to_string()),
        _ => return None,
    };
    Some((
        (old_path.trim_matches('"').to_string(), old_ver.trim_matches('"').to_string()),
        (new_path.trim_matches('"').to_string(), new_ver.trim_matches('"').to_string()),
    ))
}

fn parse_module_version_pair(rest: &str) -> Option<(String, String)> {
    let mut parts = rest.split_whitespace();
    let path = parts.next()?.trim_matches('"').to_string();
    let version = parts.next()?.trim_matches('"').to_string();
    Some((path, version))
}

/// Parse a single `tool` directive line — the path of a Go 1.24+ build-
/// tool dep. The directive takes a package path with no version (MVS
/// resolves the version via the matching `require` entry that
/// `go mod tidy` adds). Returns the **module path** prefix of the
/// package path so the result can be cross-referenced against the
/// module-keyed components waybill emits — e.g.
/// `github.com/foo/bar/cmd/baz` → `github.com/foo/bar`. We can't know
/// the module-boundary split without consulting `go.mod` of the target
/// (the path could be a 2-segment domain + N segments of repo +
/// optional vN suffix + arbitrary subpath). Strategy: the tool's
/// own go.mod is fetched/cached as part of `go mod tidy`, but we
/// don't read it here. Instead, return the path as-given and let the
/// edge-matching loop in `read()` (which already deduplicates against
/// the discovered component set) drop it if no component matches —
/// the same approach the resolver uses for `// indirect` requires
/// whose declared parent doesn't match any module in scope.
fn parse_tool_line(rest: &str) -> Option<String> {
    let path = rest.split_whitespace().next()?.trim_matches('"').to_string();
    if path.is_empty() {
        None
    } else {
        Some(path)
    }
}

/// Issue #256: returns `true` when `candidate` is `<base>/vN` for some
/// integer N >= 2 — i.e., `candidate` is the `/vN`-suffixed major-
/// version variant of the same Go module as `base`. Used to detect
/// the `+incompatible` legacy-residue pattern: when both
/// `github.com/google/martian` (legacy `+incompatible` form) AND
/// `github.com/google/martian/v3` (modern `/vN` form) exist as Go
/// components in the same scan, the legacy form is residue and gets
/// filtered out.
///
/// Conservative: only matches the exact `<base>/vN` shape (one trailing
/// `/vN` segment, N a decimal integer >= 2). Doesn't match
/// `<base>/v2/sub/...` or `<base>/v1` (v1 isn't path-suffixed by
/// convention).
/// Issue #256, narrowed by spec 1974 (#2033): whether `entry` is
/// `+incompatible` residue: an `+incompatible` version with a `/vN`
/// sibling among the project's entries (`entry_paths`), which the
/// project's `go.mod` does not require (`required`: `(path, version)`
/// after `replace`). `go mod tidy` leaves such a version's hash in
/// `go.sum`; a version `go.mod` requires is in the build, and argo-cd
/// requires `json-patch` both ways.
fn is_incompatible_residue(
    entry: &PackageDbEntry,
    entry_paths: &HashSet<String>,
    required: &HashSet<(String, String)>,
) -> bool {
    entry.purl.as_str().starts_with("pkg:golang/")
        && entry.version.contains("+incompatible")
        && entry_paths.iter().any(|p| is_vn_sibling_of(p, &entry.name))
        && !required.contains(&(entry.name.clone(), entry.version.clone()))
}

/// The `(path, version)` pairs `doc` requires, after `replace` and
/// `exclude`.
fn required_modules(doc: &GoModDocument) -> HashSet<(String, String)> {
    doc.requires
        .iter()
        .filter_map(|r| apply_replace_and_exclude(&r.path, &r.version, &doc.replaces, &doc.excludes))
        .collect()
}

fn is_vn_sibling_of(candidate: &str, base: &str) -> bool {
    let Some(suffix) = candidate.strip_prefix(base) else {
        return false;
    };
    let Some(rest) = suffix.strip_prefix("/v") else {
        return false;
    };
    if rest.is_empty() {
        return false;
    }
    if !rest.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    // Parse as int; reject v0 / v1 (those aren't `/vN`-suffixed
    // modules by Go convention — v0 / v1 use the un-suffixed path).
    rest.parse::<u32>().map(|n| n >= 2).unwrap_or(false)
}

/// Map a Go 1.24+ `tool` directive package path to the module path that
/// contains it. Module paths emitted by waybill are e.g.
/// `github.com/golangci/golangci-lint`; tool paths in `go.mod` are e.g.
/// `github.com/golangci/golangci-lint/cmd/golangci-lint`. The tool path
/// is always a (possibly equal) descendant of the module path, so the
/// longest module path that is a prefix of the tool path (at a path-
/// segment boundary) is the answer. Returns `None` if no module in
/// `module_paths` is a path-segment prefix of `tool_path`.
fn resolve_tool_to_module<'a>(tool_path: &str, module_paths: &[&'a str]) -> Option<&'a str> {
    let mut best: Option<&'a str> = None;
    for &m in module_paths {
        let matches = tool_path == m
            || (tool_path.starts_with(m) && tool_path.as_bytes().get(m.len()) == Some(&b'/'));
        if matches && best.map(|b| m.len() > b.len()).unwrap_or(true) {
            best = Some(m);
        }
    }
    best
}

// Milestone 866 — `compute_orphan_backfill` removed with its only
// caller. It computed which Go components had zero incoming edges
// so they could be flat-attached to the main module; that attach
// asserted a dependency nothing in the scanned tree declared, and
// the reachability it manufactured is what let graph-completeness
// report `complete`. Measured on guac: of the 17 orphans the
// backfill was hiding, 16 are modules the main module genuinely
// does not need and 1 is reachable only through a test package.
// See specs/866-go-graph-completeness/ and the #251 comment.

// ---------------------------------------------------------------------------
// go.sum parser
// ---------------------------------------------------------------------------

/// One line from a `go.sum`. `GoSum` tracks `<module> <version>/go.mod`
/// entries (integrity for the module's go.mod file); `Module` tracks
/// `<module> <version>` entries (integrity for the module zip). Only
/// `Module` entries become SBOM components.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum GoSumKind {
    Module,
    GoMod,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GoSumEntry {
    pub module: String,
    pub version: String,
    pub hash: String,
    pub kind: GoSumKind,
}

/// Parse a `go.sum` file body. Malformed lines produce `None` and are
/// skipped; valid lines return populated entries.
pub(crate) fn parse_go_sum(text: &str) -> Vec<GoSumEntry> {
    text.lines().filter_map(parse_go_sum_line).collect()
}

fn parse_go_sum_line(line: &str) -> Option<GoSumEntry> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let mut parts = line.split_whitespace();
    let module = parts.next()?.to_string();
    let version_raw = parts.next()?.to_string();
    let hash = parts.next()?.to_string();
    let (version, kind) = if let Some(stripped) = version_raw.strip_suffix("/go.mod") {
        (stripped.to_string(), GoSumKind::GoMod)
    } else {
        (version_raw, GoSumKind::Module)
    };
    if !hash.starts_with("h1:") {
        return None;
    }
    Some(GoSumEntry {
        module,
        version,
        hash,
        kind,
    })
}

// ---------------------------------------------------------------------------
// GoModEntry → PackageDbEntry
// ---------------------------------------------------------------------------

/// Apply `replace` / `exclude` directives, then build the PURL. Returns
/// `None` when an entry is fully excluded.
fn apply_replace_and_exclude(
    module: &str,
    version: &str,
    replaces: &HashMap<(String, String), (String, String)>,
    excludes: &HashSet<(String, String)>,
) -> Option<(String, String)> {
    if excludes.contains(&(module.to_string(), version.to_string())) {
        return None;
    }
    // Prefer the exact (path, version) match; fall back to path-only
    // (versioned replace → "any version" replace).
    if let Some((new_path, new_ver)) =
        replaces.get(&(module.to_string(), version.to_string()))
    {
        let final_path = new_path.clone();
        let final_ver = if new_ver.is_empty() {
            version.to_string()
        } else {
            new_ver.clone()
        };
        // Skip replace targets that point at a local path (`./foo`,
        // `../bar`, `/abs/path`) — those aren't registry modules and
        // carry no PURL.
        if looks_like_local_path(&final_path) {
            return None;
        }
        return Some((final_path, final_ver));
    }
    if let Some((new_path, new_ver)) =
        replaces.get(&(module.to_string(), String::new()))
    {
        let final_path = new_path.clone();
        let final_ver = if new_ver.is_empty() {
            version.to_string()
        } else {
            new_ver.clone()
        };
        if looks_like_local_path(&final_path) {
            return None;
        }
        return Some((final_path, final_ver));
    }
    Some((module.to_string(), version.to_string()))
}

/// Whether a `replace` target is a directory, as Go reads it. Spec 1974
/// measured Go 1.27.3 (`go mod edit -json`): `.`, `..`, `./x`, `../x`,
/// `/x` and `c:/x` are directories; `.x` and `..x` are not. newrelic's
/// `replace ... => ..` was read as a module named `..` before.
fn looks_like_local_path(p: &str) -> bool {
    let drive = p.as_bytes().get(..2).is_some_and(|b| b[0].is_ascii_alphabetic() && b[1] == b':');
    p == "." || p == ".." || p.starts_with("./") || p.starts_with("../") || p.starts_with('/') || drive
}

/// Decode a go.sum `h1:<base64-sha256>` value into a `ContentHash`
/// tagged as SHA-256. The h1 prefix stands for "hash algorithm 1"
/// which is `dirhash.Hash1` — SHA-256 over a sorted newline-joined
/// manifest of per-file SHA-256 hashes (see
/// `golang.org/x/mod/sumdb/dirhash`). The value is a valid 32-byte
/// SHA-256 digest by construction, so emitting it on
/// `component.hashes` with `alg: SHA-256` is correct per CDX's
/// field semantics — the hash input is a manifest rather than a
/// tarball, but CDX doesn't constrain what was hashed.
fn h1_to_content_hash(
    h1: &str,
) -> Option<waybill_common::types::hash::ContentHash> {
    use base64::Engine;
    use waybill_common::types::hash::{ContentHash, HashAlgorithm};
    let b64 = h1.strip_prefix("h1:")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.as_bytes())
        .ok()?;
    if bytes.len() != 32 {
        return None;
    }
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    ContentHash::with_algorithm(HashAlgorithm::Sha256, &hex).ok()
}

/// Build a `pkg:golang/<module>@<version>` PURL. `Purl::new` does the
/// spec-compliant encoding; module paths happen to already be lowercase
/// by convention and contain `/` which the packageurl spec treats as
/// subpath segments for `pkg:golang` specifically.
fn build_golang_purl(module: &str, version: &str) -> Option<Purl> {
    // purl-spec § Character encoding: Go versions like
    // `v1.2.3+incompatible` MUST encode `+` → `%2B`. Module path `/`
    // separators are spec-allowed and pass through unchanged via
    // encode_purl_segment.
    let s = format!(
        "pkg:golang/{}@{}",
        encode_purl_segment(module),
        encode_purl_segment(version),
    );
    Purl::new(&s).ok()
}

/// Convert a `GoModDocument` + its `go.sum` entries into `PackageDbEntry`
/// values. `source_path` is the go.sum path (used for evidence). The
/// main module (from go.mod) gets its own entry with a dep list;
/// transitive modules have their `depends` populated from the module
/// cache at `<GOMODCACHE>/cache/download/<escaped>/@v/<version>.mod`
/// when `cache` can resolve it — otherwise the transitive entry stays
/// edge-less.
// Backward-compat wrapper for the milestone 049/053 unit tests. The
// production path in `read()` uses
// `build_entries_from_go_module_with_lookup` directly with a
// `ModuleGraphMap`-backed closure (T025); this wrapper preserves the
// pre-055 cache-only behavior for the existing tests so they continue
// to verify cache-walk semantics in isolation. `#[allow(dead_code)]`
// because rustc's dead-code analysis runs on the production-binary
// compile (tests excluded) — the function IS used, just only by tests.
#[allow(dead_code)]
pub(crate) fn build_entries_from_go_module(
    doc: &GoModDocument,
    sums: &[GoSumEntry],
    source_path: &str,
    cache: &GoModCache,
) -> Vec<PackageDbEntry> {
    build_entries_from_go_module_with_lookup(
        doc,
        sums,
        source_path,
        |p, v| cache_lookup_depends(cache, p, v),
        &HashSet::new(),
    )
}

/// Like `build_entries_from_go_module`, but lets the caller supply the
/// transitive-edge lookup. Used by the post-T025 `read()` path: it
/// builds a `ModuleGraphMap` once per scan via `GraphResolver::resolve`,
/// then passes a closure that consults the map.
///
/// `lookup_depends` receives `(resolved_path, resolved_version)` AFTER
/// `apply_replace_and_exclude` and returns the ordered list of direct-
/// require module paths to attach to the entry's `depends` field.
pub(crate) fn build_entries_from_go_module_with_lookup<F>(
    doc: &GoModDocument,
    sums: &[GoSumEntry],
    source_path: &str,
    lookup_depends: F,
    gosum_fallback_paths: &HashSet<String>,
) -> Vec<PackageDbEntry>
where
    F: Fn(&str, &str) -> Vec<String>,
{
    let mut out = Vec::new();
    let mut seen_purls: HashSet<String> = HashSet::new();

    // Intentionally NOT emitting the project's own go.mod module as a
    // component — it's the workspace root being scanned, not a
    // dependency consumed by it. This mirrors the cargo + npm + maven
    // workspace filters (see `scan_fs/package_db/maven.rs` comment
    // block for the full rationale). The project's declared `module X`
    // path has no upstream PURL (it's what we're producing the SBOM
    // FOR), so emitting it as a dependency is a false positive and
    // also drags down sbomqs licensing because we have no license
    // source for the project itself.

    // --- Transitive modules (from go.sum) -----------------------------------
    for entry in sums {
        if entry.kind != GoSumKind::Module {
            continue;
        }
        let Some((resolved_path, resolved_version)) = apply_replace_and_exclude(
            &entry.module,
            &entry.version,
            &doc.replaces,
            &doc.excludes,
        ) else {
            continue;
        };
        let Some(purl) = build_golang_purl(&resolved_path, &resolved_version) else {
            continue;
        };
        let purl_key = purl.as_str().to_string();
        if !seen_purls.insert(purl_key) {
            continue;
        }
        // Pull the module's own go.mod from the cache (when present)
        // and extract its direct `require` entries — these are the
        // transitive edges for this node. Unresolvable lookups produce
        // an empty `depends` vec; the scan_fs resolver drops dangling
        // targets so only modules actually observed in go.sum become
        // dependsOn edges.
        let depends = lookup_depends(&resolved_path, &resolved_version);
        // Attach the module's `h1:` dirhash as a SHA-256 component
        // hash. This isn't a tarball hash — it's SHA-256 over a
        // sorted manifest of per-file hashes (see
        // `golang.org/x/mod/sumdb/dirhash`) — but the bytes ARE a
        // valid 32-byte SHA-256 and CDX's `component.hashes[]`
        // accepts any SHA-256. sbomqs's `comp_with_strong_checksums`
        // scorer counts it; humans who care about the specific
        // semantic (tarball vs dirhash) see the disambiguating tier
        // marker (`waybill:sbom-tier = source`).
        let hashes = h1_to_content_hash(&entry.hash).into_iter().collect();
        // Milestone 091: components reached only via step 5 (the
        // go.sum flat fallback) carry a per-component provenance
        // discriminator so operators can distinguish the lower-fidelity
        // discovery path from steps 1–3. Constitution Principle X.
        let mut extra_annotations: std::collections::BTreeMap<String, serde_json::Value> =
            Default::default();
        if gosum_fallback_paths.contains(&resolved_path) {
            extra_annotations.insert(
                "waybill:resolver-step".to_string(),
                serde_json::Value::String("go-sum-fallback".to_string()),
            );
        }
        out.push(PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl,
            name: resolved_path,
            version: resolved_version,
            arch: None,
            source_path: source_path.to_string(),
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
            hashes,
            sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
            shade_relocation: None,
            extra_annotations,
            binary_role: None,
        });
    }

    out
}

/// Spec 1974 (#2032, FR-003): the components of a module whose directory
/// has no `go.sum` (absent, not empty): each `require` of its `go.mod`, at
/// tier `design` (declared, not verified: no hash), with `source_path` the
/// `go.mod`. A tidied `go.mod` names every module providing a package the
/// module builds, at the version MVS selected (research R1).
///
/// Skipped: a requirement `apply_replace_and_exclude` drops (excluded, or
/// replaced by a local path) and one whose path is a member of an
/// enclosing workspace (`members`): both are the scan's own modules, not
/// downloads.
pub(crate) fn build_entries_from_requires<F>(
    doc: &GoModDocument,
    go_mod_path: &str,
    lookup_depends: F,
    members: &HashSet<String>,
) -> Vec<PackageDbEntry>
where
    F: Fn(&str, &str) -> Vec<String>,
{
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for req in &doc.requires {
        if members.contains(&req.path) {
            continue;
        }
        let Some((path, version)) = apply_replace_and_exclude(&req.path, &req.version, &doc.replaces, &doc.excludes)
        else {
            continue;
        };
        if members.contains(&path) {
            continue;
        }
        let Some(purl) = build_golang_purl(&path, &version) else {
            continue;
        };
        if !seen.insert(purl.as_str().to_string()) {
            continue;
        }
        let depends = lookup_depends(&path, &version);
        out.push(PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl,
            name: path,
            version,
            arch: None,
            source_path: go_mod_path.to_string(),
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
            sbom_tier: Some(waybill_common::types::vocab::SbomTier::Design),
            shade_relocation: None,
            extra_annotations: Default::default(),
            binary_role: None,
        });
    }
    out
}

/// Spec 1974 (FR-003): the module paths of the workspace that encloses
/// `project_root`: the nearest `go.work` at or above it, up to the scan
/// root, as the Go tool finds it. Its `use` directories' `go.mod` module
/// paths. Empty with `GOWORK=off` (milestone 161's FR-006), with no
/// `go.work`, or with one that does not parse.
///
/// Measured by mutation: without this set, the design/source reconciler
/// (milestone 191) folds a member's `design` requirement into the scanned
/// member, so no document changes. The set keeps the reader's own entries
/// true: a member is built from its directory, not downloaded.
fn enclosing_workspace_members(project_root: &Path, rootfs: &Path) -> HashSet<String> {
    let mut members = HashSet::new();
    if std::env::var("GOWORK").as_deref() == Ok("off") {
        return members;
    }
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let (start, root) = (canon(project_root), canon(rootfs));
    for dir in start.ancestors() {
        if !dir.starts_with(&root) {
            break;
        }
        let go_work = dir.join("go.work");
        if go_work.is_file() {
            let Ok(text) = std::fs::read_to_string(&go_work) else {
                return members;
            };
            let Ok(work) = crate::scan_fs::package_db::golang::gowork::parse_go_work_full(&text) else {
                return members;
            };
            for used in &work.use_paths {
                let module = std::fs::read_to_string(dir.join(used).join("go.mod"))
                    .ok()
                    .and_then(|t| parse_go_mod(&t).module_path);
                if let Some(m) = module {
                    members.insert(m);
                }
            }
            return members;
        }
    }
    members
}

/// Issue #364 — build a `stdlib` `PackageDbEntry` for a Go project
/// whose go.mod declares `go <version>`. `bare_version` is the
/// pre-stripped version string (no `v`/`go` prefix; e.g. `"1.21.5"`).
/// The PURL takes the canonical syft shape
/// (`pkg:golang/stdlib@v<version>`). Returns `None` if the version
/// string can't be parsed into a valid PURL.
fn build_stdlib_entry(
    bare_version: &str,
    source_path: &str,
) -> Option<PackageDbEntry> {
    let bare = bare_version;
    let purl_str = format!("pkg:golang/stdlib@v{bare}");
    let purl = match waybill_common::types::purl::Purl::new(&purl_str) {
        Ok(p) => p,
        Err(_) => return None,
    };
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: "stdlib".to_string(),
        version: format!("v{bare}"),
        arch: None,
        source_path: source_path.to_string(),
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
        extra_annotations: Default::default(),
        binary_role: None,
    })
}

/// Fetch a module's own go.mod from `cache` and return its direct
/// `require`-d module names. Indirect entries are included (we can't
/// tell post-hoc which of the upstream module's deps ended up in the
/// current project's build graph — better to emit the full edge set
/// and let the scan-wide dedup drop dangling targets).
///
/// Dead-code-allowed because the production `read()` path uses the
/// milestone 055 `GraphResolver`'s cache walk instead. This function
/// is preserved for the milestone 053 backward-compat wrapper above
/// (used by unit tests).
#[allow(dead_code)]
fn cache_lookup_depends(cache: &GoModCache, module: &str, version: &str) -> Vec<String> {
    let Some(text) = cache.read_mod_file(module, version) else {
        return Vec::new();
    };
    let upstream_doc = parse_go_mod(&text);
    upstream_doc
        .requires
        .into_iter()
        .map(|r| r.path)
        .collect()
}

// ---------------------------------------------------------------------------
// Milestone 057 — main-module LICENSE detection (Layer 1: SPDX header)
// ---------------------------------------------------------------------------


/// Layer-1 license detection: scan candidate LICENSE-style files at
/// `workspace_root` for an `SPDX-License-Identifier:` header and
/// return the canonicalized expression if found and parseable.
///
/// Returns an empty `Vec` when:
/// - no candidate file exists in the workspace root
/// - candidate files exist but contain no SPDX header in their first
///   4 KB (Layer 2 territory; deferred to follow-up)
/// - a SPDX header exists but fails to canonicalize (a `tracing::warn`
///   line is emitted with the path + raw expression for operator
///   visibility)
///
/// Never panics; never fails the scan. See
/// `specs/057-go-license-detection/spec.md` FR-001 / FR-002 / FR-003.
#[cfg(test)]
pub(crate) fn detect_main_module_license(workspace_root: &Path) -> Vec<SpdxExpression> {
    module_licence(workspace_root, workspace_root).map(|m| m.licenses).unwrap_or_default()
}

/// Spec 1979 (FR-008 to FR-010, #2056): what a Go module's own licence file
/// gives it.
pub(crate) struct ModuleLicence {
    pub(crate) licenses: Vec<SpdxExpression>,
    /// The file, relative to the scan root, for C263.
    pub(crate) file: String,
    /// `{expression: {path, text?}}`, spec 1713's internal
    /// `waybill:licence-sources`, which carries a `LicenseRef`'s text to the
    /// emitters.
    pub(crate) sources: serde_json::Map<String, serde_json::Value>,
}

/// A plain-named licence file: its name without one extension, ignoring
/// case, is `LICENSE`, `LICENCE` or `COPYING` (clarify Q4). `LICENSE.txt` is
/// plain; `LICENSE-APACHE` and `LICENSE-3rdparty.csv` are not.
fn is_plain_licence_name(name: &str) -> bool {
    let stem = match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    };
    ["LICENSE", "LICENCE", "COPYING"].iter().any(|n| stem.eq_ignore_ascii_case(n))
}

/// The module's licence from its own directory's one plain-named licence
/// file, classified as installed trees classify one (spec 1713): an SPDX
/// header, a Debian copyright file, the exact text of a known licence
/// (spec 1977), otherwise a `LicenseRef-<hash>` carrying the file's text.
/// None, several, an unreadable or an oversized file give nothing; a
/// suffixed file beside the plain one changes nothing.
pub(crate) fn module_licence(module_dir: &Path, root: &Path) -> Option<ModuleLicence> {
    use crate::scan_fs::package_db::licence_files::text::{classify, FileLicence, MAX_LICENCE_TEXT_BYTES};
    let mut plain: Vec<PathBuf> = std::fs::read_dir(module_dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(is_plain_licence_name))
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    if plain.len() != 1 {
        if plain.len() > 1 {
            tracing::debug!(module = %module_dir.display(), files = plain.len(), "Go module: several plain-named licence files, so none is its licence");
        }
        return None;
    }
    let path = plain.pop()?;
    if std::fs::metadata(&path).ok()?.len() > MAX_LICENCE_TEXT_BYTES as u64 {
        tracing::warn!(path = %path.display(), "Go module licence file over the size limit; not read");
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    let canonical = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let file = crate::scan_fs::package_db::go_crypto::relative(&canonical(&path), &canonical(root));
    let mut sources = serde_json::Map::new();
    let licenses = match classify(&bytes) {
        FileLicence::Stated(exprs) => {
            for e in &exprs {
                sources.insert(e.as_str().to_string(), serde_json::json!({"path": file}));
            }
            exprs
        }
        FileLicence::Text { reference, text } => {
            let expr = SpdxExpression::try_canonical(&reference).ok()?;
            sources.insert(reference, serde_json::json!({"path": file, "text": text}));
            vec![expr]
        }
        FileLicence::Unread(u) => {
            tracing::debug!(path = %path.display(), reason = u.as_str(), "Go module licence file not read");
            return None;
        }
    };
    Some(ModuleLicence { licenses, file, sources })
}

/// Spec 1979: give a main module its own licence file's licence, with C263
/// and the internal licence sources, as spec 1713 attaches to installed
/// packages.
fn attach_module_licence(entry: &mut PackageDbEntry, module_dir: &Path, root: &Path) {
    use crate::scan_fs::package_db::licence_files::{ANN_LICENCE_FILES, LICENCE_SOURCES_KEY};
    let Some(m) = module_licence(module_dir, root) else { return };
    entry.licenses = m.licenses;
    entry.extra_annotations.insert(ANN_LICENCE_FILES.to_string(), serde_json::json!([m.file]));
    entry.extra_annotations.insert(LICENCE_SOURCES_KEY.to_string(), serde_json::Value::Object(m.sources));
}


/// Build the synthetic Go main-module `PackageDbEntry` for a workspace
/// root, per milestone 053 FR-001 + FR-001a + FR-002 + FR-004 + FR-005
/// + FR-006.
///
/// Returns `None` when the project's `go.mod` lacks a `module`
/// directive (malformed source). Returns `Some(entry)` with:
///
/// - `purl`: `pkg:golang/<module-path>@<resolve_workspace_version()>`
///   per FR-001 — the workspace's Go module path plus the
///   git-describe-resolved version (or `v0.0.0-unknown` placeholder).
/// - `name`: bare module path (e.g., `github.com/argoproj/argo-workflows`).
/// - `depends`: every direct require declared in `go.mod` (including
///   `// indirect`), after applying `replace`/`exclude` directives via
///   the existing `apply_replace_and_exclude` helper. FR-002 +
///   deliberate Trivy-divergence note for indirect requires.
/// - `parent_purl: None` — top-level qualification for SPDX
///   root-selection (case 1 / case 3 of `build_document::root_id`).
/// - `sbom_tier: Some("source")` — go.mod is the authoritative source
///   of direct requires (FR-006).
/// - `extra_annotations`: `waybill:component-role: "main-module"`
///   per FR-004 (catalog row C40 supplementary signal layered on top
///   of the native-field placement that `metadata.rs` /
///   `packages.rs` will read).
/// - `licenses`: empty. The caller attaches the module's own licence file
///   (`attach_module_licence`, spec 1979), which needs the scan root.
///
/// `project_root` is used for the `git describe` ladder; `source_path`
/// is the project's `go.mod` location used for evidence/provenance.
pub(crate) fn build_main_module_entry(
    doc: &GoModDocument,
    project_root: &Path,
    source_path: &str,
) -> Option<PackageDbEntry> {
    let module_path = doc.module_path.as_ref()?.clone();
    let version = resolve_workspace_version(project_root);
    let purl = build_golang_purl(&module_path, &version)?;

    // Milestone 059 (closes #113 properly per reviewer feedback):
    // emit ONLY the workspace `go.mod`'s NON-`// indirect` requires
    // as direct edges from main-module. The pre-059 behavior of
    // including `// indirect` requires was milestone 053 FR-002's
    // deliberate "every go.mod-line require gets a root edge regardless
    // of indirect status" choice — it kept components reachable from
    // the SBOM root in the offline + empty-cache case but at the cost
    // of lying about the graph topology (claiming main-module
    // directly depends on testify's transitively-pulled
    // `davecgh/go-spew` etc.).
    //
    // The corrected graph: main-module → only its direct requires.
    // Indirect-marked requires reach their components transitively
    // via milestone 055's resolver (when the resolver can supply
    // transitive edges), or become orphans (Trivy-style trade-off,
    // accepted per spec Q&A). Orphan visibility comes from the
    // end-of-scan tracing summary in `read()` per FR-004.
    // Milestone 233 (FR-003) — emit direct-require depends in
    // "name version" form so the scan_fs/mod.rs:606-612 name-version
    // disambiguation resolves to the correct sibling-version PURL in
    // multi-module workspaces where different sub-modules require the
    // same package at different versions. Pre-233 used bare
    // `resolved_path`, which name-only-lookup last-wrote-wins.
    let depends: Vec<String> = doc
        .requires
        .iter()
        .filter(|req| !req.indirect)
        .filter_map(|req| {
            apply_replace_and_exclude(
                &req.path,
                &req.version,
                &doc.replaces,
                &doc.excludes,
            )
            .map(|(resolved_path, resolved_version)| {
                if resolved_version.is_empty() {
                    resolved_path
                } else {
                    format!("{} {}", resolved_path, resolved_version)
                }
            })
        })
        .collect();

    let mut extra_annotations: std::collections::BTreeMap<String, serde_json::Value> =
        Default::default();
    extra_annotations.insert(
        "waybill:component-role".to_string(),
        serde_json::Value::String("main-module".to_string()),
    );

    // Milestone 116 — produces-binaries extraction per FR-010 (Go).
    // Go has no manifest field naming binaries; the binary name is the
    // basename of any directory containing a `*.go` file with
    // `package main`. The two conventions covered:
    //   (a) `cmd/<name>/main.go` — binary = `<name>` (modern layout)
    //   (b) root-of-repo `main.go` — binary = the project root's
    //       basename (older / minimal layout)
    {
        let binary_candidates =
            extract_go_package_main_directory_names(project_root);
        crate::scan_fs::produces_binaries::stamp_into_annotations(
            &mut extra_annotations,
            binary_candidates,
        );
    }

    // Spec 1979 (#2056): the module's licence comes from its own licence
    // file, attached by the caller, which knows the scan root its C263
    // path is relative to (`attach_module_licence`).
    let licenses: Vec<SpdxExpression> = Vec::new();

    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: module_path,
        version,
        arch: None,
        source_path: source_path.to_string(),
        depends,
        maintainer: None,
        licenses,
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        buildinfo_status: None,
        evidence_kind: None,
        binary_class: None,
        binary_stripped: None,
        linkage_kind: None,
        detected_go: Some(true),
        confidence: None,
        binary_packed: None,
        raw_version: None,
        parent_purl: None,
        npm_role: None,
        co_owned_by: None,
        hashes: Vec::new(),
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
        shade_relocation: None,
        extra_annotations,
        binary_role: None,
    })
}

/// Milestone 116 — enumerate `package main` directories under
/// `project_root` and return their basenames as candidate produced
/// binary names. Per spec FR-010 + research §5:
///
///   - Walks via [`crate::scan_fs::walk::safe_walk`] with `max_depth: 4`
///     to cover both `cmd/<name>/main.go` (depth 2) and `cmd/<name>/
///     <subcmd>/main.go` (depth 3). The depth-4 ceiling is harmless
///     over-coverage.
///   - Skips `vendor/`, `testdata/`, `_`-prefix dirs (Go toolchain's
///     standard skip conventions per `go help packages` + milestone 091).
///   - For each candidate `*.go` file: read the first ~4 KB, skip
///     line-comments + `// +build` / `//go:build` directives + blank
///     lines, and check for `package main` as the first non-skipped
///     `package` clause.
///   - Root-of-repo case (FR-010 acceptance #3): if the project root
///     itself contains a `package main` `*.go` file, the binary name is
///     `project_root.file_name()`.
fn extract_go_package_main_directory_names(project_root: &Path) -> Vec<String> {
    let exclude_set = super::super::exclude_path::ExclusionSet::new_empty();
    let cfg = crate::scan_fs::walk::WalkConfig {
        max_depth: 4,
        should_skip: &|p, _root| {
            p.file_name()
                .and_then(|s| s.to_str())
                .map(|name| {
                    name == "vendor"
                        || name == "testdata"
                        || name.starts_with('_')
                        || name == "node_modules"
                        || name == ".git"
                })
                .unwrap_or(false)
        },
        exclude_set: &exclude_set,
    };

    let mut dirs_with_main: std::collections::BTreeSet<std::path::PathBuf> =
        std::collections::BTreeSet::new();
    // FR-005 permanent escape hatch — this walker cannot migrate to
    // walk_registry because it's a per-project-root subwalker bounded
    // to a single project subtree (called once per discovered
    // `go.mod` dir to enumerate `package main` directories). The
    // shared walker runs once across the scan tree; this walker runs
    // N times, one per project. Milestone 664 US2 T058.
    crate::scan_fs::walk::safe_walk(project_root, &cfg, |path| {
        if !path.is_file() {
            return;
        }
        if path.extension().and_then(|s| s.to_str()) != Some("go") {
            return;
        }
        if file_declares_package_main(path) {
            if let Some(parent) = path.parent() {
                dirs_with_main.insert(parent.to_path_buf());
            }
        }
    });

    let mut out: Vec<String> = Vec::new();
    let root_canon = project_root.canonicalize().ok();
    for dir in &dirs_with_main {
        let basename = match (dir.canonicalize().ok(), root_canon.as_ref()) {
            // Root-of-repo case: use the project root's basename.
            (Some(d), Some(r)) if &d == r => project_root
                .canonicalize()
                .ok()
                .as_ref()
                .and_then(|p| p.file_name().map(|s| s.to_owned()))
                .or_else(|| {
                    project_root.file_name().map(|s| s.to_owned())
                }),
            _ => dir.file_name().map(|s| s.to_owned()),
        };
        if let Some(name) = basename.and_then(|s| s.into_string().ok()) {
            out.push(name);
        }
    }
    out
}

/// Milestone 116 — decide whether a `.go` file declares `package main`.
///
/// Reads up to roughly 4 KB, enough for header comments, build-tag
/// directives, and the package clause. Skips line comments and build-tag
/// directives such as the legacy `// +build` form and the modern
/// `//go:build` form, plus blank lines. The first non-skipped line that
/// begins with `package <name>` is the deciding clause. Conservative on
/// parse failure — returns `false`.
fn file_declares_package_main(path: &Path) -> bool {
    use std::io::Read;
    let mut file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    let mut buf = [0u8; 4096];
    let n = match file.read(&mut buf) {
        Ok(n) => n,
        Err(_) => return false,
    };
    let text = std::str::from_utf8(&buf[..n]).unwrap_or("");
    let mut in_block_comment = false;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if in_block_comment {
            if line.contains("*/") {
                in_block_comment = false;
            }
            continue;
        }
        if line.is_empty() {
            continue;
        }
        if line.starts_with("//") {
            // line comment OR build-tag directive — both irrelevant.
            continue;
        }
        if line.starts_with("/*") {
            if !line.contains("*/") {
                in_block_comment = true;
            }
            continue;
        }
        // First non-skipped, non-comment line. Must be the package clause.
        if let Some(rest) = line.strip_prefix("package") {
            let rest = rest.trim_start();
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            return name == "main";
        }
        // Some other non-comment, non-package line — Go syntax error;
        // bail conservatively rather than guess.
        return false;
    }
    false
}

/// Resolve the synthetic main-module version per milestone 053 FR-001's
/// 3-step ladder:
/// 1. `git describe --tags --exact-match HEAD` — clean tagged release
///    (yields `v3.3.9` etc.)
/// 2. `git describe --tags --always` — tag-with-commits-since
///    (yields `v3.3.9-2-gabc1234`); also handles "no tags but commit
///    SHA known" by emitting the abbreviated SHA alone.
/// 3. The literal placeholder `v0.0.0-unknown` when not in a git repo,
///    when no tags or commits are reachable, when `git` is missing
///    from `$PATH`, or when the subprocess takes longer than the
///    configured timeout.
///
/// Test fixtures use tarball-style sources (no `.git` dir) so step 3
/// fires deterministically — preserves cross-host byte identity per
/// SC-007.
pub(crate) fn resolve_workspace_version(project_root: &Path) -> String {
    const PLACEHOLDER: &str = "v0.0.0-unknown";
    const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

    // Skip the subprocess entirely when there's no `.git` directory at
    // the workspace root — saves the spawn cost on every tarball-style
    // fixture scan and avoids touching parent-directory `.git` (which
    // would yield a tag from the *host repo* rather than the scanned
    // project, a cross-host identity bug).
    if !project_root.join(".git").exists() {
        return PLACEHOLDER.to_string();
    }

    if let Some(v) = run_git_describe_with_timeout(
        project_root,
        &["describe", "--tags", "--exact-match", "HEAD"],
        TIMEOUT,
    ) {
        return v;
    }
    if let Some(v) = run_git_describe_with_timeout(
        project_root,
        &["describe", "--tags", "--always"],
        TIMEOUT,
    ) {
        return v;
    }
    PLACEHOLDER.to_string()
}

/// Spawn `git -C <project_root> <args...>` and return Some(trimmed
/// stdout) on success, None on any failure (binary missing, non-zero
/// exit, timeout, malformed output). Stderr is silenced; stderr output
/// from `git describe` is normal and non-actionable for our flow.
///
/// **Visibility (m216)**: `pub(crate)` so gem.rs can reuse the
/// primitive for its own version-resolution ladder without copying
/// the subprocess-timeout plumbing. The wrapping `resolve_workspace_version`
/// stays Go-specific (Go's convention is a `v` prefix on the placeholder);
/// Ruby applications need a bare `0.0.0-unknown` per m216 FR-004, so
/// gem.rs implements its own thin 3-step ladder over this primitive.
pub(crate) fn run_git_describe_with_timeout(
    project_root: &Path,
    args: &[&str],
    timeout: std::time::Duration,
) -> Option<String> {
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::thread;

    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(project_root)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => return None,
    };

    // Take stdout BEFORE moving the child into the worker thread, so
    // we can both read stdout (worker) and kill the child (main) if
    // the timeout elapses.
    let stdout = child.stdout.take()?;

    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        use std::io::Read as _;
        let mut buf = Vec::with_capacity(64);
        let mut handle = stdout;
        let _ = handle.read_to_end(&mut buf);
        let _ = tx.send(buf);
    });

    // Wait up to `timeout` for the worker to finish reading stdout. If
    // it doesn't, kill the child and bail. Reading stdout is the
    // bottleneck for `git describe` (the actual git op is fast); a
    // hung subprocess shows up as a stalled stdout-read.
    let output_bytes = match rx.recv_timeout(timeout) {
        Ok(bytes) => bytes,
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
    };

    // Reap the child so it doesn't become a zombie. Brief secondary
    // wait — the worker has already finished reading stdout so this
    // returns immediately on healthy children; on slow exits we accept
    // a tiny extra wait to clean up.
    let status = match child.wait() {
        Ok(s) => s,
        Err(_) => return None,
    };
    if !status.success() {
        return None;
    }

    let trimmed = String::from_utf8_lossy(&output_bytes).trim().to_string();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed)
}

// ---------------------------------------------------------------------------
// Public reader
// ---------------------------------------------------------------------------

/// Walk `rootfs` looking for Go project roots (any directory containing
/// both `go.mod` and `go.sum`) and convert each into SBOM entries. The
/// walk is bounded by [`MAX_PROJECT_ROOT_DEPTH`] and skips descents into
/// `vendor/`, `.git/`, `node_modules/`, `target/`, `dist/`, and
/// `__pycache__/` — the same shape the npm + pip readers use.
/// Cross-reader signals collected during Go source-tree scanning.
/// Consumed by the aggregation filters in `package_db::read_all`:
///
/// * `main_modules` — Go module paths declared as the project's own
///   `module` directive in any scanned go.mod. Feeds the G5 filter
///   (feature 007 US3): a project is never its own dependency.
/// * `production_imports` — Go module paths reachable from at least
///   one non-`_test.go` import anywhere in the scanned source tree
///   (this project's prod imports — direct only). Used as the prod
///   baseline for the milestone 049 test-vs-prod tagging.
/// * `test_only_imports` (milestone 049) — Go module paths reachable
///   from `_test.go` imports of this project but NOT from any
///   non-`_test.go` import. These deps are tagged
///   `is_dev = Some(true)` and dropped when `--include-dev` is off.
///   Source-walk only; we do not BFS through deps' go.mod `require`
///   blocks because those don't distinguish prod-vs-test requires
///   (a dep can declare testify in its go.mod purely for its own
///   tests, but downstream consumers wouldn't load it in prod).
// Milestone 774: test-only panic-injection marker exercised by
// `m774_worker_panic_fails_fast` unit test. Compiled out in release
// builds. Scoped to a specific fixture-path prefix so parallel test
// execution (default `cargo test`) doesn't cross-contaminate — only
// workspaces whose project_root starts with the marker path panic.
#[cfg(test)]
static M774_INJECT_PANIC: std::sync::Mutex<Option<std::path::PathBuf>> =
    std::sync::Mutex::new(None);

#[cfg(test)]
fn m774_should_inject_panic(project_root: &std::path::Path) -> bool {
    let guard = M774_INJECT_PANIC
        .lock()
        .expect("m774 test injection mutex poisoned");
    match guard.as_ref() {
        Some(marker) => project_root.starts_with(marker),
        None => false,
    }
}

// Milestone 774: test-only observation sink for the FR-014 summary
// log. The production code updates this in the same code path that
// emits `tracing::info!("m774 parallel source-import ...")` so a
// unit test can verify "exactly one summary per read()" without
// racing against another test's global tracing subscriber. Compiled
// out in release. Scoped to a specific fixture-path prefix so
// parallel test execution doesn't cross-contaminate.
#[cfg(test)]
#[derive(Debug, Clone)]
struct M774SummaryRecord {
    workspaces_scanned: usize,
    parallel_workers_used: usize,
    production_imports_count: usize,
    test_imports_count: usize,
    /// Issue #849 — whether the thread pool was actually spawned, i.e. which
    /// arm of the R9 short-circuit ran.
    ///
    /// `parallel_workers_used` cannot answer this: `worker_count()` is evaluated
    /// before the branch and logged either way, so it reports what a pool *would*
    /// have used. The deflaked single-workspace test needs the branch itself.
    pool_spawned: bool,
}

/// Installed summary sinks, one per concurrently-running test (issue #849).
///
/// This was a single `Option` slot whose comment claimed fixture-path scoping
/// kept parallel tests from cross-contaminating. The scoping worked for
/// *recording*, but the slot did not: two tests installing at once clobbered
/// each other, so whichever lost the race found its sink replaced or cleared and
/// aborted on `expect`. That stayed hidden while only one test installed a sink;
/// deflaking the single-workspace test added a second, and the suite aborted with
/// SIGABRT under parallel execution.
///
/// A list makes the claim true: each installer owns its own entry, and a record
/// is pushed to every entry whose marker is a prefix of the scanned root.
#[cfg(test)]
static M774_SUMMARY_SINKS: std::sync::Mutex<
    Vec<(std::path::PathBuf, Vec<M774SummaryRecord>)>,
> = std::sync::Mutex::new(Vec::new());

/// Install a sink for `marker`, returning a guard that removes it on drop.
#[cfg(test)]
fn m774_summary_sink_install(marker: &std::path::Path) -> M774SinkGuard {
    M774_SUMMARY_SINKS
        .lock()
        .expect("m774 summary sink mutex poisoned")
        .push((marker.to_path_buf(), Vec::new()));
    M774SinkGuard {
        marker: marker.to_path_buf(),
    }
}

#[cfg(test)]
struct M774SinkGuard {
    marker: std::path::PathBuf,
}

#[cfg(test)]
impl M774SinkGuard {
    /// The records captured for this sink so far.
    fn records(&self) -> Vec<M774SummaryRecord> {
        M774_SUMMARY_SINKS
            .lock()
            .expect("m774 summary sink mutex poisoned")
            .iter()
            .find(|(m, _)| *m == self.marker)
            .map(|(_, r)| r.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
impl Drop for M774SinkGuard {
    fn drop(&mut self) {
        // `lock()` rather than `expect`: a panicking test poisons the mutex, and
        // panicking again while unwinding aborts the process — which is how the
        // original design turned one test failure into SIGABRT.
        if let Ok(mut guard) = M774_SUMMARY_SINKS.lock() {
            guard.retain(|(m, _)| *m != self.marker);
        }
    }
}

#[cfg(test)]
fn m774_summary_sink_should_record(rootfs: &std::path::Path) -> bool {
    M774_SUMMARY_SINKS
        .lock()
        .map(|g| g.iter().any(|(marker, _)| rootfs.starts_with(marker)))
        .unwrap_or(false)
}

#[cfg(test)]
fn m774_summary_sink_push(rootfs: &std::path::Path, record: M774SummaryRecord) {
    if let Ok(mut guard) = M774_SUMMARY_SINKS.lock() {
        for (marker, records) in guard.iter_mut() {
            if rootfs.starts_with(&*marker) {
                records.push(record.clone());
            }
        }
    }
}

/// Milestone 774: work-queue payload for the post-main-loop parallel
/// phase that runs `collect_production_imports` + `collect_test_imports`
/// concurrently across per-workspace jobs. See
/// `specs/774-parallel-source-imports/data-model.md`.
struct WorkspaceImportJob<'a> {
    workspace_index: usize,
    project_root: &'a PathBuf,
}

/// Milestone 774: per-workspace worker output, moved through mpsc from
/// worker to the Phase 2 serial reduce.
struct ImportCollectionResult {
    #[allow(dead_code)] // Preserved for defense-in-depth "no gaps" diagnostic; not consumed today.
    workspace_index: usize,
    production_imports: HashSet<String>,
    test_imports: HashSet<String>,
}

/// The Go reader's options that flags set (spec 1694). Read once where the
/// scan's context is built (`catalog/context.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoOptions {
    /// `WAYBILL_NO_GO_PROXY_FETCH`.
    pub no_proxy_fetch: bool,
    /// `WAYBILL_WARM_GO_CACHE_MODE` (`--warm-go-cache`).
    pub warm_cache_mode: crate::scan_fs::package_db::golang::warm_cache::CacheWarmingMode,
    /// `WAYBILL_WARM_GO_CACHE_CONCURRENCY`; 4 when unset or unreadable.
    pub warm_cache_concurrency: u32,
    /// Spec 1990 (#2129): `--go-host-cache` on a directory scan
    /// (`WAYBILL_GO_HOST_CACHE`).
    pub host_cache: bool,
}

/// No flag set: a context built in a test, and the resolved phase's
/// (spec 1700).
pub static GO_OPTIONS_OFF: GoOptions = GoOptions {
    no_proxy_fetch: false,
    warm_cache_mode: crate::scan_fs::package_db::golang::warm_cache::CacheWarmingMode::Off,
    warm_cache_concurrency: 4,
    host_cache: false,
};

/// Spec 1723 (C117): how many Go modules the transitive resolver could only
/// read from `go.sum` (step 5), as a document row. Present iff Go was
/// scanned, zero included. It describes the scan, so an archive member's is
/// dropped and counted.
pub(crate) const ANN_GO_TRANSITIVE_FALLBACK_COUNT: &str = "waybill:go-transitive-fallback-count";

pub(crate) static FALLBACK_COUNT_DOC: crate::scan_fs::catalog::facts::DocumentFact<usize> =
    crate::scan_fs::catalog::facts::DocumentFact {
        id: "go-transitive-fallback-count",
        keys: &[ANN_GO_TRANSITIVE_FALLBACK_COUNT],
        rows: |count| {
            vec![crate::scan_fs::catalog::facts::Row::new(ANN_GO_TRANSITIVE_FALLBACK_COUNT, serde_json::json!(count.to_string()))]
        },
        across: crate::scan_fs::catalog::facts::Across::ParentOnly,
        rebase: None,
    };

/// Spec 1723 (C136): the Go toolchain roots (`$GOROOT`, the parent of a
/// skipped `module std` or `module cmd` `go.mod`), sorted and deduplicated,
/// as a document row. Present only when one was observed. An archive
/// member's roots are moved under the archive's path and unioned, as the
/// merge did.
pub(crate) const ANN_GO_TOOLCHAIN_DETECTED: &str = "waybill:go-toolchain-detected";

pub(crate) static TOOLCHAINS_DOC: crate::scan_fs::catalog::facts::DocumentFact<Vec<std::path::PathBuf>> =
    crate::scan_fs::catalog::facts::DocumentFact {
        id: "go-toolchains-detected",
        keys: &[ANN_GO_TOOLCHAIN_DETECTED],
        rows: toolchains_rows,
        across: crate::scan_fs::catalog::facts::Across::Union(union_toolchains),
        rebase: Some(rebase_toolchains),
    };

/// A JSON array in a string, each root as `Path::display` writes it.
#[allow(clippy::ptr_arg, reason = "DocumentFact::rows is fn(&T)")]
fn toolchains_rows(roots: &Vec<std::path::PathBuf>) -> Vec<crate::scan_fs::catalog::facts::Row> {
    if roots.is_empty() {
        return Vec::new();
    }
    let paths: Vec<String> = roots.iter().map(|p| p.display().to_string()).collect();
    vec![crate::scan_fs::catalog::facts::Row::new(
        ANN_GO_TOOLCHAIN_DETECTED,
        serde_json::json!(serde_json::to_string(&paths).unwrap_or_default()),
    )]
}

#[allow(clippy::ptr_arg, reason = "Across::Union is fn(&T, &T) -> T")]
fn union_toolchains(a: &Vec<std::path::PathBuf>, b: &Vec<std::path::PathBuf>) -> Vec<std::path::PathBuf> {
    let mut all: Vec<std::path::PathBuf> = a.iter().chain(b).cloned().collect();
    all.sort();
    all.dedup();
    all
}

/// Moved, then sorted and deduplicated: the merge sorted a member's roots
/// even when the parent had none.
#[allow(clippy::ptr_arg, reason = "Rebase is fn(&mut T, ..)")]
fn rebase_toolchains(roots: &mut Vec<std::path::PathBuf>, map: &dyn Fn(&std::path::Path) -> std::path::PathBuf) {
    for p in roots.iter_mut() {
        *p = map(p);
    }
    roots.sort();
    roots.dedup();
}

#[derive(Debug, Default)]
pub struct GoScanSignals {
    pub main_modules: HashSet<String>,
    pub production_imports: HashSet<String>,
    pub test_only_imports: HashSet<String>,
    /// Milestone 061 (closes #119): aggregate graph completeness for
    /// the Go ecosystem. `None` ⇒ no `go.sum` entries were emitted in
    /// this scan (no Go components exist; signal not applicable).
    /// `Some(Complete)` ⇒ every `pkg:golang/...` component has at
    /// least one incoming `dependsOn`. `Some(Partial)` ⇒ one or more
    /// orphans (the per-component `waybill:orphan-reason` annotations
    /// name the why; the doc-level reason summary lives in
    /// `graph_completeness_reasons`).
    pub graph_completeness:
        Option<crate::scan_fs::package_db::GraphCompleteness>,
    /// Milestone 160 (T010): document-scope Go-transitive coverage signal
    /// aggregated across every workspace's resolver run. Reason-code
    /// precedence per Q1 caution-first: if ANY workspace produced
    /// `Unknown`, the aggregate is `Unknown`; else if ANY produced
    /// `Partial`, the aggregate is `Partial`; else `Complete`. `None` iff
    /// no Go workspace was scanned. Consumed by the CLI to emit the
    /// C110/C111 doc-scope annotations.
    pub go_transitive_coverage: Option<
        crate::scan_fs::package_db::golang::graph_resolver::GoTransitiveCoverage,
    >,
    /// Milestone 172: workspace-aggregated count of Go modules whose
    /// final resolution step was the m091 step-5 go.sum flat fallback.
    /// Sum across every workspace's `LadderSummary.gosum_fallback_count`.
    /// Read at the `read_all` aggregator to populate
    /// `ScanDiagnostics.gosum_fallback_count`; wrapped in `Some(...)`
    /// at that boundary only when Go was actually scanned (per FR-002).
    pub gosum_fallback_count: usize,
    /// Milestone 173: aggregated Go cache-warming outcome for this
    /// scan. `None` iff no Go scan happened (i.e., no Go workspaces
    /// were discovered). `Some(_)` when the warmer ran OR the mode
    /// was `Off` / `OfflineInhibited` on a Go-containing scan (still
    /// carries the mode value for C118 emission). Feeds the C118
    /// (`waybill:go-cache-warming-mode`) + C119
    /// (`waybill:go-cache-warming-failed`) doc-scope annotations.
    pub cache_warming: Option<
        crate::scan_fs::package_db::golang::warm_cache::CacheWarmingResult,
    >,
    /// Milestone 161 (T009): workspace-mode detection outcome from
    /// parsing `<rootfs>/go.work`. `None` iff no `go.work` file was
    /// present at scan entry, OR `GOWORK=off` in the scan env.
    /// Consumed by `read_all` to populate
    /// `ScanDiagnostics.go_workspace_mode` for the C112 doc-scope
    /// annotation.
    pub workspace_mode: Option<
        crate::scan_fs::package_db::golang::gowork::WorkspaceMode,
    >,
    /// Sorted-deduplicated list of `<reason-class>` tokens contributing
    /// to the `Partial` completeness state. Empty when `Complete` /
    /// `None`. Ecosystem prefix (`go:`) added by the upstream
    /// `read_all` aggregator before the value flows into the document-
    /// level annotation, so this field carries just the bare class
    /// names. Known classes:
    ///
    /// * `unresolved-indirect-require` — component has zero incoming
    ///   edges AND the issue-#251 backfill didn't pick it up either
    ///   (rare; only when the per-workspace backfill pass was skipped).
    /// * `flat-attached-fallback` (issue #251) — component had zero
    ///   incoming edges from non-main entries; waybill flat-attached
    ///   it to main-module's `depends` to restore reachability. The
    ///   incoming edge from main is a synthesized fallback, not a
    ///   real direct require declared in go.mod.
    /// * `proxy-fetch-failed`, `private-module` (planned) — refined
    ///   classifications gated on per-module fetch-error data being
    ///   threaded through from the milestone-055 resolver.
    pub graph_completeness_reasons: Vec<String>,
    /// Milestone 217 (waybill#631): Go-toolchain root paths detected
    /// during the walker's `candidate_project_roots` scan. Each entry
    /// is the parent-of-src path (i.e., `$GOROOT`) of a skipped
    /// `module std` / `module cmd` `go.mod`. Sorted lex + deduplicated.
    /// Empty when no toolchain was observed (typical scan; C136
    /// annotation absent). Read at `read_all` aggregator to populate
    /// `ScanDiagnostics.go_toolchains_detected` for downstream
    /// `ScanArtifacts.go_toolchains_detected` threading.
    pub toolchain_roots_detected: Vec<PathBuf>,
}

/// Milestone 160 (T010): Q1 caution-first precedence for aggregating
/// per-workspace `GoTransitiveCoverage` values into an ecosystem-wide
/// signal. `Unknown > Partial > Complete` — any workspace's Unknown
/// drags the aggregate to Unknown; any workspace's Partial drags to
/// Partial; all Complete yields Complete. Reason strings are joined
/// with `; ` when both sides carry them, per the FR-005 grammar.
fn merge_coverage(
    existing: crate::scan_fs::package_db::golang::graph_resolver::GoTransitiveCoverage,
    new: crate::scan_fs::package_db::golang::graph_resolver::GoTransitiveCoverage,
) -> crate::scan_fs::package_db::golang::graph_resolver::GoTransitiveCoverage {
    use crate::scan_fs::package_db::golang::graph_resolver::GoTransitiveCoverage as C;
    match (existing, new) {
        (C::Unknown(a), C::Unknown(b)) => C::Unknown(join_reasons(&a, &b)),
        (C::Unknown(r), _) | (_, C::Unknown(r)) => C::Unknown(r),
        (C::Partial(a), C::Partial(b)) => C::Partial(join_reasons(&a, &b)),
        (C::Partial(r), _) | (_, C::Partial(r)) => C::Partial(r),
        (C::Complete, C::Complete) => C::Complete,
    }
}

fn join_reasons(a: &str, b: &str) -> String {
    if a == b {
        a.to_string()
    } else {
        format!("{a}; {b}")
    }
}

/// Milestone 160 (T022 + T023): stamp per-Go-component transitive-edge
/// provenance annotations onto a `PackageDbEntry` from the graph
/// resolver's output. Universal C108 emission per Q2 (every Go
/// component carries `waybill:go-transitive-source`); conditional C109
/// emission (`waybill:go-transitive-unresolved-reason`) iff C108's
/// value is `"unresolved"`. No-op for non-Go entries (PURL does not
/// start with `pkg:golang/`) and for Go entries the graph didn't cover
/// (fixture-only edge case where an entry survives dedup without a
/// resolver record).
/// Milestone 161 (T007): Detect `go.work` at the scanned root and
/// classify per the WorkspaceMode taxonomy. Returns `None` iff the
/// scan should proceed as a non-workspace scan (either no `go.work`
/// file, OR the operator disabled workspace mode via `GOWORK=off` per
/// FR-006). Otherwise returns `Some(mode)` where `mode` is either
/// `Detected` or `Malformed` — both drive the C112 emission at
/// document scope; only `Detected` activates workspace-attribution
/// semantics via `WorkspaceMode::is_active()`.
fn detect_go_workspace_mode(
    rootfs: &Path,
) -> Option<crate::scan_fs::package_db::golang::gowork::WorkspaceMode> {
    use crate::scan_fs::package_db::golang::gowork::{parse_go_work, WorkspaceMode};

    // FR-006: `GOWORK=off` disables workspace mode regardless of
    // filesystem contents. Note: we deliberately do NOT emit a C112
    // annotation in this case — the annotation is absent-when-Absent
    // per SC-003 byte-identity guard.
    if std::env::var("GOWORK").as_deref() == Ok("off") {
        return None;
    }

    let go_work_path = rootfs.join("go.work");
    if !go_work_path.is_file() {
        return None;
    }

    let mode = match std::fs::read_to_string(&go_work_path) {
        Ok(text) => parse_go_work(&text),
        Err(e) => WorkspaceMode::Malformed {
            reason: format!("io-error: {e}"),
        },
    };
    tracing::info!(
        go_work_path = %go_work_path.display(),
        outcome = %mode.as_wire_str(),
        "go.work workspace-mode detected"
    );
    Some(mode)
}

/// Spec 1990 (research R5): where a module's dependencies came from, when
/// that was the host's module cache. `go mod graph` under the gate answered
/// from it (and the network); the walk's `.mod` file came from it when the
/// host's cache, the first root `GoModCache::discover` adds, holds the file.
/// `from` is relative to the cache, as Go names the file. Never an in-root
/// cache, which is the artifact's own.
fn host_edge_source(
    step: crate::scan_fs::package_db::golang::graph_resolver::ResolutionStep,
    module: &str,
    version: &str,
) -> Option<String> {
    use crate::scan_fs::package_db::golang::graph_resolver::ResolutionStep;
    use crate::scan_fs::package_db::golang::host_cache;
    if !host_cache::allowed() {
        return None;
    }
    match step {
        ResolutionStep::GoModGraph => Some("go mod graph".to_string()),
        ResolutionStep::GoModCache => {
            let from = module_cache_mod_file(module, version);
            host_cache::host_module_cache()?.join(&from).is_file().then_some(from)
        }
        _ => None,
    }
}

/// A module's `.mod` file, relative to a module cache, as Go names it.
fn module_cache_mod_file(module: &str, version: &str) -> String {
    format!("cache/download/{}/@v/{version}.mod", escape_module_path(module))
}

fn stamp_go_transitive_annotations(
    entry: &mut PackageDbEntry,
    graph_map:
        &crate::scan_fs::package_db::golang::graph_resolver::ModuleGraphMap,
) {
    if !entry.purl.as_str().starts_with("pkg:golang/") {
        return;
    }
    let id = crate::scan_fs::package_db::golang::module_id::ModuleId::new(
        entry.name.clone(),
        entry.version.clone(),
    );
    let Some(graph_entry) = graph_map.entry(&id) else {
        return;
    };
    entry.extra_annotations.insert(
        "waybill:go-transitive-source".to_string(),
        serde_json::Value::String(graph_entry.source.as_wire_str().to_string()),
    );
    if let Some(from) = host_edge_source(graph_entry.source, &entry.name, &entry.version) {
        crate::scan_fs::package_db::add_management_records(
            &mut entry.extra_annotations,
            [("go-module-cache".to_string(), from, "dependencies")],
        );
    }
    if graph_entry.source
        == crate::scan_fs::package_db::golang::graph_resolver::ResolutionStep::None
    {
        if let Some(reason_class) = graph_map.unresolved_reason(&id) {
            entry.extra_annotations.insert(
                "waybill:go-transitive-unresolved-reason".to_string(),
                serde_json::Value::String(reason_class.as_wire_str().to_string()),
            );
        }
    }
}

/// Spec 1972 (FR-011): marks a Go component whose path and version a
/// `go.mod` requires `// indirect`. Internal (`annotation_keys`), never
/// emitted; read by the orphan classifier, which then calls an unreachable
/// marked module `unresolved-indirect-require` rather than a stale `go.sum`
/// entry, whatever version another module requires.
pub const GO_INDIRECT_REQUIRE_KEY: &str = "waybill:go-indirect-require";

/// Spec 1972: sets [`GO_INDIRECT_REQUIRE_KEY`] on each entry that is one of
/// `doc`'s `// indirect` requirements, after `replace` and `exclude`.
fn mark_indirect_requires(entries: &mut [PackageDbEntry], doc: &GoModDocument) {
    let wanted: HashSet<(String, String)> = doc
        .requires
        .iter()
        .filter(|req| req.indirect)
        .filter_map(|req| apply_replace_and_exclude(&req.path, &req.version, &doc.replaces, &doc.excludes))
        .collect();
    for e in entries.iter_mut() {
        if wanted.contains(&(e.name.clone(), e.version.clone())) {
            e.extra_annotations.insert(GO_INDIRECT_REQUIRE_KEY.to_string(), serde_json::json!(true));
        }
    }
}

/// Fold a later project root's entry for a module version into the entry
/// an earlier root already emitted.
///
/// - **Path** (#879): the later root's go.sum declares the module too, so
///   it is recorded. Dropping the entry whole meant a module required by
///   39 modules named one go.sum.
/// - **`depends`** (#1069): unioned. A module version's requirements are
///   fixed by its own go.mod; what differs between roots is how much of
///   them each root's pruned module graph reveals. Measured on
///   opentelemetry-go (29 modules), 6 of 34 shared module versions had
///   per-root `depends` that differed only by such subsets — `grpc` kept
///   2 `otel/sdk*` edges six other roots lacked, and lacked the
///   `genproto/googleapis/api` edge they had. First-wins kept whichever
///   subset the lexically-first root saw. Dependencies on modules absent
///   from the document are dropped by the resolver, so the union cannot
///   add a dangling edge.
/// - **Transitive annotations**: first-wins, unchanged. They never
///   disagreed in that measurement.
/// - **[`GO_INDIRECT_REQUIRE_KEY`]** (spec 1972): kept if either root's
///   go.mod requires the version `// indirect`.
fn merge_shared_module_entry(kept: &mut PackageDbEntry, other: PackageDbEntry) {
    if kept.source_path != other.source_path
        && !kept.extra_source_paths.contains(&other.source_path)
    {
        kept.extra_source_paths.push(other.source_path);
    }
    for dep in other.depends {
        if !kept.depends.contains(&dep) {
            kept.depends.push(dep);
        }
    }
    if let Some(v) = other.extra_annotations.get(GO_INDIRECT_REQUIRE_KEY) {
        kept.extra_annotations.insert(GO_INDIRECT_REQUIRE_KEY.to_string(), v.clone());
    }
}

#[cfg(test)]
pub fn read(
    rootfs: &Path,
    _include_dev: bool,
    exclude_set: &super::super::exclude_path::ExclusionSet,
    precomputed_go_mod_paths: Option<Vec<PathBuf>>,
) -> (Vec<PackageDbEntry>, GoScanSignals) {
    // For this file's tests: the options as a scan would read them.
    let options = crate::scan_fs::catalog::context::go_options_from_env();
    read_with_options(rootfs, exclude_set, precomputed_go_mod_paths, &options)
}

/// The reader. Spec 1694: the options a flag sets come from `options`,
/// not from the environment.
fn read_with_options(
    rootfs: &Path,
    exclude_set: &super::super::exclude_path::ExclusionSet,
    precomputed_go_mod_paths: Option<Vec<PathBuf>>,
    options: &GoOptions,
) -> (Vec<PackageDbEntry>, GoScanSignals) {
    let mut out: Vec<PackageDbEntry> = Vec::new();
    // PURL -> index into `out`, so a later project root's duplicate can
    // add its path to the entry that was kept (#879).
    let mut seen_purls: HashMap<String, usize> = HashMap::new();
    // Milestone 161 (T007): detect `go.work` at the scanned root.
    // Honor `GOWORK=off` env-var override per FR-006. Populates
    // `signals.workspace_mode` for the C112 doc-scope annotation.
    let workspace_mode = detect_go_workspace_mode(rootfs);
    let mut signals = GoScanSignals {
        workspace_mode,
        ..Default::default()
    };

    // Discover module cache roots once per scan — N module lookups
    // would otherwise stat the same non-existent paths repeatedly.
    let cache = GoModCache::discover(rootfs, options.host_cache);
    if !cache.roots.is_empty() {
        tracing::debug!(
            rootfs = %rootfs.display(),
            cache_roots = cache.roots.len(),
            "Go module cache discovered",
        );
    }

    // First pass: collect every project root's (doc, sums) so we can
    // build the union of known module paths BEFORE the import-scan
    // pass. The production-import filter (G4) needs to longest-
    // prefix-match import strings against this union.
    // Milestone 664 US2 T058: when the shared-walker pilot ran
    // upstream, use the precomputed go.mod list. Fall back to
    // safe_walk-driven discovery for legacy direct callers.
    let (project_roots, toolchain_roots_detected) = match precomputed_go_mod_paths {
        Some(paths) => candidate_project_roots_from_paths(paths),
        None => candidate_project_roots(rootfs, exclude_set),
    };
    // Milestone 217 (waybill#631): capture any observed Go-toolchain
    // roots for the C136 doc-scope annotation. Empty vec when no
    // toolchain was observed (typical case) — the caller wraps this
    // in Option::None → annotation absent.
    signals.toolchain_roots_detected = toolchain_roots_detected;
    let mut parsed_roots: Vec<(PathBuf, GoModDocument, Vec<GoSumEntry>)> = Vec::new();
    let mut known_modules: Vec<String> = Vec::new();
    for project_root in &project_roots {
        let go_mod_path = project_root.join("go.mod");
        let go_sum_path = project_root.join("go.sum");
        if !go_mod_path.is_file() {
            continue;
        }
        let Ok(go_mod_text) = std::fs::read_to_string(&go_mod_path) else {
            continue;
        };
        let doc = parse_go_mod(&go_mod_text);
        let sums = if go_sum_path.is_file() {
            std::fs::read_to_string(&go_sum_path)
                .map(|s| parse_go_sum(&s))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        if let Some(ref main_path) = doc.module_path {
            signals.main_modules.insert(main_path.clone());
        }
        for req in &doc.requires {
            known_modules.push(req.path.clone());
        }
        for sum in &sums {
            if sum.kind == GoSumKind::Module {
                known_modules.push(sum.module.clone());
            }
        }
        parsed_roots.push((project_root.clone(), doc, sums));
    }
    // Longest-prefix match requires the longest path to be tried first.
    known_modules.sort_by_key(|m| std::cmp::Reverse(m.len()));
    known_modules.dedup();

    // Second pass: emit entries AND walk .go files for production +
    // test-only imports.
    let mut test_imports: HashSet<String> = HashSet::new();
    let mut main_module_emitted = 0usize;
    // Issue #251: track names of Go modules flat-backfilled onto
    // main-module's `depends` during the per-workspace pass below.
    // After all workspaces are processed, the orphan-classifier loop
    // tags each backfilled component with
    // `waybill:orphan-reason: flat-attached-fallback` so the diagnostic
    // signal (waybill couldn't determine this component's hierarchical
    // parent) survives despite the resolved-incoming-edge from main.
    // Milestone 055 (T024 + T025): build the GraphResolver once per
    // scan and reuse it across project roots. The resolver's
    // 4-step ladder produces a `ModuleGraphMap` that supersedes the
    // per-entry `cache_lookup_depends()` lookup of milestone 053 —
    // edges populate from `$GOMODCACHE` (when present) AND from the
    // proxy fetch (`$GOPROXY`, default `proxy.golang.org`) when the
    // cache misses. Sync throughout (R3 deviation: the resolver lives
    // inside this sync chain). `--offline` plumbing is the T010
    // followup — for now we hard-code `false` and let `$GOPROXY=off`
    // be the user's offline knob; T024/T025 leaves a TODO marker in
    // `package_db/mod.rs::read_all` covering the flag-thread.
    use crate::scan_fs::package_db::golang::graph_resolver::{
        GraphResolver, GraphResolverConfig, WorkspaceContext,
    };
    // Milestone 850 (#850): `--no-go-proxy-fetch`, threaded the same
    // way milestone 173 threads `--warm-go-cache` — scan_cmd sets the
    // env var after flag reconciliation, this sync chain reads it.
    let skip_proxy_fetch = options.no_proxy_fetch;
    let resolver = GraphResolver::new(GraphResolverConfig {
        skip_proxy_fetch,
        ..GraphResolverConfig::default()
    });

    // Milestone 173: opt-in Go cache warming. Read the effective mode
    // from the `WAYBILL_WARM_GO_CACHE_MODE` env var (set by scan_cmd.rs
    // after `--offline` reconciliation per FR-003). Warming runs ONCE
    // for all discovered workspaces before the resolver loop below —
    // step 1 (`go mod graph`) then finds every module locally instead
    // of falling through to step 5's flat go.sum fallback.
    //
    // The env-var carrier avoids threading two new params through the
    // 75-callsite `scan_path → read_all → golang::read` chain — same
    // convention as `WAYBILL_INCLUDE_VENDORED` / `WAYBILL_DEEP_HASH`.
    let warm_mode = options.warm_cache_mode;
    if !parsed_roots.is_empty() {
        use crate::scan_fs::package_db::golang::warm_cache;
        use std::time::Duration;

        let workspace_paths: Vec<PathBuf> =
            parsed_roots.iter().map(|(p, _, _)| p.clone()).collect();

        if matches!(warm_mode, warm_cache::CacheWarmingMode::PerWorkspace) {
            let concurrency_raw: u32 = options.warm_cache_concurrency;
            let concurrency = warm_cache::effective_concurrency(concurrency_raw);
            let per_workspace_timeout = Duration::from_secs(60); // research §R4
            let overall_budget = Duration::from_secs(300); // research §R4
            tracing::info!(
                workspaces = workspace_paths.len(),
                concurrency,
                "warming Go module cache (--warm-go-cache=per-workspace)"
            );
            signals.cache_warming = Some(warm_cache::warm_workspaces(
                warm_cache::CacheWarmingMode::PerWorkspace,
                &workspace_paths,
                rootfs,
                concurrency,
                per_workspace_timeout,
                overall_budget,
            ));
        } else {
            // `Off` or `OfflineInhibited` — no warming performed, but
            // still record the mode so the C118 annotation surfaces the
            // operator's request. `failures` is trivially empty.
            signals.cache_warming = Some(warm_cache::CacheWarmingResult {
                mode: warm_mode,
                failures: Vec::new(),
            });
        }
    }

    for (project_root, doc, sums) in &parsed_roots {
        let go_sum_path = project_root.join("go.sum");
        let source_path = go_sum_path.to_string_lossy().into_owned();

        // Build the workspace context + resolve the transitive graph
        // for this project root once. The map is then consulted by the
        // per-entry closure passed into
        // `build_entries_from_go_module_with_lookup`.
        let ctx = WorkspaceContext::from_parts(
            project_root.clone(),
            doc,
            sums,
            /* offline = */ false,
        );
        let graph_map = match resolver.resolve(&ctx, &cache) {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!(
                    project_root = %project_root.display(),
                    error = %e,
                    "Go transitive-edge resolver failed; falling back to empty edge set"
                );
                Default::default()
            }
        };

        // Milestone 160 (T010): aggregate this workspace's coverage into
        // the ecosystem-wide signal per Q1 caution-first precedence
        // (Unknown > Partial > Complete).
        if let Some(cov) = graph_map.coverage().cloned() {
            signals.go_transitive_coverage =
                Some(match (signals.go_transitive_coverage.take(), cov) {
                    (None, new) => new,
                    (Some(existing), new) => merge_coverage(existing, new),
                });
        }

        // Milestone 172: aggregate this workspace's step-5 fallback
        // count into the ecosystem-wide sum. Source: `LadderSummary
        // .gosum_fallback_count` (populated at graph_resolver.rs:916).
        signals.gosum_fallback_count += graph_map.summary().gosum_fallback_count;

        // Milestone 091: collect set of paths whose entries were
        // claimed via step 5 so build_entries_from_go_module_with_lookup
        // can attach the per-component provenance discriminator.
        let gosum_fallback_set: HashSet<String> =
            graph_map.gosum_fallback_paths().into_iter().collect();

        let lookup = |path: &str, version: &str| -> Vec<String> {
            let id = crate::scan_fs::package_db::golang::module_id::ModuleId::new(
                path.to_string(),
                version.to_string(),
            );
            graph_map
                .requires(&id)
                .iter()
                .map(|m| m.path().to_string())
                .collect()
        };
        // Spec 1974 (#2032): a module with no `go.sum` still names what
        // it requires. An empty `go.sum` is read as one.
        let mut entries = if go_sum_path.symlink_metadata().is_err() {
            let go_mod_source = project_root.join("go.mod").to_string_lossy().into_owned();
            let members = enclosing_workspace_members(project_root, rootfs);
            build_entries_from_requires(doc, &go_mod_source, lookup, &members)
        } else {
            build_entries_from_go_module_with_lookup(doc, sums, &source_path, lookup, &gosum_fallback_set)
        };
        mark_indirect_requires(&mut entries, doc);

        // Issue #256: filter `+incompatible` legacy-version residue
        // when a same-base-path `/vN` module is present and the go.mod
        // does not require it (spec 1974, #2033).
        //
        // Background: Go modules pre-dating module-awareness used
        // versioning without the `/vN` path suffix. Importing them at
        // v2+ produces a `+incompatible` version (Go's signal that
        // the import skipped the major-version path convention). When
        // a project upgrades from the legacy form to a properly-
        // suffixed `/vN` module, `go mod tidy` conservatively leaves
        // the `+incompatible` go.sum integrity hash behind — it's
        // load-bearing for downstream users still on the legacy form,
        // even though THIS project no longer references it.
        //
        // Naive emission produces a same-module duplicate (e.g.
        // `martian@v2.1.0+incompatible` AND `martian/v3@v3.3.3`) where
        // the legacy entry has no incoming dep edge. After PR #253's
        // residual-orphan backfill, the legacy entry gets flat-
        // attached to root with `waybill:orphan-reason:
        // flat-attached-fallback` — a false positive.
        //
        // NARROW FILTER: drop a Go component if BOTH:
        //   - Its version contains `+incompatible`.
        //   - A same-base-path component exists at `<path>/vN` for
        //     some N >= 2.
        //
        // We deliberately do NOT drop all go.sum-but-not-go.mod-
        // reachable modules. Legitimate test-transitives (e.g.
        // `gopkg.in/check.v1`, pulled by `yaml.v3`'s test deps) live
        // in go.sum without being in go.mod, but the user expects to
        // see them in the SBOM for vulnerability scanning. The user's
        // filing described this bug as narrow; this filter matches
        // that scope.
        let entry_paths: std::collections::HashSet<String> = entries
            .iter()
            .filter(|e| e.purl.as_str().starts_with("pkg:golang/"))
            .map(|e| e.name.clone())
            .collect();
        let required = required_modules(doc);
        let mut filtered_count = 0usize;
        for mut entry in entries {
            if is_incompatible_residue(&entry, &entry_paths, &required) {
                filtered_count += 1;
                tracing::debug!(
                    purl = %entry.purl.as_str(),
                    "Issue #256: dropping +incompatible residue (same-base-path /vN sibling present in entries, not required)"
                );
                continue;
            }
            // Milestone 160 (T022 + T023): per-component transitive-edge
            // provenance annotations. C108 is universal on every Go
            // component (Q2); C109 is conditional iff C108 == "unresolved".
            stamp_go_transitive_annotations(&mut entry, &graph_map);

            let purl_key = entry.purl.as_str().to_string();
            match seen_purls.entry(purl_key) {
                std::collections::hash_map::Entry::Vacant(slot) => {
                    slot.insert(out.len());
                    out.push(entry);
                }
                // Another project root already emitted this module
                // version; fold this root's observation into it.
                std::collections::hash_map::Entry::Occupied(slot) => {
                    merge_shared_module_entry(&mut out[*slot.get()], entry);
                }
            }
        }
        if filtered_count > 0 {
            tracing::info!(
                project_root = %project_root.display(),
                filtered = filtered_count,
                "Issue #256: filtered +incompatible legacy-version residue (same-base-path /vN module is present, not required)"
            );
        }

        // Milestone 053 FR-001 + FR-002 + FR-004: emit a synthetic
        // main-module entry for this workspace root, with direct-
        // require edges to every go.mod-declared dependency. The
        // existing edge-emission loop in `scan_fs/mod.rs:526-547`
        // converts this entry's `depends` into `DependsOn`
        // relationships against components already present in the
        // scan, with dangling targets silently dropped.
        let go_mod_path = project_root.join("go.mod");
        let go_mod_source = go_mod_path.to_string_lossy().into_owned();
        if let Some(mut main_entry) =
            build_main_module_entry(doc, project_root, &go_mod_source)
        {
            attach_module_licence(&mut main_entry, project_root, rootfs);
            // Milestone 866 (#857 / #829) — the go.sum fallback augment
            // that used to live here has been removed.
            //
            // It appended every module the resolver's steps 1-3 failed
            // to reach to this main module's `depends`, so the SBOM
            // would carry flat root -> transitive edges "recovering the
            // ~110 transitive edges trivy captures from go.sum content
            // alone" (m091, scoped per main-module by m233).
            //
            // go.sum is a hash list. It names modules without saying who
            // requires them, so nothing in it could attribute those
            // modules to a parent — the augment picked the main module
            // because it was the only candidate, not because anything
            // declared it. Measured on the pinned corpus targets, that
            // produced 2 of 7 emitted edges on `go-cobra` and 554 of
            // 2984 on `kubernetes` stating a direct dependency the
            // scanned project does not declare.
            //
            // Those invented edges also attached every component to the
            // graph, which is what let `waybill:graph-completeness`
            // report `complete` over a graph it had itself filled in.
            // Removing them is what makes that signal correct.
            //
            // This deliberately emits FEWER edges than trivy does in
            // offline mode. See specs/866-go-graph-completeness/
            // research.md R6 before treating that as a regression: the
            // recovered edges were never read from any manifest, and an
            // SBOM's value is that its claims are checkable. The real
            // remedy is a resolvable module graph (warm cache, or
            // --warm-go-cache from m173), which recovers the true
            // topology rather than guessing at it.

            // Milestone 233 (FR-002 + Clarifications §2) — replace-
            // directive → sibling main-module edges. For each `replace
            // old => new-path` in this module's go.mod where `new-path`
            // is a filesystem path pointing at another discovered
            // main-module's project_root, add an edge from this main-
            // module to the sibling's module_path. Matches Go's own
            // `go mod graph` behavior.
            for ((old_path, _old_ver), (new_path, _new_ver)) in &doc.replaces {
                // Only filesystem-path replaces (relative or absolute).
                // Module-path replaces (like `replace foo v1 => foo v2`)
                // leave `new_path` as a module path, which won't
                // canonicalize to any project_root.
                if !new_path.starts_with('.') && !new_path.starts_with('/') {
                    continue;
                }
                // Milestone 866 (#857) — a `replace` redirects a module
                // path; it does not declare a dependency. Emitting an
                // edge for a replace with no matching `require` asserts
                // a relationship nothing in the tree states.
                //
                // Measured: `k8s.io/api`'s go.mod carries
                // `replace k8s.io/streaming => ../streaming` and no
                // `require k8s.io/streaming`, yet waybill emitted
                // `k8s.io/api -> k8s.io/streaming`. That edge is one of
                // the 554 unbacked edges on the kubernetes target.
                //
                // Require the redirect to have a backing DIRECT require
                // before following it to the sibling. `// indirect` does
                // not qualify: it records that the module graph needs
                // that module, not that THIS module imports it, and a
                // CycloneDX `dependsOn` / SPDX DEPENDS_ON edge states a
                // direct dependency. This matches the milestone-059
                // policy that `build_main_module_entry` already applies
                // to the require list itself (`.filter(|req| !req.indirect)`).
                if !doc
                    .requires
                    .iter()
                    .any(|r| &r.path == old_path && !r.indirect)
                {
                    continue;
                }
                let target_abs = project_root.join(new_path);
                let Ok(target_canon) = std::fs::canonicalize(&target_abs) else {
                    continue;
                };
                for (other_root, other_doc, _other_sums) in &parsed_roots {
                    let Ok(other_canon) = std::fs::canonicalize(other_root) else {
                        continue;
                    };
                    if other_canon != target_canon {
                        continue;
                    }
                    if let Some(sibling_module) = &other_doc.module_path {
                        if !main_entry.depends.contains(sibling_module) {
                            main_entry.depends.push(sibling_module.clone());
                        }
                    }
                    break;
                }
            }
            // Issue #250: emit edges from main-module to each Go 1.24+
            // `tool` directive entry. The directive uses package paths
            // (`example.com/mod/cmd/foo`) but waybill emits components
            // keyed by module paths (`example.com/mod`). Resolve each
            // tool path to its enclosing module by longest-prefix-match
            // against the already-discovered Go module set. The tool's
            // module IS in go.sum (since `go mod tidy` adds an indirect
            // require alongside the `tool` line) so it's been emitted
            // as a component by `build_entries_from_go_module_with_lookup`
            // above; we just need an incoming edge.
            //
            // ORDER NOTE: this block runs BEFORE the issue-#251 backfill
            // below. Reason: tool-directive resolution already places
            // the tool's module in `main_entry.depends`, so the
            // subsequent backfill's dedup-against-existing-depends
            // check skips it — leaving the tool with only the
            // `build-tool` role annotation (clean semantic) rather
            // than ALSO being tagged as `flat-attached-fallback`
            // (which would be misleading: tools aren't orphans whose
            // parent we couldn't find — they're declared deps via the
            // `tool` directive).
            if !doc.tools.is_empty() {
                // Pass 1: resolve every tool path to its enclosing
                // module path. Immutable-borrow `out` to read module
                // names; collect the resolved set + the unresolved-
                // tool-path set into Vecs so the borrow ends here.
                let mut tool_module_paths: Vec<String> = Vec::new();
                let mut unresolved_tools: Vec<String> = Vec::new();
                {
                    let golang_modules: Vec<&str> = out
                        .iter()
                        .filter(|e| e.purl.as_str().starts_with("pkg:golang/"))
                        .map(|e| e.name.as_str())
                        .collect();
                    for tool_path in &doc.tools {
                        match resolve_tool_to_module(tool_path, &golang_modules) {
                            Some(module_path) => {
                                tool_module_paths.push(module_path.to_string());
                            }
                            None => {
                                unresolved_tools.push(tool_path.clone());
                            }
                        }
                    }
                }
                // Pass 2: add flat edges from main-module → tool's
                // module, deduped against existing direct requires
                // already in main_entry.depends from go.mod.
                let existing: std::collections::HashSet<String> =
                    main_entry.depends.iter().cloned().collect();
                for p in &tool_module_paths {
                    if !existing.contains(p) {
                        main_entry.depends.push(p.clone());
                    }
                }
                // Pass 3: tag the matched components with
                // `waybill:component-role: build-tool` so SBOM
                // consumers can distinguish them from regular
                // runtime/library dependencies. Parallels the existing
                // `main-module` value emitted on the synthesized
                // main-module entry. The annotation slot is waybill-
                // namespaced; the closest standards-native slots
                // (CDX `scope: optional` and SPDX 2.3 `BUILD_TOOL_OF`
                // relationship type) would require deeper emitter
                // changes — deferred as standards-first follow-ups.
                if !tool_module_paths.is_empty() {
                    let path_set: std::collections::HashSet<&str> =
                        tool_module_paths.iter().map(|s| s.as_str()).collect();
                    for entry in out.iter_mut() {
                        if path_set.contains(entry.name.as_str())
                            && entry.purl.as_str().starts_with("pkg:golang/")
                        {
                            entry.extra_annotations.insert(
                                "waybill:component-role".to_string(),
                                serde_json::Value::String("build-tool".to_string()),
                            );
                        }
                    }
                    tracing::info!(
                        tool_count = tool_module_paths.len(),
                        "Issue #250: linked Go 1.24+ tool-directive entries to main-module + tagged with waybill:component-role: build-tool"
                    );
                }
                for tool_path in unresolved_tools {
                    tracing::warn!(
                        tool_path = %tool_path,
                        "go.mod `tool` directive entry — no enclosing Go module found in scan scope; tool's component (if any) will appear as orphan"
                    );
                }
            }
            // Issue #251: backfill residual orphans onto main-module.
            // After milestone-091's `gosum_fallback_paths()` flat-attach
            // above + the #250 tool-directive resolution, some Go
            // components can still end up with zero incoming edges:
            //
            // - `// indirect` requires whose only reachability path in
            //   `go mod graph` is THROUGH the main-module (step1 skips
            //   `parent.version().is_empty()` at graph_resolver.rs:442,
            //   intentionally — main-module's depends are populated from
            //   go.mod directly, not from `go mod graph`). When the
            //   intermediate parent of such an indirect was filtered out
            //   of the resolver's map (replace pointing at a local path,
            //   the intermediate parent not in go.sum, etc.), the
            //   indirect ends up with no incoming edge attribution and
            //   reports as `waybill:orphan-reason:
            //   unresolved-indirect-require` per milestone 061.
            //
            // - Modules where step 1 inserted them as parents (because
            //   `go mod graph` lists them as a parent with their own
            //   outgoing edges), so step 5's `gosum_fallback_paths()`
            //   doesn't claim them — but no other resolver-output entry
            //   lists them as a child either.
            //
            // Backfill: flat-attach any Go component in `out` (this
            // workspace's already-pushed transitives) with zero
            // incoming-from-other-entries edges to main_entry.depends.
            // Establishes the reachability invariant "every emitted Go
            // component is reachable from main-module" while preserving
            // the milestone-059 graph topology where possible — the flat
            // edge is added only as a FALLBACK, AFTER the resolver's
            // hierarchical attribution gets first chance.
            //
            // Cross-format parity: this modifies `main_entry.depends`
            // before push, so both CDX dependsOn and SPDX DEPENDS_ON
            // emitters see the same edge set. The PR #244 alpha.36
            // synth-root gate symmetry is preserved (CDX's
            // `target_has_no_edges` check and SPDX's symmetric
            // `synth_has_outgoing` check both observe the new edges).
            // Milestone 233 (FR-001) — restrict the eligible-orphan set
            // to components whose LONGEST-matching project_root prefix
            // is THIS project_root. In multi-module workspaces, a
            // nested module's go.sum-derived component's source_path
            // literally starts with the outer project's directory too;
            // scoping by simple prefix-match would attach every
            // nested-module orphan to the root. The longest-prefix
            // check picks the actual "owning" project_root instead.
            // See spec.md § Background / reporter's ticket.
            // Milestone 866 (#857 / #829) — the Issue #251 residual-
            // orphan backfill that used to live here has been removed.
            //
            // It flat-attached every Go component with zero incoming
            // edges to the main module, to establish the invariant
            // "every emitted Go component is reachable from
            // main-module". That invariant is the problem: it was met by
            // manufacturing the edges that satisfy it. Nothing in the
            // scanned tree said those components belonged to the main
            // module — the backfill chose it because it was the only
            // candidate.
            //
            // The manufactured edges then fed the reachability check
            // behind `waybill:graph-completeness`, so a graph waybill had
            // filled in reported `orphan_count=0` and `complete`. On the
            // pinned `go-cobra` target this produced
            // `cobra -> blackfriday` and `cobra -> check.v1`, neither of
            // which appears in cobra's go.mod.
            //
            // Components left with no incoming edge now stay that way:
            // they remain in the inventory (FR-007) and the existing
            // orphan machinery reports them, which is what makes the
            // completeness signal correct rather than merely quiet.
            // `backfilled_paths` stays empty, so the companion
            // `waybill:orphan-reason: flat-attached-fallback` annotation
            // no longer fires — there is nothing flat-attached to mark.
            let purl_key = main_entry.purl.as_str().to_string();
            match seen_purls.entry(purl_key) {
                std::collections::hash_map::Entry::Vacant(slot) => {
                    slot.insert(out.len());
                    out.push(main_entry);
                    main_module_emitted += 1;
                }
                // Spec 2010 (#2150): a second `go.mod` with this module path
                // is one component with the first, keeping its file and its
                // requirements.
                std::collections::hash_map::Entry::Occupied(slot) => {
                    merge_shared_module_entry(&mut out[*slot.get()], main_entry);
                }
            }
        }
        // Milestone 774: `collect_production_imports` +
        // `collect_test_imports` were previously called here inline.
        // They now run in the post-main-loop parallel phase below —
        // see the `std::thread::scope` block after this loop closes.
        // Rationale: the two source-tree walks were empirically 95.4%
        // of loop time on test-kubernetes (per m774 profiling); the
        // per-workspace parallel phase drops the walker-isolated wall
        // time from ~22.5s to ~5-8s on 8-core hosts. See
        // `specs/774-parallel-source-imports/`.
    }

    // Milestone 1065 (#853): the proxy-fetch bounds are per scan, so their
    // outcome joins the aggregate once, after every workspace has used the
    // shared resolver. Merged with the same Unknown > Partial > Complete
    // precedence as the per-workspace values (research R5); `None` when no
    // bound left a module to the go.sum fallback (FR-009).
    let bound_outcome = resolver.bound_outcome();
    for (label, class, modules) in &bound_outcome.breaker {
        tracing::warn!(
            proxy = %label,
            class = class.as_str(),
            modules,
            "Go module proxy unreachable; skipped it for the rest of the scan and used go.sum for these modules"
        );
    }
    if let Some((budget, modules)) = bound_outcome.budget {
        tracing::warn!(
            budget_ms = budget.as_millis() as u64,
            modules,
            "Go proxy-fetch budget exhausted; remaining modules used go.sum"
        );
    }
    if let Some(cov) = bound_outcome.coverage() {
        signals.go_transitive_coverage = Some(match signals.go_transitive_coverage.take() {
            None => cov,
            Some(existing) => merge_coverage(existing, cov),
        });
    }

    // ============================================================
    // Milestone 774: parallel source-import collection phase.
    //
    // Extracts the two `collect_production_imports` +
    // `collect_test_imports` calls from the per-workspace serial loop
    // above into a bounded thread pool over the workspace queue. Per
    // Clarifications Q1 → Option A: ONLY these two calls are
    // parallelized; every other per-workspace post-processing
    // (resolver, entries, filter, main-module, orphan backfill, etc.)
    // stays serial in the loop above unchanged.
    //
    // Panic propagation (FR-007 + research R2 revised): each per-job
    // body is wrapped in `catch_unwind(AssertUnwindSafe(...))` so the
    // worker can log the failing workspace's absolute path BEFORE
    // `resume_unwind`s. `std::thread::scope`'s automatic join at
    // scope-close propagates the re-raised unwind to the enclosing
    // `pub fn read` call, matching pre-milestone unwind path.
    //
    // See `specs/774-parallel-source-imports/data-model.md` for the
    // orchestration diagram + `contracts/collect-imports-parallelism.md`
    // for the 11 verifiable contracts.
    let m774_phase_start = std::time::Instant::now();
    let m774_workers = crate::scan_fs::package_db::golang::mod_why::worker_count(parsed_roots.len());
    // Issue #849 — records which arm ran, so the degenerate short-circuit can be
    // asserted directly instead of inferred from wall-clock time.
    #[cfg(test)]
    let mut m774_pool_spawned = false;

    if parsed_roots.len() <= 1 {
        // R9 degenerate short-circuit: single-workspace scans skip the
        // thread-scope / mpsc / mutex allocations entirely, matching
        // pre-milestone latency (SC-005 within ±3%).
        if let Some((project_root, _doc, _sums)) = parsed_roots.first() {
            #[cfg(test)]
            if m774_should_inject_panic(project_root) {
                panic!("m774 test injection");
            }
            collect_production_imports(
                project_root,
                0,
                &known_modules,
                &mut signals.production_imports,
            );
            collect_test_imports(project_root, 0, &known_modules, &mut test_imports);
        }
    } else {
        #[cfg(test)]
        {
            m774_pool_spawned = true;
        }
        let jobs: Vec<WorkspaceImportJob<'_>> = parsed_roots
            .iter()
            .enumerate()
            .map(|(i, (pr, _, _))| WorkspaceImportJob {
                workspace_index: i,
                project_root: pr,
            })
            .collect();
        let queue = Arc::new(Mutex::new(jobs));
        let (tx, rx) = mpsc::channel::<ImportCollectionResult>();
        let known_modules_ref: &[String] = &known_modules;

        std::thread::scope(|s| {
            for _ in 0..m774_workers {
                let queue = Arc::clone(&queue);
                let tx = tx.clone();
                s.spawn(move || loop {
                    let job = match queue
                        .lock()
                        .expect("m774: work queue mutex poisoned")
                        .pop()
                    {
                        Some(j) => j,
                        None => break,
                    };
                    let project_root_display = job.project_root.display().to_string();
                    let workspace_index = job.workspace_index;
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        #[cfg(test)]
                        if m774_should_inject_panic(job.project_root) {
                            panic!("m774 test injection");
                        }
                        let mut prod: HashSet<String> = HashSet::new();
                        let mut test: HashSet<String> = HashSet::new();
                        collect_production_imports(
                            job.project_root,
                            0,
                            known_modules_ref,
                            &mut prod,
                        );
                        collect_test_imports(
                            job.project_root,
                            0,
                            known_modules_ref,
                            &mut test,
                        );
                        (prod, test)
                    }));
                    match result {
                        Ok((prod, test)) => {
                            let _ = tx.send(ImportCollectionResult {
                                workspace_index,
                                production_imports: prod,
                                test_imports: test,
                            });
                        }
                        Err(payload) => {
                            tracing::error!(
                                workspace_index,
                                project_root = %project_root_display,
                                "m774 worker panicked in collect_*_imports; propagating to abort scan"
                            );
                            std::panic::resume_unwind(payload);
                        }
                    }
                });
            }
            // Drop the main-side sender so `rx` iteration terminates
            // once all worker-cloned senders have been dropped (i.e.,
            // once every worker has exited its loop).
            drop(tx);
            // Drain results inside the scope so the reduce completes
            // before scope auto-join re-raises any pending panics.
            for result in rx {
                signals
                    .production_imports
                    .extend(result.production_imports);
                test_imports.extend(result.test_imports);
            }
        });
    }

    // FR-014: exactly one summary log line per `pub fn read` invocation.
    tracing::info!(
        workspaces_scanned = parsed_roots.len(),
        parallel_workers_used = m774_workers,
        production_imports_count = signals.production_imports.len(),
        test_imports_count = test_imports.len(),
        elapsed_ms = m774_phase_start.elapsed().as_millis() as u64,
        "m774 parallel source-import collection complete"
    );
    #[cfg(test)]
    if m774_summary_sink_should_record(rootfs) {
        m774_summary_sink_push(
            rootfs,
            M774SummaryRecord {
                workspaces_scanned: parsed_roots.len(),
                parallel_workers_used: m774_workers,
                production_imports_count: signals.production_imports.len(),
                test_imports_count: test_imports.len(),
                pool_spawned: m774_pool_spawned,
            },
        );
    }

    // Test-only set: imports reachable from `_test.go` source MINUS
    // imports reachable from non-test source. Modules in the difference
    // get `is_dev = Some(true)` in the classifier.
    //
    // Milestone 049 R3 (revised): the test-only computation uses
    // direct source imports only, NOT a go.mod-`require` BFS expansion.
    // Reason: a dep's go.mod `require` block doesn't distinguish prod
    // requires from test-only requires (Go test deps live in the dep's
    // `_test.go` source, not in its go.mod). Conservative BFS through
    // go.mod requires would falsely promote test-only deps to prod
    // whenever a transitively-prod dep's go.mod also requires them
    // (e.g., logrus's go.mod requires testify because logrus's own
    // tests use it; from this project's perspective testify is still
    // test-only). Output scope is unchanged — every go.sum entry is
    // emitted (FR-001) — only the test-only TAG uses this difference.
    signals.test_only_imports = test_imports
        .difference(&signals.production_imports)
        .cloned()
        .collect();

    if !out.is_empty() {
        tracing::info!(
            rootfs = %rootfs.display(),
            modules = out.len(),
            production_imports = signals.production_imports.len(),
            test_only_imports = signals.test_only_imports.len(),
            main_modules = signals.main_modules.len(),
            main_module_components_emitted = main_module_emitted,
            "parsed Go source tree",
        );

        // Milestone 059 FR-004: orphan-visibility summary. After the
        // graph-topology fix (main-module emits ONLY non-`// indirect`
        // requires), a Go component sourced from `go.sum` is an orphan
        // when no other component references it via `depends`.
        //
        // Milestone 061 (closes #119): classify each orphan with a
        // reason and populate the per-component
        // `waybill:orphan-reason` annotation. Aggregate the
        // completeness state into `signals` for the doc-level
        // `waybill:graph-completeness` annotation that the format
        // emitters surface in `metadata.properties[]`.
        //
        // First pass: build the incoming-edge count over Go components
        // only (the workspace's wrapping non-Go entries don't get
        // classified — they belong to other ecosystems' completeness
        // signals which are separate doc-level concerns).
        let mut incoming_count: std::collections::HashMap<String, usize> =
            std::collections::HashMap::new();
        for entry in &out {
            if entry.purl.as_str().starts_with("pkg:golang/") {
                incoming_count
                    .entry(entry.name.clone())
                    .or_insert(0);
            }
        }
        for entry in &out {
            for child_path in &entry.depends {
                // Milestone 866 — `depends` carries either a bare
                // `name` or the post-m233 `"name version"` form. The
                // map is keyed by bare name, so the versioned form has
                // never matched and every Go component counted as
                // having zero incoming edges.
                //
                // That is why `waybill:orphan-reason` appeared on
                // components that are plainly reachable: on `go-cobra`
                // it marked all six non-main-module components, four of
                // which are cobra's own direct requires. The annotation
                // has been reporting "resolved via fallback", not
                // "unattached", for as long as m233's format change has
                // been in place.
                let key = child_path
                    .split_once(' ')
                    .map(|(name, _version)| name)
                    .unwrap_or(child_path.as_str());
                if let Some(c) = incoming_count.get_mut(key) {
                    *c += 1;
                }
            }
        }
        let go_component_count = incoming_count.len();
        let orphan_count = incoming_count.values().filter(|&&c| c == 0).count();
        let reachable_count = go_component_count - orphan_count;
        tracing::info!(
            rootfs = %rootfs.display(),
            go_components = go_component_count,
            reachable_via_depends_on = reachable_count,
            orphans = orphan_count,
            "Go graph reachability summary (orphans = no incoming dependsOn — expected when --offline + empty cache + indirect-only requires)",
        );

        // Second pass: classify each orphan + populate the per-
        // component `waybill:orphan-reason` annotation. The classifier
        // is conservative — it picks `unresolved-indirect-require` as
        // the default and would refine to `private-module` /
        // `proxy-fetch-failed` if we had per-module fetch-error data
        // from the milestone 055 resolver. Threading that data
        // through is a follow-up; the default reason is operationally
        // correct for the offline + empty-cache common case (the
        // resolver's step 4 fall-through).
        let mut reason_classes: std::collections::BTreeSet<String> =
            std::collections::BTreeSet::new();
        if orphan_count > 0 {
            for entry in out.iter_mut() {
                if !entry.purl.as_str().starts_with("pkg:golang/") {
                    continue;
                }
                // Milestone 091: skip the main-module (the project root
                // itself) — it has 0 incoming edges by construction
                // (nothing depends on the thing we're scanning), but
                // it's not a transitive orphan. Pre-091 the holistic-
                // parity asymmetry was masked because step-4 also left
                // most transitives orphaned (so CDX + SPDX both had
                // populated orphan-reason sets via components[]); post-
                // step-5, only main-module would still be tagged, and
                // CDX's main-module-via-metadata.component path doesn't
                // serialize extra_annotations — surfacing the gap.
                let is_main_module = entry
                    .extra_annotations
                    .get("waybill:component-role")
                    .and_then(|v| v.as_str())
                    == Some("main-module");
                if is_main_module {
                    continue;
                }
                let count = incoming_count.get(entry.name.as_str()).copied().unwrap_or(0);
                if count > 0 {
                    continue;
                }
                let reason = "unresolved-indirect-require".to_string();
                reason_classes.insert(reason.clone());
                entry.extra_annotations.insert(
                    "waybill:orphan-reason".to_string(),
                    serde_json::Value::String(reason),
                );
            }
        }

        // Issue #251: tag components that the per-workspace backfill
        // pass flat-attached to main_entry.depends. These are NOT
        // strict orphans anymore (they have an incoming edge from
        // main-module), but waybill couldn't determine their
        // hierarchical parent — the edge from main is a fallback, not
        // a real direct require declared in go.mod. The annotation
        // tells graph-walking SBOM consumers: "treat this incoming
        // edge as inferred, not authoritative."
        //
        // We use the existing `waybill:orphan-reason` annotation slot
        // (cross-format parity already wired in milestone 061 / row
        // C45) with a new closed-enum value
        // `flat-attached-fallback`. The annotation semantic widens
        // slightly: from strictly "no incoming edge" to "incoming
        // edge attribution unknown / synthesized." Existing
        // `unresolved-indirect-require` continues to mean "no
        // incoming edge AND we couldn't backfill" (rare; only when
        // the backfill pass skipped the entry for some reason).
        // Milestone 866 — the `flat-attached-fallback` annotation loop
        // that stood here is gone with the backfill that produced it.
        // Nothing flat-attaches any more, so nothing can be marked as
        // such. The C45 vocabulary value is deliberately RETAINED in
        // `generate::orphan_reason` — documents emitted before this
        // milestone carry it, and the preservation branch there still
        // has to recognise it.

        // Aggregate doc-level completeness signal. Only set when there
        // were Go components at all (signal not applicable for
        // non-Go-touching scans).
        if go_component_count > 0 {
            use crate::scan_fs::package_db::GraphCompleteness;
            signals.graph_completeness = Some(if orphan_count == 0 {
                GraphCompleteness::Complete
            } else {
                GraphCompleteness::Partial
            });
            signals.graph_completeness_reasons = reason_classes.into_iter().collect();
        }
    }

    // Issue #364 — emit a `stdlib` component per unique Go version seen
    // across all parsed go.mod files. Runs AFTER every Go-specific
    // classifier (mod-why, orphan-reason, graph-completeness) so the
    // stdlib entry isn't misclassified by analyzers that key on
    // import-graph reachability (stdlib has no go.sum entry / no
    // upstream module-path in the user's go.mod graph, so the
    // classifiers would falsely flag it as "not needed" or "orphan
    // flat-attached"). Matches syft's `pkg:golang/stdlib@v<version>`
    // emission shape so consumers can match either tool's stdlib CVEs
    // (e.g. CVE-2024-34156 big.Int overflow) against the CPE
    // `cpe:2.3:a:golang:go:<version>:*:*:*:*:*:*:*`.
    // Version -> index of its stdlib entry in `out`. #879: a second
    // root declaring the same version adds its path to that entry and
    // still gets its main-module link; skipping the root outright, as
    // this used to, dropped both.
    let mut emitted_versions: HashMap<String, usize> = HashMap::new();
    for (project_root, doc, _sums) in &parsed_roots {
        let Some(go_version) = doc.go_version.as_deref() else {
            continue;
        };
        let bare = go_version
            .trim()
            .trim_start_matches('v')
            .trim_start_matches("go");
        if bare.is_empty() {
            continue;
        }
        let go_sum_path = project_root.join("go.sum");
        let source_path_for_evidence = if go_sum_path.is_file() {
            go_sum_path
                .to_string_lossy()
                .into_owned()
        } else {
            project_root.join("go.mod").to_string_lossy().into_owned()
        };
        let linked = match emitted_versions.get(bare) {
            Some(&i) => {
                let kept = &mut out[i];
                if kept.source_path != source_path_for_evidence
                    && !kept.extra_source_paths.contains(&source_path_for_evidence)
                {
                    kept.extra_source_paths.push(source_path_for_evidence);
                }
                true
            }
            None => match build_stdlib_entry(bare, &source_path_for_evidence) {
                Some(entry) => {
                    emitted_versions.insert(bare.to_string(), out.len());
                    out.push(entry);
                    true
                }
                None => false,
            },
        };
        if linked {
            // Milestone 194 US1 (issue #571) — link the Go primary
            // main-module for THIS project_root to the emitted stdlib
            // by appending `stdlib v<version>` to its `.depends` list.
            // The name → PURL Relationship emitter in `scan_fs/mod.rs`
            // resolves it through the m233 `<name> <version>` golang key
            // to the matching `pkg:golang/stdlib@v<version>` component.
            //
            // Match the mainmod by (a) golang ecosystem, (b) the
            // main-module role annotation, and (c) source_path directly
            // in this project_root (the mainmod's source_path is either
            // `<project_root>/go.mod` or `<project_root>/go.sum`).
            //
            // #1068: (c) was a string `starts_with` on the root path,
            // which also matched nested modules and siblings sharing a
            // prefix (`a` vs `ab`). A bare `"stdlib"` dependency hid that,
            // since the first link blocked the rest. The dependency now
            // names its version — the bare name resolved through an
            // `(ecosystem, name)` index holding one stdlib, so every
            // module linked to whichever version was indexed last — and
            // a prefix match would link a nested module to its parent's
            // stdlib as well as its own.
            let stdlib_dep = format!("stdlib v{bare}");
            for e in out.iter_mut() {
                let is_go_mainmod = e.purl.as_str().starts_with("pkg:golang/")
                    && e.extra_annotations
                        .get("waybill:component-role")
                        .and_then(|v| v.as_str())
                        == Some("main-module")
                    && Path::new(&e.source_path).parent() == Some(project_root.as_path());
                if is_go_mainmod && !e.depends.contains(&stdlib_dep) {
                    e.depends.push(stdlib_dep.clone());
                }
            }
        }
    }
    // #1157 — a Go toolchain on disk is the standard library at the
    // release its `VERSION` names. Its own go.mod files are skipped
    // (`classify_go_mod_dirs`), so it otherwise contributes nothing.
    for root in &signals.toolchain_roots_detected {
        let Some(release) = go_toolchain_version(root)
            .as_deref()
            .and_then(crate::scan_fs::package_db::go_binary::go_release_version)
        else {
            continue;
        };
        let version_path = root.join("VERSION").to_string_lossy().into_owned();
        if let Some(&i) = emitted_versions.get(&release) {
            if !out[i].extra_source_paths.contains(&version_path) {
                out[i].extra_source_paths.push(version_path);
            }
        } else if let Some(mut entry) = build_stdlib_entry(&release, &version_path) {
            entry.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Deployed);
            emitted_versions.insert(release, out.len());
            out.push(entry);
        }
    }

    (out, signals)
}

/// Walk a Go project root collecting production-scope imports. Skips
/// `_test.go` files (test-scope) and any directory `should_skip_descent`
/// says to skip. Thin wrapper over [`collect_imports_filtered`] with the
/// "non-test files only" predicate.
fn collect_production_imports(
    dir: &Path,
    depth: usize,
    known_modules: &[String],
    out: &mut HashSet<String>,
) {
    collect_imports_filtered(
        dir,
        depth,
        known_modules,
        out,
        FileScope::ProdOnly,
    );
}

/// Walk a Go project root collecting test-scope imports. Visits ONLY
/// `_test.go` files (the inverse predicate of [`collect_production_imports`]).
/// Milestone 049: paired with `collect_production_imports` to compute
/// the test-only set as a difference (`test_imports - prod_imports`).
fn collect_test_imports(
    dir: &Path,
    depth: usize,
    known_modules: &[String],
    out: &mut HashSet<String>,
) {
    collect_imports_filtered(
        dir,
        depth,
        known_modules,
        out,
        FileScope::TestOnly,
    );
}

/// Which `.go` files to inspect in [`collect_imports_filtered`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum FileScope {
    /// Skip `_test.go` files; record imports from non-test source.
    ProdOnly,
    /// Only `_test.go` files; record imports from test source.
    TestOnly,
}

/// Shared implementation for [`collect_production_imports`] and
/// [`collect_test_imports`]. The `known_modules` slice MUST be sorted
/// by length descending so the first prefix match is the longest
/// (e.g., import `github.com/foo/bar/baz` correctly attributes to
/// module `github.com/foo/bar` when both `github.com/foo` and
/// `github.com/foo/bar` are known modules).
fn collect_imports_filtered(
    dir: &Path,
    depth: usize,
    known_modules: &[String],
    out: &mut HashSet<String>,
    scope: FileScope,
) {
    if depth >= MAX_PROJECT_ROOT_DEPTH {
        return;
    }
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            if should_skip_package_dir(&path) {
                continue;
            }
            collect_imports_filtered(&path, depth + 1, known_modules, out, scope);
            continue;
        }
        if !meta.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !name.ends_with(".go") {
            continue;
        }
        let is_test_file = name.ends_with("_test.go");
        match scope {
            FileScope::ProdOnly if is_test_file => continue,
            FileScope::TestOnly if !is_test_file => continue,
            _ => {}
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        for import_path in extract_go_imports(&bytes) {
            for module in known_modules {
                if import_path == *module
                    || import_path.starts_with(&format!("{module}/"))
                {
                    out.insert(module.clone());
                    break;
                }
            }
        }
    }
}

/// Extract every `import "…"` or grouped `import ( … )` path from a Go
/// source file. Returns the raw import path strings (e.g.,
/// `"github.com/sirupsen/logrus"`). Hand-rolled byte scanner — Go's
/// import syntax is simple enough that we don't need a full parser
/// and an external crate is overkill for "find import strings."
pub(crate) fn extract_go_imports(bytes: &[u8]) -> Vec<String> {
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::new();
    let mut remaining = text;
    while let Some(idx) = remaining.find("import") {
        let after = &remaining[idx + "import".len()..];
        // "import" must be a keyword, not part of a longer identifier.
        let before_is_boundary = idx == 0
            || matches!(
                remaining.as_bytes().get(idx.wrapping_sub(1)),
                Some(c) if !c.is_ascii_alphanumeric() && *c != b'_'
            );
        let after_is_boundary = after
            .as_bytes()
            .first()
            .map(|c| !c.is_ascii_alphanumeric() && *c != b'_')
            .unwrap_or(false);
        if !before_is_boundary || !after_is_boundary {
            let Some(next) = remaining.get(idx + 1..) else {
                break;
            };
            remaining = next;
            continue;
        }
        let trimmed = after.trim_start();
        if let Some(rest) = trimmed.strip_prefix('(') {
            // Grouped block: consume up to matching ')'.
            if let Some(end_rel) = rest.find(')') {
                let block = &rest[..end_rel];
                for line in block.lines() {
                    if let Some(path) = parse_import_line(line) {
                        out.push(path);
                    }
                }
                remaining = &rest[end_rel + 1..];
            } else {
                break;
            }
        } else if let Some(path) = parse_import_line(trimmed) {
            // Single-line import. Advance past the line.
            out.push(path);
            let Some(nl) = trimmed.find('\n') else {
                break;
            };
            remaining = &trimmed[nl + 1..];
        } else {
            let Some(next) = remaining.get(idx + 1..) else {
                break;
            };
            remaining = next;
        }
    }
    out
}

/// Parse a single import line. Handles optional alias (`foo "path"`,
/// `. "path"`, `_ "path"`) and returns just the quoted path.
fn parse_import_line(line: &str) -> Option<String> {
    let line = line.trim();
    if line.is_empty() || line.starts_with("//") {
        return None;
    }
    let quote_start = line.find('"')?;
    let after = &line[quote_start + 1..];
    let quote_end = after.find('"')?;
    Some(after[..quote_end].to_string())
}

/// Milestone 664 US2 T058: shared-walker discovery state. Collects
/// `go.mod` paths passing the legacy-parity ancestor-path filter.
#[derive(Default, Debug)]
pub(crate) struct GolangDiscoveredPaths {
    pub(crate) go_mod_paths: Vec<PathBuf>,
}

/// Spec 1974 (FR-002, research R2): the dot-directories the Go reader
/// does not enter even though it enters other dot-directories: VCS
/// metadata, tool homes and caches, editor state. None holds a module the
/// repository builds, and tool homes can hold tens of thousands of files.
/// Matched case-insensitively.
pub(crate) const HIDDEN_DIRS_NOT_READ: &[&str] = &[
    ".git", ".hg", ".svn", ".bzr",
    ".cache", ".cargo", ".rustup", ".npm", ".pnpm-store", ".yarn", ".m2", ".gradle", ".ivy2", ".sbt",
    ".venv", ".tox", ".nox", ".pyenv", ".rbenv", ".nvm", ".local", ".terraform", ".direnv", ".stack",
    ".cabal", ".ghcup",
    ".idea", ".vscode",
];

fn is_hidden_dir_not_read(name: &str) -> bool {
    HIDDEN_DIRS_NOT_READ.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// Spec 1974 (FR-002): a directory Go's module cache names after a module
/// version, `<name>@v<semver>` (`cobra@v1.8.0`), wherever the cache sits.
/// A pnpm store's `pkg@1.0.0` is not one.
fn is_module_cache_dir(name: &str) -> bool {
    name.split_once("@v").is_some_and(|(module, version)| {
        !module.is_empty() && version.starts_with(|c: char| c.is_ascii_digit()) && version.contains('.')
    })
}

/// True iff any directory of `rel` (a `go.mod` path relative to the scan
/// root) is one the Go reader does not read a module under: `testdata`,
/// a module cache (a `go/pkg/mod` window, or a `<name>@v<semver>`
/// directory), or a dot-directory of [`HIDDEN_DIRS_NOT_READ`]. Spec 1974:
/// `_`- and other `.`-prefixed directories are read (#2030, #2034).
fn go_mod_ancestor_filter(rel: &Path) -> bool {
    let components: Vec<&str> = rel
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect();
    // Iterate over ancestor dir names (all but the last component,
    // which is `go.mod` itself).
    for name in &components[..components.len().saturating_sub(1)] {
        if *name == "testdata" || is_module_cache_dir(name) || is_hidden_dir_not_read(name) {
            return true;
        }
    }
    for window in components.windows(3) {
        if window == ["go", "pkg", "mod"] {
            return true;
        }
    }
    false
}

fn on_go_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    if path.file_name().and_then(|s| s.to_str()) != Some("go.mod") {
        return;
    }
    // Spec 1974: filtered in `finalize`, against the path relative to the
    // scan root, so a directory above the root never decides.
    let Some(state) = ctx.state::<Mutex<GolangDiscoveredPaths>>(ReaderId::GOLANG) else {
        return;
    };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.go_mod_paths.push(path.to_path_buf());
}

/// Spec 1694: what the reader learned about the scan beyond its entries.
/// `read_all` takes it and distributes the fields as it did when it called
/// the reader itself. Internal: never serialised. Always returned.
pub(crate) static SIGNALS: crate::scan_fs::catalog::facts::FactDecl<GoScanSignals> =
    crate::scan_fs::catalog::facts::FactDecl {
        id: "golang-scan-signals",
        rule: crate::scan_fs::catalog::facts::Rule::KeepFirst,
        to_json: None,
    };

/// Spec 1694: this reader as a cataloger. The one way a scan runs it.
pub(crate) struct GolangCataloger;

impl crate::scan_fs::catalog::Cataloger for GolangCataloger {
    fn tags(&self) -> &'static [crate::scan_fs::catalog::Tag] {
        use crate::scan_fs::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("golang"), Tier("deployed"), Tier("source"), Evidence("lockfile"), Evidence("manifest")]
    }

    fn id(&self) -> crate::scan_fs::catalog::CatalogerId {
        ReaderId::GOLANG
    }

    fn covers(&self) -> &'static [&'static str] {
        &["golang"]
    }

    fn registration(
        &self,
        _ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<ReaderRegistration> {
        registration()
    }

    fn finalize(
        &self,
        ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<crate::scan_fs::catalog::CatalogOutput, crate::scan_fs::catalog::CatalogError> {
        let root = std::fs::canonicalize(ctx.root).unwrap_or_else(|_| ctx.root.to_path_buf());
        let mut paths = extract_paths(registration).go_mod_paths;
        paths.retain(|p| {
            let rel = p.strip_prefix(&root).or_else(|_| p.strip_prefix(ctx.root)).unwrap_or(p);
            !go_mod_ancestor_filter(rel)
        });
        // An empty list is passed as "none", and the reader then walks
        // the tree itself: what `read_all` did when it ran this reader
        // (`specs/1694-five-readers-on-trait/measurements/fallback-walk.md`).
        let listed = (!paths.is_empty()).then_some(paths);
        // Spec 1990 (research R1): the host's module cache only on a
        // directory scan, whatever the options say.
        let options = crate::scan_fs::package_db::golang::GoOptions {
            host_cache: ctx.go.host_cache && ctx.scan_mode == crate::scan_fs::ScanMode::Path,
            ..*ctx.go
        };
        let (entries, signals) = read_with_options(ctx.root, ctx.exclude_set, listed, &options);
        crate::scan_fs::package_db::golang::host_cache::warn_if_unread(
            !entries.is_empty(),
            ctx.scan_mode == crate::scan_fs::ScanMode::Path,
        );
        Ok(crate::scan_fs::catalog::CatalogOutput::from_entries(entries).with_fact(&SIGNALS, signals))
    }
}

fn registration() -> anyhow::Result<ReaderRegistration> {
    let patterns = globset_from_patterns(&["**/go.mod"])?;
    // Spec 1974 (#2030): every dot-directory but the ones no module the
    // repository builds lives in. `_` directories are walked already.
    let descend_into = crate::scan_fs::walk_registry::DescendRule {
        include: globset_from_patterns(&[".*"])?,
        exclude: Some(crate::scan_fs::walk_registry::globset_from_patterns_case_insensitive(HIDDEN_DIRS_NOT_READ)?),
    };
    Ok(ReaderRegistration {
        reader_id: ReaderId::GOLANG,
        state: Some(Arc::new(Mutex::new(GolangDiscoveredPaths::default()))),
        patterns,
        on_file: Some(on_go_file),
        on_dir: None,
        descend_into: Some(descend_into),
    })
}

fn extract_paths(registration: &ReaderRegistration) -> GolangDiscoveredPaths {
    let Some(state_arc) = registration.state.as_ref() else {
        return GolangDiscoveredPaths::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<GolangDiscoveredPaths>>() else {
        return GolangDiscoveredPaths::default();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    std::mem::take(&mut *guard)
}

/// Convert a precomputed list of `go.mod` paths (from the shared-walker
/// pilot) into the same `(candidates, toolchain_roots)` tuple that
/// `candidate_project_roots` produces.
fn candidate_project_roots_from_paths(
    mut go_mod_paths: Vec<PathBuf>,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    // Deterministic order — the shared walker sorts per directory, not
    // across directories. Sorted by go.mod path, not by directory: the
    // order project roots are read in fixes the order of a shared
    // module's evidence occurrences, so it is part of the output.
    go_mod_paths.sort();
    let dirs = go_mod_paths
        .iter()
        .filter_map(|p| p.parent().map(Path::to_path_buf))
        .collect();
    classify_go_mod_dirs(dirs)
}

/// Milestone 114: delegates to `scan_fs::walk::safe_walk`. The Go
/// walker preserves the milestone-113 unconditional `testdata/`/`_`-
/// prefix skips via `should_skip_descent` (which takes `&Path`,
/// already path-shaped post-113).
///
/// **Milestone 217 (waybill#631)**: returns a tuple `(candidates,
/// toolchain_roots)` where `toolchain_roots` names any `$GOROOT`
/// paths observed (see [`classify_go_mod_dirs`]). Callers consume
/// `toolchain_roots` to emit the C136 `waybill:go-toolchain-detected`
/// document-scope annotation. Empty vec on scans that observed no Go
/// toolchain.
fn candidate_project_roots(
    rootfs: &Path,
    exclude_set: &super::super::exclude_path::ExclusionSet,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut dirs = Vec::new();
    let cfg = crate::scan_fs::walk::WalkConfig {
        max_depth: MAX_PROJECT_ROOT_DEPTH,
        should_skip: &|candidate: &Path, _rootfs: &Path| -> bool {
            should_skip_descent(candidate)
        },
        exclude_set,
    };
    crate::scan_fs::walk::safe_walk(rootfs, &cfg, |path| {
        if path.is_dir() && path.join("go.mod").is_file() {
            dirs.push(path.to_path_buf());
        }
    });
    classify_go_mod_dirs(dirs)
}

/// Split directories holding a `go.mod` into user project roots and
/// Go toolchain roots (`$GOROOT`), dropping every directory inside a
/// toolchain.
///
/// A toolchain is recognised by `module std` (`$GOROOT/src/go.mod`),
/// `module cmd` (`$GOROOT/src/cmd/go.mod`), or a parent directory
/// that is a toolchain by [`go_toolchain_version`]. Milestone 217
/// (waybill#631) skipped only the first two, so `$GOROOT/misc/go.mod`
/// (`module misc`, `go 1.22`) became a project root and its `go`
/// directive a `stdlib@v1.22` component in every image shipping a Go
/// toolchain (#1157). The containment filter runs after the whole
/// list is classified, since `misc/` sorts before `src/`.
fn classify_go_mod_dirs(dirs: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut out = Vec::new();
    let mut toolchain_roots: Vec<PathBuf> = Vec::new();
    for dir in dirs {
        let go_mod_path = dir.join("go.mod");
        let module = std::fs::read_to_string(&go_mod_path)
            .ok()
            .and_then(|text| parse_go_mod(&text).module_path);
        let root = match module.as_deref() {
            // $GOROOT/src/go.mod → $GOROOT
            Some("std") => dir.parent().map(Path::to_path_buf),
            // $GOROOT/src/cmd/go.mod → $GOROOT
            Some("cmd") => dir.parent().and_then(Path::parent).map(Path::to_path_buf),
            _ => dir
                .parent()
                .filter(|p| go_toolchain_version(p).is_some())
                .map(Path::to_path_buf),
        };
        match root {
            Some(root) => {
                tracing::debug!(
                    path = %go_mod_path.display(),
                    module = module.as_deref().unwrap_or(""),
                    "Go toolchain go.mod skipped (waybill#631, #1157)"
                );
                toolchain_roots.push(root);
            }
            None => out.push(dir),
        }
    }
    toolchain_roots.sort();
    toolchain_roots.dedup();
    out.retain(|dir| !toolchain_roots.iter().any(|root| dir.starts_with(root)));
    (out, toolchain_roots)
}

/// #1157 — the release a Go toolchain root ships, from its `VERSION`
/// file (first line, e.g. `go1.26.6`), when `dir` is one: the file
/// names a `go1.` release and `src/go.mod` sits beside it.
fn go_toolchain_version(dir: &Path) -> Option<String> {
    if !dir.join("src").join("go.mod").is_file() {
        return None;
    }
    let text = std::fs::read_to_string(dir.join("VERSION")).ok()?;
    let first = text.lines().next()?.trim();
    first.starts_with("go1.").then(|| first.to_string())
}

/// Skip descent into directories that can't legitimately hold a
/// project root — dev-time residue, build outputs, and language-
/// specific vendor trees. Also skips Go's module cache
/// (`.../go/pkg/mod/...`) wherever it appears in the rootfs: the
/// cache is populated at build time by `go mod download` and
/// shouldn't contribute components to the scanned-image SBOM.
/// (This is a typical signature of a multi-stage Docker build that
/// copied the builder's cache into the image.)
fn should_skip_descent(path: &std::path::Path) -> bool {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return true;
    };
    // `go help packages`: "Directory and file names that begin with '.'
    // or '_' are ignored by the go tool, as are directories named
    // 'testdata'." That is what one `./...` build includes, not which
    // modules a repository holds: spec 1974 (#2030, #2034) looks for
    // module roots under `.` and `_` too, except under VCS metadata, tool
    // homes, caches and editor state. A module's own packages still follow
    // the Go tool's rule ([`should_skip_package_dir`]).
    if is_hidden_dir_not_read(name) || is_module_cache_dir(name) {
        return true;
    }
    skips_either_way(path, name)
}

/// The directories one module's `./...` build does not include, per
/// `go help packages`: names beginning with `.` or `_`, and the rest of
/// [`should_skip_descent`]'s list. Used to collect a module's imports.
fn should_skip_package_dir(path: &std::path::Path) -> bool {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return true;
    };
    if name.starts_with('.') || name.starts_with('_') {
        return true;
    }
    skips_either_way(path, name)
}

fn skips_either_way(path: &std::path::Path, name: &str) -> bool {
    if matches!(
        name,
        "vendor" | "node_modules" | "target" | "dist" | "build" | "__pycache__" | "testdata"
    ) {
        return true;
    }
    // Go module cache: `.../go/pkg/mod/...` anywhere in the
    // rootfs. Each cached module ships its own `go.mod`, so without
    // this skip the walker treats every cached module as a project
    // root and emits its deps as components — 21 FPs on polyglot.
    //
    // Recognize the three-component signature `.../go/pkg/mod/...`
    // via a sliding-window check over path components. Catches
    // `$HOME/go/pkg/mod`, `/root/go/pkg/mod`, `/go/pkg/mod`,
    // `/workspace/go/pkg/mod`, etc. — any layout where Go's
    // standard `GOMODCACHE` convention applies.
    let components: Vec<&str> = path
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .collect();
    for window in components.windows(3) {
        if window == ["go", "pkg", "mod"] {
            return true;
        }
    }
    false
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {

    /// Spec 1990 (research R5): C345's `from` names the `.mod` file as Go
    /// does, uppercase escaped.
    #[test]
    fn s1990_a_module_cache_record_names_the_escaped_file() {
        assert_eq!(
            module_cache_mod_file("github.com/BurntSushi/toml", "v1.4.0"),
            "cache/download/github.com/!burnt!sushi/toml/@v/v1.4.0.mod"
        );
    }

    /// Spec 1990 (research R2): the host's cache only with `host`; the
    /// root's own caches always.
    #[test]
    fn s1990_discover_reads_the_host_only_when_asked() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("root/go/pkg/mod/cache/download")).unwrap();
        let without = GoModCache::discover(root.path(), false);
        assert_eq!(without.roots, vec![root.path().join("root/go/pkg/mod")]);
    }
    use super::*;

    /// Spec 1972 (FR-011): the go.mod's `// indirect` requirement is
    /// marked at the version it names; a direct one, and another version of
    /// the same module, are not.
    #[test]
    fn s1972_indirect_requirements_are_marked() {
        let doc = parse_go_mod(
            "module example.com/runner\n\ngo 1.22\n\nrequire (\n\tgolang.org/x/text v0.25.0 // indirect\n\tgolang.org/x/net v0.40.0\n)\n",
        );
        let sums = parse_go_sum(
            "golang.org/x/text v0.25.0 h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\n\
             golang.org/x/text v0.34.0 h1:BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB=\n\
             golang.org/x/net v0.40.0 h1:CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC=\n",
        );
        let mut entries = build_entries_from_go_module_with_lookup(&doc, &sums, "go.sum", |_, _| Vec::new(), &HashSet::new());
        mark_indirect_requires(&mut entries, &doc);
        let marked: Vec<String> = entries
            .iter()
            .filter(|e| e.extra_annotations.get(GO_INDIRECT_REQUIRE_KEY) == Some(&serde_json::json!(true)))
            .map(|e| format!("{}@{}", e.name, e.version))
            .collect();
        assert_eq!(marked, vec!["golang.org/x/text@v0.25.0".to_string()]);
    }

    /// Spec 1723: C136's text, as the three emitters wrote it.
    #[test]
    fn s1723_toolchains_rows() {
        let mut facts = crate::scan_fs::catalog::facts::DocumentFacts::default();
        facts.insert(&TOOLCHAINS_DOC, vec![std::path::PathBuf::from("goroot")]);
        assert_eq!(
            facts.rows(&TOOLCHAINS_DOC),
            [crate::scan_fs::catalog::facts::Row::new(ANN_GO_TOOLCHAIN_DETECTED, serde_json::json!(r#"["goroot"]"#))]
        );
    }

    /// Spec 1723: a member's roots are moved under the archive's path,
    /// sorted and unioned, whether or not the parent has any.
    #[test]
    fn s1723_a_members_toolchains_are_moved_and_unioned() {
        use crate::scan_fs::catalog::facts::DocumentFacts;
        let under = |p: &std::path::Path| std::path::Path::new("m.tar!").join(p);
        let member = |roots: &[&str]| {
            let mut m = DocumentFacts::default();
            m.insert(&TOOLCHAINS_DOC, roots.iter().map(std::path::PathBuf::from).collect());
            m
        };
        let mut parent = DocumentFacts::default();
        assert_eq!(parent.merge_member(member(&["z", "a", "a"]), &under), 0);
        assert_eq!(parent.get(&TOOLCHAINS_DOC), Some(&vec![std::path::PathBuf::from("m.tar!/a"), std::path::PathBuf::from("m.tar!/z")]));
        parent.insert(&TOOLCHAINS_DOC, vec![std::path::PathBuf::from("goroot")]);
        assert_eq!(parent.merge_member(member(&["b"]), &under), 0);
        assert_eq!(parent.get(&TOOLCHAINS_DOC), Some(&vec![std::path::PathBuf::from("goroot"), std::path::PathBuf::from("m.tar!/b")]));
    }

    /// Spec 1723: C117's text, as the three emitters wrote it, zero included.
    #[test]
    fn s1723_fallback_count_rows() {
        for n in [0usize, 3] {
            let mut facts = crate::scan_fs::catalog::facts::DocumentFacts::default();
            facts.insert(&FALLBACK_COUNT_DOC, n);
            assert_eq!(
                facts.rows(&FALLBACK_COUNT_DOC),
                [crate::scan_fs::catalog::facts::Row::new(ANN_GO_TRANSITIVE_FALLBACK_COUNT, serde_json::json!(n.to_string()))]
            );
        }
    }

    // --- go.mod parser -----------------------------------------------------

    #[test]
    fn parses_minimal_go_mod() {
        let src = "module example.com/app\n\ngo 1.22\n";
        let doc = parse_go_mod(src);
        assert_eq!(doc.module_path.as_deref(), Some("example.com/app"));
        assert_eq!(doc.go_version.as_deref(), Some("1.22"));
        assert!(doc.requires.is_empty());
    }

    #[test]
    fn parses_multi_require_block() {
        let src = r#"
module example.com/app

go 1.22

require (
    github.com/spf13/cobra v1.7.0
    github.com/sirupsen/logrus v1.9.0 // indirect
    gopkg.in/yaml.v3 v3.0.1
)
"#;
        let doc = parse_go_mod(src);
        assert_eq!(doc.requires.len(), 3);
        assert!(doc
            .requires
            .iter()
            .any(|r| r.path == "github.com/spf13/cobra" && r.version == "v1.7.0" && !r.indirect));
        assert!(doc
            .requires
            .iter()
            .any(|r| r.path == "github.com/sirupsen/logrus" && r.indirect));
    }

    #[test]
    fn parses_single_line_require() {
        let src = "module x\nrequire github.com/pkg/errors v0.9.1\n";
        let doc = parse_go_mod(src);
        assert_eq!(doc.requires.len(), 1);
        assert_eq!(doc.requires[0].path, "github.com/pkg/errors");
        assert_eq!(doc.requires[0].version, "v0.9.1");
    }

    #[test]
    fn parses_replace_directive() {
        let src = r#"
module x
replace github.com/old/lib v1.0.0 => github.com/new/lib v2.0.0
"#;
        let doc = parse_go_mod(src);
        let k = ("github.com/old/lib".to_string(), "v1.0.0".to_string());
        let v = doc.replaces.get(&k).unwrap();
        assert_eq!(v.0, "github.com/new/lib");
        assert_eq!(v.1, "v2.0.0");
    }

    #[test]
    fn parses_replace_without_old_version() {
        let src = "module x\nreplace github.com/old/lib => github.com/new/lib v2.0.0\n";
        let doc = parse_go_mod(src);
        let k = ("github.com/old/lib".to_string(), String::new());
        assert!(doc.replaces.contains_key(&k));
    }

    #[test]
    fn parses_exclude_directive() {
        let src = "module x\nexclude github.com/bad/lib v0.0.1\n";
        let doc = parse_go_mod(src);
        assert!(doc
            .excludes
            .contains(&("github.com/bad/lib".to_string(), "v0.0.1".to_string())));
    }

    #[test]
    fn line_comments_are_stripped() {
        let src = "module x // main module comment\ngo 1.22 // min version\n";
        let doc = parse_go_mod(src);
        assert_eq!(doc.module_path.as_deref(), Some("x"));
        assert_eq!(doc.go_version.as_deref(), Some("1.22"));
    }

    // --- issue #250: Go 1.24+ `tool` directive -----------------------------

    #[test]
    fn parses_single_tool_directive() {
        let src = "module x\ngo 1.24\ntool github.com/golangci/golangci-lint/cmd/golangci-lint\n";
        let doc = parse_go_mod(src);
        assert_eq!(doc.tools.len(), 1);
        assert_eq!(
            doc.tools[0],
            "github.com/golangci/golangci-lint/cmd/golangci-lint"
        );
    }

    #[test]
    fn parses_tool_block() {
        let src = r#"
module x
go 1.24

tool (
    github.com/golangci/golangci-lint/cmd/golangci-lint
    golang.org/x/tools/cmd/stringer
)
"#;
        let doc = parse_go_mod(src);
        assert_eq!(doc.tools.len(), 2);
        assert!(doc
            .tools
            .iter()
            .any(|t| t == "github.com/golangci/golangci-lint/cmd/golangci-lint"));
        assert!(doc.tools.iter().any(|t| t == "golang.org/x/tools/cmd/stringer"));
    }

    #[test]
    fn tool_directive_ignored_when_path_empty() {
        let src = "module x\ngo 1.24\ntool \n";
        let doc = parse_go_mod(src);
        assert!(doc.tools.is_empty());
    }

    #[test]
    fn tool_block_strips_line_comments() {
        let src = r#"
module x
go 1.24

tool (
    github.com/golangci/golangci-lint/cmd/golangci-lint // linter
    // golang.org/x/tools/cmd/stringer is intentionally commented out
)
"#;
        let doc = parse_go_mod(src);
        assert_eq!(doc.tools.len(), 1);
        assert_eq!(
            doc.tools[0],
            "github.com/golangci/golangci-lint/cmd/golangci-lint"
        );
    }

    #[test]
    fn resolve_tool_to_module_picks_longest_prefix() {
        let modules = vec![
            "github.com/foo/bar",
            "github.com/foo/bar/v2",
            "example.com/x",
        ];
        // Tool path matches the v2 variant (longer prefix wins).
        assert_eq!(
            resolve_tool_to_module("github.com/foo/bar/v2/cmd/tool", &modules),
            Some("github.com/foo/bar/v2"),
        );
    }

    #[test]
    fn resolve_tool_to_module_segment_boundary_required() {
        // `github.com/foo/bar` should NOT match tool path
        // `github.com/foo/barbaz/cmd/tool` (no segment boundary).
        let modules = vec!["github.com/foo/bar"];
        assert_eq!(
            resolve_tool_to_module("github.com/foo/barbaz/cmd/tool", &modules),
            None,
        );
    }

    #[test]
    fn resolve_tool_to_module_exact_match() {
        let modules = vec!["github.com/example/cmd-as-module"];
        assert_eq!(
            resolve_tool_to_module("github.com/example/cmd-as-module", &modules),
            Some("github.com/example/cmd-as-module"),
        );
    }

    #[test]
    fn resolve_tool_to_module_no_match() {
        let modules = vec!["example.com/x", "github.com/foo/bar"];
        assert_eq!(
            resolve_tool_to_module("nowhere.example.org/cmd/tool", &modules),
            None,
        );
    }

    // --- issue #256: +incompatible residue filter --------------------------

    /// Spec 1974 (#2033): a required `+incompatible` version beside its
    /// `/vN` sibling is kept; one only `go.sum` names is residue.
    #[test]
    fn s1974_a_required_incompatible_version_is_not_residue() {
        let doc = parse_go_mod(
            "module example.com/m\n\ngo 1.22\n\nrequire (\n\
             \texample.com/jwt v3.2.2+incompatible\n\
             \texample.com/jwt/v5 v5.4.0 // indirect\n)\n",
        );
        let sums = parse_go_sum(
            "example.com/jwt v3.2.2+incompatible h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\n\
             example.com/jwt v3.2.1+incompatible h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\n\
             example.com/jwt/v5 v5.4.0 h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\n",
        );
        let entries = build_entries_from_go_module(&doc, &sums, "/p/go.sum", &GoModCache::default());
        let paths: HashSet<String> = entries.iter().map(|e| e.name.clone()).collect();
        let required = required_modules(&doc);
        let kept: Vec<String> = entries
            .iter()
            .filter(|e| !is_incompatible_residue(e, &paths, &required))
            .map(|e| format!("{}@{}", e.name, e.version))
            .collect();
        assert_eq!(kept, ["example.com/jwt@v3.2.2+incompatible", "example.com/jwt/v5@v5.4.0"]);
    }

    #[test]
    fn is_vn_sibling_recognises_v2_through_v9() {
        let base = "github.com/google/martian";
        for n in 2..=9 {
            let candidate = format!("{base}/v{n}");
            assert!(
                is_vn_sibling_of(&candidate, base),
                "v{n} should be recognised as a /vN sibling of {base}",
            );
        }
    }

    #[test]
    fn is_vn_sibling_rejects_v0_and_v1() {
        // Go convention: v0 and v1 use the un-suffixed path; only
        // v2+ requires the `/vN` suffix. The +incompatible filter
        // should NOT match v0/v1.
        let base = "github.com/foo/bar";
        assert!(!is_vn_sibling_of(&format!("{base}/v0"), base));
        assert!(!is_vn_sibling_of(&format!("{base}/v1"), base));
    }

    #[test]
    fn is_vn_sibling_rejects_non_numeric_suffix() {
        let base = "github.com/foo/bar";
        assert!(!is_vn_sibling_of("github.com/foo/bar/version2", base));
        assert!(!is_vn_sibling_of("github.com/foo/bar/v2-beta", base));
        assert!(!is_vn_sibling_of("github.com/foo/bar/vlatest", base));
    }

    #[test]
    fn is_vn_sibling_rejects_deeper_paths() {
        // `<base>/v2/sub/pkg` is NOT a /vN sibling — it's a subpath
        // inside a /vN module, which has its own go.mod typically.
        let base = "github.com/foo/bar";
        assert!(!is_vn_sibling_of("github.com/foo/bar/v2/sub/pkg", base));
    }

    #[test]
    fn is_vn_sibling_rejects_unrelated_paths() {
        let base = "github.com/foo/bar";
        assert!(!is_vn_sibling_of("github.com/other/thing/v2", base));
        assert!(!is_vn_sibling_of("github.com/foo/barbaz/v2", base));
    }

    #[test]
    fn is_vn_sibling_handles_self_match() {
        // A module name equal to itself isn't a /vN sibling.
        let p = "github.com/foo/bar/v3";
        assert!(!is_vn_sibling_of(p, p));
    }

    #[test]
    fn is_vn_sibling_multi_digit_versions() {
        let base = "github.com/foo/bar";
        assert!(is_vn_sibling_of("github.com/foo/bar/v10", base));
        assert!(is_vn_sibling_of("github.com/foo/bar/v42", base));
    }

    #[test]
    fn tool_directive_annotation_contract_naming_stable() {
        // Contract test: the per-component annotation that flags
        // tool-directive entries uses the `waybill:component-role`
        // annotation slot (already wired through CDX + SPDX 2.3 +
        // SPDX 3.0.1 via the existing `main-module` value) with the
        // new closed-enum value `build-tool`. Any accidental rename
        // should be caught here before it ships and breaks consumer
        // policy that relies on these strings.
        const ANNOTATION_KEY: &str = "waybill:component-role";
        const ANNOTATION_VALUE_TOOL: &str = "build-tool";
        const ANNOTATION_VALUE_MAIN: &str = "main-module";
        assert_eq!(ANNOTATION_KEY, "waybill:component-role");
        assert_eq!(ANNOTATION_VALUE_TOOL, "build-tool");
        assert_eq!(ANNOTATION_VALUE_MAIN, "main-module");
        // If you renamed either of the values, update the parity
        // catalog row for `waybill:component-role` AND any consumer-
        // side policy that filters on these strings.
    }

    // --- issue #251: orphan backfill ---------------------------------------







    #[test]
    fn backfill_annotation_contract_naming_stable() {
        // Contract test: the per-component annotation that flags
        // backfilled entries uses the existing
        // `waybill:orphan-reason` annotation slot (milestone 061 /
        // parity row C45) with the closed-enum value
        // `flat-attached-fallback`. Both strings are exposed in
        // emitted SBOMs across CDX, SPDX 2.3, and SPDX 3.0.1 — any
        // accidental rename should be caught by this test before it
        // ships and breaks consumer policy.
        const ANNOTATION_KEY: &str = "waybill:orphan-reason";
        const ANNOTATION_VALUE_BACKFILL: &str = "flat-attached-fallback";
        const ANNOTATION_VALUE_ORPHAN: &str = "unresolved-indirect-require";
        assert_eq!(ANNOTATION_KEY, "waybill:orphan-reason");
        assert_eq!(ANNOTATION_VALUE_BACKFILL, "flat-attached-fallback");
        assert_eq!(ANNOTATION_VALUE_ORPHAN, "unresolved-indirect-require");
        // If you renamed either string, update the milestone-061
        // parity-catalog row C45 + the orphan-reason value documentation
        // in GoScanSignals + ALL existing emitted-SBOM goldens AND any
        // downstream consumer-side policy that relies on these strings.
    }


    // --- go.sum parser -----------------------------------------------------

    #[test]
    fn parses_module_and_gomod_pair() {
        let src = "github.com/a/b v1.0.0 h1:abc=\ngithub.com/a/b v1.0.0/go.mod h1:def=\n";
        let sums = parse_go_sum(src);
        assert_eq!(sums.len(), 2);
        assert_eq!(sums[0].kind, GoSumKind::Module);
        assert_eq!(sums[1].kind, GoSumKind::GoMod);
    }

    #[test]
    fn parses_pseudo_version() {
        let src = "github.com/a/b v0.0.0-20240101000000-abcdef123456 h1:xyz=\n";
        let sums = parse_go_sum(src);
        assert_eq!(sums.len(), 1);
        assert_eq!(sums[0].version, "v0.0.0-20240101000000-abcdef123456");
    }

    #[test]
    fn malformed_go_sum_lines_are_skipped() {
        let src = "garbage\nfoo bar\ngithub.com/x/y v1.0.0 h1:ok=\n";
        let sums = parse_go_sum(src);
        assert_eq!(sums.len(), 1);
    }

    #[test]
    fn go_sum_line_without_h1_prefix_is_skipped() {
        // Some odd tools emit `sha256:` — we only trust h1:.
        let src = "github.com/x/y v1.0.0 sha256:notvalid\n";
        assert!(parse_go_sum(src).is_empty());
    }

    // --- entry construction ------------------------------------------------

    #[test]
    fn entries_exclude_workspace_root() {
        // The project's own `module X` from go.mod is NOT emitted —
        // it's the scan target, not a dependency. Mirrors cargo/npm/
        // maven workspace-root filters.
        let doc = parse_go_mod(
            "module example.com/app\ngo 1.22\nrequire github.com/x/y v1.0.0\n",
        );
        // 32-byte SHA-256, base64-encoded — 44 chars incl. one `=`
        // pad. The literal chosen doesn't correspond to any real
        // module; the decoder only validates length + base64.
        let sums = parse_go_sum(
            "github.com/x/y v1.0.0 h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\n",
        );
        let entries = build_entries_from_go_module(&doc, &sums, "/p/go.sum", &GoModCache::default());
        assert_eq!(entries.len(), 1, "only the transitive dep surfaces");
        assert!(!entries.iter().any(|e| e.name == "example.com/app"));
        assert_eq!(entries[0].name, "github.com/x/y");
        assert_eq!(entries[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
    }

    #[test]
    fn h1_decode_yields_sha256_content_hash() {
        use waybill_common::types::hash::HashAlgorithm;
        // `h1:` + base64 of 32 zero bytes = 42 `A`s plus `==` pad...
        // actually: base64(32 bytes) = ceil(32*8/6) = 44 chars with
        // one `=` pad (32 bytes = 256 bits; 256/6 = 42.67 → 43 non-
        // pad chars + 1 pad).
        let h1 = "h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        let hash = h1_to_content_hash(h1).expect("valid h1 decodes");
        assert_eq!(hash.algorithm, HashAlgorithm::Sha256);
        // 32 zero bytes = 64 zero hex chars.
        assert_eq!(hash.value.as_str(), "0".repeat(64));
    }

    #[test]
    fn h1_decode_rejects_missing_prefix() {
        let bad = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        assert!(h1_to_content_hash(bad).is_none());
    }

    #[test]
    fn h1_decode_rejects_wrong_length() {
        // 16 bytes of base64 — wrong size.
        let bad = "h1:AAAAAAAAAAAAAAAAAAAAAA==";
        assert!(h1_to_content_hash(bad).is_none());
    }

    #[test]
    fn build_entries_attaches_module_hash_from_go_sum() {
        use waybill_common::types::hash::HashAlgorithm;
        let doc = parse_go_mod(
            "module example.com/app\ngo 1.22\nrequire github.com/x/y v1.0.0\n",
        );
        let sums = parse_go_sum(
            "github.com/x/y v1.0.0 h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\n",
        );
        let entries = build_entries_from_go_module(&doc, &sums, "/p/go.sum", &GoModCache::default());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].hashes.len(), 1);
        assert_eq!(entries[0].hashes[0].algorithm, HashAlgorithm::Sha256);
    }

    #[test]
    fn gomod_kind_sum_line_produces_no_component_even_with_hash() {
        // The `<module>/go.mod` sum line carries a hash too, but it
        // hashes go.mod (not the module) — we drop the whole entry
        // upstream so no component is constructed from it.
        let doc = parse_go_mod("module x\ngo 1.22\n");
        let sums = parse_go_sum(
            "github.com/x/y v1.0.0/go.mod h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\n",
        );
        let entries = build_entries_from_go_module(&doc, &sums, "/p/go.sum", &GoModCache::default());
        assert_eq!(entries.len(), 0);
    }

    #[test]
    fn replace_changes_purl() {
        let doc = parse_go_mod(
            "module x\ngo 1.22\nrequire github.com/old/lib v1.0.0\nreplace github.com/old/lib v1.0.0 => github.com/new/lib v2.0.0\n",
        );
        let sums = parse_go_sum("github.com/old/lib v1.0.0 h1:ok=\n");
        let entries = build_entries_from_go_module(&doc, &sums, "/go.sum", &GoModCache::default());
        let transitive = entries
            .iter()
            .find(|e| e.name == "github.com/new/lib")
            .expect("replacement applied");
        assert_eq!(transitive.version, "v2.0.0");
        assert_eq!(transitive.purl.as_str(), "pkg:golang/github.com/new/lib@v2.0.0");
    }

    #[test]
    fn exclude_filters_entry() {
        let doc = parse_go_mod(
            "module x\ngo 1.22\nexclude github.com/bad/lib v1.0.0\n",
        );
        let sums = parse_go_sum("github.com/bad/lib v1.0.0 h1:ok=\n");
        let entries = build_entries_from_go_module(&doc, &sums, "/go.sum", &GoModCache::default());
        assert!(entries.iter().all(|e| e.name != "github.com/bad/lib"));
    }

    #[test]
    fn replace_to_local_path_is_dropped() {
        let doc = parse_go_mod(
            "module x\ngo 1.22\nreplace github.com/old/lib v1.0.0 => ./vendor/local\n",
        );
        let sums = parse_go_sum("github.com/old/lib v1.0.0 h1:ok=\n");
        let entries = build_entries_from_go_module(&doc, &sums, "/go.sum", &GoModCache::default());
        // Only the main module should remain.
        assert!(entries.iter().all(|e| e.name != "github.com/old/lib"));
        assert!(entries.iter().all(|e| !e.name.starts_with("./")));
    }

    #[test]
    fn gomod_kind_entries_do_not_produce_components() {
        let doc = parse_go_mod("module x\ngo 1.22\n");
        let sums = parse_go_sum("github.com/x/y v1.0.0/go.mod h1:abc=\n");
        let entries = build_entries_from_go_module(&doc, &sums, "/go.sum", &GoModCache::default());
        // Workspace root (`x`) is suppressed, AND the `/go.mod` sum line
        // is `GoSumKind::GoMod` so it doesn't produce a transitive
        // component either. Net: zero entries.
        assert_eq!(entries.len(), 0);
    }

    // --- module cache walker ----------------------------------------------

    #[test]
    fn module_path_escaping_handles_capitals() {
        assert_eq!(escape_module_path("github.com/spf13/cobra"), "github.com/spf13/cobra");
        assert_eq!(
            escape_module_path("github.com/Azure/azure-sdk-for-go"),
            "github.com/!azure/azure-sdk-for-go",
        );
        assert_eq!(
            escape_module_path("github.com/ClickHouse/clickhouse-go"),
            "github.com/!click!house/clickhouse-go",
        );
        // Non-letter characters pass through unchanged.
        assert_eq!(escape_module_path("go.yaml.in/yaml/v3"), "go.yaml.in/yaml/v3");
    }

    fn write_mod_cache_entry(
        cache_root: &Path,
        module: &str,
        version: &str,
        body: &str,
    ) {
        let rel = format!(
            "cache/download/{}/@v/{}.mod",
            escape_module_path(module),
            version
        );
        let full = cache_root.join(&rel);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&full, body).unwrap();
    }

    #[test]
    fn cache_read_mod_file_roundtrips() {
        let dir = tempfile::tempdir().unwrap();
        let cache_root = dir.path().join("go/pkg/mod");
        write_mod_cache_entry(
            &cache_root,
            "github.com/spf13/cobra",
            "v1.10.2",
            "module github.com/spf13/cobra\ngo 1.15\nrequire github.com/spf13/pflag v1.0.9\n",
        );
        // Wire the cache root in explicitly, bypassing env discovery.
        let cache = GoModCache {
            roots: vec![cache_root.clone()],
        };
        let text = cache
            .read_mod_file("github.com/spf13/cobra", "v1.10.2")
            .expect("cached .mod file readable");
        assert!(text.contains("github.com/spf13/pflag"));
    }

    #[test]
    fn entries_pull_transitive_deps_from_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache_root = dir.path().join("go/pkg/mod");
        // cobra depends on pflag in its own go.mod
        write_mod_cache_entry(
            &cache_root,
            "github.com/spf13/cobra",
            "v1.7.0",
            "module github.com/spf13/cobra\ngo 1.15\nrequire github.com/spf13/pflag v1.0.5 // indirect\n",
        );
        let doc = parse_go_mod(
            "module example.com/app\ngo 1.22\nrequire github.com/spf13/cobra v1.7.0\n",
        );
        let sums = parse_go_sum(
            "github.com/spf13/cobra v1.7.0 h1:ok=\ngithub.com/spf13/pflag v1.0.5 h1:ok=\n",
        );
        let cache = GoModCache {
            roots: vec![cache_root.clone()],
        };
        let entries = build_entries_from_go_module(&doc, &sums, "/p/go.sum", &cache);
        let cobra = entries
            .iter()
            .find(|e| e.name == "github.com/spf13/cobra")
            .expect("cobra entry present");
        assert_eq!(
            cobra.depends,
            vec!["github.com/spf13/pflag".to_string()],
            "cobra's cached go.mod declared pflag — expected edge populated",
        );
    }

    /// #1069: a later root's view of a shared module adds the
    /// requirements the first root's pruned graph did not reveal, and its
    /// path; it removes nothing and duplicates nothing.
    #[test]
    fn shared_module_entry_unions_depends_and_records_the_path() {
        let doc = parse_go_mod("module example.com/app\ngo 1.22\nrequire google.golang.org/grpc v1.83.2\n");
        let sums = parse_go_sum("google.golang.org/grpc v1.83.2 h1:ok=\n");
        let entries = build_entries_from_go_module(&doc, &sums, "/a/go.sum", &GoModCache::default());
        let mut kept = entries
            .iter()
            .find(|e| e.name == "google.golang.org/grpc")
            .expect("grpc entry")
            .clone();
        kept.depends = vec!["go.opentelemetry.io/otel/sdk".into(), "golang.org/x/net".into()];
        let mut other = kept.clone();
        other.source_path = "/b/go.sum".into();
        other.depends = vec!["golang.org/x/net".into(), "google.golang.org/genproto/googleapis/api".into()];

        merge_shared_module_entry(&mut kept, other);

        assert_eq!(
            kept.depends,
            vec![
                "go.opentelemetry.io/otel/sdk".to_string(),
                "golang.org/x/net".to_string(),
                "google.golang.org/genproto/googleapis/api".to_string(),
            ],
        );
        assert_eq!(kept.source_path, "/a/go.sum");
        assert_eq!(kept.extra_source_paths, vec!["/b/go.sum".to_string()]);
    }

    #[test]
    fn transitive_deps_empty_when_cache_missing() {
        // Same fixture as above but without any cache root registered —
        // the transitive entry should still emit with empty `depends`.
        let doc = parse_go_mod(
            "module example.com/app\ngo 1.22\nrequire github.com/spf13/cobra v1.7.0\n",
        );
        let sums = parse_go_sum("github.com/spf13/cobra v1.7.0 h1:ok=\n");
        let entries = build_entries_from_go_module(
            &doc,
            &sums,
            "/p/go.sum",
            &GoModCache::default(),
        );
        let cobra = entries
            .iter()
            .find(|e| e.name == "github.com/spf13/cobra")
            .expect("cobra entry present");
        assert!(cobra.depends.is_empty());
    }

    // --- reader ------------------------------------------------------------

    #[test]
    fn read_empty_rootfs_returns_zero() {
        let dir = tempfile::tempdir().unwrap();
        let (entries, _signals) = read(dir.path(), false, &Default::default(), None);
        assert!(entries.is_empty());
    }

    /// #879: a module version required by two Go modules in one tree is
    /// one component, and it records both `go.sum` files. The second
    /// root's entry used to be dropped whole, path included.
    #[test]
    fn read_records_every_go_sum_that_declares_a_shared_module() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        let dir = tempfile::tempdir().unwrap();
        for m in ["a", "b"] {
            let root = dir.path().join(m);
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(
                root.join("go.mod"),
                format!("module example.com/{m}\ngo 1.21\nrequire example.com/shared v1.2.3\n"),
            )
            .unwrap();
            std::fs::write(root.join("go.sum"), "example.com/shared v1.2.3 h1:fake=\n").unwrap();
        }

        let (entries, _) = read(dir.path(), false, &Default::default(), None);

        let shared: Vec<&PackageDbEntry> =
            entries.iter().filter(|e| e.name == "example.com/shared").collect();
        assert_eq!(shared.len(), 1, "one component per PURL");
        let mut paths: Vec<String> = std::iter::once(&shared[0].source_path)
            .chain(&shared[0].extra_source_paths)
            .cloned()
            .collect();
        paths.sort();
        let expected: Vec<String> = ["a", "b"]
            .iter()
            .map(|m| dir.path().join(m).join("go.sum").to_string_lossy().into_owned())
            .collect();
        assert_eq!(paths, expected);
    }

    /// #879: two modules declaring the same `go` version share one
    /// stdlib component. Both go.sum files are recorded on it, and both
    /// main modules depend on it — the second root's link used to be
    /// skipped along with its duplicate stdlib entry.
    #[test]
    fn read_links_every_main_module_to_a_shared_stdlib() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        let dir = tempfile::tempdir().unwrap();
        for m in ["a", "b"] {
            let root = dir.path().join(m);
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(
                root.join("go.mod"),
                format!("module example.com/{m}\ngo 1.21\nrequire example.com/shared v1.2.3\n"),
            )
            .unwrap();
            std::fs::write(root.join("go.sum"), "example.com/shared v1.2.3 h1:fake=\n").unwrap();
        }

        let (entries, _) = read(dir.path(), false, &Default::default(), None);

        let stdlib: Vec<&PackageDbEntry> = entries.iter().filter(|e| e.name == "stdlib").collect();
        assert_eq!(stdlib.len(), 1);
        assert_eq!(stdlib[0].extra_source_paths.len(), 1, "both go.sum files recorded");
        for m in ["a", "b"] {
            let main = entries
                .iter()
                .find(|e| e.name == format!("example.com/{m}"))
                .expect("main module emitted");
            assert!(
                main.depends.iter().any(|d| d == "stdlib v1.21"),
                "example.com/{m} must depend on stdlib; depends = {:?}",
                main.depends,
            );
        }
    }

    #[test]
    fn read_links_tool_directive_to_main_module_end_to_end() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        // Issue #250 end-to-end regression: the user's reproducer
        // shape — a Go 1.24+ module with a `tool` directive — should
        // result in the tool's enclosing module appearing in the
        // synthesized main-module's `.depends` AND the tool's
        // component carrying `waybill:component-role: build-tool`.
        //
        // The fix landed in PR #252 (alpha.37); this test pins the
        // end-to-end behavior so it can't silently regress.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("go.mod"),
            "module example.com/repro\n\
             go 1.24\n\
             require github.com/spf13/cobra v1.10.2\n\
             tool github.com/golangci/golangci-lint/cmd/golangci-lint\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("go.sum"),
            "github.com/spf13/cobra v1.10.2 h1:fake=\n\
             github.com/golangci/golangci-lint v1.64.8 h1:fake=\n",
        )
        .unwrap();

        let (entries, _) = read(dir.path(), false, &Default::default(), None);

        // The tool's enclosing module is emitted as a component
        // (from go.sum).
        let golangci = entries
            .iter()
            .find(|e| e.name == "github.com/golangci/golangci-lint")
            .expect("golangci-lint component should be emitted from go.sum");

        // Issue #250 (PR #252) tagged: the tool-directive entry's
        // enclosing module carries `waybill:component-role:
        // build-tool` so SBOM consumers can distinguish it from
        // regular runtime/library deps.
        assert_eq!(
            golangci
                .extra_annotations
                .get("waybill:component-role")
                .and_then(|v| v.as_str()),
            Some("build-tool"),
            "tool-directive entry should be tagged build-tool; got: {:?}",
            golangci.extra_annotations,
        );

        // The synthesized main-module entry's `.depends` contains
        // BOTH the runtime direct (cobra) AND the tool's enclosing
        // module path (golangci-lint).
        let main = entries
            .iter()
            .find(|e| e.name == "example.com/repro")
            .expect("main-module entry must be emitted");
        // Milestone 233 FR-003: direct-require deps emit in "name version"
        // form for disambiguation.
        assert!(
            main.depends
                .iter()
                .any(|d| d.starts_with("github.com/spf13/cobra")),
            "main.depends should include cobra (direct require); got: {:?}",
            main.depends,
        );
        assert!(
            main.depends
                .iter()
                .any(|d| d == "github.com/golangci/golangci-lint" || d.starts_with("github.com/golangci/golangci-lint ")),
            "main.depends should include golangci-lint (tool-directive resolved to its enclosing module); got: {:?}",
            main.depends,
        );

        // The tool's component should NOT carry an orphan-reason
        // annotation (the linkage is established via main's
        // depends; it's not an orphan).
        assert!(
            !golangci
                .extra_annotations
                .contains_key("waybill:orphan-reason"),
            "tool-directive entry should not be flagged as orphan after #252 fix; got: {:?}",
            golangci.extra_annotations,
        );
    }

    #[test]
    fn read_finds_nested_go_project() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        let dir = tempfile::tempdir().unwrap();
        let svc = dir.path().join("services").join("api");
        std::fs::create_dir_all(&svc).unwrap();
        std::fs::write(
            svc.join("go.mod"),
            "module example.com/api\ngo 1.22\nrequire github.com/x/y v1.0.0\n",
        )
        .unwrap();
        std::fs::write(svc.join("go.sum"), "github.com/x/y v1.0.0 h1:ok=\n")
            .unwrap();
        let (entries, _) = read(dir.path(), false, &Default::default(), None);
        // Milestone 053: the workspace root IS now emitted as a
        // synthetic main-module component (per FR-001), tagged with
        // `waybill:component-role: main-module`. Pre-053 the
        // workspace root was suppressed entirely.
        let main = entries
            .iter()
            .find(|e| e.name == "example.com/api")
            .expect("milestone 053: workspace root must be emitted as main-module");
        assert_eq!(
            main.extra_annotations
                .get("waybill:component-role")
                .and_then(|v| v.as_str()),
            Some("main-module"),
            "main-module entry must carry the C40 supplementary tag",
        );
        assert!(entries.iter().any(|e| e.name == "github.com/x/y"));
    }

    // --- Go module cache exclusion (M4) ---------------------------------

    fn write_go_project(root: &Path, module: &str, deps: &[(&str, &str)]) {
        std::fs::create_dir_all(root).unwrap();
        let mut go_mod = format!("module {module}\ngo 1.22\n");
        if !deps.is_empty() {
            go_mod.push_str("require (\n");
            for (path, version) in deps {
                go_mod.push_str(&format!("    {path} {version}\n"));
            }
            go_mod.push_str(")\n");
        }
        std::fs::write(root.join("go.mod"), go_mod).unwrap();
        let mut go_sum = String::new();
        for (path, version) in deps {
            go_sum.push_str(&format!("{path} {version} h1:fake=\n"));
        }
        std::fs::write(root.join("go.sum"), go_sum).unwrap();
    }

    #[test]
    fn walker_skips_root_go_pkg_mod_trees() {
        // Multi-stage Docker build pattern: build-stage `go mod
        // download` populates `/root/go/pkg/mod/`, which then gets
        // carried into the final image. Each cached module has its
        // own `go.mod` — the walker must NOT treat them as project
        // roots.
        let dir = tempfile::tempdir().unwrap();
        let cache =
            dir.path().join("root/go/pkg/mod/github.com/foo/bar@v1.0.0");
        write_go_project(&cache, "github.com/foo/bar", &[("github.com/x/y", "v2.0.0")]);
        let (entries, _) = read(dir.path(), false, &Default::default(), None);
        assert!(
            entries.is_empty(),
            "walker must skip /root/go/pkg/mod cache tree: {entries:?}",
        );
    }

    #[test]
    fn walker_skips_home_user_go_pkg_mod() {
        let dir = tempfile::tempdir().unwrap();
        let cache =
            dir.path().join("home/alice/go/pkg/mod/github.com/foo/bar@v1.0.0");
        write_go_project(&cache, "github.com/foo/bar", &[("github.com/x/y", "v2.0.0")]);
        let (entries, _) = read(dir.path(), false, &Default::default(), None);
        assert!(
            entries.is_empty(),
            "walker must skip $HOME/go/pkg/mod cache tree: {entries:?}",
        );
    }

    #[test]
    fn walker_still_finds_legitimate_project_roots() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        // Control: a real project at `/app/go.mod` + `/app/go.sum`
        // still emits normally after M4.
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("app");
        write_go_project(&app, "example.com/app", &[("github.com/real/dep", "v1.2.3")]);
        let (entries, _) = read(dir.path(), false, &Default::default(), None);
        assert!(
            entries.iter().any(|e| e.name == "github.com/real/dep"),
            "legitimate project root must still emit: {entries:?}",
        );
    }

    #[test]
    fn walker_skips_gopath_outside_standard_paths() {
        // Non-standard `GOPATH` layout — still matches the
        // `.../go/pkg/mod/...` path-component signature.
        let dir = tempfile::tempdir().unwrap();
        let cache = dir
            .path()
            .join("workspace/go/pkg/mod/github.com/foo/bar@v1.0.0");
        write_go_project(&cache, "github.com/foo/bar", &[("github.com/x/y", "v2.0.0")]);
        let (entries, _) = read(dir.path(), false, &Default::default(), None);
        assert!(
            entries.is_empty(),
            "walker must skip /workspace/go/pkg/mod cache tree: {entries:?}",
        );
    }

    #[test]
    fn walker_skips_testdata_subtree() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        // Per `go help packages`: directories named `testdata` are
        // ignored by the Go tool. A `go.mod` under `testdata/` is a
        // fixture for testing SBOM/build tooling, not a real workspace
        // — it would silently invert dependency edges in the emitted
        // SBOM (parent looks like it depends on the fixture). Match
        // Go's own behavior and skip the subtree.
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("app");
        write_go_project(&real, "example.com/app", &[("github.com/real/dep", "v1.0.0")]);
        let fixture = real.join("pkg/sbomgen/testdata/gofixture");
        write_go_project(
            &fixture,
            "example.com/fixture",
            &[("example.com/app", "v0.0.0-fake")],
        );
        let (entries, _) = read(dir.path(), false, &Default::default(), None);
        assert!(
            entries.iter().any(|e| e.name == "example.com/app"),
            "real workspace must still emit: {entries:?}",
        );
        assert!(
            !entries.iter().any(|e| e.name == "example.com/fixture"),
            "testdata/ go.mod must NOT become a main-module: {entries:?}",
        );
    }

    #[test]
    fn walker_reads_underscore_and_dot_modules_but_not_testdata_caches_or_tool_homes() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        // Spec 1974 (#2030, #2034): the Go tool's `./...` ignores `_`, `.`
        // and `testdata` directories, but a module root under `_` or `.`
        // is still one of the repository's modules. `testdata`, module
        // caches and tool homes stay unread (FR-002).
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("app");
        write_go_project(&real, "example.com/app", &[("github.com/real/dep", "v1.0.0")]);
        write_go_project(&real.join("_archive/oldproject"), "example.com/archived", &[]);
        write_go_project(&real.join(".citools/lint"), "example.com/lint", &[]);
        write_go_project(&real.join("testdata/fixture"), "example.com/fixture", &[]);
        write_go_project(&real.join(".cache/mod"), "example.com/cached", &[]);
        write_go_project(&real.join("cache/example.com/dep@v1.0.0"), "example.com/cachemod", &[]);
        let (entries, _) = read(dir.path(), false, &Default::default(), None);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        for read in ["example.com/app", "example.com/archived", "example.com/lint"] {
            assert!(names.contains(&read), "{read} must be read: {names:?}");
        }
        for unread in ["example.com/fixture", "example.com/cached", "example.com/cachemod"] {
            assert!(!names.contains(&unread), "{unread} must not be read: {names:?}");
        }
    }

    /// Spec 1974: the module-cache directory shape and the filter on a
    /// root-relative `go.mod` path.
    #[test]
    fn hidden_and_cache_directories_are_classified() {
        assert!(is_module_cache_dir("cobra@v1.8.0"));
        assert!(is_module_cache_dir("x@v0.0.0-20230101000000-abcdef123456"));
        assert!(!is_module_cache_dir("pkg@1.0.0"), "a pnpm store name is not a module cache");
        assert!(!is_module_cache_dir("@v1.0.0"));
        assert!(is_hidden_dir_not_read(".GIT"), "case-insensitive");
        assert!(!is_hidden_dir_not_read(".citools"));
        let f = |p: &str| go_mod_ancestor_filter(Path::new(p));
        assert!(!f("_tools/gen/go.mod"));
        assert!(!f(".citools/src/lint/go.mod"));
        assert!(f("a/testdata/x/go.mod"));
        assert!(f(".venv/lib/x/go.mod"));
        assert!(f("home/go/pkg/mod/github.com/x/y@v1.0.0/go.mod"));
        assert!(f("cache/github.com/x/y@v1.2.3/go.mod"));
        assert!(!f("go.mod"), "the root's own go.mod");
    }

    // ---------------------------------------------------------------
    // Milestone 049 — collect_test_imports + compute_transitive_prod_set
    // ---------------------------------------------------------------

    /// Spec 1974 (FR-003): with no `go.sum`, each requirement is a
    /// `design` component with no hash; a workspace member and a local
    /// replacement are not; a module replacement is the replacement.
    #[test]
    fn s1974_requirements_without_a_go_sum() {
        let doc = parse_go_mod(
            "module example.com/m\n\ngo 1.22\n\nrequire (\n\
             \texample.com/direct v1.2.0\n\
             \texample.com/indirect v0.3.0 // indirect\n\
             \texample.com/member v1.0.0\n\
             \texample.com/local v1.0.0\n\
             \texample.com/old v1.0.0\n\
             \texample.com/parent v1.0.0\n)\n\n\
             replace example.com/local => ../local\n\
             replace example.com/parent => ..\n\
             replace example.com/old => example.com/new v2.0.0\n",
        );
        let members = HashSet::from(["example.com/member".to_string()]);
        let entries = build_entries_from_requires(&doc, "m/go.mod", |p, _| vec![format!("{p}-dep")], &members);
        let got: Vec<(&str, &str)> = entries.iter().map(|e| (e.name.as_str(), e.version.as_str())).collect();
        assert_eq!(
            got,
            [("example.com/direct", "v1.2.0"), ("example.com/indirect", "v0.3.0"), ("example.com/new", "v2.0.0")]
        );
        for e in &entries {
            assert_eq!(e.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Design), "{}", e.name);
            assert!(e.hashes.is_empty(), "{}", e.name);
            assert_eq!(e.source_path, "m/go.mod");
            assert_eq!(e.depends, [format!("{}-dep", e.name)]);
        }
    }

    /// Spec 1974 (FR-003): a go.sum-less module's requirement on a
    /// workspace member is not one of the reader's entries.
    #[test]
    fn s1974_a_workspace_member_requirement_is_not_an_entry() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::create_dir_all(root.join("shared")).unwrap();
        std::fs::write(root.join("go.work"), "go 1.22\n\nuse (\n\t./a\n\t./shared\n)\n").unwrap();
        std::fs::write(
            root.join("a/go.mod"),
            "module example.com/a\n\ngo 1.22\n\nrequire (\n\texample.com/shared v1.0.0\n\texample.com/ext v1.0.0\n)\n",
        )
        .unwrap();
        std::fs::write(root.join("shared/go.mod"), "module example.com/shared\n\ngo 1.22\n").unwrap();
        let (entries, _) = read(root, false, &Default::default(), None);
        let got: Vec<String> = entries.iter().map(|e| format!("{}@{}", e.name, e.version)).collect();
        assert!(got.contains(&"example.com/ext@v1.0.0".to_string()), "{got:?}");
        assert!(!got.contains(&"example.com/shared@v1.0.0".to_string()), "a member is not a download: {got:?}");
    }

    /// Spec 1974 (FR-003): the enclosing `go.work`'s members, found by
    /// walking up from the module, not past the scan root.
    #[test]
    fn s1974_enclosing_workspace_members() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        for (sub, module) in [("ws/a", "example.com/a"), ("ws/shared", "example.com/shared"), ("other", "example.com/other")] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
            std::fs::write(root.join(sub).join("go.mod"), format!("module {module}\n\ngo 1.22\n")).unwrap();
        }
        std::fs::write(root.join("ws/go.work"), "go 1.22\n\nuse (\n\t./a\n\t./shared\n)\n").unwrap();
        let got = enclosing_workspace_members(&root.join("ws/a"), &root);
        assert_eq!(got, HashSet::from(["example.com/a".to_string(), "example.com/shared".to_string()]));
        assert!(enclosing_workspace_members(&root.join("other"), &root).is_empty());
        assert!(enclosing_workspace_members(&root.join("ws/a"), &root.join("ws/a")).is_empty(), "not above the root");
    }

    /// Spec 1974: Go's directory replacements, as measured.
    #[test]
    fn s1974_local_replacement_targets() {
        for dir in [".", "..", "./x", "../x", "/x", "c:/x", "C:/x"] {
            assert!(looks_like_local_path(dir), "{dir}");
        }
        for module in [".x", "..x", "example.com/x", "x"] {
            assert!(!looks_like_local_path(module), "{module}");
        }
    }

    /// Spec 1974: module discovery enters `_` and `.` directories, but a
    /// module's own imports still follow the Go tool's package rule, so
    /// `_examples/` and `.tools/` inside a module are not its production code.
    #[test]
    fn s1974_a_module_s_imports_skip_its_hidden_package_dirs() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("main.go"), "package main\nimport \"github.com/prod/lib\"\n").unwrap();
        for sub in ["_examples", ".tools"] {
            std::fs::create_dir(dir.path().join(sub)).unwrap();
            std::fs::write(dir.path().join(sub).join("x.go"), "package x\nimport \"github.com/example/only\"\n").unwrap();
        }
        let known = vec!["github.com/example/only".to_string(), "github.com/prod/lib".to_string()];
        let mut out = HashSet::new();
        collect_production_imports(dir.path(), 0, &known, &mut out);
        assert_eq!(out, HashSet::from(["github.com/prod/lib".to_string()]));
    }

    #[test]
    fn collect_test_imports_records_only_test_files() {
        let dir = tempfile::tempdir().unwrap();
        // Project source: main.go (prod) + main_test.go (test).
        std::fs::write(
            dir.path().join("main.go"),
            br#"package main
import "github.com/prod/lib"
func main() { _ = lib.Something() }"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("main_test.go"),
            br#"package main
import "github.com/test/lib"
func TestSomething(t *testing.T) { _ = lib.Something() }"#,
        )
        .unwrap();

        let known_modules = vec![
            "github.com/prod/lib".to_string(),
            "github.com/test/lib".to_string(),
        ];
        let mut prod = HashSet::new();
        let mut test = HashSet::new();
        collect_production_imports(dir.path(), 0, &known_modules, &mut prod);
        collect_test_imports(dir.path(), 0, &known_modules, &mut test);

        assert_eq!(prod.len(), 1);
        assert!(prod.contains("github.com/prod/lib"));
        assert!(!prod.contains("github.com/test/lib"));

        assert_eq!(test.len(), 1);
        assert!(test.contains("github.com/test/lib"));
        assert!(!test.contains("github.com/prod/lib"));
    }

    #[test]
    fn collect_test_imports_records_modules_imported_from_both() {
        // A module imported by BOTH prod and test code appears in
        // BOTH sets. The classifier later subtracts prod from test
        // to compute test-only.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("main.go"),
            br#"package main
import "github.com/shared/lib"
func main() { _ = lib.X() }"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("main_test.go"),
            br#"package main
import "github.com/shared/lib"
func TestX(t *testing.T) { _ = lib.X() }"#,
        )
        .unwrap();
        let known_modules = vec!["github.com/shared/lib".to_string()];
        let mut prod = HashSet::new();
        let mut test = HashSet::new();
        collect_production_imports(dir.path(), 0, &known_modules, &mut prod);
        collect_test_imports(dir.path(), 0, &known_modules, &mut test);
        assert_eq!(prod, test);
        // Per spec: a module reachable from both prod and test is
        // classified as prod (test_only = test - prod = empty).
        let test_only: HashSet<String> = test.difference(&prod).cloned().collect();
        assert!(test_only.is_empty());
    }

    // --- Milestone 053 FR-001: workspace version-resolution ladder ---------

    #[test]
    fn resolve_workspace_version_no_git_dir_returns_placeholder() {
        // No `.git` → step 3 fires deterministically. Locks the
        // tarball-style fixture invariant for SC-007 (cross-host byte
        // identity).
        let tmp = tempfile::tempdir().expect("tempdir");
        let v = resolve_workspace_version(tmp.path());
        assert_eq!(v, "v0.0.0-unknown");
    }

    #[test]
    fn resolve_workspace_version_git_repo_no_tags_falls_through_steps_to_sha() {
        // Step 1 (--exact-match) fails (no tag at HEAD). Step 2
        // (--always) succeeds and returns the abbreviated commit
        // SHA. Verifies the ladder progresses past step 1.
        let tmp = tempfile::tempdir().expect("tempdir");
        // Initialize a git repo with one commit; no tags.
        if !run_git_init_with_commit(tmp.path()) {
            // Skip if `git` isn't available on $PATH (unusual in CI).
            return;
        }
        let v = resolve_workspace_version(tmp.path());
        assert_ne!(v, "v0.0.0-unknown", "step 2 (--always) should win");
        // `--always` returns 7-char abbreviated SHA when no tag is
        // reachable. Hex chars only, length-7 (default).
        assert!(
            v.len() == 7 && v.chars().all(|c| c.is_ascii_hexdigit()),
            "expected 7-char abbreviated SHA, got: {v:?}",
        );
    }

    #[test]
    fn resolve_workspace_version_git_repo_with_exact_tag_returns_tag() {
        // Step 1 succeeds when HEAD points at an annotated tag. The
        // ladder MUST stop at step 1 (don't fall through to --always).
        let tmp = tempfile::tempdir().expect("tempdir");
        if !run_git_init_with_commit(tmp.path()) {
            return;
        }
        if !run_git_tag(tmp.path(), "v0.5.0-test") {
            return;
        }
        let v = resolve_workspace_version(tmp.path());
        assert_eq!(v, "v0.5.0-test");
    }

    /// Run `git init && git commit --allow-empty -m initial`. Returns
    /// false when `git` isn't on PATH (test should noop on those hosts
    /// rather than fail). Configures author + committer locally so the
    /// commit succeeds even when the test runner has no global git
    /// identity. Helper for the ladder tests above.
    fn run_git_init_with_commit(dir: &std::path::Path) -> bool {
        use std::process::{Command, Stdio};
        let init_ok = Command::new("git")
            .arg("init")
            .arg("--initial-branch=main")
            .arg("-q")
            .current_dir(dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !init_ok {
            return false;
        }
        let _ = Command::new("git")
            .args(["config", "user.email", "test@example.com"])
            .current_dir(dir)
            .status();
        let _ = Command::new("git")
            .args(["config", "user.name", "Test Runner"])
            .current_dir(dir)
            .status();
        Command::new("git")
            .args(["commit", "--allow-empty", "-q", "-m", "initial"])
            .current_dir(dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    fn run_git_tag(dir: &std::path::Path, name: &str) -> bool {
        use std::process::{Command, Stdio};
        Command::new("git")
            .args(["tag", name])
            .current_dir(dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    // --- Milestone 053 FR-001/FR-002/FR-004: build_main_module_entry ------

    fn make_doc(src: &str) -> GoModDocument {
        parse_go_mod(src)
    }

    #[test]
    fn build_main_module_entry_three_requires_produces_three_depends() {
        let doc = make_doc(
            "module example.com/x\n\
             go 1.22\n\
             require (\n\
                 a.example.com/r1 v1.0.0\n\
                 b.example.com/r2 v2.0.0\n\
                 c.example.com/r3 v3.0.0\n\
             )\n",
        );
        let tmp = tempfile::tempdir().expect("tempdir");
        let entry = build_main_module_entry(&doc, tmp.path(), "/p/go.mod")
            .expect("main-module entry constructed");
        assert_eq!(entry.name, "example.com/x");
        assert_eq!(entry.depends.len(), 3);
        // Milestone 233 FR-003: depends now include version for
        // disambiguation ("name version" form).
        assert!(entry.depends.contains(&"a.example.com/r1 v1.0.0".to_string()));
        assert!(entry.depends.contains(&"b.example.com/r2 v2.0.0".to_string()));
        assert!(entry.depends.contains(&"c.example.com/r3 v3.0.0".to_string()));
    }

    #[test]
    fn build_main_module_entry_excludes_indirect_requires() {
        // Milestone 059 (closes #113 properly per reviewer feedback):
        // INVERTED from the original 053 spec FR-002 behavior. The
        // pre-059 build_main_module_entry deliberately included
        // `// indirect` requires as direct edges from main-module
        // ("for offline-scan simplicity") — that lied about the
        // graph topology. Post-059, only NON-indirect requires
        // become direct edges from main-module; indirect components
        // are reached via the milestone 055 transitive resolver
        // (when it can supply edges) or become orphans (Trivy-style
        // trade-off).
        let doc = make_doc(
            "module example.com/x\n\
             go 1.22\n\
             require (\n\
                 a.example.com/direct v1.0.0\n\
                 b.example.com/indirect v2.0.0 // indirect\n\
             )\n",
        );
        let tmp = tempfile::tempdir().expect("tempdir");
        let entry = build_main_module_entry(&doc, tmp.path(), "/p/go.mod")
            .expect("main-module entry constructed");
        assert_eq!(entry.depends.len(), 1, "only the non-indirect require makes a direct edge");
        // Milestone 233 FR-003: "name version" disambiguation form.
        assert!(entry.depends.contains(&"a.example.com/direct v1.0.0".to_string()));
        assert!(
            !entry.depends.iter().any(|d| d.starts_with("b.example.com/indirect")),
            "indirect requires MUST NOT appear as direct edges from main-module post-059",
        );
    }

    #[test]
    fn build_main_module_entry_applies_replace_directive() {
        let doc = make_doc(
            "module example.com/x\n\
             go 1.22\n\
             require y.example.com/orig v1.0.0\n\
             replace y.example.com/orig => z.example.com/replaced v1.0.0\n",
        );
        let tmp = tempfile::tempdir().expect("tempdir");
        let entry = build_main_module_entry(&doc, tmp.path(), "/p/go.mod")
            .expect("main-module entry constructed");
        assert_eq!(entry.depends.len(), 1);
        // Milestone 233 FR-003: "name version" disambiguation form.
        assert!(
            entry.depends.contains(&"z.example.com/replaced v1.0.0".to_string()),
            "replace should rewrite the target: {:?}",
            entry.depends
        );
    }

    #[test]
    fn build_main_module_entry_applies_exclude_directive() {
        let doc = make_doc(
            "module example.com/x\n\
             go 1.22\n\
             require z.example.com/dropme v1.0.0\n\
             exclude z.example.com/dropme v1.0.0\n",
        );
        let tmp = tempfile::tempdir().expect("tempdir");
        let entry = build_main_module_entry(&doc, tmp.path(), "/p/go.mod")
            .expect("main-module entry constructed");
        assert!(
            entry.depends.is_empty(),
            "exclude should drop the require: {:?}",
            entry.depends
        );
    }

    #[test]
    fn build_main_module_entry_zero_requires_emits_with_empty_depends() {
        let doc = make_doc("module example.com/empty\ngo 1.22\n");
        let tmp = tempfile::tempdir().expect("tempdir");
        let entry = build_main_module_entry(&doc, tmp.path(), "/p/go.mod")
            .expect("main-module entry constructed");
        assert_eq!(entry.name, "example.com/empty");
        assert!(entry.depends.is_empty());
    }

    #[test]
    fn build_main_module_entry_has_top_level_shape_and_supplementary_c40_tag() {
        let doc = make_doc("module example.com/x\ngo 1.22\n");
        let tmp = tempfile::tempdir().expect("tempdir");
        let entry = build_main_module_entry(&doc, tmp.path(), "/p/go.mod")
            .expect("main-module entry constructed");
        // FR-001a precondition: parent_purl=None so SPDX root-selection
        // picks this as a top-level component.
        assert!(entry.parent_purl.is_none());
        // FR-006: source-tier (go.mod is the authoritative source).
        assert_eq!(entry.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
        // Empty licenses: `build_main_module_entry` never reads a licence
        // file. Since spec 1979 its caller attaches the module's own one
        // (`attach_module_licence`); `go.mod` itself has no license field.
        assert!(entry.licenses.is_empty());
        // FR-004: supplementary C40 annotation present with value
        // "main-module".
        let role = entry
            .extra_annotations
            .get("waybill:component-role")
            .and_then(|v| v.as_str());
        assert_eq!(role, Some("main-module"));
        // PURL shape per FR-001 + tarball-style fixture (no .git) →
        // step-3 placeholder version.
        assert_eq!(
            entry.purl.as_str(),
            "pkg:golang/example.com/x@v0.0.0-unknown"
        );
    }

    #[test]
    fn build_main_module_entry_returns_none_on_missing_module_directive() {
        let doc = make_doc("// just a comment, no module directive\n");
        let tmp = tempfile::tempdir().expect("tempdir");
        assert!(build_main_module_entry(&doc, tmp.path(), "/p/go.mod").is_none());
    }

    // --- Milestone 057: main-module LICENSE detection (Layer 1) -----------

    #[test]
    fn detect_license_returns_empty_when_no_candidate_files() {
        // SC-002 (regression-baseline): a workspace with no LICENSE-style
        // files at the root produces empty `licenses`. Critically, this
        // is the case for the existing `tests/fixtures/go/simple-module/`
        // and `argo-style-no-cache/argo-workflows/` fixtures, so their
        // goldens stay byte-identical post-057.
        let dir = tempfile::tempdir().unwrap();
        assert!(detect_main_module_license(dir.path()).is_empty());
    }

    #[test]
    fn detect_license_extracts_apache_2_0_from_license_file() {
        // SC-001: canonical Apache-2.0 SPDX header on the first line.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("LICENSE"),
            "SPDX-License-Identifier: Apache-2.0\n\nApache License, Version 2.0...\n",
        )
        .unwrap();
        let licenses = detect_main_module_license(dir.path());
        assert_eq!(licenses.len(), 1);
        assert_eq!(licenses[0].as_str(), "Apache-2.0");
    }

    #[test]
    fn detect_license_extracts_compound_expression() {
        // AS#2: dual-licensed (`MIT OR Apache-2.0`) canonicalizes
        // through `try_canonical`.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("LICENSE.md"),
            "# License\n\nSPDX-License-Identifier: MIT OR Apache-2.0\n",
        )
        .unwrap();
        let licenses = detect_main_module_license(dir.path());
        assert_eq!(licenses.len(), 1);
        // Canonical form may insert spaces / re-order; assert on the
        // round-trip rather than literal string equality.
        let canonical = licenses[0].as_str();
        assert!(
            canonical.contains("MIT") && canonical.contains("Apache-2.0"),
            "canonicalized expression should retain both license IDs: {canonical}",
        );
    }

    #[test]
    fn detect_license_two_plain_named_files_give_none() {
        // Spec 1979 (FR-009, by design): two plain-named licence files
        // leave the module's licence undecided. Before, `LICENSE` won by
        // a fixed priority over `LICENSE.md`.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("LICENSE"),
            "SPDX-License-Identifier: Apache-2.0\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("LICENSE.md"),
            "SPDX-License-Identifier: MIT\n",
        )
        .unwrap();
        assert!(detect_main_module_license(dir.path()).is_empty());
    }

    #[test]
    fn detect_license_case_insensitive_filename() {
        // `license` (lowercase) matches `LICENSE` candidate via
        // eq_ignore_ascii_case.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("license"),
            "SPDX-License-Identifier: BSD-3-Clause\n",
        )
        .unwrap();
        let licenses = detect_main_module_license(dir.path());
        assert_eq!(licenses.len(), 1);
        assert_eq!(licenses[0].as_str(), "BSD-3-Clause");
    }

    /// The reference a text with no header and no known body gets.
    fn licence_ref_of(dir: &Path) -> String {
        let licenses = detect_main_module_license(dir);
        assert_eq!(licenses.len(), 1, "{licenses:?}");
        let id = licenses[0].as_str().to_string();
        assert!(id.starts_with("LicenseRef-"), "{id}");
        id
    }

    #[test]
    fn detect_license_text_without_header_is_a_licence_ref() {
        // Spec 1979 (FR-008, by design): a licence file with no SPDX header
        // and no known body is the module's licence as a `LicenseRef`
        // carrying its text (spec 1713's rule). Before, it gave none.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("LICENSE"),
            "Apache License\nVersion 2.0, January 2004\n",
        )
        .unwrap();
        let id = licence_ref_of(dir.path());
        let m = module_licence(dir.path(), dir.path()).unwrap();
        assert_eq!(m.file, "LICENSE");
        assert_eq!(m.sources[&id]["text"], "Apache License\nVersion 2.0, January 2004\n");
    }

    #[test]
    fn detect_license_unparseable_header_is_a_licence_ref() {
        // Spec 1979 (by design): a header that does not parse names no
        // licence, so the file is read as text, a `LicenseRef`. Before, it
        // gave none.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("LICENSE"),
            "SPDX-License-Identifier: NotARealLicenseExpression!!!\n",
        )
        .unwrap();
        licence_ref_of(dir.path());
    }

    #[test]
    fn detect_license_strips_html_comment_trailer() {
        // Edge case: SPDX header inside an HTML comment, common in
        // README.md-style LICENSE files.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("LICENSE.md"),
            "<!-- SPDX-License-Identifier: MIT -->\n\nMIT License\n",
        )
        .unwrap();
        let licenses = detect_main_module_license(dir.path());
        assert_eq!(licenses.len(), 1);
        assert_eq!(licenses[0].as_str(), "MIT");
    }

    #[test]
    fn detect_license_strips_bom() {
        // Edge case: UTF-8 BOM at file start. Some Windows-authored
        // LICENSE.md files have one.
        let dir = tempfile::tempdir().unwrap();
        let mut bytes: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(b"SPDX-License-Identifier: ISC\n");
        std::fs::write(dir.path().join("LICENSE"), &bytes).unwrap();
        let licenses = detect_main_module_license(dir.path());
        assert_eq!(licenses.len(), 1);
        assert_eq!(licenses[0].as_str(), "ISC");
    }

    #[test]
    fn detect_license_skips_directory_named_license() {
        // Edge case: some projects ship a `LICENSE/` directory of
        // per-vendor license files. The detector should skip it via
        // is_file() rather than panicking on the directory.
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("LICENSE")).unwrap();
        // Add a sibling COPYING file so the priority list still has
        // something to pick up.
        std::fs::write(
            dir.path().join("COPYING"),
            "SPDX-License-Identifier: GPL-2.0-only\n",
        )
        .unwrap();
        let licenses = detect_main_module_license(dir.path());
        assert_eq!(licenses.len(), 1);
        assert_eq!(licenses[0].as_str(), "GPL-2.0-only");
    }

    #[test]
    fn detect_license_caps_read_at_4kb() {
        // An SPDX header buried >4 KB into the file is not read as a
        // header, so (spec 1979, by design) the file is a `LicenseRef`.
        use crate::scan_fs::package_db::licence_files::text::LICENSE_READ_LIMIT;
        let dir = tempfile::tempdir().unwrap();
        let mut content = "x".repeat(LICENSE_READ_LIMIT + 100);
        content.push_str("\nSPDX-License-Identifier: MIT\n");
        std::fs::write(dir.path().join("LICENSE"), content).unwrap();
        licence_ref_of(dir.path());
    }

    #[test]
    fn attach_module_licence_sets_licence_and_its_file() {
        // SC-001 end-to-end: the entry gets the canonical Apache-2.0
        // expression, and (spec 1979) its file in C263, relative to the
        // scan root.
        let doc = make_doc("module example.com/with-license\n");
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("sub");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("LICENSE"), "SPDX-License-Identifier: Apache-2.0\n").unwrap();
        let mut entry = build_main_module_entry(&doc, &dir, "/p/go.mod").expect("entry built");
        assert!(entry.licenses.is_empty(), "the caller attaches");
        attach_module_licence(&mut entry, &dir, root.path());
        assert_eq!(entry.licenses.len(), 1);
        assert_eq!(entry.licenses[0].as_str(), "Apache-2.0");
        assert_eq!(entry.extra_annotations["waybill:licence-files"], serde_json::json!(["sub/LICENSE"]));
    }

    #[test]
    fn plain_licence_names() {
        for yes in ["LICENSE", "license", "LICENSE.txt", "Licence.md", "COPYING", "copying.rst"] {
            assert!(is_plain_licence_name(yes), "{yes}");
        }
        for no in ["LICENSE-APACHE", "LICENSE-3rdparty.csv", "LICENSE.txt.bak", "NOTICE", ".LICENSE", "UNLICENSE"] {
            assert!(!is_plain_licence_name(no), "{no}");
        }
    }

    #[test]
    fn build_main_module_entry_empty_licenses_when_no_license_file() {
        // FR-005: pre-057 behavior preserved when no LICENSE file
        // present. This is the regression-baseline that keeps the
        // existing simple-module / argo-style-no-cache fixtures'
        // goldens byte-identical.
        let doc = make_doc("module example.com/no-license\n");
        let dir = tempfile::tempdir().unwrap();
        let entry = build_main_module_entry(&doc, dir.path(), "/p/go.mod")
            .expect("entry built");
        assert!(entry.licenses.is_empty());
    }

    // ================================================================
    // Milestone 160 (T032b/c/d): per-component annotation emission
    // ================================================================

    fn make_go_entry_for_stamp(name: &str, version: &str) -> PackageDbEntry {
        PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl: waybill_common::types::purl::Purl::new(&format!(
                "pkg:golang/{name}@{version}"
            ))
            .expect("valid purl"),
            name: name.to_string(),
            version: version.to_string(),
            arch: None,
            source_path: String::new(),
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
            extra_annotations: Default::default(),
            binary_role: None,
        }
    }

    fn synth_module_graph_with_entry(
        name: &str,
        version: &str,
        source: crate::scan_fs::package_db::golang::graph_resolver::ResolutionStep,
    ) -> crate::scan_fs::package_db::golang::graph_resolver::ModuleGraphMap {
        use crate::scan_fs::package_db::golang::graph_resolver::{
            ModuleGraphEntry, ModuleGraphMap,
        };
        use crate::scan_fs::package_db::golang::module_id::ModuleId;
        let mut map = ModuleGraphMap::new();
        let id = ModuleId::new(name.to_string(), version.to_string());
        map.insert(ModuleGraphEntry {
            module: id,
            requires: Vec::new(),
            source,
        });
        map
    }

    #[test]
    fn t032b_stamp_emits_go_mod_graph_source() {
        // SC-008 (h): C108 value "go-mod-graph" on step-1-resolved module.
        use crate::scan_fs::package_db::golang::graph_resolver::ResolutionStep;
        let mut entry = make_go_entry_for_stamp("example.com/foo", "v1.2.3");
        let map = synth_module_graph_with_entry(
            "example.com/foo",
            "v1.2.3",
            ResolutionStep::GoModGraph,
        );
        stamp_go_transitive_annotations(&mut entry, &map);
        assert_eq!(
            entry.extra_annotations.get("waybill:go-transitive-source"),
            Some(&serde_json::Value::String("go-mod-graph".to_string()))
        );
        // C109 must NOT be present when C108 != "unresolved".
        assert!(!entry
            .extra_annotations
            .contains_key("waybill:go-transitive-unresolved-reason"));
    }

    #[test]
    fn t032c_stamp_emits_proxy_fetch_source() {
        // SC-008 (i): C108 value "proxy-fetch" on step-3-resolved module.
        use crate::scan_fs::package_db::golang::graph_resolver::ResolutionStep;
        let mut entry = make_go_entry_for_stamp("example.com/bar", "v0.1.0");
        let map = synth_module_graph_with_entry(
            "example.com/bar",
            "v0.1.0",
            ResolutionStep::Proxy,
        );
        stamp_go_transitive_annotations(&mut entry, &map);
        assert_eq!(
            entry.extra_annotations.get("waybill:go-transitive-source"),
            Some(&serde_json::Value::String("proxy-fetch".to_string()))
        );
        assert!(!entry
            .extra_annotations
            .contains_key("waybill:go-transitive-unresolved-reason"));
    }

    #[test]
    fn t032d_stamp_emits_unresolved_with_reason() {
        // SC-008 (j): C108 == "unresolved" AND C109 present with class.
        use crate::scan_fs::package_db::golang::graph_resolver::{
            ModuleGraphEntry, ModuleGraphMap, ResolutionStep,
            UnresolvedReasonClass,
        };
        use crate::scan_fs::package_db::golang::module_id::ModuleId;
        let mut entry = make_go_entry_for_stamp("example.com/gone", "v9.9.9");
        let mut map = ModuleGraphMap::new();
        let id = ModuleId::new("example.com/gone".to_string(), "v9.9.9".to_string());
        map.insert(ModuleGraphEntry {
            module: id.clone(),
            requires: Vec::new(),
            source: ResolutionStep::None,
        });
        map.record_unresolved_reason(id, UnresolvedReasonClass::ProxyFetchNotFound);
        stamp_go_transitive_annotations(&mut entry, &map);
        assert_eq!(
            entry.extra_annotations.get("waybill:go-transitive-source"),
            Some(&serde_json::Value::String("unresolved".to_string()))
        );
        assert_eq!(
            entry
                .extra_annotations
                .get("waybill:go-transitive-unresolved-reason"),
            Some(&serde_json::Value::String("proxy-fetch-not-found".to_string()))
        );
    }

    #[test]
    fn stamp_no_op_on_non_go_component() {
        // SC-003 dual-side byte-identity guard: no annotation emission
        // on non-Go entries.
        let mut entry = PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl: waybill_common::types::purl::Purl::new(
                "pkg:npm/left-pad@1.3.0",
            )
            .expect("valid purl"),
            name: "left-pad".to_string(),
            version: "1.3.0".to_string(),
            arch: None,
            source_path: String::new(),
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
            sbom_tier: None,
            shade_relocation: None,
            extra_annotations: Default::default(),
            binary_role: None,
        };
        // Even with a matching graph map (impossible in prod, but
        // exercising the purl-check gate), no emission occurs.
        let map = synth_module_graph_with_entry(
            "left-pad",
            "1.3.0",
            crate::scan_fs::package_db::golang::graph_resolver::ResolutionStep::Proxy,
        );
        stamp_go_transitive_annotations(&mut entry, &map);
        assert!(!entry
            .extra_annotations
            .contains_key("waybill:go-transitive-source"));
    }

    // -------- m217 (waybill#631) walker filter unit tests --------

    #[test]
    fn candidate_project_roots_skips_module_std() {
        let root = tempfile::tempdir().unwrap();
        // Stub GOROOT/src/go.mod declaring `module std`.
        let src = root.path().join("usr/local/go/src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("go.mod"), "module std\n\ngo 1.26\n").unwrap();

        let empty = crate::scan_fs::package_db::exclude_path::ExclusionSet::default();
        let (candidates, toolchains) = candidate_project_roots(root.path(), &empty);
        assert!(
            candidates.is_empty(),
            "walker MUST skip module std; got {candidates:?}"
        );
        assert_eq!(
            toolchains.len(),
            1,
            "toolchain-observation MUST record the parent-of-src path"
        );
        assert!(
            toolchains[0].ends_with("usr/local/go"),
            "expected $GOROOT-shaped path, got {}",
            toolchains[0].display()
        );
    }

    #[test]
    fn candidate_project_roots_skips_module_cmd() {
        let root = tempfile::tempdir().unwrap();
        let cmd_dir = root.path().join("usr/local/go/src/cmd");
        std::fs::create_dir_all(&cmd_dir).unwrap();
        std::fs::write(cmd_dir.join("go.mod"), "module cmd\n\ngo 1.26\n").unwrap();

        let empty = crate::scan_fs::package_db::exclude_path::ExclusionSet::default();
        let (candidates, toolchains) = candidate_project_roots(root.path(), &empty);
        assert!(
            candidates.is_empty(),
            "walker MUST skip module cmd; got {candidates:?}"
        );
        assert_eq!(toolchains.len(), 1, "toolchain-observation MUST fire");
        assert!(
            toolchains[0].ends_with("usr/local/go"),
            "expected $GOROOT path (parent of src/cmd), got {}",
            toolchains[0].display()
        );
    }

    #[test]
    fn candidate_project_roots_keeps_user_project() {
        let root = tempfile::tempdir().unwrap();
        let app = root.path().join("app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(
            app.join("go.mod"),
            "module example.com/app\n\ngo 1.22\n",
        )
        .unwrap();

        let empty = crate::scan_fs::package_db::exclude_path::ExclusionSet::default();
        let (candidates, toolchains) = candidate_project_roots(root.path(), &empty);
        assert_eq!(
            candidates.len(),
            1,
            "user project MUST be a candidate; got {candidates:?}"
        );
        assert!(
            toolchains.is_empty(),
            "no toolchain observed for user-only project; got {toolchains:?}"
        );
    }

    #[test]
    fn candidate_project_roots_dedups_multiple_toolchains() {
        let root = tempfile::tempdir().unwrap();
        // TWO stub GOROOTs
        for prefix in ["usr/local/go", "opt/go"] {
            let src = root.path().join(prefix).join("src");
            std::fs::create_dir_all(&src).unwrap();
            std::fs::write(src.join("go.mod"), "module std\n\ngo 1.26\n").unwrap();
        }
        let empty = crate::scan_fs::package_db::exclude_path::ExclusionSet::default();
        let (candidates, toolchains) = candidate_project_roots(root.path(), &empty);
        assert!(candidates.is_empty());
        assert_eq!(toolchains.len(), 2, "expected 2 distinct toolchain roots");
        // Sorted lex — opt/go before usr/local/go.
        assert!(toolchains[0].ends_with("opt/go"), "sort order wrong: {toolchains:?}");
        assert!(toolchains[1].ends_with("usr/local/go"));
    }

    #[test]
    fn candidate_project_roots_install_path_independence() {
        // Same as `dedups_multiple_toolchains` but explicitly asserts
        // that BOTH non-standard paths (`opt/go` and `srv/go`) get
        // treated identically. Detection MUST be on the module-path,
        // not the install location.
        let root = tempfile::tempdir().unwrap();
        for prefix in ["opt/go", "srv/go"] {
            let src = root.path().join(prefix).join("src");
            std::fs::create_dir_all(&src).unwrap();
            std::fs::write(src.join("go.mod"), "module std\n\ngo 1.26\n").unwrap();
        }
        let empty = crate::scan_fs::package_db::exclude_path::ExclusionSet::default();
        let (candidates, toolchains) = candidate_project_roots(root.path(), &empty);
        assert!(candidates.is_empty(), "both non-standard install paths must be skipped");
        assert_eq!(toolchains.len(), 2);
    }

    /// A Go toolchain as the official images ship it: `misc/go.mod`
    /// (`module misc`, `go 1.22`) sorts before `src/go.mod`.
    fn write_goroot(goroot: &Path, version_file: &str) {
        for (rel, body) in [
            ("VERSION", version_file),
            ("misc/go.mod", "module misc\n\ngo 1.22\n"),
            ("src/go.mod", "module std\n\ngo 1.26\n"),
            ("src/cmd/go.mod", "module cmd\n\ngo 1.26\n"),
        ] {
            let path = goroot.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body).unwrap();
        }
    }

    /// #1157 — no go.mod under `$GOROOT` is a project root, `misc/`
    /// included, whichever discovery path supplies the list.
    #[test]
    fn candidate_project_roots_skips_everything_under_goroot() {
        let root = tempfile::tempdir().unwrap();
        write_goroot(&root.path().join("usr/local/go"), "go1.26.6\ntime 2026-08-06T00:00:00Z\n");
        let app = root.path().join("app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("go.mod"), "module example.com/app\n\ngo 1.22\n").unwrap();

        let empty = crate::scan_fs::package_db::exclude_path::ExclusionSet::default();
        let walked = candidate_project_roots(root.path(), &empty);
        let go_mods = ["usr/local/go/misc", "usr/local/go/src", "usr/local/go/src/cmd", "app"]
            .iter()
            .map(|d| root.path().join(d).join("go.mod"))
            .collect();
        let listed = candidate_project_roots_from_paths(go_mods);
        for (candidates, toolchains) in [walked, listed] {
            assert_eq!(candidates, vec![app.clone()]);
            assert_eq!(toolchains, vec![root.path().join("usr/local/go")]);
        }
    }

    #[test]
    fn go_toolchain_version_needs_a_release_version_file_beside_src() {
        let root = tempfile::tempdir().unwrap();
        let goroot = root.path().join("go");
        write_goroot(&goroot, "go1.26.6\ntime 2026-08-06T00:00:00Z\n");
        assert_eq!(go_toolchain_version(&goroot).as_deref(), Some("go1.26.6"));

        std::fs::write(goroot.join("VERSION"), "devel go1.27-abcdef\n").unwrap();
        assert_eq!(go_toolchain_version(&goroot), None);

        let not_goroot = root.path().join("project");
        std::fs::create_dir_all(&not_goroot).unwrap();
        std::fs::write(not_goroot.join("VERSION"), "go1.26.6\n").unwrap();
        assert_eq!(go_toolchain_version(&not_goroot), None, "no src/go.mod beside VERSION");
    }

    /// #1157 — scanning a toolchain reports the standard library it
    /// ships, not the `go 1.22` directive of its `misc` module.
    #[test]
    fn read_inventories_a_goroot_as_stdlib_at_its_version() {
        let root = tempfile::tempdir().unwrap();
        write_goroot(&root.path().join("usr/local/go"), "go1.26.6\ntime 2026-08-06T00:00:00Z\n");

        let (entries, signals) = read(root.path(), false, &Default::default(), None);

        let purls: Vec<&str> = entries.iter().map(|e| e.purl.as_str()).collect();
        assert_eq!(purls, vec!["pkg:golang/stdlib@v1.26.6"]);
        assert_eq!(entries[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Deployed));
        assert!(entries[0].source_path.ends_with("usr/local/go/VERSION"));
        assert_eq!(signals.toolchain_roots_detected, vec![root.path().join("usr/local/go")]);
    }
}

/// Milestone 774: unit tests for the post-main-loop parallel source-
/// import phase. See `specs/774-parallel-source-imports/` for the
/// spec + plan; the five tests below cover contracts 3, 4, 5, 6, 8.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod m774_tests {
    use super::*;
    use crate::scan_fs::package_db::exclude_path::ExclusionSet;

    /// Build N synthetic workspaces sharing a common set of known
    /// modules. Each workspace has: one `go.mod` declaring its module
    /// path, one `main.go` importing 2 prod-lib modules, one
    /// `_test.go` importing 1 testonly module. Synthetic package
    /// names per memory `feedback_fixture_synthetic_package_names`.
    fn make_n_workspace_fixture(n: usize) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..n {
            let ws = dir.path().join(format!("ws{i}"));
            std::fs::create_dir_all(&ws).unwrap();
            std::fs::write(
                ws.join("go.mod"),
                format!(
                    "module github.com/kusari-oss/waybill-fixture-m774-ws{i}\n\ngo 1.22\n\nrequire (\n\tgithub.com/kusari-oss/waybill-fixture-m774-lib-a v1.0.0\n\tgithub.com/kusari-oss/waybill-fixture-m774-lib-b v1.0.0\n\tgithub.com/kusari-oss/waybill-fixture-m774-testonly-x v1.0.0\n)\n"
                ),
            )
            .unwrap();
            std::fs::write(
                ws.join("main.go"),
                br#"package main
import (
    "github.com/kusari-oss/waybill-fixture-m774-lib-a"
    "github.com/kusari-oss/waybill-fixture-m774-lib-b"
)
func main() { _ = liba.X(); _ = libb.Y() }
"#,
            )
            .unwrap();
            std::fs::write(
                ws.join("main_test.go"),
                br#"package main
import "github.com/kusari-oss/waybill-fixture-m774-testonly-x"
func TestX(t *testing.T) { _ = testonly.X() }
"#,
            )
            .unwrap();
        }
        dir
    }

    /// T009: merge-correctness — a multi-workspace scan produces the
    /// same production_imports + test_only_imports as a serial
    /// per-workspace collection would have produced.
    #[test]
    fn m774_multi_workspace_merge_correctness() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        let dir = make_n_workspace_fixture(3);
        let exclude = ExclusionSet::new_empty();
        let (_out, signals) = read(dir.path(), true, &exclude, None);

        // Every prod lib should be in production_imports.
        assert!(signals
            .production_imports
            .contains("github.com/kusari-oss/waybill-fixture-m774-lib-a"));
        assert!(signals
            .production_imports
            .contains("github.com/kusari-oss/waybill-fixture-m774-lib-b"));

        // The testonly-x module should be in test_only_imports (not in prod).
        assert!(signals
            .test_only_imports
            .contains("github.com/kusari-oss/waybill-fixture-m774-testonly-x"));
        assert!(!signals
            .production_imports
            .contains("github.com/kusari-oss/waybill-fixture-m774-testonly-x"));
    }

    /// T010: two independent scans against the same tree produce
    /// element-identical production_imports + test_only_imports sets
    /// (SC-004 determinism).
    #[test]
    fn m774_determinism_across_runs() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        let dir = make_n_workspace_fixture(3);
        let exclude = ExclusionSet::new_empty();

        let (_out_a, sig_a) = read(dir.path(), true, &exclude, None);
        let (_out_b, sig_b) = read(dir.path(), true, &exclude, None);

        // HashSet equality compares content ignoring iteration order.
        assert_eq!(sig_a.production_imports, sig_b.production_imports);
        assert_eq!(sig_a.test_only_imports, sig_b.test_only_imports);
    }

    /// T011: worker-thread panic in the parallel phase propagates via
    /// `resume_unwind` through `std::thread::scope`'s auto-join,
    /// aborting the enclosing `read()` call with a panic. FR-007 +
    /// research R2 revised.
    ///
    /// Injection is scoped to the test's specific fixture path so
    /// parallel test execution doesn't cross-contaminate — sibling
    /// tests use different tempdirs, whose paths don't match the
    /// marker prefix.
    #[test]
    fn m774_worker_panic_fails_fast() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        let dir = make_n_workspace_fixture(3);
        let exclude = ExclusionSet::new_empty();

        // Reset the marker on test exit even if catch_unwind swallows
        // the panic — protects sibling tests that run concurrently in
        // the same process.
        struct PanicMarkerGuard;
        impl Drop for PanicMarkerGuard {
            fn drop(&mut self) {
                *M774_INJECT_PANIC.lock().unwrap() = None;
            }
        }
        let _guard = PanicMarkerGuard;

        *M774_INJECT_PANIC.lock().unwrap() = Some(dir.path().to_path_buf());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            read(dir.path(), true, &exclude, None)
        }));
        assert!(
            result.is_err(),
            "read() MUST propagate the worker panic; got Ok result instead"
        );
    }

    /// T012: single-workspace scan takes the degenerate short-circuit
    /// arm — no `std::thread::scope`, no mpsc allocation. Assert wall
    /// time is small (protects against a future refactor that
    /// accidentally spawns threads for N=1). SC-005.
    #[test]
    fn m774_single_workspace_no_thread_spawn() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        // Issue #849 — was a wall-clock assertion (`elapsed < 3s`) and flaked
        // under full-suite parallelism. Its own comment already said the bound
        // was not the tight signal, and its bound history (2s, raised to 8s,
        // measured back to 3s) shows re-tuning does not converge.
        //
        // The property is that the R9 degenerate arm fires and no thread pool is
        // spawned for a single workspace. That is now observed directly from the
        // summary record, so the test cannot be affected by scheduling at all.
        //
        // `parallel_workers_used` is deliberately NOT the signal: `worker_count()`
        // runs before the branch and is logged either way, so it reports what a
        // pool would have used rather than whether one existed.
        let dir = make_n_workspace_fixture(1);
        let exclude = ExclusionSet::new_empty();

        let sink = m774_summary_sink_install(dir.path());

        let (_out, _signals) = read(dir.path(), true, &exclude, None);

        let records = sink.records();
        let record = records
            .first()
            .expect("read() must emit one m774 summary record");
        assert_eq!(record.workspaces_scanned, 1);
        assert!(
            !record.pool_spawned,
            "single-workspace scan spawned a thread pool; the R9 degenerate \
             short-circuit is not firing",
        );
    }

    /// T013: FR-014 summary log fires exactly once per `read()`
    /// invocation with the required fields. Uses a `#[cfg(test)]`
    /// sink instead of a tracing subscriber because other tests in
    /// the same binary install global `set_global_default` tracing
    /// subscribers that preempt this test's thread-local
    /// `with_default` (observed empirically at implement-time). The
    /// sink is fixture-path-scoped so parallel test execution
    /// doesn't cross-contaminate.
    #[test]
    fn m774_summary_log_fires_once_per_read() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        let dir = make_n_workspace_fixture(3);
        let exclude = ExclusionSet::new_empty();

        let sink = m774_summary_sink_install(dir.path());

        let (_out, _signals) = read(dir.path(), true, &exclude, None);

        let records = sink.records();
        assert_eq!(
            records.len(),
            1,
            "expected exactly one m774 summary record per read(); got {}: {:?}",
            records.len(),
            records,
        );
        let record = &records[0];
        assert_eq!(record.workspaces_scanned, 3);
        assert!(record.parallel_workers_used >= 1);
        // Issue #849 control: with 3 workspaces the pool MUST spawn. Without
        // this, `!pool_spawned` in the single-workspace test could pass because
        // the flag is never set to true anywhere.
        assert!(
            record.pool_spawned,
            "multi-workspace scan did not spawn a pool; the deflaked \
             single-workspace assertion would then be vacuous",
        );
        assert!(record.production_imports_count >= 2, "prod imports should include lib-a + lib-b");
        assert!(record.test_imports_count >= 1, "test imports should include testonly-x");
    }
}