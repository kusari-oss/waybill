//! Tier 4: `uv.lock` parser — milestone 106 US1 (issue #276).
//!
//! Parses [uv](https://docs.astral.sh/uv/)'s lockfile format (TOML with
//! a top-level `[[package]]` array, structurally similar to
//! `Cargo.lock`). Sibling reader to `poetry.rs` and `pipfile.rs`;
//! invoked from [`super::read`] per-project-root alongside the other
//! Python lockfile readers.
//!
//! Schema (uv 0.5+):
//!
//! ```toml
//! version = 1
//! requires-python = ">=3.11"
//!
//! [[package]]
//! name = "httpx"
//! version = "0.27.2"
//! source = { registry = "https://pypi.org/simple" }
//! dependencies = [
//!     { name = "anyio" },
//!     { name = "certifi" },
//! ]
//!
//! [[package]]
//! name = "my-workspace-member"
//! version = "0.1.0"
//! source = { editable = "apps/web" }   # or { virtual = "..." }
//! ```
//!
//! Workspace handling per Clarification Q1 of milestone 106: when the
//! root `pyproject.toml` declares `[tool.uv.workspace]` with a `members`
//! array, waybill emits a synthetic workspace-root + each member as
//! main-module + intra-workspace dependency edges. The workspace-root
//! component is built by [`waybill_catalog::workspace::synthesize_workspace_root`].

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use waybill_common::types::hash::ContentHash;
use waybill_common::types::purl::{encode_purl_segment, Purl};

use waybill_catalog::workspace::{synthesize_workspace_root, workspace_root_name};
use waybill_catalog::entry::PackageDbEntry;
use super::extras::{self, ExtraEdge};
use super::{build_pypi_purl_str, normalize_pypi_name_for_purl};

/// Milestone 674: default PyPI registry URL. Non-default values
/// trigger emission of the `waybill:pypi-source-url` annotation so
/// downstream consumers can distinguish public-PyPI resolves from
/// private-mirror resolves.
pub(super) const DEFAULT_PYPI_REGISTRY: &str = "https://pypi.org/simple";

/// Milestone 674: parsed representation of the `source = { ... }`
/// inline table on a uv.lock `[[package]]` entry. Six variants match
/// uv's own source-model enumeration.
///
/// See `specs/674-uv-lock-reader/contracts/source_variants.md` for
/// per-variant PURL construction rules + annotation emission rules.
/// Extracted from the caller-side `toml::Value` (rather than serde-
/// deserialized) to preserve m106's permissive shape-drift tolerance.
enum UvSourceShape<'a> {
    /// `source = { registry = "..." }` — the common case. Emits as
    /// `pkg:pypi/*`.
    Registry { url: &'a str },
    /// `source = { git = "URL", rev = "SHA" }` — cloned git repo.
    /// Emits as `pkg:generic/*` with source-type + source-url
    /// annotations naming `<git-url>@<rev>`.
    Git { url: &'a str, rev: &'a str },
    /// `source = { path = "..." }` — local filesystem package.
    /// Emits as `pkg:generic/*` with source-type=path.
    Path { path: &'a str },
    /// `source = { url = "..." }` — direct HTTP(s) install source.
    /// Emits as `pkg:generic/*` with source-type=url.
    Url { url: &'a str },
    /// `source = { editable = "..." }` — pyproject-in-place install.
    /// KEPT as `pkg:pypi/*` for m106 workspace-mode backward-compat.
    /// Workspace members get `waybill:component-role=main-module`
    /// per m106 Clarification Q1.
    Editable,
    /// `source = { virtual = "..." }` — no-code pseudo-package.
    /// KEPT as `pkg:pypi/*` for m106 backward-compat (m183 US3 test
    /// uses `virtual = "."` on the pyproject's own package).
    Virtual,
    /// Unknown / missing `source` table — treated as source-only /
    /// permissive fallback. Emits as `pkg:pypi/*` (m106 behavior).
    Unknown,
}

impl<'a> UvSourceShape<'a> {
    /// Extract the source variant from a `[[package]].source` table.
    /// Returns `UvSourceShape::Unknown` when the source key doesn't
    /// match any of the 6 known variants — permissive-tolerance for
    /// future uv schema drift.
    fn from_table(source_tbl: Option<&'a toml::value::Table>) -> Self {
        let Some(tbl) = source_tbl else {
            return UvSourceShape::Unknown;
        };
        if let Some(url) = tbl.get("registry").and_then(|v| v.as_str()) {
            return UvSourceShape::Registry { url };
        }
        if let Some(url) = tbl.get("git").and_then(|v| v.as_str()) {
            let rev = tbl.get("rev").and_then(|v| v.as_str()).unwrap_or("");
            return UvSourceShape::Git { url, rev };
        }
        if let Some(path) = tbl.get("path").and_then(|v| v.as_str()) {
            return UvSourceShape::Path { path };
        }
        if let Some(url) = tbl.get("url").and_then(|v| v.as_str()) {
            return UvSourceShape::Url { url };
        }
        if tbl.contains_key("editable") {
            return UvSourceShape::Editable;
        }
        if tbl.contains_key("virtual") {
            return UvSourceShape::Virtual;
        }
        UvSourceShape::Unknown
    }
}

/// Milestone 674: extract SHA-256 hashes from a uv.lock `[[package]]`
/// entry's `sdist` (Option<Table>) + `wheels` (Array<Table>). Every
/// hash is stored as `sha256:<hex>` in uv.lock; we extract just the
/// hex and construct a `ContentHash`. Dedup by hex-value to avoid
/// duplicate hashes when many wheel platforms share the same content
/// hash.
fn extract_sha256_hashes(pkg_tbl: &toml::value::Table) -> Vec<ContentHash> {
    let mut hashes: Vec<ContentHash> = Vec::new();
    let push_from_table = |out: &mut Vec<ContentHash>, tbl: &toml::value::Table| {
        if let Some(hash_str) = tbl.get("hash").and_then(|v| v.as_str()) {
            if let Some(hex) = hash_str.strip_prefix("sha256:") {
                if let Ok(h) = ContentHash::sha256(hex) {
                    out.push(h);
                }
            }
        }
    };
    if let Some(sdist_tbl) = pkg_tbl.get("sdist").and_then(|v| v.as_table()) {
        push_from_table(&mut hashes, sdist_tbl);
    }
    if let Some(wheels_arr) = pkg_tbl.get("wheels").and_then(|v| v.as_array()) {
        for wheel in wheels_arr {
            if let Some(wheel_tbl) = wheel.as_table() {
                push_from_table(&mut hashes, wheel_tbl);
            }
        }
    }
    hashes.sort_by(|a, b| a.value.as_str().cmp(b.value.as_str()));
    hashes.dedup_by(|a, b| a.value.as_str() == b.value.as_str());
    hashes
}

/// Internal-only annotation key carrying the artifact URL that
/// `uv.lock` recorded for a registry-resolved package (#800).
///
/// Internal because the URL's destination is the NATIVE `distribution`
/// external reference that `scan_fs::external_refs_from_purl` builds
/// from it -- a CycloneDX `externalReference` / SPDX
/// `PACKAGE_MANAGER` ref, not a `waybill:` property. Principle V puts
/// the standards-native field first, and emitting both would publish
/// the same URL twice under two names. `is_internal_emission_key`
/// strips this key at every per-format iteration site, so it never
/// reaches a serialized SBOM and needs no catalog row.
pub const ARTIFACT_URL_KEY: &str = "waybill:pypi-artifact-url";

/// Extract the artifact URL for a `uv.lock` `[[package]]` entry (#800).
///
/// m776 rejected pypi distribution URLs because they are not derivable
/// from a PURL: the sdist filename uses the project's own spelling,
/// which PURL normalizes away, so `typing-extensions` 404s where
/// `typing_extensions` resolves. That reasoning is unchanged and still
/// documented at the emission site. This reads the URL `uv` already
/// recorded instead of deriving one, so there is nothing to get wrong --
/// the value is digest-addressed and came from the resolve itself.
///
/// Returns, in order of preference:
///   1. `sdist.url` -- the source distribution. Unambiguous.
///   2. the single `wheels[].url`, when there is exactly ONE wheel.
///   3. `None` when several wheels exist.
///
/// Case 3 is the honest answer rather than a shortfall. Several wheels
/// means several platforms, and choosing one would assert a platform the
/// scan has no basis to assert -- a `distribution` ref naming a
/// `win32` wheel on a Linux scan is the plausible-but-wrong shape
/// Principle IX exists to prevent. Measured against Apache Airflow's
/// 947-package lockfile: 797 entries carry an sdist URL, 9 more are
/// wheel-only with exactly one wheel (every one `py3-none-any`, so
/// genuinely platform-independent), and 6 publish many platform wheels
/// and correctly get nothing.
fn extract_artifact_url(pkg_tbl: &toml::value::Table) -> Option<String> {
    let from_sdist = pkg_tbl
        .get("sdist")
        .and_then(|v| v.as_table())
        .and_then(|t| t.get("url"))
        .and_then(|v| v.as_str());
    if let Some(u) = from_sdist {
        return Some(u.to_string());
    }

    let wheels = pkg_tbl.get("wheels").and_then(|v| v.as_array())?;
    let mut urls = wheels
        .iter()
        .filter_map(|w| w.as_table()?.get("url")?.as_str());
    let first = urls.next()?;
    // A second wheel means a platform choice. Decline it.
    if urls.next().is_some() {
        return None;
    }
    Some(first.to_string())
}

/// Spec 1642 (research R2): each editable or virtual entry of
/// `<rootfs>/uv.lock`, as (normalized name, the entry's path resolved
/// against the lock's directory). The pip main-module pass cross-checks a
/// merged entry's directory against it. Empty when the lock is absent or
/// unparseable (`read_uv_lock` already warned).
pub(super) fn editable_sources(rootfs: &Path) -> Vec<(String, std::path::PathBuf)> {
    let Ok(text) = std::fs::read_to_string(rootfs.join("uv.lock")) else {
        return Vec::new();
    };
    let Ok(parsed) = toml::from_str::<toml::Value>(&text) else {
        return Vec::new();
    };
    parsed
        .get("package")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let t = p.as_table()?;
            let name = t.get("name")?.as_str()?;
            let source = t.get("source")?.as_table()?;
            let rel = source.get("editable").or_else(|| source.get("virtual"))?.as_str()?;
            Some((normalize_pypi_name_for_purl(name), rootfs.join(rel)))
        })
        .collect()
}

/// Read `<rootfs>/uv.lock` if present. Returns None when absent or
/// unparseable. Mirrors `read_poetry_lock` and `read_pipfile_lock` in
/// shape so the dispatcher can call all three uniformly.
///
/// Issue #783: the `include_dev` parameter is now honored — when
/// `false`, `[package.dev-dependencies]` group members are dropped
/// entirely (no edges, no components). When `true` (default), dev-group
/// members are treated as PEP 735 dependency-groups per the pyproject
/// sibling handler at `pip/mod.rs:1189`.
pub(super) fn read_uv_lock(rootfs: &Path, include_dev: bool) -> Option<Vec<PackageDbEntry>> {
    let path = rootfs.join("uv.lock");
    let text = std::fs::read_to_string(&path).ok()?;
    let parsed: toml::Value = match toml::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            // Spec 2005 (#2156): the document says so.
            waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PIP, &path);
            tracing::warn!(
                target: "waybill::scan_fs::package_db::pip::uv_lock",
                path = %path.display(),
                error = %e,
                "uv.lock parse failed; skipping (FR-010 warn-and-continue)"
            );
            return None;
        }
    };
    let source_path = path.to_string_lossy().into_owned();
    Some(parse_uv_lock_with_flags(
        &parsed,
        &source_path,
        rootfs,
        include_dev,
    ))
}

/// Milestone 674 FR-002 Pants fallback entry-point: parse a
/// uv.lock byte-slice into `PackageDbEntry` records. Used by
/// `pants::mod::read` when `pants::lockfile::parse` fails on a
/// Pants-declared file (the file may be a uv.lock, not a Pex JSON
/// lockfile — modern Pants supports uv as a resolver backend).
///
/// `pants_resolve_name` is threaded into every emitted component
/// as a `waybill:pants-resolve` annotation, matching the m223
/// Pants scope-tag convention.
///
/// Returns `None` on parse failure (WARN-and-skip per m223 contract).
pub fn parse_uv_lock_bytes(
    bytes: &[u8],
    source_path: &str,
    pants_resolve_name: &str,
) -> Option<Vec<PackageDbEntry>> {
    let text = std::str::from_utf8(bytes).ok()?;
    let parsed: toml::Value = toml::from_str(text)
        .map_err(|e| {
            // Spec 2005 (#2156): the document says so.
            waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PIP, std::path::Path::new(source_path));
            tracing::warn!(
                target: "waybill::scan_fs::package_db::pip::uv_lock",
                source_path = %source_path,
                error = %e,
                "uv.lock (Pants FR-002 fallback) parse failed; skipping"
            );
        })
        .ok()?;
    // Version-gate: only accept version=1 (matches milestone 106).
    let version = parsed.get("version").and_then(|v| v.as_integer()).unwrap_or(-1);
    if version != 1 {
        tracing::warn!(
            target: "waybill::scan_fs::package_db::pip::uv_lock",
            source_path = %source_path,
            version = version,
            "uv.lock (Pants FR-002 fallback): unsupported schema version (expected 1); skipping"
        );
        return None;
    }
    let mut entries = parse_uv_lock(&parsed, source_path, Path::new("/tmp/nonexistent"));
    // Retroactively decorate every emitted entry with the Pants
    // resolve-name annotation. Simpler than threading the param
    // through the parse loop — the annotation bag is a BTreeMap
    // that the emit loop already populates.
    for entry in &mut entries {
        // #911 — membership is a lex-sorted JSON array, even for one
        // resolve. This reader is easy to overlook: it stamps the annotation
        // when uv is a Pants resolver backend, and leaving it on the scalar
        // would reintroduce the cross-reader inconsistency #901 fixed.
        entry.extra_annotations.insert(
            waybill_catalog::pants_resolve::ANNOTATION_KEY.to_string(),
            waybill_catalog::pants_resolve::write([pants_resolve_name]),
        );
        // #919 (m922) — which Pants language namespace this resolve lives in. The
        // split groups on it; without it two resolves sharing a name merge into one
        // document. Taken from THIS reader's identity, never inferred from the
        // component's PURL ecosystem — a Python resolve routinely contains
        // pkg:generic/* members, so ecosystem carries no namespace signal (R2).
        entry.extra_annotations.insert(
            waybill_catalog::pants_resolve::NAMESPACE_KEY.to_string(),
            waybill_catalog::pants_resolve::write_namespace(
                waybill_catalog::pants_resolve::LanguageNamespace::Python,
            ),
        );
    }
    Some(entries)
}

/// The version the pyproject reader gives a project whose version is
/// dynamic (milestone 068, spec Q1).
const DYNAMIC_VERSION_PLACEHOLDER: &str = "0.0.0-unknown";

/// Spec 1981: a uv git source as a purl `vcs_url`: `git+<url>@<rev>`, the
/// URL without its `?branch=`/`?rev=` query or `#<sha>` fragment, and the
/// rev from `rev = …`, else the fragment. Credentials are removed.
pub(super) fn git_vcs_url(url: &str, rev: &str, source_path: &str) -> String {
    let (base, fragment) = url.split_once('#').unwrap_or((url, ""));
    let base = base.split('?').next().unwrap_or(base);
    let base = waybill_catalog::identifiers::sanitize::sanitize_declared_url(base, source_path).into_owned();
    let rev = if rev.is_empty() { fragment } else { rev };
    let base = if base.starts_with("git+") { base } else { format!("git+{base}") };
    if rev.is_empty() { base } else { format!("{base}@{rev}") }
}

/// A lock entry's PURL: `pkg:generic` for a path or URL source, `pkg:pypi`
/// otherwise (milestone 674). Spec 1981 (clarify Q1): a git source is
/// `pkg:pypi/<name>@<version>?vcs_url=git+<url>@<rev>`, the identity every
/// Python reader gives a named package from git.
fn entry_purl_str(name: &str, version: &str, source_tbl: Option<&toml::value::Table>, source_path: &str) -> String {
    match UvSourceShape::from_table(source_tbl) {
        UvSourceShape::Git { url, rev } => Purl::from_parts(
            "pypi",
            &normalize_pypi_name_for_purl(name),
            Some(version),
            &[("vcs_url", &git_vcs_url(url, rev, source_path))],
        )
        .map(|p| p.as_str().to_string())
        .unwrap_or_else(|_| format!("pkg:generic/{}@{}", encode_purl_segment(name), encode_purl_segment(version))),
        UvSourceShape::Path { .. } | UvSourceShape::Url { .. } => format!(
            "pkg:generic/{}@{}",
            encode_purl_segment(name),
            encode_purl_segment(version),
        ),
        _ => build_pypi_purl_str(name, version),
    }
}

/// Parse an already-deserialised `uv.lock` TOML document. Public-in-
/// module so unit tests can drive parsing without disk I/O.
///
/// Kept for existing callers (Pants FR-002 fallback + unit tests) —
/// defaults `include_dev = true` so pre-#783 behavior is byte-identical
/// for consumers that don't yet thread the flag.
/// #1163 — one `uv.lock` dependency entry (`{ name = "requests",
/// extra = ["socks"] }`) as an [`ExtraEdge`].
fn uv_edge(dep: &toml::Value, gated_by: &BTreeSet<String>) -> Option<ExtraEdge> {
    let t = dep.as_table()?;
    let name = t.get("name")?.as_str()?;
    let requests = t
        .get("extra")
        .and_then(|v| v.as_array())
        .map(|a| extras::names(a.iter().filter_map(|x| x.as_str())))
        .unwrap_or_default();
    Some(ExtraEdge {
        target: normalize_pypi_name_for_purl(name),
        requests,
        gated_by: gated_by.clone(),
    })
}

/// #1163 — the extras active on each package of a `uv.lock`. uv records
/// requested extras on the requesting edge, and the project itself is a
/// package of the lock, so no outside seeds are needed. The project's own
/// extras are active only if something in the lock asks for them: `uv
/// sync` installs none by default.
fn uv_active_extras(packages: &[toml::Value], include_dev: bool) -> HashMap<String, BTreeSet<String>> {
    extras::active_extras([], &uv_extras_graph(packages, include_dev))
}

/// Spec 1541 (#1593): the extras active when the project's own extras are
/// installed. An extra active here but not in [`uv_active_extras`] is
/// reached only through one of the project's optional extras, so its
/// children are optional dependencies: on ROCm TheRock, `nccl4py[cu13]`
/// requests `nvidia-cutlass-dsl[cu13]`, whose child was otherwise stranded.
fn uv_optionally_active_extras(packages: &[toml::Value], include_dev: bool) -> HashMap<String, BTreeSet<String>> {
    let seeds = packages.iter().filter_map(|p| p.as_table()).filter_map(|t| {
        let own = matches!(
            UvSourceShape::from_table(t.get("source").and_then(|v| v.as_table())),
            UvSourceShape::Editable | UvSourceShape::Virtual
        );
        let name = t.get("name")?.as_str()?;
        let extras: BTreeSet<String> = t
            .get("optional-dependencies")
            .and_then(|v| v.as_table())
            .into_iter()
            .flat_map(|o| o.keys())
            .map(|e| extras::normalize_extra(e))
            .collect();
        own.then(|| (normalize_pypi_name_for_purl(name), extras))
    });
    extras::active_extras(seeds, &uv_extras_graph(packages, include_dev))
}

fn uv_extras_graph(packages: &[toml::Value], include_dev: bool) -> HashMap<String, Vec<ExtraEdge>> {
    let none = BTreeSet::new();
    let mut graph: HashMap<String, Vec<ExtraEdge>> = HashMap::new();
    for tbl in packages.iter().filter_map(|p| p.as_table()) {
        let Some(name) = tbl.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let edges = graph.entry(normalize_pypi_name_for_purl(name)).or_default();
        let deps = tbl.get("dependencies").and_then(|v| v.as_array());
        edges.extend(deps.into_iter().flatten().filter_map(|d| uv_edge(d, &none)));
        if include_dev {
            for (_, arr) in tbl.get("dev-dependencies").and_then(|v| v.as_table()).into_iter().flatten() {
                edges.extend(arr.as_array().into_iter().flatten().filter_map(|d| uv_edge(d, &none)));
            }
        }
        for (extra, arr) in tbl.get("optional-dependencies").and_then(|v| v.as_table()).into_iter().flatten() {
            let gate = extras::names([extra.as_str()]);
            edges.extend(arr.as_array().into_iter().flatten().filter_map(|d| uv_edge(d, &gate)));
        }
    }
    graph
}

pub fn parse_uv_lock(
    root: &toml::Value,
    source_path: &str,
    rootfs: &Path,
) -> Vec<PackageDbEntry> {
    parse_uv_lock_with_flags(root, source_path, rootfs, true)
}

/// Issue #783 — same as `parse_uv_lock` but with an explicit
/// `include_dev` flag. `false` drops `[package.dev-dependencies]`
/// entirely (no edges, no components); `true` treats them as PEP 735
/// dependency-groups (edges from the parent + LifecycleScope::Optional
/// + `waybill:optional-derivation = "pep-735-dependency-groups:<group>"`).
pub fn parse_uv_lock_with_flags(
    root: &toml::Value,
    source_path: &str,
    rootfs: &Path,
    include_dev: bool,
) -> Vec<PackageDbEntry> {
    let mut out = Vec::new();

    let Some(packages) = root.get("package").and_then(|v| v.as_array()) else {
        return out;
    };

    // #1163 — the extras requested anywhere in the lock. A package's
    // `[package.optional-dependencies].<extra>` children are its
    // dependencies exactly when that extra is active.
    let active = uv_active_extras(packages, include_dev);
    let extra_is_active = |pkg_name: &str, extra: &str| {
        active
            .get(&normalize_pypi_name_for_purl(pkg_name))
            .is_some_and(|a| a.contains(&extras::normalize_extra(extra)))
    };
    let optionally_active = uv_optionally_active_extras(packages, include_dev);
    let extra_is_optionally_active = |pkg_name: &str, extra: &str| {
        optionally_active
            .get(&normalize_pypi_name_for_purl(pkg_name))
            .is_some_and(|a| a.contains(&extras::normalize_extra(extra)))
    };

    // Detect workspace mode by reading the root pyproject.toml's
    // `[tool.uv.workspace]` block. When present, collect the set of
    // workspace member names so we can tag them with
    // `waybill:component-role: "main-module"` at emission time and
    // emit a synthetic workspace-root above them.
    let workspace_info = detect_workspace(rootfs);

    // Milestone 183 US3 — accumulate the set of extras-gated child
    // names declared under any `[package.optional-dependencies].<extra>`
    // sub-table. Diamond-shape (FR-005) is per-package: a name that
    // ALSO appears in the same package's `dependencies = [...]` array
    // is excluded (Runtime wins). Applied via the shared post-pass
    // helper `super::apply_optional_derivation_annotation` after the
    // main emission loop — this ensures the classification only fires
    // for entries the loop actually emitted (workspace members with
    // a matching top-level `[[package]]` block).
    let mut optional_child_names: std::collections::HashSet<String> =
        std::collections::HashSet::new();

    // Issue #783 — accumulate the set of PEP 735 dev-group members
    // declared under any `[package.dev-dependencies].<group>` sub-table
    // AND remember the group each name came from so we can derive the
    // `waybill:optional-derivation` string (`pep-735-dependency-groups:
    // <group>`) at emission time. Diamond-shape: a name that ALSO
    // appears in the same package's `dependencies = [...]` array is
    // excluded (Runtime wins), matching the m183 US3 optional-deps
    // handling one section above. Populated only when `include_dev`
    // is true; empty otherwise (drops the deps entirely).
    let mut dev_group_of: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for pkg in packages {
        let Some(tbl) = pkg.as_table() else {
            continue;
        };
        let primary_dep_names: std::collections::HashSet<&str> = tbl
            .get("dependencies")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|dep| dep.as_table()?.get("name")?.as_str())
                    .collect()
            })
            .unwrap_or_default();
        let pkg_name = tbl.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if let Some(opt_table) = tbl.get("optional-dependencies").and_then(|v| v.as_table()) {
            for (extra_name, arr) in opt_table {
                // An active extra's children are installed, not optional.
                if extra_is_active(pkg_name, extra_name) {
                    continue;
                }
                if let Some(deps_arr) = arr.as_array() {
                    for dep in deps_arr {
                        if let Some(child_name) = dep
                            .as_table()
                            .and_then(|t| t.get("name"))
                            .and_then(|v| v.as_str())
                        {
                            if !primary_dep_names.contains(child_name) {
                                optional_child_names.insert(child_name.to_string());
                            }
                        }
                    }
                }
            }
        }
        // Issue #783 — mirror the optional-dependencies pre-pass for
        // PEP 735 dev-groups. Only accumulate when include_dev is set.
        if include_dev {
            if let Some(dev_table) = tbl.get("dev-dependencies").and_then(|v| v.as_table()) {
                for (group_name, arr) in dev_table {
                    if let Some(deps_arr) = arr.as_array() {
                        for dep in deps_arr {
                            if let Some(child_name) = dep
                                .as_table()
                                .and_then(|t| t.get("name"))
                                .and_then(|v| v.as_str())
                            {
                                // Diamond-shape: Runtime wins if this
                                // name is also in the parent's primary
                                // `dependencies` array.
                                if primary_dep_names.contains(child_name) {
                                    continue;
                                }
                                // First-write-wins if a name appears
                                // under multiple groups (rare but
                                // possible); the group label is
                                // best-effort for the derivation
                                // annotation.
                                dev_group_of
                                    .entry(child_name.to_string())
                                    .or_insert_with(|| group_name.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    // Spec 1541 (#1593), research R4: each entry's PURL by (name, version),
    // so a dependency the lock pins to one of several versions (a fork
    // under markers) is wired to that version exactly. A bare name resolves
    // to whichever version the name lookup holds, which left the other
    // versions of a fork unreachable.
    let purl_of: HashMap<(String, String), String> = packages
        .iter()
        .filter_map(|p| p.as_table())
        .filter_map(|t| {
            let name = t.get("name")?.as_str()?.trim();
            let version = t.get("version")?.as_str()?.trim();
            (!name.is_empty() && !version.is_empty()).then(|| {
                (
                    (normalize_pypi_name_for_purl(name), version.to_string()),
                    entry_purl_str(name, version, t.get("source").and_then(|v| v.as_table()), source_path),
                )
            })
        })
        .collect();
    let present: HashSet<String> = packages
        .iter()
        .filter_map(|p| p.as_table()?.get("name")?.as_str())
        .map(normalize_pypi_name_for_purl)
        .collect();
    // A name the lock lists exactly once resolves to that entry too, so an
    // edge never leaves its lock. A bare name resolves across the whole scan:
    // on TheRock, tensilelite's dev group named `pre-commit`, which resolved
    // to another lock's 4.5.1 and stranded this lock's 4.6.0 and everything
    // under it.
    let mut only_version: HashMap<String, Option<String>> = HashMap::new();
    for (name, version) in purl_of.keys() {
        only_version
            .entry(name.clone())
            .and_modify(|v| *v = None)
            .or_insert_with(|| Some(version.clone()));
    }
    let target = |dep: &toml::Value| -> Option<String> {
        let t = dep.as_table()?;
        let name = t.get("name")?.as_str()?;
        let key = normalize_pypi_name_for_purl(name);
        let version = t
            .get("version")
            .and_then(|v| v.as_str())
            .map(|v| v.trim().to_string())
            .or_else(|| only_version.get(&key).cloned().flatten());
        let pinned = version.and_then(|v| purl_of.get(&(key, v)));
        Some(pinned.cloned().unwrap_or_else(|| name.to_string()))
    };

    for pkg in packages {
        let Some(tbl) = pkg.as_table() else {
            continue;
        };
        let name = tbl.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
        let version = tbl.get("version").and_then(|v| v.as_str()).unwrap_or("").trim();
        let source_tbl = tbl.get("source").and_then(|v| v.as_table());
        let source_shape = UvSourceShape::from_table(source_tbl);
        if name.is_empty() {
            // Per spec edge case "source-only entry": uv.lock entries
            // without a top-level `name` are unresolvable. Warn and skip.
            // Spec 2005 (#2156): the document says so.
            waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PIP, std::path::Path::new(source_path));
            tracing::warn!(
                target: "waybill::scan_fs::package_db::pip::uv_lock",
                source_path = %source_path,
                "uv.lock entry has no `name` field; skipping"
            );
            continue;
        }
        // Spec 1541 (#1593), research R4: the project's own entry, editable
        // or virtual, carries no version when its `pyproject.toml` declares
        // a dynamic one. It is emitted with the pyproject reader's
        // placeholder version and says why; skipping it stranded everything
        // only it depends on (nccl4py on ROCm TheRock).
        let project_without_version = version.is_empty()
            && matches!(source_shape, UvSourceShape::Editable | UvSourceShape::Virtual);
        if version.is_empty() && !project_without_version {
            // Source-only entry (e.g. git source without resolved version
            // at lockfile-write time). Warn and skip per spec US1
            // scenario 4 + FR-010.
            // Spec 2005 (#2156): the document says so.
            waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PIP, std::path::Path::new(source_path));
            tracing::warn!(
                target: "waybill::scan_fs::package_db::pip::uv_lock",
                package = %name,
                source_path = %source_path,
                "uv.lock entry has no `version`; skipping"
            );
            continue;
        }

        // `dependencies` is an array of inline tables in uv.lock:
        //   dependencies = [{ name = "anyio" }, { name = "certifi" }]
        // Distinct from poetry.lock which uses a nested table.
        let mut depends: Vec<String> = tbl
            .get("dependencies")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(&target).collect())
            .unwrap_or_default();

        // #1163 — children of an active extra are dependencies.
        //
        // Spec 1541 (#1593): so are the project's own unrequested extras,
        // as optional dependencies (their scope is set below), as the
        // pyproject reader already treats them. Without the edge an extra
        // nothing requested, such as a CUDA variant, was unreachable from
        // the project declaring it. Only the project's own entry (editable
        // or virtual): a dependency's unrequested extras stay edgeless,
        // because #1163 found they chain unrelated packages together.
        let own_project = matches!(source_shape, UvSourceShape::Editable | UvSourceShape::Virtual);
        if let Some(opt_table) = tbl.get("optional-dependencies").and_then(|v| v.as_table()) {
            for (extra_name, arr) in opt_table {
                if !own_project && !extra_is_optionally_active(name, extra_name) {
                    continue;
                }
                for child in arr.as_array().into_iter().flatten() {
                    let Some(child_name) = child.as_table().and_then(|t| t.get("name")).and_then(|v| v.as_str()) else {
                        continue;
                    };
                    if !present.contains(&normalize_pypi_name_for_purl(child_name)) {
                        continue;
                    }
                    if let Some(to) = target(child) {
                        if !depends.iter().any(|d| d == &to) {
                            depends.push(to);
                        }
                    }
                }
            }
        }

        // Issue #783 — append PEP 735 dev-group children to `depends`
        // so the parent → dev-group edges land in the graph. Dedup
        // against the primary-deps set already collected above so
        // Runtime-classified names don't double up in `depends`.
        if include_dev {
            if let Some(dev_table) = tbl.get("dev-dependencies").and_then(|v| v.as_table()) {
                let primary_set: std::collections::HashSet<String> =
                    depends.iter().cloned().collect();
                let mut added: std::collections::HashSet<String> =
                    std::collections::HashSet::new();
                for (_group_name, arr) in dev_table {
                    if let Some(deps_arr) = arr.as_array() {
                        for dep in deps_arr {
                            if let Some(to) = target(dep) {
                                if primary_set.contains(&to) {
                                    continue;
                                }
                                if added.insert(to.clone()) {
                                    depends.push(to);
                                }
                            }
                        }
                    }
                }
            }
        }


        // Milestone 674: parse the `source = { ... }` inline table
        // into a UvSourceShape. Drives per-variant PURL selection
        // + variant-specific annotations. Registry / Editable /
        // Virtual / Unknown all emit as `pkg:pypi/*` (preserves
        // m106 workspace-mode backward-compat); Git / Path / Url
        // emit as `pkg:generic/*` per m674 FR-005 through FR-007.
        // The pyproject reader's identity for a dynamic version (milestone
        // 068), so the two entries for one project merge.
        let version = if project_without_version { DYNAMIC_VERSION_PLACEHOLDER } else { version };
        let purl_str = entry_purl_str(name, version, source_tbl, source_path);
        let Ok(purl) = Purl::new(&purl_str) else {
            // Spec 2005 (#2156): the document says so.
            waybill_catalog::catalog::losses::unnamed(waybill_catalog::walk_registry::ReaderId::PIP, &format!("{name} {version}"), std::path::Path::new(source_path));
            tracing::warn!(
                target: "waybill::scan_fs::package_db::pip::uv_lock",
                package = %name,
                version = %version,
                "uv.lock entry produced invalid PURL; skipping"
            );
            continue;
        };

        let mut extra: std::collections::BTreeMap<String, serde_json::Value> =
            Default::default();

        // Milestone 674 (C157): every uv.lock-emitted component
        // carries a `waybill:python-lockfile-format=uv` annotation
        // for downstream format-provenance visibility.
        extra.insert(
            "waybill:python-lockfile-format".to_string(),
            serde_json::Value::String("uv".to_string()),
        );

        // Milestone 674: per-variant annotations for non-registry
        // sources + non-default registry URLs.
        // Spec 1640 (#1647, D5, D6): a declared index or source URL loses
        // its userinfo before it is compared or recorded.
        let declared = |u: &str| waybill_catalog::identifiers::sanitize::sanitize_declared_url(u, source_path).into_owned();
        let source_kind: Option<String> = match &source_shape {
            UvSourceShape::Registry { url } => {
                let url = declared(url);
                if url != DEFAULT_PYPI_REGISTRY {
                    extra.insert(
                        "waybill:pypi-source-url".to_string(),
                        serde_json::Value::String(url.to_string()),
                    );
                }
                // #800: the artifact URL `uv` resolved, carried to the
                // emitter for the native `distribution` external
                // reference. Registry-sourced entries only -- the Git /
                // Path / Url shapes emit as `pkg:generic/*` and already
                // carry `waybill:source-url`, and Editable / Virtual
                // entries are the project being scanned rather than a
                // published artifact.
                if let Some(raw) = extract_artifact_url(tbl) {
                    // A private index can embed credentials in the
                    // resolved URL, and an SBOM is a document that gets
                    // shared (spec 1640 S3).
                    let cleaned = waybill_catalog::identifiers::sanitize::sanitize_declared_url(&raw, source_path);
                    extra.insert(
                        ARTIFACT_URL_KEY.to_string(),
                        serde_json::Value::String(cleaned.into_owned()),
                    );
                }
                None
            }
            UvSourceShape::Git { url, rev } => {
                // Milestone 674: waybill:source-url annotation carries
                // the resolved git URL + rev. The `source_type` field
                // below drives the `waybill:source-type` emission via
                // the standard PackageDbEntry serialization (no
                // manual annotation insert here to avoid emit-pipeline
                // collision).
                extra.insert(
                    "waybill:source-url".to_string(),
                    serde_json::Value::String(format!("{}@{}", declared(url), rev)),
                );
                Some("git".to_string())
            }
            UvSourceShape::Path { path } => {
                extra.insert(
                    "waybill:source-url".to_string(),
                    serde_json::Value::String(format!("file://{}", path)),
                );
                Some("local".to_string())
            }
            UvSourceShape::Url { url } => {
                extra.insert(
                    "waybill:source-url".to_string(),
                    serde_json::Value::String(declared(url)),
                );
                Some("url".to_string())
            }
            UvSourceShape::Editable
            | UvSourceShape::Virtual
            | UvSourceShape::Unknown => None,
        };

        if project_without_version {
            extra.insert(
                "waybill:unresolved-reason".to_string(),
                serde_json::Value::String(
                    "dynamic version in pyproject.toml; not resolved from the lock".to_string(),
                ),
            );
        }

        // Component-role annotation for workspace members (per
        // Clarification Q1 of milestone 106).
        if let Some(ws) = &workspace_info {
            if ws.member_names.contains(name) {
                extra.insert(
                    "waybill:component-role".to_string(),
                    serde_json::Value::String("main-module".to_string()),
                );
            }
        }

        // Milestone 674: FR-002 Pants integration — the caller can
        // pre-populate `pants_resolve_name` when this parse is
        // invoked from the Pants FR-002 fallback path. See
        // `pants/mod.rs::read` for the caller-side wiring.
        // (For the standalone-uv path — `read_uv_lock` — this is
        // always None; a helper wrapper `parse_uv_lock_bytes` below
        // exposes the pants-context entry.)

        // Milestone 674: hash extraction from sdist + wheels.
        let hashes = extract_sha256_hashes(tbl);

        out.push(PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl,
            name: name.to_string(),
            version: version.to_string(),
            arch: None,
            source_path: source_path.to_string(),
            depends,
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: source_kind,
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
            extra_annotations: extra,
            binary_role: None,
        });
    }

    // If we detected a workspace, also emit the synthetic
    // workspace-root component with dependsOn edges to each member
    // (per FR-015 + contracts/workspace-emission.md).
    if let Some(ws) = workspace_info {
        let root_pyproject = rootfs.join("pyproject.toml");
        let root_name = workspace_root_name(ws.root_name.as_deref());
        if let Some(mut root_entry) = synthesize_workspace_root(&root_name, &root_pyproject) {
            // Each member, by its exact PURL in this lock. Spec 1541
            // (#1593): the root is `pkg:generic`, and a bare name resolves
            // in the depender's ecosystem, so a pypi member never resolved
            // and the root had no edge (`rocisa` under TheRock's
            // tensilelite). The root project is a member too when the lock
            // lists it, as uv's `[manifest]` records.
            let mut members: Vec<String> = ws.member_names.iter().cloned().collect();
            if let Some(own) = ws.root_name.as_deref() {
                if !members.iter().any(|m| m == own)
                    && only_version.contains_key(&normalize_pypi_name_for_purl(own))
                {
                    members.push(own.to_string());
                }
            }
            members.sort();
            root_entry.depends = members
                .iter()
                .map(|m| {
                    let key = normalize_pypi_name_for_purl(m);
                    only_version
                        .get(&key)
                        .cloned()
                        .flatten()
                        .and_then(|v| purl_of.get(&(key, v)).cloned())
                        .unwrap_or_else(|| m.clone())
                })
                .collect();
            out.push(root_entry);
        }
    }

    // Milestone 183 US3 — apply the shared post-pass. Marks every
    // emitted entry whose name is in `optional_child_names` AND whose
    // `lifecycle_scope.is_none()` (Decision 3 lockfile-precedence
    // guard: since uv.lock is itself a lockfile, entries typically
    // reach the post-pass with `None` and get classified here; the
    // guard is a defense-in-depth pin) with `LifecycleScope::Optional`
    // + the `waybill:optional-derivation = "pip-optional-dependencies"`
    // annotation.
    super::apply_optional_derivation_annotation(&mut out, &optional_child_names);

    // Issue #783 — parallel post-pass for PEP 735 dev-groups. Marks
    // each emitted entry whose name is in `dev_group_of` AND whose
    // `lifecycle_scope.is_none()` with `LifecycleScope::Optional` +
    // `waybill:optional-derivation = "pep-735-dependency-groups:<group>"`.
    // Different derivation string from the optional-deps case above
    // because PEP 735 dev-groups are a distinct concept from PEP 621
    // extras — matches the sibling pyproject handler at pip/mod.rs:1189.
    if !dev_group_of.is_empty() {
        for entry in out.iter_mut() {
            let Some(group_name) = dev_group_of.get(&entry.name) else {
                continue;
            };
            if entry.lifecycle_scope.is_some() {
                // Lockfile-precedence: don't override a
                // pre-classified entry (Runtime / Development /
                // Optional). Includes the m183 US3 post-pass above
                // which classifies as Optional first — in that
                // (very unlikely) case optional-deps derivation wins.
                continue;
            }
            entry.lifecycle_scope =
                Some(waybill_common::resolution::LifecycleScope::Optional);
            entry.extra_annotations.insert(
                "waybill:optional-derivation".to_string(),
                serde_json::Value::String(format!(
                    "pep-735-dependency-groups:{group_name}"
                )),
            );
        }
    }

    out
}

/// Information collected from the root `pyproject.toml`'s
/// `[tool.uv.workspace]` block when present.
struct WorkspaceInfo {
    /// Set of workspace-member project names (the `name` field from
    /// each member's own `pyproject.toml`'s `[project]` table).
    member_names: HashSet<String>,
    /// The root manifest's `name` field, if present. Used to derive
    /// the synthetic workspace-root component's name.
    root_name: Option<String>,
}

/// Detect whether the project at `rootfs` declares a uv workspace.
/// Returns `Some(WorkspaceInfo)` when the root `pyproject.toml` has
/// `[tool.uv.workspace]` with a `members` array. The member names
/// are resolved by reading each member-path's own `pyproject.toml`.
fn detect_workspace(rootfs: &Path) -> Option<WorkspaceInfo> {
    let root_path = rootfs.join("pyproject.toml");
    let text = std::fs::read_to_string(&root_path).ok()?;
    let parsed: toml::Value = toml::from_str(&text).ok()?;

    let workspace_block = parsed
        .get("tool")
        .and_then(|v| v.get("uv"))
        .and_then(|v| v.get("workspace"))?;
    let members_arr = workspace_block.get("members").and_then(|v| v.as_array())?;

    let mut member_names: HashSet<String> = HashSet::new();
    for m in members_arr {
        let Some(rel) = m.as_str() else { continue };
        let member_pyproject = rootfs.join(rel).join("pyproject.toml");
        let member_text = match std::fs::read_to_string(&member_pyproject) {
            Ok(s) => s,
            Err(e) => {
                // Spec 2005 (#2156): the document says so.
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PIP, &member_pyproject);
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::pip::uv_lock",
                    member = %rel,
                    path = %member_pyproject.display(),
                    error = %e,
                    "uv workspace member's pyproject.toml unreadable; skipping member"
                );
                continue;
            }
        };
        let member_parsed: toml::Value = match toml::from_str(&member_text) {
            Ok(v) => v,
            Err(e) => {
                // Spec 2005 (#2156): the document says so.
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PIP, &member_pyproject);
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::pip::uv_lock",
                    member = %rel,
                    error = %e,
                    "uv workspace member's pyproject.toml malformed; skipping member"
                );
                continue;
            }
        };
        if let Some(name) = member_parsed
            .get("project")
            .and_then(|p| p.get("name"))
            .and_then(|n| n.as_str())
        {
            member_names.insert(name.trim().to_string());
        }
    }

    let root_name = parsed
        .get("project")
        .and_then(|p| p.get("name"))
        .and_then(|n| n.as_str())
        .map(|s| s.to_string());

    Some(WorkspaceInfo {
        member_names,
        root_name,
    })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::fs;

    fn write(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
    }

    // ── #800: the artifact URL uv.lock already recorded ────────

    /// Build a one-package lockfile and return its artifact-URL
    /// annotation, if any. Package names are synthetic
    /// (`waybill-fixture-*`) so the fixture never names a real
    /// coordinate an advisory scan would flag.
    fn artifact_url(pkg_body: &str) -> Option<String> {
        let src = format!(
            "version = 1\nrequires-python = \">=3.11\"\n\n\
             [[package]]\nname = \"waybill-fixture-pkg\"\nversion = \"1.2.3\"\n{pkg_body}"
        );
        let parsed: toml::Value = toml::from_str(&src).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let entries = parse_uv_lock(&parsed, "/tmp/uv.lock", tmp.path());
        let e = entries
            .iter()
            .find(|e| e.name == "waybill-fixture-pkg")
            .expect("fixture package must emit");
        e.extra_annotations
            .get(ARTIFACT_URL_KEY)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    }

    #[test]
    fn m800_sdist_url_is_carried_verbatim() {
        let got = artifact_url(
            "source = { registry = \"https://pypi.org/simple\" }\n\
             sdist = { url = \"https://files.pythonhosted.org/packages/ab/cd/waybill_fixture_pkg-1.2.3.tar.gz\", hash = \"sha256:aa\" }\n",
        );
        assert_eq!(
            got.as_deref(),
            Some("https://files.pythonhosted.org/packages/ab/cd/waybill_fixture_pkg-1.2.3.tar.gz"),
            "the sdist URL must be carried exactly as recorded, not rebuilt"
        );
    }

    #[test]
    fn m800_sdist_wins_over_wheels() {
        let got = artifact_url(
            "source = { registry = \"https://pypi.org/simple\" }\n\
             sdist = { url = \"https://files.pythonhosted.org/packages/ab/cd/pkg-1.2.3.tar.gz\", hash = \"sha256:aa\" }\n\
             wheels = [\n\
               { url = \"https://files.pythonhosted.org/packages/ef/01/pkg-1.2.3-py3-none-any.whl\", hash = \"sha256:bb\" },\n\
             ]\n",
        );
        assert!(
            got.as_deref().unwrap().ends_with(".tar.gz"),
            "source distribution is the unambiguous artifact; got {got:?}"
        );
    }

    #[test]
    fn m800_single_wheel_is_emitted_when_there_is_no_sdist() {
        // 9 of Airflow's 15 sdist-less packages look like this, and
        // every one was `py3-none-any` -- one wheel means there is no
        // platform to choose, so the URL is exact.
        let got = artifact_url(
            "source = { registry = \"https://pypi.org/simple\" }\n\
             wheels = [\n\
               { url = \"https://files.pythonhosted.org/packages/ef/01/pkg-1.2.3-py3-none-any.whl\", hash = \"sha256:bb\" },\n\
             ]\n",
        );
        assert_eq!(
            got.as_deref(),
            Some("https://files.pythonhosted.org/packages/ef/01/pkg-1.2.3-py3-none-any.whl")
        );
    }

    #[test]
    fn m800_many_wheels_emit_nothing_rather_than_pick_a_platform() {
        // The case that decides whether this feature is honest. Six of
        // Airflow's sdist-less packages publish 2-55 platform wheels;
        // naming one would assert a platform the scan has no basis to
        // assert -- a `win32` wheel on a Linux scan reads as fact.
        let got = artifact_url(
            "source = { registry = \"https://pypi.org/simple\" }\n\
             wheels = [\n\
               { url = \"https://files.pythonhosted.org/packages/ef/01/pkg-1.2.3-cp311-cp311-win32.whl\", hash = \"sha256:bb\" },\n\
               { url = \"https://files.pythonhosted.org/packages/ef/02/pkg-1.2.3-cp311-cp311-manylinux_2_17_x86_64.whl\", hash = \"sha256:cc\" },\n\
             ]\n",
        );
        assert_eq!(got, None, "a platform choice must be declined, not guessed");
    }

    #[test]
    fn m800_editable_entries_get_no_artifact_url() {
        // An editable entry is the project being scanned, not something
        // published. It stays `pkg:pypi/*` for m106 compatibility, so
        // the guard has to be the recorded URL's absence rather than
        // the PURL type.
        let got = artifact_url("source = { editable = \".\" }\n");
        assert_eq!(got, None);
    }

    #[test]
    fn m800_private_index_credentials_are_stripped() {
        // An SBOM is a document that gets shared, and a private index
        // can put userinfo in the resolved URL.
        let got = artifact_url(
            "source = { registry = \"https://idx.invalid/simple\" }\n\
             sdist = { url = \"https://user:secret@idx.invalid/packages/pkg-1.2.3.tar.gz\", hash = \"sha256:aa\" }\n",
        )
        .expect("a private-index URL is still a real artifact URL");
        assert!(!got.contains("secret"), "password survived: {got}");
        assert!(!got.contains("user:"), "username survived: {got}");
        assert!(got.contains("idx.invalid"), "host must survive: {got}");
    }

    #[test]
    fn emits_basic_pypi_components() {
        let src = r#"
version = 1
requires-python = ">=3.11"

[[package]]
name = "httpx"
version = "0.27.2"
source = { registry = "https://pypi.org/simple" }

[[package]]
name = "pydantic"
version = "2.9.2"
source = { registry = "https://pypi.org/simple" }
"#;
        let parsed: toml::Value = toml::from_str(src).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let entries = parse_uv_lock(&parsed, "/tmp/uv.lock", tmp.path());
        assert_eq!(entries.len(), 2, "got: {entries:?}");
        let httpx = entries.iter().find(|e| e.name == "httpx").unwrap();
        assert_eq!(httpx.purl.as_str(), "pkg:pypi/httpx@0.27.2");
        let pydantic = entries.iter().find(|e| e.name == "pydantic").unwrap();
        assert_eq!(pydantic.purl.as_str(), "pkg:pypi/pydantic@2.9.2");
    }

    #[test]
    fn emits_dependency_edges() {
        let src = r#"
version = 1

[[package]]
name = "httpx"
version = "0.27.2"
source = { registry = "https://pypi.org/simple" }
dependencies = [
    { name = "anyio" },
    { name = "certifi" },
]

[[package]]
name = "anyio"
version = "4.4.0"
source = { registry = "https://pypi.org/simple" }

[[package]]
name = "certifi"
version = "2024.8.30"
source = { registry = "https://pypi.org/simple" }
"#;
        let parsed: toml::Value = toml::from_str(src).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let entries = parse_uv_lock(&parsed, "/tmp/uv.lock", tmp.path());
        assert_eq!(entries.len(), 3);
        let httpx = entries.iter().find(|e| e.name == "httpx").unwrap();
        assert_eq!(httpx.depends, vec!["pkg:pypi/anyio@4.4.0".to_string(), "pkg:pypi/certifi@2024.8.30".to_string()]);
    }

    #[test]
    fn warns_on_source_only_entry() {
        // Entry with no name+version → skipped, no panic, no entry in output.
        let src = r#"
version = 1

[[package]]
name = "good-package"
version = "1.0.0"
source = { registry = "https://pypi.org/simple" }

[[package]]
name = "bad-no-version"
source = { registry = "https://pypi.org/simple" }
"#;
        let parsed: toml::Value = toml::from_str(src).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let entries = parse_uv_lock(&parsed, "/tmp/uv.lock", tmp.path());
        assert_eq!(entries.len(), 1, "got: {entries:?}");
        assert_eq!(entries[0].name, "good-package");
    }

    #[test]
    fn emits_workspace_root_and_members() {
        // Synthetic uv workspace: root pyproject declares members
        // apps/web and libs/shared; each member has its own pyproject
        // with a [project] name field; uv.lock has [[package]] entries
        // for each member + their deps.
        let tmp = tempfile::tempdir().unwrap();
        let rootfs = tmp.path();
        write(
            &rootfs.join("pyproject.toml"),
            r#"
[project]
name = "my-monorepo"

[tool.uv.workspace]
members = ["apps/web", "libs/shared"]
"#,
        );
        write(
            &rootfs.join("apps/web/pyproject.toml"),
            r#"
[project]
name = "web"
"#,
        );
        write(
            &rootfs.join("libs/shared/pyproject.toml"),
            r#"
[project]
name = "shared"
"#,
        );
        let lockfile_src = r#"
version = 1

[[package]]
name = "web"
version = "0.1.0"
source = { editable = "apps/web" }
dependencies = [
    { name = "shared" },
]

[[package]]
name = "shared"
version = "0.1.0"
source = { editable = "libs/shared" }

[[package]]
name = "httpx"
version = "0.27.2"
source = { registry = "https://pypi.org/simple" }
"#;
        let parsed: toml::Value = toml::from_str(lockfile_src).unwrap();
        let entries = parse_uv_lock(&parsed, "/tmp/uv.lock", rootfs);

        // Expect: 2 workspace-member components + 1 PyPI component + 1
        // synthetic workspace-root = 4 total.
        assert_eq!(entries.len(), 4, "got: {entries:?}");

        // Workspace members carry component-role: main-module.
        let web = entries.iter().find(|e| e.name == "web").unwrap();
        assert_eq!(
            web.extra_annotations
                .get("waybill:component-role")
                .and_then(|v| v.as_str()),
            Some("main-module"),
        );
        let shared = entries.iter().find(|e| e.name == "shared").unwrap();
        assert_eq!(
            shared
                .extra_annotations
                .get("waybill:component-role")
                .and_then(|v| v.as_str()),
            Some("main-module"),
        );

        // External PyPI dep does NOT carry component-role.
        let httpx = entries.iter().find(|e| e.name == "httpx").unwrap();
        assert!(!httpx.extra_annotations.contains_key("waybill:component-role"));

        // Synthetic workspace-root component is present.
        let ws_root = entries
            .iter()
            .find(|e| e.purl.as_str() == "pkg:generic/my-monorepo")
            .expect("workspace-root component must be emitted");
        assert_eq!(
            ws_root
                .extra_annotations
                .get("waybill:component-role")
                .and_then(|v| v.as_str()),
            Some("workspace-root"),
        );
        // Workspace-root depends on each member, by its PURL in this lock
        // (spec 1541). The root manifest's own name is not in this lock, so
        // it is not a member.
        let mut depends_sorted = ws_root.depends.clone();
        depends_sorted.sort();
        assert_eq!(
            depends_sorted,
            vec!["pkg:pypi/shared@0.1.0".to_string(), "pkg:pypi/web@0.1.0".to_string()]
        );

        // Intra-workspace edge: web depends on shared.
        assert_eq!(web.depends, vec!["pkg:pypi/shared@0.1.0".to_string()]);
    }

    #[test]
    fn emits_intra_workspace_edge_only_when_declared() {
        // Independent workspace members (no inter-dep declared) MUST
        // NOT have edges between them. This is the "foo and bar with
        // no dependency" requirement from Clarification Q1.
        let tmp = tempfile::tempdir().unwrap();
        let rootfs = tmp.path();
        write(
            &rootfs.join("pyproject.toml"),
            r#"
[project]
name = "tools"

[tool.uv.workspace]
members = ["foo", "bar"]
"#,
        );
        write(&rootfs.join("foo/pyproject.toml"), r#"
[project]
name = "foo"
"#);
        write(&rootfs.join("bar/pyproject.toml"), r#"
[project]
name = "bar"
"#);
        let lockfile_src = r#"
version = 1

[[package]]
name = "foo"
version = "0.1.0"
source = { editable = "foo" }

[[package]]
name = "bar"
version = "0.1.0"
source = { editable = "bar" }
"#;
        let parsed: toml::Value = toml::from_str(lockfile_src).unwrap();
        let entries = parse_uv_lock(&parsed, "/tmp/uv.lock", rootfs);
        let foo = entries.iter().find(|e| e.name == "foo").unwrap();
        let bar = entries.iter().find(|e| e.name == "bar").unwrap();
        assert!(
            !foo.depends.iter().any(|d| d == "bar" || d.starts_with("pkg:pypi/bar@")),
            "foo MUST NOT depend on bar (no declared edge); got: {:?}",
            foo.depends,
        );
        assert!(
            !bar.depends.iter().any(|d| d == "foo" || d.starts_with("pkg:pypi/foo@")),
            "bar MUST NOT depend on foo (no declared edge); got: {:?}",
            bar.depends,
        );
    }

    // ── Milestone 183 US3 — uv.lock optional-dependencies classification ──

    #[test]
    fn optional_dependencies_sub_table_classifies() {
        // A `[package.optional-dependencies].dev = [{ name = "pytest" }]`
        // sub-table must cause the pytest [[package]] entry (also
        // present as a top-level [[package]] block) to classify as
        // Optional + carry the derivation annotation.
        let src = r#"
version = 1
requires-python = ">=3.11"

[[package]]
name = "my-app"
version = "0.1.0"
source = { virtual = "." }

[package.optional-dependencies]
dev = [{ name = "pytest" }]

[[package]]
name = "pytest"
version = "7.4.0"
source = { registry = "https://pypi.org/simple" }
"#;
        let parsed: toml::Value = toml::from_str(src).unwrap();
        let out = parse_uv_lock(&parsed, "/uv.lock", Path::new("/tmp/nonexistent"));
        let pytest = out
            .iter()
            .find(|e| e.name == "pytest")
            .expect("pytest emitted");
        assert_eq!(
            pytest.lifecycle_scope,
            Some(waybill_common::resolution::LifecycleScope::Optional)
        );
        assert_eq!(
            pytest.extra_annotations.get("waybill:optional-derivation"),
            Some(&serde_json::Value::String("pip-optional-dependencies".to_string()))
        );

        // Regression pin: my-app itself stays unclassified (main-module
        // shape). Not classified by the post-pass because its name
        // isn't in `optional_child_names`.
        let my_app = out
            .iter()
            .find(|e| e.name == "my-app")
            .expect("my-app emitted");
        assert!(!my_app
            .extra_annotations
            .contains_key("waybill:optional-derivation"));
    }

    #[test]
    fn uv_lock_diamond_shape_runtime_wins() {
        // FR-005: pytest in BOTH the primary `dependencies` array AND
        // an `optional-dependencies.<extra>` array of the same package
        // — Runtime wins, no derivation annotation.
        let src = r#"
version = 1

[[package]]
name = "my-app"
version = "0.1.0"
source = { virtual = "." }
dependencies = [{ name = "pytest" }]

[package.optional-dependencies]
test = [{ name = "pytest" }]

[[package]]
name = "pytest"
version = "7.4.0"
source = { registry = "https://pypi.org/simple" }
"#;
        let parsed: toml::Value = toml::from_str(src).unwrap();
        let out = parse_uv_lock(&parsed, "/uv.lock", Path::new("/tmp/nonexistent"));
        let pytest = out
            .iter()
            .find(|e| e.name == "pytest")
            .expect("pytest emitted");
        assert!(
            pytest.lifecycle_scope
                != Some(waybill_common::resolution::LifecycleScope::Optional),
            "diamond-shape violated: pytest classified as Optional"
        );
        assert!(!pytest
            .extra_annotations
            .contains_key("waybill:optional-derivation"));
    }

    // ── Issue #783 — [package.dev-dependencies] handling ──────────────

    /// The reproducer from the issue: `demo-app` (root) has a PEP 735
    /// `dev` group containing `datamodel-code-generator`. Pre-#783 the
    /// edge `demo-app → datamodel-code-generator` was missing entirely.
    /// Post-#783 the edge is present AND the child is classified as
    /// Optional with the correct `pep-735-dependency-groups:dev`
    /// derivation.
    #[test]
    fn dev_dependencies_produce_edges_and_scope_issue_783() {
        let src = r#"
version = 1
requires-python = ">=3.9"

[[package]]
name = "demo-app"
version = "0.1.0"
source = { editable = "." }
dependencies = [{ name = "certifi" }]

[package.dev-dependencies]
dev = [{ name = "datamodel-code-generator" }]

[[package]]
name = "certifi"
version = "2025.1.31"
source = { registry = "https://pypi.org/simple" }

[[package]]
name = "datamodel-code-generator"
version = "0.31.2"
source = { registry = "https://pypi.org/simple" }
"#;
        let parsed: toml::Value = toml::from_str(src).unwrap();
        let entries =
            parse_uv_lock(&parsed, "/tmp/uv.lock", Path::new("/tmp/nonexistent"));
        let demo = entries
            .iter()
            .find(|e| e.name == "demo-app")
            .expect("demo-app emitted");
        assert!(
            demo.depends.contains(&"pkg:pypi/certifi@2025.1.31".to_string()),
            "runtime edge missing: {:?}",
            demo.depends,
        );
        assert!(
            demo.depends.contains(&"pkg:pypi/datamodel-code-generator@0.31.2".to_string()),
            "issue #783: dev-group edge missing on demo-app: {:?}",
            demo.depends,
        );
        let dcg = entries
            .iter()
            .find(|e| e.name == "datamodel-code-generator")
            .expect("datamodel-code-generator emitted");
        assert_eq!(
            dcg.lifecycle_scope,
            Some(waybill_common::resolution::LifecycleScope::Optional),
            "dev-group child must be classified as Optional",
        );
        assert_eq!(
            dcg.extra_annotations.get("waybill:optional-derivation"),
            Some(&serde_json::Value::String(
                "pep-735-dependency-groups:dev".to_string()
            )),
            "dev-group child must carry the PEP 735 derivation string",
        );
    }

    /// `include_dev = false` must drop dev-group edges AND leave the
    /// child unclassified (i.e., byte-identical to pre-#783 output).
    /// Regression guard for `WAYBILL_INCLUDE_DEV=0` operators.
    #[test]
    fn dev_dependencies_dropped_when_include_dev_false() {
        let src = r#"
version = 1

[[package]]
name = "demo-app"
version = "0.1.0"
source = { editable = "." }
dependencies = [{ name = "certifi" }]

[package.dev-dependencies]
dev = [{ name = "datamodel-code-generator" }]

[[package]]
name = "certifi"
version = "2025.1.31"
source = { registry = "https://pypi.org/simple" }

[[package]]
name = "datamodel-code-generator"
version = "0.31.2"
source = { registry = "https://pypi.org/simple" }
"#;
        let parsed: toml::Value = toml::from_str(src).unwrap();
        let entries = parse_uv_lock_with_flags(
            &parsed,
            "/tmp/uv.lock",
            Path::new("/tmp/nonexistent"),
            /* include_dev = */ false,
        );
        let demo = entries.iter().find(|e| e.name == "demo-app").unwrap();
        assert!(
            !demo.depends.iter().any(|d| d == "datamodel-code-generator" || d.starts_with("pkg:pypi/datamodel-code-generator@")),
            "include_dev=false must not add dev-group edges, got: {:?}",
            demo.depends,
        );
        let dcg = entries
            .iter()
            .find(|e| e.name == "datamodel-code-generator")
            .expect("component still emitted (lockfile-declared)");
        assert!(
            dcg.lifecycle_scope.is_none(),
            "include_dev=false must leave scope unset, got: {:?}",
            dcg.lifecycle_scope,
        );
        assert!(
            !dcg.extra_annotations.contains_key("waybill:optional-derivation"),
            "include_dev=false must not attach derivation annotation",
        );
    }

    /// Diamond-shape (mirrors the m183 US3 optional-deps guard at
    /// `uv_lock_diamond_shape_runtime_wins`): a name in BOTH the
    /// primary `dependencies` array AND a `[package.dev-dependencies]`
    /// group MUST keep Runtime scope — no derivation annotation, no
    /// duplicate edge.
    #[test]
    fn dev_dependencies_diamond_shape_runtime_wins() {
        let src = r#"
version = 1

[[package]]
name = "demo-app"
version = "0.1.0"
source = { editable = "." }
dependencies = [{ name = "pytest" }]

[package.dev-dependencies]
dev = [{ name = "pytest" }]

[[package]]
name = "pytest"
version = "7.4.0"
source = { registry = "https://pypi.org/simple" }
"#;
        let parsed: toml::Value = toml::from_str(src).unwrap();
        let entries =
            parse_uv_lock(&parsed, "/tmp/uv.lock", Path::new("/tmp/nonexistent"));
        let demo = entries.iter().find(|e| e.name == "demo-app").unwrap();
        assert_eq!(
            demo.depends.iter().filter(|d| *d == "pkg:pypi/pytest@7.4.0").count(),
            1,
            "duplicate pytest edge on demo-app: {:?}",
            demo.depends,
        );
        let pytest = entries.iter().find(|e| e.name == "pytest").unwrap();
        assert!(
            pytest.lifecycle_scope.is_none(),
            "diamond-shape violated: pytest lost Runtime scope, got: {:?}",
            pytest.lifecycle_scope,
        );
        assert!(
            !pytest
                .extra_annotations
                .contains_key("waybill:optional-derivation"),
            "diamond-shape violated: pytest picked up derivation annotation",
        );
    }

    /// Multiple dev-groups (`dev`, `docs`) — each child carries its
    /// own group name in the derivation annotation.
    #[test]
    fn dev_dependencies_multiple_groups_labelled_correctly() {
        let src = r#"
version = 1

[[package]]
name = "demo-app"
version = "0.1.0"
source = { editable = "." }

[package.dev-dependencies]
dev = [{ name = "pytest" }]
docs = [{ name = "mkdocs" }]

[[package]]
name = "pytest"
version = "7.4.0"
source = { registry = "https://pypi.org/simple" }

[[package]]
name = "mkdocs"
version = "1.6.0"
source = { registry = "https://pypi.org/simple" }
"#;
        let parsed: toml::Value = toml::from_str(src).unwrap();
        let entries =
            parse_uv_lock(&parsed, "/tmp/uv.lock", Path::new("/tmp/nonexistent"));
        let pytest = entries.iter().find(|e| e.name == "pytest").unwrap();
        assert_eq!(
            pytest.extra_annotations.get("waybill:optional-derivation"),
            Some(&serde_json::Value::String(
                "pep-735-dependency-groups:dev".to_string()
            )),
        );
        let mkdocs = entries.iter().find(|e| e.name == "mkdocs").unwrap();
        assert_eq!(
            mkdocs.extra_annotations.get("waybill:optional-derivation"),
            Some(&serde_json::Value::String(
                "pep-735-dependency-groups:docs".to_string()
            )),
        );
    }

    #[test]
    fn uv_lock_optional_absent_stays_none() {
        // Regression pin: no `[package.optional-dependencies]` sub-table
        // anywhere → no classification, no annotation. Pre-m183 behavior
        // preserved for byte-identity per SC-005.
        let src = r#"
version = 1

[[package]]
name = "my-app"
version = "0.1.0"
source = { virtual = "." }
dependencies = [{ name = "httpx" }]

[[package]]
name = "httpx"
version = "0.27.2"
source = { registry = "https://pypi.org/simple" }
"#;
        let parsed: toml::Value = toml::from_str(src).unwrap();
        let out = parse_uv_lock(&parsed, "/uv.lock", Path::new("/tmp/nonexistent"));
        for entry in &out {
            assert!(
                !entry
                    .extra_annotations
                    .contains_key("waybill:optional-derivation"),
                "unexpected derivation annotation on {}: {:?}",
                entry.name,
                entry.extra_annotations
            );
            // Also: lifecycle_scope stays None (pre-m183 behavior for
            // uv.lock's Tier-2 emission).
            assert!(
                entry.lifecycle_scope.is_none(),
                "unexpected lifecycle_scope on {}: {:?}",
                entry.name,
                entry.lifecycle_scope
            );
        }
    }

    /// #1163 — a `[package.optional-dependencies]` child is a dependency
    /// when something in the lock requests that extra, and then it is
    /// not classified optional. An unrequested extra's child stays an
    /// optional component with no edge (m183).
    #[test]
    fn requested_extra_children_are_dependencies() {
        let tmp = tempfile::tempdir().unwrap();
        let src = r#"
version = 1

[[package]]
name = "app"
version = "0.1.0"
source = { editable = "." }
dependencies = [{ name = "requests", extra = ["socks"] }]

[[package]]
name = "requests"
version = "2.31.0"
source = { registry = "https://pypi.org/simple" }
dependencies = [{ name = "certifi" }]

[package.optional-dependencies]
socks = [{ name = "pysocks" }]
use-chardet-on-py3 = [{ name = "chardet" }]

[[package]]
name = "certifi"
version = "2024.2.2"
source = { registry = "https://pypi.org/simple" }

[[package]]
name = "pysocks"
version = "1.7.1"
source = { registry = "https://pypi.org/simple" }

[[package]]
name = "chardet"
version = "5.2.0"
source = { registry = "https://pypi.org/simple" }
"#;
        let parsed: toml::Value = toml::from_str(src).unwrap();
        let entries = parse_uv_lock(&parsed, "/tmp/uv.lock", tmp.path());
        let get = |n: &str| entries.iter().find(|e| e.name == n).unwrap();
        assert_eq!(get("requests").depends, vec!["pkg:pypi/certifi@2024.2.2".to_string(), "pkg:pypi/pysocks@1.7.1".to_string()]);
        let optional = |n: &str| get(n).extra_annotations.contains_key("waybill:optional-derivation");
        assert!(!optional("pysocks"), "an active extra's child is installed, not optional");
        assert!(optional("chardet"), "an unrequested extra's child stays optional");
    }

    // ── Spec 1541 (#1593), research R4 ─────────────────────────────────

    fn s1541_parse(src: &str) -> Vec<PackageDbEntry> {
        let tmp = tempfile::tempdir().unwrap();
        let parsed: toml::Value = toml::from_str(src).unwrap();
        parse_uv_lock(&parsed, "/tmp/uv.lock", tmp.path())
    }

    /// The project's entry with a dynamic version is emitted versionless,
    /// says why, and keeps its edges.
    #[test]
    fn s1541_a_versionless_editable_project_is_emitted() {
        let entries = s1541_parse(
            r#"
version = 1

[[package]]
name = "proj"
source = { editable = "." }
dependencies = [{ name = "dep" }]

[[package]]
name = "dep"
version = "1.0.0"
source = { registry = "https://pypi.org/simple" }

[[package]]
name = "gitonly"
source = { git = "https://example.invalid/x.git#abc" }
"#,
        );
        let proj = entries.iter().find(|e| e.name == "proj").expect("emitted");
        assert_eq!(proj.purl.as_str(), "pkg:pypi/proj@0.0.0-unknown");
        assert_eq!(proj.depends, vec!["pkg:pypi/dep@1.0.0".to_string()]);
        assert!(proj.extra_annotations.contains_key("waybill:unresolved-reason"));
        assert!(
            !entries.iter().any(|e| e.name == "gitonly"),
            "a versionless entry that is not the project is still skipped"
        );
    }

    /// A dependency pinned to one of several versions targets that version's
    /// PURL; a bare name stays a name.
    #[test]
    fn s1541_a_forked_dependency_targets_each_version() {
        let entries = s1541_parse(
            r#"
version = 1

[[package]]
name = "proj"
version = "0.1.0"
source = { editable = "." }
dependencies = [
    { name = "numpy", version = "1.0.0", source = { registry = "https://pypi.org/simple" }, marker = "python_full_version < '3.11'" },
    { name = "numpy", version = "2.0.0", source = { registry = "https://pypi.org/simple" }, marker = "python_full_version >= '3.11'" },
    { name = "six" },
]

[[package]]
name = "numpy"
version = "1.0.0"
source = { registry = "https://pypi.org/simple" }

[[package]]
name = "numpy"
version = "2.0.0"
source = { registry = "https://pypi.org/simple" }

[[package]]
name = "six"
version = "1.16.0"
source = { registry = "https://pypi.org/simple" }
"#,
        );
        let proj = entries.iter().find(|e| e.name == "proj").unwrap();
        assert_eq!(
            proj.depends,
            vec![
                "pkg:pypi/numpy@1.0.0".to_string(),
                "pkg:pypi/numpy@2.0.0".to_string(),
                "pkg:pypi/six@1.16.0".to_string()
            ],
            "a name the lock lists once resolves inside the lock"
        );
    }

    /// The project's own unrequested extra gets an optional edge; the child
    /// stays optional.
    #[test]
    fn s1541_the_projects_unrequested_extra_is_an_optional_edge() {
        let entries = s1541_parse(
            r#"
version = 1

[[package]]
name = "proj"
version = "0.1.0"
source = { editable = "." }

[package.optional-dependencies]
cu12 = [{ name = "cuda-bindings" }, { name = "not-in-lock" }]

[[package]]
name = "cuda-bindings"
version = "12.0.0"
source = { registry = "https://pypi.org/simple" }
"#,
        );
        let proj = entries.iter().find(|e| e.name == "proj").unwrap();
        assert_eq!(proj.depends, vec!["pkg:pypi/cuda-bindings@12.0.0".to_string()], "only children in the lock");
        let child = entries.iter().find(|e| e.name == "cuda-bindings").unwrap();
        assert_eq!(child.lifecycle_scope, Some(waybill_common::resolution::LifecycleScope::Optional));
    }

    /// TheRock's `nccl4py[cu13]` shape: the project's own extra requests a
    /// dependency's extra. That extra's child gets an edge, scoped optional,
    /// because only an optional extra reaches it.
    #[test]
    fn s1541_an_extra_requested_by_the_projects_extra_is_optional() {
        let entries = s1541_parse(
            r#"
version = 1

[[package]]
name = "proj"
version = "0.1.0"
source = { editable = "." }

[package.optional-dependencies]
cu13 = [{ name = "dsl", extra = ["cu13"] }]

[[package]]
name = "dsl"
version = "4.7.0"
source = { registry = "https://pypi.org/simple" }

[package.optional-dependencies]
cu13 = [{ name = "dsl-libs-cu13" }]

[[package]]
name = "dsl-libs-cu13"
version = "4.7.0"
source = { registry = "https://pypi.org/simple" }
"#,
        );
        let dsl = entries.iter().find(|e| e.name == "dsl").unwrap();
        assert_eq!(dsl.depends, vec!["pkg:pypi/dsl-libs-cu13@4.7.0".to_string()]);
        let libs = entries.iter().find(|e| e.name == "dsl-libs-cu13").unwrap();
        assert_eq!(libs.lifecycle_scope, Some(waybill_common::resolution::LifecycleScope::Optional));
    }

    /// TheRock's tensilelite: the root pyproject is itself a member (uv's
    /// `[manifest]` lists it) and declares one more workspace member. The
    /// synthesized `pkg:generic` root reaches both by PURL; a bare pypi name
    /// resolved in the `generic` ecosystem and never matched.
    #[test]
    fn s1541_a_workspace_root_reaches_its_members_and_its_own_project() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("pyproject.toml"),
            "[project]\nname = \"tensile\"\nversion = \"5.0.0\"\n\n[tool.uv.workspace]\nmembers = [\"rocisa\"]\n",
        )
        .unwrap();
        std::fs::create_dir_all(tmp.path().join("rocisa")).unwrap();
        std::fs::write(
            tmp.path().join("rocisa/pyproject.toml"),
            "[project]\nname = \"rocisa\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        let src = r#"
version = 1

[manifest]
members = ["rocisa", "tensile"]

[[package]]
name = "rocisa"
version = "0.1.0"
source = { editable = "rocisa" }

[[package]]
name = "tensile"
version = "5.0.0"
source = { editable = "." }
"#;
        let parsed: toml::Value = toml::from_str(src).unwrap();
        let entries = parse_uv_lock(&parsed, "/tmp/uv.lock", tmp.path());
        let root = entries
            .iter()
            .find(|e| e.purl.as_str().starts_with("pkg:generic/"))
            .expect("workspace root");
        assert_eq!(
            root.depends,
            vec!["pkg:pypi/rocisa@0.1.0".to_string(), "pkg:pypi/tensile@5.0.0".to_string()]
        );
    }
}
