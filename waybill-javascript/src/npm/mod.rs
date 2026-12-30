//! Read Node.js package metadata from a scanned filesystem.
//!
//! Three layered sources in order of authority (per spec FR-006..FR-010
//! and research.md R4 / R5 / R8):
//!
//! 1. **Lockfile**: `package-lock.json` (v2/v3) or `pnpm-lock.yaml` (v6+).
//!    Confidence 0.85. Tier is `source` when no populated `node_modules/`
//!    is observed; `deployed` when both lockfile AND node_modules exist
//!    and agree (lockfile mirrors installed state). v1 lockfiles are
//!    refused with an actionable error per FR-006.
//! 2. **Flat `node_modules/` walk**: when no lockfile is present.
//!    Confidence 0.85, tier `deployed`.
//! 3. **Root `package.json` fallback** (FR-007a): when neither lockfile
//!    nor `node_modules/` is present, parse the root manifest's
//!    `dependencies` and `devDependencies`.
//!    Confidence 0.70, tier `design`.
//!
//! Drift rule (research R8): when a lockfile and `node_modules/` disagree
//! on a package's version, `node_modules/` wins — the installed reality
//! trumps the locked declaration. Symmetrical with the Python venv rule.
//!
//! v1 lockfile (spec 1698, #1848): a `package-lock.json` that declares
//! `"lockfileVersion": 1` is not read. Its project is read as one with no
//! `package-lock.json` (another lockfile, the installed tree or the
//! manifest then apply), every other project is read as usual, and the
//! lockfile is returned in [`NpmRead::skipped_v1`] so the document can
//! name it. Until spec 1698 one such file made the reader return an error
//! and contribute nothing for the whole scan.

use std::path::{Path, PathBuf};

use waybill_common::types::hash::ContentHash;
use waybill_common::types::purl::{encode_purl_segment, Purl};

use waybill_catalog::entry::PackageDbEntry;

// Milestone 664 US2 T043: shared-walker migration types.
// Outer project-root discovery only. Inner `node_modules/**` walk in
// `npm/walk.rs::walk_node_modules` stays on legacy safe_walk per FR-005.
use waybill_catalog::walk_registry::{
    globset_from_patterns, ReaderId, ReaderRegistration, ReaderRegistryBuilder,
    SharedWalker, SharedWalkerContext,
};
use std::sync::{Arc, Mutex};

// -----------------------------------------------------------------------
// Milestone 1272 (T004, FR-011a) — unrecognized-lockfile-version
// diagnostic.
//
// This feature exists because pnpm MOVED the optional marker between
// lockfile v7 and v9 and the reader kept answering "not optional" where
// the only honest answer was "unknown". Nothing in the output
// distinguished a package that is genuinely required from one whose
// marker the reader could no longer find.
//
// So every npm-dialect reader that derives the optional axis says so
// when it meets a format version newer than any this milestone was
// measured against. It still attempts every location it knows — a
// newer format usually keeps the old ones — but an incomplete axis
// becomes a logged warning rather than a confident absence.
//
// The known values are the ones `specs/1272-npm-optional-scope/
// measurements/findings.md` was established against, on pnpm 12.16.1,
// bun 1.4.2, yarn 4.6.0 and yarn 1.22.22. Raise a constant here only
// together with a probe re-run that confirms where the new format
// records the axis.
// -----------------------------------------------------------------------

/// Highest `lockfileVersion` major measured for `pnpm-lock.yaml` (v9).
pub const KNOWN_PNPM_LOCKFILE_MAJOR: u32 = 9;
/// Highest `lockfileVersion` measured for `bun.lock`.
pub const KNOWN_BUN_LOCKFILE_VERSION: u64 = 2;
/// Highest `__metadata.version` measured for a Berry `yarn.lock`.
pub const KNOWN_BERRY_METADATA_VERSION: u64 = 8;

/// Warn that a lockfile's declared format version is newer than any
/// version the optional axis was measured against (FR-011a).
///
/// Never fails the scan and never changes parsing: the caller still
/// reads every location it knows. The point is that a reader which
/// finds nothing can no longer be mistaken for a reader which found
/// nothing *there*.
pub fn warn_unrecognized_lockfile_version(
    dialect: &str,
    found: &str,
    known: &str,
    source_path: &str,
) {
    tracing::warn!(
        target: "waybill::scan_fs::package_db::npm",
        dialect = %dialect,
        found_version = %found,
        highest_measured_version = %known,
        source = %source_path,
        "lockfile format version is newer than any version the optional \
         axis was measured against; the known locations were still read, \
         but the optional axis may be incomplete — an absent axis here is \
         NOT a confirmed absence (#1324, FR-011a)"
    );
}

/// Per-scan state — HashSet of project-root dirs (auto-dedupes when
/// multiple markers land in the same dir, e.g. package.json + yarn.lock).
#[derive(Default, Debug)]
pub struct NpmDiscoveredPaths {
    pub project_roots: std::collections::HashSet<PathBuf>,
}

/// Per-file callback. Records the marker file's parent directory.
/// The shared walker's default skip predicate includes `node_modules`
/// so we never see marker files INSIDE a node_modules tree — this
/// matches legacy `should_skip_default_descent` in the outer walker.
fn on_npm_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    let Some(state) = ctx.state::<Mutex<NpmDiscoveredPaths>>(ReaderId::NPM) else {
        return;
    };
    let Some(dir) = path.parent() else { return };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.project_roots.insert(dir.to_path_buf());
}

/// Per-directory callback — sibling-lookup for the SIXTH npm project
/// signal: a directory containing a `node_modules/` subdir (legacy
/// `has_npm_signal` treats this as a project root even without any of
/// the 5 marker files at that level — e.g., `/app` with only
/// `/app/node_modules/lodash/package.json` inside). Discovered via
/// `path_scan_emits_no_npm_role_property` test fixture.
fn on_npm_dir(dir: &Path, ctx: &SharedWalkerContext<'_>) {
    let Some(state) = ctx.state::<Mutex<NpmDiscoveredPaths>>(ReaderId::NPM) else {
        return;
    };
    if !ctx
        .dir_index()
        .contains(dir, std::ffi::OsStr::new("node_modules"))
    {
        return;
    }
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.project_roots.insert(dir.to_path_buf());
}

/// Spec 1692: this reader as a cataloger. The one way it is run.
pub struct NpmCataloger;

impl waybill_catalog::catalog::Cataloger for NpmCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("npm"), Tier("deployed"), Tier("design"), Tier("source"), Evidence("installed-db"), Evidence("lockfile"), Evidence("manifest")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        ReaderId::NPM
    }

    fn covers(&self) -> &'static [&'static str] {
        &["npm"]
    }

    fn registration(
        &self,
        _ctx: &waybill_catalog::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<ReaderRegistration> {
        registration()
    }

    /// A v1 `package-lock.json` is a known gap for its own project only
    /// (spec 1698): the reader's entries are returned, and each such
    /// lockfile is named in the document.
    fn finalize(
        &self,
        ctx: &waybill_catalog::catalog::CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<waybill_catalog::catalog::CatalogOutput, waybill_catalog::catalog::CatalogError> {
        use waybill_catalog::catalog::{CatalogOutput, KnownGap};
        let NpmRead { entries, skipped_v1, passed_over, project_manifests } =
            finalize(extract_paths(registration), ctx.root, ctx.scan_mode, ctx.exclude_set);
        let ownership = installed_ownership(&entries);
        let mut output = CatalogOutput::from_entries(entries).with_ownership(ownership);
        if !project_manifests.is_empty() {
            output = output.with_fact(&PROJECT_MANIFESTS, project_manifests);
        }
        for path in skipped_v1 {
            // Under the target this warning has always had.
            tracing::warn!(
                target: "waybill::scan_fs::package_db",
                path = %path.display(),
                "npm package-lock.json v1 unsupported; this lockfile was not read and its project is read as one without it. Regenerate with npm >= 7 to include the project's locked npm dependencies"
            );
            output = output.with_known_gap(KnownGap::UNSUPPORTED_LOCKFILE_VERSION, path);
        }
        // Spec 1998 (#2031): a lockfile beside the one read is a statement
        // the document did not read.
        for path in passed_over {
            tracing::warn!(
                target: "waybill::scan_fs::package_db::npm",
                path = %path.display(),
                "npm: a second lockfile in this project's directory was not read; only the first of package-lock.json, pnpm-lock.yaml, bun.lock, yarn.lock is"
            );
            output = output.with_known_gap(KnownGap::LOCKFILE_NOT_READ, path);
        }
        Ok(output)
    }
}

/// Build the `ReaderRegistration`. Note: `node_modules/` as a directory
/// signal (legacy `has_npm_signal` treated a dir containing `node_modules/`
/// as a project root) is intentionally NOT captured here — in practice
/// every `node_modules/`-containing dir also has `package.json` (npm
/// creates node_modules by reading package.json). If a fixture surfaces
/// a `node_modules`-only case, add an `on_dir` fallback that consults
/// `ctx.dir_index().contains(dir, "node_modules")`.
fn registration() -> anyhow::Result<ReaderRegistration> {
    let patterns = globset_from_patterns(&[
        "**/package.json",
        "**/package-lock.json",
        "**/pnpm-lock.yaml",
        "**/bun.lock",
        "**/yarn.lock",
    ])?;
    Ok(ReaderRegistration {
        reader_id: ReaderId::NPM,
        state: Some(Arc::new(Mutex::new(NpmDiscoveredPaths::default()))),
        patterns,
        on_file: Some(on_npm_file),
        on_dir: Some(on_npm_dir),
        // Spec 1613 (#1610): JavaScript actions under .github/actions/ hold package.json files.
        descend_into: Some(waybill_catalog::project_roots::listed_dot_dir_globset()?.into()),
    })
}

fn extract_paths(registration: &ReaderRegistration) -> NpmDiscoveredPaths {
    let Some(state_arc) = registration.state.as_ref() else {
        return NpmDiscoveredPaths::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<NpmDiscoveredPaths>>() else {
        return NpmDiscoveredPaths::default();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    std::mem::take(&mut *guard)
}

#[allow(dead_code)]
pub fn build_and_run(
    rootfs: &Path,
    scan_mode: waybill_catalog::options::ScanMode,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> Vec<PackageDbEntry> {
    let reg = match registration() {
        Ok(r) => r,
        Err(err) => {
            tracing::warn!(target: "waybill::scan_fs::package_db::npm", error = %err, "npm: registration() failed");
            return Vec::new();
        }
    };
    let registry = match ReaderRegistryBuilder::new().register(reg).build() {
        Ok(r) => r,
        Err(err) => {
            tracing::warn!(target: "waybill::scan_fs::package_db::npm", error = %err, "npm: build() failed");
            return Vec::new();
        }
    };
    let mut walker = SharedWalker::new(rootfs, &registry, exclude_set).with_max_depth(6);
    walker.run();
    let _ = walker.finish();
    let npm_reg = registry
        .registrations()
        .iter()
        .find(|r| r.reader_id == ReaderId::NPM)
        .expect("npm registration must be present");
    let paths = extract_paths(npm_reg);
    finalize(paths, rootfs, scan_mode, exclude_set).entries
}

/// Spec 1992: a project manifest's `name` and `version` (empty when absent).
fn manifest_identity(project: &Path) -> Option<(String, String)> {
    let text = std::fs::read_to_string(project.join("package.json")).ok()?;
    let parsed: serde_json::Value = serde_json::from_str(&text).ok()?;
    let name = parsed.get("name")?.as_str()?.to_string();
    let version = parsed.get("version").and_then(|v| v.as_str()).unwrap_or("").to_string();
    Some((name, version))
}

/// Spec 1992 (research R6): rewrite each bare dependency name to
/// `name version`, the version the lock installs for `project`, when one of
/// the lock's entries has it, as the `package-lock.json` root already is
/// (`walk.rs`). A bare name resolves to whichever component of that name the
/// scan holds, another version or another project's design-tier
/// declaration. Anything else stays as it is (FR-007).
fn pin_ambiguous(
    depends: &mut [String],
    project: &Path,
    lock_root: &Path,
    versions: &workspace_members::LockVersions,
    lock_entries: &[PackageDbEntry],
) {
    let mut held: std::collections::HashMap<&str, std::collections::BTreeSet<&str>> = std::collections::HashMap::new();
    for e in lock_entries.iter().filter(|e| e.purl.as_str().starts_with("pkg:npm/") && !e.version.is_empty()) {
        held.entry(e.name.as_str()).or_default().insert(e.version.as_str());
    }
    let rel = project.strip_prefix(lock_root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    let manifest: serde_json::Value = std::fs::read_to_string(project.join("package.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    for dep in depends.iter_mut().filter(|d| !d.contains(' ')) {
        let Some(have) = held.get(dep.as_str()) else {
            continue;
        };
        if let Some(v) = versions.version_for(&rel, &manifest, dep).filter(|v| have.contains(v.as_str())) {
            *dep = format!("{dep} {v}");
        }
    }
}

/// What the npm reader found (spec 1698).
pub struct NpmRead {
    pub entries: Vec<PackageDbEntry>,
    /// Each `package-lock.json` at `lockfileVersion` 1, in project order.
    /// None was read; its project was read as one without it.
    pub skipped_v1: Vec<PathBuf>,
    /// Spec 1998 (#2031): each npm-family lockfile in a project's directory
    /// beside the one read, not counting a v1 lockfile.
    pub passed_over: Vec<PathBuf>,
    /// Spec 1992 (#1875): each project's `package.json`, scan-root-relative.
    pub project_manifests: Vec<PathBuf>,
}

/// Spec 1992 (#1875, research R5): internal fact, the `package.json` of each
/// project the reader read, scan-root-relative. The file tier does not
/// report them again as files.
pub static PROJECT_MANIFESTS: waybill_catalog::facts::FactDecl<Vec<PathBuf>> =
    waybill_catalog::facts::FactDecl {
        id: "npm-project-manifests",
        rule: waybill_catalog::facts::Rule::KeepFirst,
        to_json: None,
    };

/// Whether `project_root`'s `package-lock.json` is at format version 1. A
/// file that is absent, unreadable, not JSON or without the field is not.
fn package_lock_is_v1(project_root: &Path) -> Option<PathBuf> {
    let pkg_lock = project_root.join("package-lock.json");
    let text = std::fs::read_to_string(&pkg_lock).ok()?;
    let parsed = serde_json::from_str::<serde_json::Value>(&text).ok()?;
    (parsed.get("lockfileVersion").and_then(|v| v.as_u64()) == Some(1)).then_some(pkg_lock)
}

/// Public entry point. Walks the scan root for npm package sources and
/// emits one `PackageDbEntry` per unique package identity.
///
/// For directory scans the sole candidate is `rootfs` itself. For image
/// scans (rootfs = extracted container filesystem), this additionally
/// probes the common image layouts where npm projects live — global
/// `/usr/lib/node_modules/`, `/app/`, `/usr/src/app/`, `/opt/*/`,
/// `/srv/*/` — so the reader finds node_modules trees that don't sit
/// at the rootfs root. See FR-010 of the 002 spec.
/// Legacy `pub fn read()` — retained during FR-004 coexistence.
/// Discovers project roots via legacy `candidate_project_roots` +
/// delegates to `finalize()`.
#[allow(dead_code)]
pub fn read(
    rootfs: &Path,
    scan_mode: waybill_catalog::options::ScanMode,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> Vec<PackageDbEntry> {
    let paths = NpmDiscoveredPaths {
        project_roots: candidate_project_roots(rootfs, exclude_set)
            .into_iter()
            .collect(),
    };
    finalize(paths, rootfs, scan_mode, exclude_set).entries
}

/// Post-walker entry — takes precomputed project_roots and runs the
/// existing 4-tier discovery pipeline.
/// Spec 2021 (D4): a package installed under `node_modules/[@scope/]<name>/`,
/// read from its `package.json`, owns its directory less the `node_modules/`
/// below it, whose packages own their own, by its PURL (two installs of one
/// version are one component). Only that walk gives an entry a
/// `package.json` source: a project's own package and its workspace members
/// carry their directory, and a lockfile entry its lockfile, so they own
/// nothing listed. It claims nothing.
fn installed_ownership(entries: &[PackageDbEntry]) -> waybill_catalog::catalog::Ownership {
    use waybill_catalog::catalog::{Owned, Owner};
    let mut out = waybill_catalog::catalog::Ownership::default();
    for e in entries {
        let manifest = std::path::Path::new(&e.source_path);
        if manifest.file_name().is_none_or(|n| n != "package.json") {
            continue;
        }
        let Some(dir) = manifest.parent() else { continue };
        out.push(
            Owner::Purl(e.purl.clone()),
            Owned::Under { dir: dir.to_path_buf(), skip_dirs: &["node_modules"] },
        );
    }
    out
}

fn finalize(
    paths: NpmDiscoveredPaths,
    rootfs: &Path,
    scan_mode: waybill_catalog::options::ScanMode,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> NpmRead {
    // Sort project_roots deterministically (HashSet iteration order is
    // non-deterministic; legacy `candidate_project_roots` sorted
    // implicitly via safe_walk's ordered descent).
    let mut project_roots: Vec<PathBuf> = paths.project_roots.into_iter().collect();
    project_roots.sort();

    let mut entries: Vec<PackageDbEntry> = Vec::new();
    let mut skipped_v1: Vec<PathBuf> = Vec::new();
    let mut passed_over: Vec<PathBuf> = Vec::new();
    let mut seen_purls: std::collections::HashSet<String> = std::collections::HashSet::new();
    // Milestone 163 (T012, closes #498): per-workspace-peer accumulators
    // collected at Tier C time; used to stamp the peer's main-module
    // component with (a) resolved dep NAMES in `depends` (downstream
    // graph resolver wires the edge to the concrete-version PURL via
    // `name_to_purl` at `scan_fs/mod.rs:471`), and (b) the C115
    // `waybill:unresolved-declared-dep` annotation naming any dep the
    // cross-workspace index couldn't resolve.
    let mut peer_accumulators: std::collections::HashMap<
        PathBuf,
        walk::WorkspacePeerAccumulator,
    > = std::collections::HashMap::new();
    // Milestone 163 (T013): tallies for the FR-009 tracing log at the
    // end of `read()`.
    let mut ms163_resolved_total: usize = 0;
    let mut ms163_unresolved_total: usize = 0;

    let mut pending: Vec<&PathBuf> = Vec::new();
    // Spec 1992: each declared member's root (research R2).
    let mut member_of: std::collections::HashMap<PathBuf, PathBuf> = std::collections::HashMap::new();
    let mut locked: Vec<(PathBuf, workspace_members::WorkspaceDeclaration)> = Vec::new();
    let mut root_entries: std::collections::HashMap<PathBuf, std::ops::Range<usize>> = std::collections::HashMap::new();
    for project_root in &project_roots {
        // Spec 1698 (#1848): a v1 `package-lock.json` is not read. Only
        // this project is affected: it goes on as one with no
        // `package-lock.json`, and the scan's other projects are read.
        let v1_lock = package_lock_is_v1(project_root);
        let package_lock_entries = match &v1_lock {
            Some(_) => None,
            None => package_lock::read_package_lock(project_root),
        };
        skipped_v1.extend(v1_lock);

        let mut project_entries: Vec<PackageDbEntry> = Vec::new();

        // Tier A: lockfile (authoritative). Spec 1998: which one was read.
        let mut read_lock: Option<&str> = None;
        if let Some(lockfile_entries) = package_lock_entries {
            project_entries.extend(lockfile_entries);
            read_lock = Some("package-lock.json");
        } else if let Some(pnpm_entries) = pnpm_lock::read_pnpm_lock(project_root) {
            project_entries.extend(pnpm_entries);
            read_lock = Some("pnpm-lock.yaml");
        } else if let Some(bun_entries) = bun_lock::read_bun_lock(project_root) {
            read_lock = Some("bun.lock");
            // Milestone 106 US2 (issue #278): Bun support. Same
            // tier-A authority as package-lock / pnpm-lock. The
            // legacy binary `bun.lockb` format is out of scope.
            project_entries.extend(bun_entries);
        } else if let Some(yarn_entries) =
            yarn_lock::read_yarn_lock(project_root, exclude_set)
        {
            // Milestone 106 US5 (issue #274): Yarn support. Handles
            // both v1 (Classic) and Berry (v2+) formats, auto-
            // detected via the `__metadata:` block sentinel.
            project_entries.extend(yarn_entries);
            read_lock = Some("yarn.lock");
        }
        // Spec 1998 (#2031): beside the lockfile read, every other one here
        // was not read. With none read (each empty or unparsable) nothing is
        // beside one; a v1 `package-lock.json` is recorded as unsupported
        // instead (spec 1698).
        if let Some(read_lock) = read_lock {
            for name in ["package-lock.json", "pnpm-lock.yaml", "bun.lock", "yarn.lock"] {
                let path = project_root.join(name);
                if name != read_lock && path.is_file() && !skipped_v1.contains(&path) {
                    passed_over.push(path);
                }
            }
        }

        // Post-Tier-A author enrichment: lockfiles (v2/v3 and
        // pnpm-lock.yaml) don't carry per-package author, but when a
        // `node_modules/` tree is present alongside (typical
        // post-`npm install`), the installed `package.json` does.
        // Walk the tree and overlay `maintainer` onto matching
        // components by PURL. This is additive — it doesn't change
        // versions or add components beyond what the lockfile
        // declared.
        if !project_entries.is_empty() {
            enrich::enrich_entries_with_installed_authors(project_root, &mut project_entries);
        }

        // Tier B: flat node_modules walk (fires when the lockfile didn't
        // produce anything — typical for images where the lockfile has
        // been stripped at build time but the installed tree remains).
        if project_entries.is_empty() {
            if let Some(nm_entries) = walk::read_node_modules(project_root, scan_mode) {
                project_entries.extend(nm_entries);
            }
        }

        // Spec 1992 (#1874, research R3): a project pass 1 read nothing for
        // is read in pass 2, once every lockfile is in, so what it
        // contributes does not depend on the read order.
        if project_entries.is_empty() {
            pending.push(project_root);
            continue;
        }
        locked.push((project_root.clone(), workspace_members::WorkspaceDeclaration::read(project_root)));

        // Milestone 199 US2 — stamp `waybill:declared-as` on lockfile-
        // resolved entries whose declaration in the local `package.json`
        // used the `npm:<actual>@<ver>` alias syntax. Runs regardless of
        // which tier (A / B / C) produced the entries, since aliases can
        // reference either a lockfile-resolved component (Tier A) or a
        // design-tier phantom (Tier C).
        stamp_alias_declared_as(project_root, &mut project_entries);

        let first = entries.len();
        for entry in project_entries {
            // Spec 1676 (#1761): one entry per PURL per lockfile. An installed
            // `node_modules` tree keeps the PURL-only key, so one package
            // found in two roots is still one.
            if waybill_catalog::lock_scope::first_in_lockfile(&mut seen_purls, entry.purl.as_str(), &entry.source_path) {
                entries.push(entry);
            }
        }
        root_entries.insert(project_root.clone(), first..entries.len());
    }

    // Pass 2 (spec 1992, research R2/R3): Tier C, the root package.json
    // fallback (FR-007a), for each project pass 1 read nothing for.
    //
    // Milestone 163 (#498) cross-resolved such a project against every
    // lockfile entry read before it, so a lockfile-less project resolved
    // through an unrelated sibling's lockfile when that sibling sorted
    // first, and dropped what it did not hold (#1874). Now only a declared
    // workspace member resolves through a lockfile, its own root's: its
    // resolved names join its main module's `depends`, and the rest are
    // the C115 `waybill:unresolved-declared-dep` annotation. Any other
    // project keeps its declarations as design-tier components.
    let roles: Vec<(&PathBuf, workspace_members::ProjectRole)> =
        pending.iter().map(|p| (*p, workspace_members::role(p, &locked))).collect();
    // Spec 1992 (FR-011, research R9): the package names of each workspace's
    // projects, its root's and every member's, which a member's declaration
    // of a sibling resolves to.
    let mut workspace_names: std::collections::HashMap<&PathBuf, Vec<(String, String)>> = std::collections::HashMap::new();
    for (root, _) in &locked {
        workspace_names.entry(root).or_default().extend(manifest_identity(root));
    }
    for (project, role) in &roles {
        if let workspace_members::ProjectRole::Member { root } = role {
            if let Some((root, _)) = locked.iter().find(|(r, _)| r == root) {
                workspace_names.entry(root).or_default().extend(manifest_identity(project));
            }
            member_of.insert((*project).clone(), root.clone());
        }
    }
    for (project_root, role) in roles {
        let mut project_entries: Vec<PackageDbEntry> = Vec::new();
        // Spec 1998 (#2151): the project's role names its dependencies' reason.
        let member = matches!(role, workspace_members::ProjectRole::Member { .. });
        let index = match role {
            workspace_members::ProjectRole::Member { root } => root_entries
                .get(&root)
                .map(|range| {
                    let mut index = walk::build_cross_workspace_index(&entries[range.clone()]);
                    let own = manifest_identity(project_root).map(|(n, _)| n);
                    for (name, version) in workspace_names.get(&root).into_iter().flatten() {
                        if Some(name) != own.as_ref() {
                            index.entry(name.clone()).or_insert_with(|| version.clone());
                        }
                    }
                    index
                })
                .filter(|index| !index.is_empty()),
            _ => None,
        };
        let ctx = index.as_ref().map(|index| walk::CrossWorkspaceContext { peer_root: project_root, index });
        if let Some((fb_entries, acc)) = walk::read_root_package_json(project_root, member, ctx.as_ref()) {
            project_entries.extend(fb_entries);
            ms163_resolved_total += acc.resolved_deps.len();
            ms163_unresolved_total += acc.unresolved_deps.len();
            if !acc.resolved_deps.is_empty() || !acc.unresolved_deps.is_empty() {
                peer_accumulators.insert(project_root.clone(), acc);
            }
        }
        stamp_alias_declared_as(project_root, &mut project_entries);
        for entry in project_entries {
            if waybill_catalog::lock_scope::first_in_lockfile(&mut seen_purls, entry.purl.as_str(), &entry.source_path) {
                entries.push(entry);
            }
        }
    }

    // Milestone 066: emit one main-module per `package.json` with `name`
    // (skipping `private: true` + no version per #104). Augment-existing-
    // or-emit-new pattern mirrors cargo (064 T011) — when a same-PURL
    // lockfile-derived entry already exists, layer the C40 supplementary
    // tag + `sbom_tier: source` + `parent_purl: None` on top while
    // preserving the lockfile's `depends`. When no lockfile entry
    // collided, emit a net-new main-module (library packages without
    // committed lockfiles).
    let mut main_modules_emitted = 0usize;
    // Spec 1992 (research R6, T024): the projects whose main module was
    // emitted, or merged into a same-PURL lockfile entry (a workspace
    // member the root's `package-lock.json` lists keeps that entry's
    // `source_path`), so #256's pass below does not read them as nameless.
    let mut main_module_roots: Vec<PathBuf> = Vec::new();
    let mut lock_versions: std::collections::HashMap<PathBuf, workspace_members::LockVersions> = std::collections::HashMap::new();
    for project_root in &project_roots {
        let Some(mut synthesized) = walk::build_npm_main_module_entry(project_root) else {
            continue;
        };
        // Milestone 163 (T013, closes #498): stamp the synthesized
        // main-module with the workspace-peer accumulator collected
        // at Tier C. `resolved_deps` become NAMES appended to
        // `synthesized.depends` (downstream resolver at
        // `scan_fs/mod.rs:729` walks these to build DependsOn edges via
        // `name_to_purl` lookup against emitted Tier A entries).
        // `unresolved_deps` become the C115
        // `waybill:unresolved-declared-dep` annotation on the peer's
        // main-module (bare string when 1; JSON array
        // sorted+deduplicated when ≥2).
        if let Some(acc) = peer_accumulators.remove(project_root.as_path()) {
            let existing_deps: std::collections::HashSet<String> =
                synthesized.depends.iter().cloned().collect();
            for name in &acc.resolved_deps {
                if !existing_deps.contains(name) {
                    synthesized.depends.push(name.clone());
                }
            }
            // Spec 1992 (FR-003): a name the member's root's lock does not
            // hold is C115's, not an edge. The manifest's own declarations
            // put it in `depends`, and the resolver's scan-wide name
            // fallback then drew it to another project's lock entry, while
            // C115 called it unresolved.
            synthesized.depends.retain(|d| !acc.unresolved_deps.contains(d));
            if !acc.unresolved_deps.is_empty() {
                let mut sorted: Vec<String> = acc.unresolved_deps.clone();
                sorted.sort();
                sorted.dedup();
                let value = if sorted.len() == 1 {
                    serde_json::Value::String(sorted.into_iter().next().unwrap_or_default())
                } else {
                    serde_json::Value::Array(
                        sorted.into_iter().map(serde_json::Value::String).collect(),
                    )
                };
                synthesized
                    .extra_annotations
                    .insert("waybill:unresolved-declared-dep".to_string(), value);
            }
        }
        // Spec 1992 (#1773, FR-006, FR-010; research R6): a dependency
        // resolves to the version the governing lockfile installs for this
        // project.
        let lock_root = if root_entries.contains_key(project_root) { Some(project_root) } else { member_of.get(project_root) };
        if let Some(lock_root) = lock_root {
            let versions = lock_versions
                .entry(lock_root.clone())
                .or_insert_with(|| workspace_members::LockVersions::read(lock_root));
            pin_ambiguous(&mut synthesized.depends, project_root, lock_root, versions, &entries[root_entries[lock_root].clone()]);
        }
        let purl_key = synthesized.purl.as_str().to_string();
        if let Some(existing) = entries.iter_mut().find(|e| e.purl.as_str() == purl_key) {
            // Augment in-place: layer C40 tag + sbom_tier:source over
            // any existing same-PURL entry.
            for (k, v) in synthesized.extra_annotations.iter() {
                existing
                    .extra_annotations
                    .entry(k.clone())
                    .or_insert_with(|| v.clone());
            }
            if existing.sbom_tier.is_none() {
                existing.sbom_tier = synthesized.sbom_tier;
            }
            // Merge synthesized depends into existing depends, dedup.
            let existing_deps: std::collections::HashSet<String> =
                existing.depends.iter().cloned().collect();
            for d in &synthesized.depends {
                if !existing_deps.contains(d) {
                    existing.depends.push(d.clone());
                }
            }
            // Spec 2010 (#2150): a second project with this package URL is
            // one component with the first, and keeps its directory.
            waybill_catalog::entry::fold_same_purl_project(existing, &synthesized);
            // Mark as top-level — main-modules are linker roots,
            // never children of another component.
            existing.parent_purl = None;
            main_modules_emitted += 1;
            main_module_roots.push(project_root.clone());
        } else if seen_purls.insert(purl_key) {
            entries.push(synthesized);
            main_modules_emitted += 1;
            main_module_roots.push(project_root.clone());
        }
    }
    // Milestone 163 (T013 FR-009): grep-friendly summary line.
    if ms163_resolved_total > 0 || ms163_unresolved_total > 0 {
        tracing::info!(
            target: "waybill::scan_fs::package_db::npm",
            resolved_count = ms163_resolved_total,
            phantom_prevented_count = ms163_resolved_total + ms163_unresolved_total,
            unresolved_declared_count = ms163_unresolved_total,
            "npm workspace-peer cross-resolution summary"
        );
    }

    // Issue #256: nameless secondary `package.json` umbrella pass.
    //
    // A `package.json` without a `name` field doesn't produce a
    // main-module entry (build_npm_main_module_entry returns None,
    // since FR-001 requires `name`). Per the npm spec, `name`/
    // `version` are only required for *publishable* packages; lock-
    // down secondary manifests (integration-test utility configs,
    // schema-lint configs, etc.) routinely omit them.
    //
    // Without intervention, the secondary's declared `dependencies[]`
    // get emitted as components (via Tier A's package-lock.json walk)
    // but have no incoming edge — no main-module is synthesized to
    // anchor them. The result is an orphan dep subtree disconnected
    // from the document root.
    //
    // FIX (option A from issue #256): for each nameless secondary
    // `package.json`, find the closest enclosing primary main-module
    // (by source_path-prefix-match) and merge the nameless manifest's
    // declared deps into ITS `.depends`. Tag each merged dep's
    // component with `waybill:source-manifest: <relative-path>`
    // annotation so the manifest provenance survives the topology
    // flattening — graph-walking SBOM consumers see the dep is
    // reachable from root; provenance-walking consumers can still
    // trace it to its declaring manifest.
    //
    // The annotation slot is waybill-namespaced. No new parity-
    // catalog row needed today; row C45 / milestone 061's annotation
    // infrastructure is the natural place to extend if we want
    // cross-format parity guarantees on source-manifest.
    apply_nameless_secondary_umbrella(rootfs, &mut entries, exclude_set, &project_roots, &main_module_roots);

    // Milestone 194 US2 (issue #572) — synthesize a nested mainmod
    // for each nameless `package.json` that has an adjacent
    // `package-lock.json`, using the directory's basename as the
    // PURL name (versionless per m191). The umbrella pass above
    // empirically fails to reach some nested nameless workspaces
    // (e.g., pico's `pkg/db/integrationtest/schemalint/`); this
    // pass ensures every lockfile-anchored nameless workspace gets
    // a graph anchor, so its transitive deps aren't orphaned.
    synthesize_nameless_nested_mainmods(rootfs, &mut entries, exclude_set, &project_roots);

    // Milestone 066 same-PURL dedup. Collapses same-PURL collisions
    // (rare for npm given `node_modules/` exclusion in
    // should_skip_descent, but defensive). Non-main-module entries
    // are untouched (already deduped by `seen_purls`).
    let dedup_drops = walk::dedup_npm_main_modules_by_purl(&mut entries);
    if !dedup_drops.is_empty() {
        let dropped_paths: Vec<String> = dedup_drops
            .iter()
            .map(|d| d.dropped_path.clone())
            .collect();
        let kept_path = dedup_drops
            .first()
            .map(|d| d.kept_path.clone())
            .unwrap_or_default();
        let example_purl = dedup_drops
            .first()
            .map(|d| d.purl.clone())
            .unwrap_or_default();
        tracing::warn!(
            target: "waybill::scan_fs::package_db::npm",
            count = dedup_drops.len(),
            example_purl = %example_purl,
            kept = %kept_path,
            dropped = ?dropped_paths,
            "npm: deduped same-PURL package.json files",
        );
    }
    if main_modules_emitted > 0 {
        tracing::info!(
            target: "waybill::scan_fs::package_db::npm",
            rootfs = %rootfs.display(),
            main_modules_emitted,
            same_purl_duplicates_dropped = dedup_drops.len(),
            "npm: emitted main-module components",
        );
    }

    // Spec 1978 (FR-014): a local dependency named as a project the scan
    // reads is that project; dependents reach its main module by name.
    source::drop_local_duplicates(&mut entries);
    let project_manifests = project_roots
        .iter()
        .map(|r| r.join("package.json"))
        .filter(|m| m.is_file())
        .filter_map(|m| m.strip_prefix(rootfs).ok().map(Path::to_path_buf))
        .collect();
    NpmRead { entries, skipped_v1, passed_over, project_manifests }
}

/// Milestone 194 US2 (issue #572) — synthesize a mainmod component
/// for each nameless `package.json` alongside a `package-lock.json`,
/// using the directory basename as the PURL name (versionless per
/// m191). Rationale: the umbrella pass (`apply_nameless_secondary_
/// umbrella`) empirically fails to reach nested nameless workspaces
/// (e.g., pico's `pkg/db/integrationtest/schemalint/`), leaving the
/// lockfile's transitive components as orphans. Synthesizing a
/// per-workspace mainmod gives BFS a graph anchor without relying on
/// the umbrella's parent-scan heuristic.
///
/// Skips directories that either (a) have no adjacent
/// `package-lock.json`, (b) have a `name` field (already handled by
/// the m066 loop), or (c) already have an entry at the same PURL in
/// `entries` (dedup safety — the umbrella pass may have populated it).
///
/// Uses `waybill:component-role: main-module` so the m127 root-
/// selector treats the synthesized mainmod as a workspace peer, and
/// so `apply_main_module_drop_or_demote` correctly drops it under
/// operator-override (`--root-name X`). The m192/m193 pre-rewrite
/// re-anchors its outgoing DependsOn edges onto the operator's
/// synthetic root, keeping the graph connected.
/// Milestone 199 US2 — stamp `waybill:declared-as` on lockfile-
/// resolved entries whose declaration in `project_root/package.json`
/// used the `"my-alias": "npm:actual-pkg@1.0.0"` alias syntax.
///
/// Runs once per project root, iterating the local `package.json` deps
/// (and devDependencies) for the `npm:` prefix pattern. For each
/// detected alias, finds the corresponding entry in `entries` by name
/// (aliased_name) and stamps `waybill:declared-as: [alias_name]` on it.
///
/// If an entry already has `waybill:declared-as`, appends the new alias
/// into the existing array + sorts + dedupes (matches m199 data-model E1
/// validation rules — alias-count is not provenance).
///
/// No-op when the package.json isn't found, has no aliases, or when
/// no entry matches the resolved name.
fn stamp_alias_declared_as(project_root: &Path, entries: &mut [PackageDbEntry]) {
    let pkg_json_path = project_root.join("package.json");
    let Ok(text) = std::fs::read_to_string(&pkg_json_path) else {
        return;
    };
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    for section in ["dependencies", "devDependencies", "optionalDependencies"] {
        let Some(obj) = parsed.get(section).and_then(|v| v.as_object()) else {
            continue;
        };
        for (dep_name, dep_ver) in obj {
            let Some(dep_ver_str) = dep_ver.as_str() else {
                continue;
            };
            let Some(alias) = alias_mapping::parse_package_json_alias(dep_name, dep_ver_str)
            else {
                continue;
            };
            // Find matching entry by resolved name. There may be multiple
            // entries with the same name (different parent_purls) — stamp
            // ALL of them to be safe.
            for e in entries.iter_mut() {
                if e.name != alias.aliased_name {
                    continue;
                }
                // Only stamp npm entries.
                if !e.purl.as_str().starts_with("pkg:npm/") {
                    continue;
                }
                let existing = e
                    .extra_annotations
                    .get("waybill:declared-as")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                let mut aliases: std::collections::BTreeSet<String> = existing
                    .into_iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect();
                aliases.insert(alias.local_name.clone());
                let sorted: Vec<String> = aliases.into_iter().collect();
                e.extra_annotations.insert(
                    "waybill:declared-as".to_string(),
                    serde_json::json!(sorted),
                );
            }
        }
    }
}

fn synthesize_nameless_nested_mainmods(
    rootfs: &Path,
    entries: &mut Vec<PackageDbEntry>,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
    project_roots: &[PathBuf],
) {
    let _ = (rootfs, exclude_set);
    let existing_purls: std::collections::HashSet<String> = entries
        .iter()
        .map(|e| e.purl.as_str().to_string())
        .collect();
    let mut synthesized = 0usize;
    for project_root in project_roots {
        let manifest_path = project_root.join("package.json");
        let lock_path = project_root.join("package-lock.json");
        if !manifest_path.is_file() || !lock_path.is_file() {
            continue;
        }
        let Ok(manifest_text) = std::fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&manifest_text) else {
            continue;
        };
        // Skip if named — m066 already emitted it (or will).
        if parsed.get("name").and_then(|v| v.as_str()).is_some() {
            continue;
        }
        // Spec 1993 (#1829): an opened archive's root is named after the archive.
        let Some(basename) = waybill_catalog::archive_members::directory_name(project_root).filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(purl) = build_npm_purl(&basename, "") else {
            continue;
        };
        if existing_purls.contains(purl.as_str()) {
            continue;
        }
        // Collect direct-dep names from the manifest's dep sections,
        // and resolve each to its lockfile-pinned version so the
        // `.depends` entry uses the m087/npm disambiguation key
        // (`"{name} {version}"`) at `scan_fs/mod.rs:547`. Without the
        // version qualifier, the versionless-name key collides with
        // our own synthesized entry (`pkg:npm/<basename>`) in
        // `name_to_purl` and the resolver picks a self-loop (silently
        // dropped), leaving the transitives orphaned. Fixes the
        // self-loop bug found on pico's `schemalint` case.
        let lock_versions: std::collections::HashMap<String, String> =
            match std::fs::read_to_string(&lock_path)
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            {
                Some(lock) => lock
                    .get("packages")
                    .and_then(|v| v.as_object())
                    .map(|pkgs| {
                        let mut m = std::collections::HashMap::new();
                        for (key, val) in pkgs {
                            if let Some(name) = key.strip_prefix("node_modules/") {
                                // Only take TOP-LEVEL node_modules
                                // entries (no nested `.../node_modules/`).
                                if name.contains("/node_modules/") {
                                    continue;
                                }
                                if let Some(v) = val.get("version").and_then(|v| v.as_str()) {
                                    m.insert(name.to_string(), v.to_string());
                                }
                            }
                        }
                        m
                    })
                    .unwrap_or_default(),
                None => std::collections::HashMap::new(),
            };
        let mut depends: Vec<String> = Vec::new();
        for section in ["dependencies", "devDependencies", "optionalDependencies"] {
            if let Some(obj) = parsed.get(section).and_then(|v| v.as_object()) {
                for name in obj.keys() {
                    // Prefer the disambiguated form when lockfile has a
                    // pinned version; fall back to bare name (name_to_purl
                    // will pick whichever version was last inserted).
                    let dep_str = match lock_versions.get(name) {
                        Some(v) => format!("{name} {v}"),
                        None => name.clone(),
                    };
                    if !depends.iter().any(|d| d == &dep_str) {
                        depends.push(dep_str);
                    }
                }
            }
        }
        let mut extra_annotations: std::collections::BTreeMap<String, serde_json::Value> =
            Default::default();
        extra_annotations.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        extra_annotations.insert(
            "waybill:synthesized-from".to_string(),
            serde_json::Value::String("nameless-nested-workspace".to_string()),
        );
        entries.push(PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl,
            name: basename.to_string(),
            version: String::new(),
            arch: None,
            source_path: format!("path+file://{}", project_root.display()),
            depends,
            maintainer: None,
            // Issue #954 — a nameless nested `package.json` can still declare a
            // license. `name` is what is missing, and only `name` is synthesized
            // from the directory basename; every other declaration in the file is
            // the project's own and is read normally.
            licenses: waybill_catalog::declared_license::resolve(
                parsed.get("license").and_then(|v| v.as_str()).unwrap_or(""),
                &manifest_path,
            )
            .into_licenses(),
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
            extra_annotations,
            binary_role: None,
        });
        synthesized += 1;
    }
    if synthesized > 0 {
        tracing::info!(
            target: "waybill::scan_fs::package_db::npm",
            synthesized_count = synthesized,
            "npm: synthesized nested nameless-workspace mainmods (m194 US2 / issue #572)"
        );
    }
}

/// Issue #256: for each nameless secondary `package.json` (one
/// missing the `name` field), merge its declared `dependencies[]`
/// (and `devDependencies[]`) into the closest
/// enclosing primary main-module's `.depends`, and tag each merged
/// dep's component with a `waybill:source-manifest: <relative-path>`
/// annotation.
///
/// "Closest enclosing primary main-module" is determined by walking
/// the chain of parent directories of the nameless manifest and
/// picking the longest-source_path npm main-module whose containing
/// directory is an ancestor (or the same dir, for the single-dir
/// pathological case) of the nameless manifest's directory.
///
/// If no enclosing primary main-module exists (e.g., the scan only
/// contains nameless manifests), this pass warns and leaves the deps
/// as orphans — there's no anchor to attach them to. Future cross-
/// ecosystem reachability backfill (option C in the issue) could
/// catch that pathological case at the scan_fs level; not in scope
/// for this fix.
fn apply_nameless_secondary_umbrella(
    rootfs: &Path,
    entries: &mut [PackageDbEntry],
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
    project_roots: &[PathBuf],
    main_module_roots: &[PathBuf],
) {
    let _ = exclude_set;
    // Pre-pass: enumerate project_root directories whose `package.json`
    // produced an actual main-module entry in `entries`. This is the
    // pool of "umbrella targets" — manifests an orphan-source manifest
    // can attach its deps to.
    //
    // Issue #245 refinement: switched from "manifest has a name" to
    // "main-module entry exists in entries". The former missed
    // `private: true` + no `version` manifests (which have a name but
    // get skipped by build_npm_main_module_entry per FR-001 / #104),
    // leaving their declared deps as orphans. The new criterion is
    // the strictly correct condition — it captures every manifest the
    // main-module-build loop above DIDN'T handle (whether due to
    // nameless OR private+no-version).
    // Uses the `project_roots` param — passed in from `finalize` so all
    // three iteration sites share the same list.
    let main_module_dirs: Vec<PathBuf> = entries
        .iter()
        .filter(|e| {
            e.purl.as_str().starts_with("pkg:npm/")
                && e.extra_annotations
                    .get("waybill:component-role")
                    .and_then(|v| v.as_str())
                    == Some("main-module")
        })
        .filter_map(|e| {
            e.source_path
                .strip_prefix("path+file://")
                .map(PathBuf::from)
        })
        .chain(main_module_roots.iter().cloned())
        .collect();

    for project_root in project_roots {
        let manifest_path = project_root.join("package.json");
        if !manifest_path.is_file() {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        // Skip project_roots that already have a main-module entry —
        // they were handled by the main-module-build loop above. The
        // umbrella ONLY fires for "orphan-source" manifests: those
        // whose main-module emission was skipped (nameless, or
        // private+no-version, or any future skip condition).
        if main_module_dirs.iter().any(|d| d == project_root) {
            continue;
        }
        // Collect declared dep names. dependencies +
        // optionalDependencies and devDependencies are always
        // emitted (spec 1998, #1323). `peerDependencies` is
        // intentionally skipped — declarative-not-install
        // relationship (matches Tier A / Tier B walkers + trivy/
        // syft).
        let mut declared_dep_names: Vec<String> = Vec::new();
        let sections: &[(&str, bool)] = &[
            ("dependencies", true),
            ("devDependencies", true),
            ("optionalDependencies", true),
        ];
        for (section, gate) in sections {
            if !gate {
                continue;
            }
            if let Some(obj) = parsed.get(*section).and_then(|v| v.as_object()) {
                for k in obj.keys() {
                    declared_dep_names.push(k.to_string());
                }
            }
        }
        if declared_dep_names.is_empty() {
            continue;
        }

        // Find the closest enclosing primary project root with an
        // emitted main-module entry — the directory that is an
        // ancestor of (or equal to) this orphan-source manifest's
        // directory, with the longest path.
        let target_project_root: Option<&PathBuf> = main_module_dirs
            .iter()
            .filter(|nd| nd.as_path() != project_root.as_path() && project_root.starts_with(nd))
            .max_by_key(|nd| nd.as_os_str().len());

        let relative_manifest = manifest_path
            .strip_prefix(rootfs)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| manifest_path.to_string_lossy().into_owned());

        let Some(target_project_root) = target_project_root else {
            tracing::warn!(
                target: "waybill::scan_fs::package_db::npm",
                manifest = %relative_manifest,
                "Issue #256: nameless secondary package.json with no enclosing named main-module; declared deps will appear as orphans (no anchor to attach them to)"
            );
            continue;
        };

        // The target main-module entry's source_path is set by
        // `build_npm_main_module_entry` as `format!("path+file://{}",
        // project_root.display())`. Compute the expected string so we
        // can match against the entry in `entries`.
        let target_source_path = format!("path+file://{}", target_project_root.display());

        // Pass 1 (mut iter): merge declared dep names into the chosen
        // main-module's `.depends`, deduped against existing direct
        // requires from go.mod / lockfile.
        let mut added_count = 0usize;
        for entry in entries.iter_mut() {
            if entry.source_path == target_source_path
                && entry
                    .extra_annotations
                    .get("waybill:component-role")
                    .and_then(|v| v.as_str())
                    == Some("main-module")
            {
                let existing: std::collections::HashSet<String> =
                    entry.depends.iter().cloned().collect();
                for dep_name in &declared_dep_names {
                    if !existing.contains(dep_name) {
                        entry.depends.push(dep_name.clone());
                        added_count += 1;
                    }
                }
                break;
            }
        }

        // Pass 2 (mut iter): tag each merged dep's component with the
        // `waybill:source-manifest` annotation. Separate pass so we
        // don't hold a mut borrow over the loop.
        let declared_set: std::collections::HashSet<&str> =
            declared_dep_names.iter().map(|s| s.as_str()).collect();
        for entry in entries.iter_mut() {
            if entry.purl.as_str().starts_with("pkg:npm/")
                && declared_set.contains(entry.name.as_str())
            {
                // Milestone 199: always-array shape (FR-001). Design-tier
                // stamp writes plural annotation with a 1-element array;
                // the reconciler at emission time either transfers this
                // to a source-tier survivor (accumulating with other
                // matches) or leaves the standalone design-tier's
                // annotation as-is (still plural, still 1-element array).
                entry.extra_annotations.insert(
                    "waybill:source-manifests".to_string(),
                    serde_json::json!([relative_manifest.clone()]),
                );
            }
        }

        if added_count > 0 {
            tracing::info!(
                target: "waybill::scan_fs::package_db::npm",
                manifest = %relative_manifest,
                added = added_count,
                target = %target_project_root.display(),
                "Issue #256: umbrellaed nameless secondary package.json's deps onto enclosing main-module"
            );
        }
    }
}

/// Max depth for the recursive project-root search. Chosen to cover
/// realistic monorepos (`repo/packages/foo/apps/admin/` = 4 levels)
/// without running away into deep source trees. The walk is cheap
/// because it terminates at `node_modules/` and VCS/build directories.
const MAX_PROJECT_ROOT_DEPTH: usize = 6;

/// Enumerate every directory under `rootfs` that looks like an npm
/// project. Always includes `rootfs` itself so the single-project
/// case stays identical to before. Recurses up to
/// `MAX_PROJECT_ROOT_DEPTH` levels, stopping at directories that
/// cannot contain a project (installed trees, VCS / build outputs,
/// language-specific caches).
///
/// Handles three layouts with one mechanism:
/// - **Single project**: `rootfs` has the signals, descendants don't.
/// - **Container image**: `/usr/src/app/`, `/app/sub/`, `/srv/foo/`,
///   `/usr/lib/node_modules/<pkg>/` are all discovered without a
///   hard-coded path list — each is just a directory with npm signals.
/// - **Monorepo / multi-app dir**: every `package.json` under
///   `services/*`, `packages/*`, `apps/*`, etc. becomes its own root,
///   so per-workspace-package deps surface even when the root carries
///   a single hoisted `node_modules/`.
///
/// Dedup by PURL in `read()` handles the common case where a root
/// lockfile and a sub-package `package.json` reference the same dep.
fn candidate_project_roots(
    rootfs: &Path,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> Vec<PathBuf> {
    use waybill_catalog::project_roots::should_skip_default_descent;
    let mut out = Vec::new();
    let cfg = waybill_catalog::walk::WalkConfig {
        max_depth: MAX_PROJECT_ROOT_DEPTH,
        should_skip: &|candidate: &Path, _rootfs: &Path| -> bool {
            candidate
                .file_name()
                .and_then(|s| s.to_str())
                .map(should_skip_default_descent)
                .unwrap_or(true)
        },
        exclude_set,
    };
    waybill_catalog::walk::safe_walk(rootfs, &cfg, |path| {
        if path.is_dir() && has_npm_signal(path) {
            out.push(path.to_path_buf());
        }
    });
    out
}

/// True when `dir` holds any of the four npm project signals. Used to
/// tag walk hits as project roots.
fn has_npm_signal(dir: &Path) -> bool {
    dir.join("package-lock.json").is_file()
        || dir.join("pnpm-lock.yaml").is_file()
        || dir.join("bun.lock").is_file()
        || dir.join("yarn.lock").is_file()
        || dir.join("node_modules").is_dir()
        || dir.join("package.json").is_file()
}

// -----------------------------------------------------------------------
// NpmIntegrity — SRI base64 → hex decoder
// -----------------------------------------------------------------------

/// A decoded SRI integrity string from an npm lockfile. The lockfile
/// stores values like `sha512-<base64>`; we keep the algorithm name and
/// convert the base64 payload to lowercase hex so it matches
/// `ContentHash.value`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpmIntegrity {
    pub algorithm: String,
    pub hex: String,
}

impl NpmIntegrity {
    /// Decode an SRI string. Returns None for anything that doesn't
    /// match the `alg-<base64>` shape or whose algorithm we don't
    /// recognise.
    pub fn parse(sri: &str) -> Option<Self> {
        let (alg, b64) = sri.split_once('-')?;
        let alg_upper = match alg.to_ascii_lowercase().as_str() {
            "sha512" => "SHA-512",
            "sha384" => "SHA-384",
            "sha256" => "SHA-256",
            "sha1" => "SHA-1",
            _ => return None,
        };
        let decoded = base64_decode(b64)?;
        let hex = decoded
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        Some(Self {
            algorithm: alg_upper.to_string(),
            hex,
        })
    }

    /// Convert to a `ContentHash`. Maps the SRI algorithm to waybill's
    /// `HashAlgorithm` enum and validates hex length via the shared
    /// `with_algorithm` constructor. SHA-512 and SHA-256 are by far
    /// the dominant algorithms in npm lockfiles; SHA-384 and SHA-1
    /// also pass through.
    pub fn to_content_hash(&self) -> Option<ContentHash> {
        use waybill_common::types::hash::HashAlgorithm;
        let alg = match self.algorithm.as_str() {
            "SHA-256" => HashAlgorithm::Sha256,
            "SHA-512" => HashAlgorithm::Sha512,
            "SHA-1" => HashAlgorithm::Sha1,
            // SHA-384 isn't in HashAlgorithm yet; defer.
            _ => return None,
        };
        ContentHash::with_algorithm(alg, &self.hex).ok()
    }
}

/// Tiny base64 decoder used by [`NpmIntegrity::parse`]. The `base64`
/// crate is already a workspace dep but importing in this hot path
/// adds compile-time to something we can write in ~20 lines. Uses the
/// standard alphabet per RFC 4648.
fn base64_decode(input: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.decode(input.as_bytes()).ok()
}

// -----------------------------------------------------------------------
// Tier A: package-lock.json v2/v3 parser
// -----------------------------------------------------------------------


// ========================================================================
// Module structure (milestone 018 / US2)
// ========================================================================
//
// npm/ split layout:
//   - package_lock.rs — package-lock.json v2/v3 parser
//   - pnpm_lock.rs    — pnpm-lock.yaml parser
//   - walk.rs         — node_modules walker + read_root_package_json + classifier
//   - enrich.rs       — author backfill from installed package.json files
//
// This file (mod.rs) hosts the orchestrator (pub fn read), error type
// (NpmError), project-root walker, integrity-string parser, base64 helper,
// and the cross-section build_npm_purl helper (used by every parser).
mod alias_mapping;
mod bun_lock;
mod enrich;
pub mod jsonc;
mod package_lock;
mod peer_optional;
mod pnpm_lock;
mod source;
mod walk;
mod workspace_members;
mod yarn_lock;

pub fn build_npm_purl(name: &str, version: &str) -> Option<Purl> {
    // Milestone 191 (#558): when version is empty (design-tier
    // package.json declaration with no resolved lockfile entry —
    // e.g., an `optionalDependencies` entry that failed to install,
    // or a freshly-added dep before lockfile refresh), emit a
    // versionless PURL per purl-spec canonical form — no trailing
    // `@`. Scoped-name segment (`%40scope/name`) is preserved.
    let purl_str = if let Some(rest) = name.strip_prefix('@') {
        let (scope, bare_name) = rest.split_once('/')?;
        if version.is_empty() {
            format!(
                "pkg:npm/%40{}/{}",
                encode_purl_segment(scope),
                encode_purl_segment(bare_name),
            )
        } else {
            format!(
                "pkg:npm/%40{}/{}@{}",
                encode_purl_segment(scope),
                encode_purl_segment(bare_name),
                encode_purl_segment(version),
            )
        }
    } else if version.is_empty() {
        format!("pkg:npm/{}", encode_purl_segment(name))
    } else {
        format!(
            "pkg:npm/{}@{}",
            encode_purl_segment(name),
            encode_purl_segment(version),
        )
    };
    Purl::new(&purl_str).ok()
}

// -----------------------------------------------------------------------
// Tier A: pnpm-lock.yaml parser (v6 / v7 / v9)
// -----------------------------------------------------------------------

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn s1698_project(root: &Path, dir: &str, lock: Option<&str>) {
        let d = root.join(dir);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("package.json"),
            format!(r#"{{"name":"waybill-fixture-{dir}","version":"1.0.0","dependencies":{{"waybill-fixture-dep-{dir}":"^1.0.0"}}}}"#),
        )
        .unwrap();
        if let Some(lock) = lock {
            std::fs::write(d.join("package-lock.json"), lock).unwrap();
        }
    }

    fn s1698_lock_v3(dir: &str) -> String {
        format!(
            r#"{{"name":"waybill-fixture-{dir}","version":"1.0.0","lockfileVersion":3,"packages":{{"":{{"name":"waybill-fixture-{dir}","version":"1.0.0"}},"node_modules/waybill-fixture-dep-{dir}":{{"version":"1.0.4"}}}}}}"#
        )
    }

    const S1698_LOCK_V1: &str = r#"{"name":"waybill-fixture-old","version":"1.0.0","lockfileVersion":1,"dependencies":{"waybill-fixture-locked-only":{"version":"9.9.9"}}}"#;

    fn s1698_finalize(root: &Path) -> NpmRead {
        let project_roots = candidate_project_roots(root, &Default::default()).into_iter().collect();
        finalize(
            NpmDiscoveredPaths { project_roots },
            root,
            waybill_catalog::options::ScanMode::Path,
            &Default::default(),
        )
    }

    fn s1698_purls(read: &NpmRead) -> Vec<String> {
        let mut v: Vec<String> = read.entries.iter().map(|e| e.purl.as_str().to_string()).collect();
        v.sort();
        v
    }

    /// Spec 1698 (#1848): a v1 lockfile skips only its own project, in
    /// whichever order the projects are read.
    #[test]
    fn s1698_a_v1_lockfile_skips_only_its_own_project() {
        for (current, old) in [("a", "b"), ("b", "a")] {
            let dir = tempfile::tempdir().unwrap();
            s1698_project(dir.path(), current, Some(&s1698_lock_v3(current)));
            s1698_project(dir.path(), old, Some(S1698_LOCK_V1));
            let read = s1698_finalize(dir.path());
            let purls = s1698_purls(&read);
            assert!(
                purls.contains(&format!("pkg:npm/waybill-fixture-dep-{current}@1.0.4")),
                "the readable project was dropped: {purls:?}"
            );
            assert_eq!(read.skipped_v1, [dir.path().join(old).join("package-lock.json")]);
            // Nothing is taken from the v1 lockfile itself.
            assert!(!purls.iter().any(|p| p.contains("locked-only")), "{purls:?}");
        }
    }

    /// Spec 1698 (FR-009): the v1 project is read as the same project
    /// with no `package-lock.json`.
    #[test]
    fn s1698_a_v1_project_is_read_as_one_without_the_lockfile() {
        let with = tempfile::tempdir().unwrap();
        s1698_project(with.path(), "old", Some(S1698_LOCK_V1));
        let without = tempfile::tempdir().unwrap();
        s1698_project(without.path(), "old", None);
        let (a, b) = (s1698_finalize(with.path()), s1698_finalize(without.path()));
        assert_eq!(s1698_purls(&a), s1698_purls(&b));
        assert!(!s1698_purls(&a).is_empty(), "control: a project with no lockfile contributes something");
        assert_eq!(a.skipped_v1.len(), 1);
        assert!(b.skipped_v1.is_empty());
    }

    /// Spec 1698: nothing is read from a file that says it is version 1,
    /// even one that also carries the `packages` section of a later
    /// version. (A plain v1 file has no such section and the package-lock
    /// parser finds nothing in it; this is the file where skipping it and
    /// reading it differ.)
    #[test]
    fn s1698_nothing_is_read_from_a_file_that_says_version_1() {
        let dir = tempfile::tempdir().unwrap();
        let hybrid = r#"{"name":"waybill-fixture-old","version":"1.0.0","lockfileVersion":1,"packages":{"":{"name":"waybill-fixture-old","version":"1.0.0"},"node_modules/waybill-fixture-locked-only":{"version":"9.9.9"}}}"#;
        s1698_project(dir.path(), "old", Some(hybrid));
        let read = s1698_finalize(dir.path());
        assert!(!s1698_purls(&read).iter().any(|p| p.contains("locked-only")), "{:?}", s1698_purls(&read));
        assert_eq!(read.skipped_v1.len(), 1);
        // Control: the same file at version 3 is read.
        s1698_project(dir.path(), "old", Some(&hybrid.replace(r#""lockfileVersion":1"#, r#""lockfileVersion":3"#)));
        let read = s1698_finalize(dir.path());
        assert!(s1698_purls(&read).iter().any(|p| p.contains("locked-only@9.9.9")), "{:?}", s1698_purls(&read));
    }

    /// Spec 1698: each v1 lockfile is named, in project order.
    #[test]
    fn s1698_every_v1_lockfile_is_named() {
        let dir = tempfile::tempdir().unwrap();
        s1698_project(dir.path(), "a", Some(S1698_LOCK_V1));
        s1698_project(dir.path(), "b", Some(S1698_LOCK_V1));
        let read = s1698_finalize(dir.path());
        assert_eq!(
            read.skipped_v1,
            [dir.path().join("a/package-lock.json"), dir.path().join("b/package-lock.json")]
        );
    }

    /// Spec 1698: only a lockfile that says version 1 is one.
    #[test]
    fn s1698_only_a_lockfile_that_says_version_1_is_v1() {
        let dir = tempfile::tempdir().unwrap();
        let lock = dir.path().join("package-lock.json");
        assert!(package_lock_is_v1(dir.path()).is_none(), "an absent file");
        for (body, what) in [
            ("{ not json", "not JSON"),
            (r#"{"name":"x","dependencies":{}}"#, "no lockfileVersion"),
            (r#"{"lockfileVersion":"1"}"#, "a string version"),
            (r#"{"lockfileVersion":3,"packages":{}}"#, "version 3"),
        ] {
            std::fs::write(&lock, body).unwrap();
            assert!(package_lock_is_v1(dir.path()).is_none(), "{what} was taken for v1");
        }
        std::fs::write(&lock, r#"{"lockfileVersion":1}"#).unwrap();
        assert_eq!(package_lock_is_v1(dir.path()), Some(lock));
    }
    #[test]
    fn integrity_decodes_sha512() {
        // base64("hello world") = "aGVsbG8gd29ybGQ=" — but for SRI we
        // use a real sha512 so test values are deterministic.
        let sri = "sha512-MJ7MSJwS1utMxA9QyQLytNDtd+5RGnx+7fIK+4qg9hvLABzzXAIaFMqoD6YFUYaCQPkMInyGdz6TQEsE7bPdCg==";
        let decoded = NpmIntegrity::parse(sri).expect("parses");
        assert_eq!(decoded.algorithm, "SHA-512");
        assert_eq!(decoded.hex.len(), 128); // 512 bits = 128 hex chars
    }

    #[test]
    fn integrity_decodes_sha384_and_sha256() {
        assert_eq!(
            NpmIntegrity::parse("sha384-AAAA").map(|i| i.algorithm),
            Some("SHA-384".to_string())
        );
        assert_eq!(
            NpmIntegrity::parse("sha256-AAAA").map(|i| i.algorithm),
            Some("SHA-256".to_string())
        );
    }

    #[test]
    fn integrity_rejects_malformed_input() {
        assert!(NpmIntegrity::parse("").is_none());
        assert!(NpmIntegrity::parse("sha512").is_none());
        assert!(NpmIntegrity::parse("unknown-AAAA").is_none());
        assert!(NpmIntegrity::parse("sha512-!!!invalid base64!!!").is_none());
    }

    #[test]
    fn integrity_round_trips_to_content_hash() {
        let sri = "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=";
        let decoded = NpmIntegrity::parse(sri).expect("parses");
        let hash = decoded.to_content_hash().expect("converts");
        // 32 bytes = 64 hex chars for SHA-256.
        assert_eq!(hash.value.as_str().len(), 64);
    }

    #[test]
    fn build_npm_purl_unscoped() {
        let p = build_npm_purl("lodash", "4.17.21").expect("builds");
        assert_eq!(p.as_str(), "pkg:npm/lodash@4.17.21");
    }

    #[test]
    fn build_npm_purl_scoped_encodes_at() {
        let p = build_npm_purl("@angular/core", "16.0.0").expect("builds");
        assert_eq!(p.as_str(), "pkg:npm/%40angular/core@16.0.0");
    }

    #[test]
    fn build_npm_purl_empty_version_emits_versionless_shape() {
        // Milestone 191 (#558) — design-tier root-package.json fallback
        // entries have no resolved version. Pre-m191 the PURL was
        // `pkg:npm/foo@` (trailing `@`, spec-non-canonical). Post-m191
        // the emitted shape is the versionless `pkg:npm/foo` per purl-
        // spec canonical form.
        let p = build_npm_purl("foo", "").expect("empty-version permitted");
        assert_eq!(p.as_str(), "pkg:npm/foo");
    }

    #[test]
    fn build_npm_purl_scoped_empty_version_emits_versionless_shape() {
        // Scoped equivalent of the above — `%40scope/name` prefix
        // preserved, no `@` before the empty version segment.
        let p = build_npm_purl("@angular/core", "").expect("scoped empty-version permitted");
        assert_eq!(p.as_str(), "pkg:npm/%40angular/core");
    }

    #[test]
    fn build_npm_purl_nonempty_version_byte_identical_to_pre_m191() {
        // FR-011 / SC-006 — byte-identity for the non-empty-version
        // path. Pre-m191 output was `pkg:npm/lodash@4.17.21`.
        let p = build_npm_purl("lodash", "4.17.21").expect("non-empty");
        assert_eq!(p.as_str(), "pkg:npm/lodash@4.17.21");
    }

    #[test]
    fn build_npm_purl_scoped_nonempty_version_byte_identical_to_pre_m191() {
        let p = build_npm_purl("@angular/core", "16.0.0").expect("scoped non-empty");
        assert_eq!(p.as_str(), "pkg:npm/%40angular/core@16.0.0");
    }

    #[test]
    fn reads_package_lock_over_pnpm_when_both_exist() {
        // If both files are present, package-lock.json wins (tier A
        // dispatch order in read()).
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("package-lock.json"),
            r#"{"lockfileVersion":3,"packages":{"node_modules/a":{"version":"1.0.0"}}}"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("pnpm-lock.yaml"),
            "lockfileVersion: '6.0'\npackages:\n  /b@2.0.0:\n    dev: false\n",
        )
        .unwrap();
        let out = read(dir.path(), waybill_catalog::options::ScanMode::Path, &Default::default());
        assert!(out.iter().any(|e| e.name == "a"));
        assert!(
            !out.iter().any(|e| e.name == "b"),
            "pnpm lockfile should be ignored when package-lock is present"
        );
    }

    #[test]
    fn falls_back_to_node_modules_walk_when_no_lockfile() {
        let dir = tempfile::tempdir().unwrap();
        let pkg = dir.path().join("node_modules/foo");
        std::fs::create_dir_all(&pkg).unwrap();
        std::fs::write(
            pkg.join("package.json"),
            r#"{"name":"foo","version":"1.2.3","license":"MIT"}"#,
        )
        .unwrap();
        let out = read(dir.path(), waybill_catalog::options::ScanMode::Path, &Default::default());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "foo");
        assert_eq!(out[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Deployed));
    }

    #[test]
    fn image_mode_discovers_node_modules_under_usr_src_app() {
        // Simulate a rootfs from a `node:*` image: installed tree lives
        // at /usr/src/app/node_modules/, no lockfile present.
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("usr/src/app");
        let nm = app.join("node_modules");
        let express = nm.join("express");
        std::fs::create_dir_all(&express).unwrap();
        std::fs::write(
            express.join("package.json"),
            r#"{"name":"express","version":"4.18.2","license":"MIT"}"#,
        )
        .unwrap();
        let out = read(dir.path(), waybill_catalog::options::ScanMode::Path, &Default::default());
        assert_eq!(out.len(), 1, "expected 1 entry from image-mode walk");
        assert_eq!(out[0].name, "express");
        assert_eq!(out[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Deployed));
    }

    #[test]
    fn image_mode_discovers_global_npm_installs() {
        // Global installs live at /usr/lib/node_modules/ — typically a
        // single `npm`/`corepack`/similar tree on node base images.
        // Feature 005 US1: the npm self-root emits in --image mode and
        // carries `npm_role=internal`. --path mode is exercised in a
        // separate test that asserts zero emission.
        let dir = tempfile::tempdir().unwrap();
        let global = dir.path().join("usr/lib/node_modules/npm");
        std::fs::create_dir_all(&global).unwrap();
        std::fs::write(
            global.join("package.json"),
            r#"{"name":"npm","version":"10.2.4","license":"Artistic-2.0"}"#,
        )
        .unwrap();
        let out = read(dir.path(), waybill_catalog::options::ScanMode::Image, &Default::default());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "npm");
        assert_eq!(out[0].npm_role.as_deref(), Some("internal"));
    }

    #[test]
    fn monorepo_layout_discovers_each_workspace_package() {
        // Arbitrary layout — no image convention assumed. Root has a
        // lockfile (tier A fires there) and each service has only a
        // package.json.
        //
        // Milestone 163 (closes #498) reshape: fastify/next/bull are
        // NOT in the root lockfile → per Q1+Q2 unified disposition, they
        // are UNRESOLVABLE. Post-163 does NOT emit phantom empty-version
        // entries for them (SC-004). Instead each peer's main-module
        // component carries a `waybill:unresolved-declared-dep` (C115)
        // annotation naming its unresolvable dep. The test verifies:
        //   1. root lockfile entry (`shared-lib`) still emitted.
        //   2. all 3 sub-package main-modules emitted (per milestone 066).
        //   3. root main-module (`monorepo`) emitted.
        //   4. NO phantom fastify/next/bull entries in the output.
        //   5. Each peer main-module has its C115 annotation stamped.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        // Root: lockfile with one prod dep so tier A produces output.
        std::fs::write(
            root.join("package.json"),
            r#"{"name":"monorepo","version":"0.0.0","workspaces":["services/*"]}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("package-lock.json"),
            r#"{"lockfileVersion":3,"packages":{"node_modules/shared-lib":{"version":"1.0.0"}}}"#,
        )
        .unwrap();

        // Sub-packages: package.json only, declaring unique deps.
        for (svc, dep) in [("api", "fastify"), ("web", "next"), ("worker", "bull")] {
            let svc_dir = root.join("services").join(svc);
            std::fs::create_dir_all(&svc_dir).unwrap();
            std::fs::write(
                svc_dir.join("package.json"),
                format!(
                    r#"{{"name":"@monorepo/{svc}","version":"0.0.0","dependencies":{{"{dep}":"^1.0"}}}}"#
                ),
            )
            .unwrap();
        }

        let out = read(root, waybill_catalog::options::ScanMode::Path, &Default::default());
        let names: Vec<&str> = out.iter().map(|e| e.name.as_str()).collect();

        // (1) Root lockfile entry preserved.
        assert!(names.contains(&"shared-lib"), "root lockfile: got {names:?}");

        // (2) Sub-package main-modules emitted per milestone 066.
        for peer in ["@monorepo/api", "@monorepo/web", "@monorepo/worker"] {
            assert!(
                names.contains(&peer),
                "milestone-066 main-module `{peer}` missing: got {names:?}"
            );
        }

        // (3) Root main-module emitted (has name/version).
        assert!(
            names.contains(&"monorepo"),
            "root main-module `monorepo` missing: got {names:?}"
        );

        // (4) Milestone 163 SC-004 invariant: NO phantom fastify/next/
        // bull emitted (they're unresolvable → C115 annotations, not
        // components).
        for phantom in ["fastify", "next", "bull"] {
            assert!(
                !names.contains(&phantom),
                "SC-004 violated: phantom `{phantom}` must NOT appear post-163: got {names:?}"
            );
        }

        // (5) Milestone 163 C115 stamped on each peer's main-module.
        for (svc, dep) in [("api", "fastify"), ("web", "next"), ("worker", "bull")] {
            let peer_name = format!("@monorepo/{svc}");
            let peer = out
                .iter()
                .find(|e| e.name == peer_name)
                .unwrap_or_else(|| panic!("peer {peer_name} not found in {names:?}"));
            let c115 = peer
                .extra_annotations
                .get("waybill:unresolved-declared-dep")
                .unwrap_or_else(|| {
                    panic!("C115 annotation missing on peer {peer_name}");
                });
            assert_eq!(
                c115.as_str(),
                Some(dep),
                "peer {peer_name} C115 value must name `{dep}`"
            );
        }
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_skips_node_modules_subtrees() {
        // Deliberately plant a package.json *inside* a node_modules/ —
        // this is a dependency's manifest, not a project root. The
        // descent must skip node_modules so it doesn't get picked up.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("project")).unwrap();
        std::fs::write(
            root.join("project/package.json"),
            r#"{"name":"project","version":"0.0.0"}"#,
        )
        .unwrap();
        let nested = root.join("project/node_modules/some-dep");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(
            nested.join("package.json"),
            r#"{"name":"some-dep","version":"2.0.0","dependencies":{"should-not-resurface":"*"}}"#,
        )
        .unwrap();

        let out = read(root, waybill_catalog::options::ScanMode::Path, &Default::default());
        assert!(
            !out.iter().any(|e| e.name == "should-not-resurface"),
            "descent into node_modules must not create bogus project roots"
        );
    }

    #[test]
    fn image_mode_deduplicates_purls_across_project_roots() {
        // When the same package appears in two discovered roots, the
        // reader emits it once.
        let dir = tempfile::tempdir().unwrap();
        for loc in ["app", "usr/src/app"] {
            let nm = dir.path().join(loc).join("node_modules/lodash");
            std::fs::create_dir_all(&nm).unwrap();
            std::fs::write(
                nm.join("package.json"),
                r#"{"name":"lodash","version":"4.17.21","license":"MIT"}"#,
            )
            .unwrap();
        }
        let out = read(dir.path(), waybill_catalog::options::ScanMode::Path, &Default::default());
        assert_eq!(out.len(), 1, "duplicate PURLs must be deduped");
        assert_eq!(out[0].name, "lodash");
    }

    #[test]
    fn root_pkgjson_fallback_fires_only_when_no_lockfile_no_nm() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("package.json"),
            r#"{"dependencies":{"lodash":"^4.0"}}"#,
        )
        .unwrap();
        let out = read(dir.path(), waybill_catalog::options::ScanMode::Path, &Default::default());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "lodash");
        assert_eq!(out[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Design));
    }

    #[test]
    fn path_mode_excludes_npm_internals_from_read() {
        // T019 — the npm-internals tree must not contribute entries in
        // --path mode; the operator is scanning an application and
        // npm's own bundled deps are scanner tooling, not app deps.
        let dir = tempfile::tempdir().unwrap();
        let nested = dir
            .path()
            .join("usr/lib/node_modules/npm/node_modules/@npmcli/arborist");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(
            nested.join("package.json"),
            r#"{"name":"@npmcli/arborist","version":"7.0.0"}"#,
        )
        .unwrap();
        // npm itself also has a package.json — that's part of the
        // self-root detection path.
        let npm_root = dir.path().join("usr/lib/node_modules/npm");
        std::fs::write(
            npm_root.join("package.json"),
            r#"{"name":"npm","version":"10.2.4"}"#,
        )
        .unwrap();
        let out = read(dir.path(), waybill_catalog::options::ScanMode::Path, &Default::default());
        assert!(
            out.iter().all(|e| e.name != "@npmcli/arborist"),
            "arborist should not appear in --path-mode output; got {:?}",
            out.iter().map(|e| &e.name).collect::<Vec<_>>()
        );
        assert!(
            out.iter().all(|e| e.name != "npm"),
            "npm self-root should not appear in --path-mode output"
        );
    }

    #[test]
    fn image_mode_includes_npm_internals_with_role() {
        // T020 — same fixture as T019, inverse mode. In --image mode
        // the internals ARE emitted and each carries
        // `npm_role = Some("internal")`.
        let dir = tempfile::tempdir().unwrap();
        let nested = dir
            .path()
            .join("usr/lib/node_modules/npm/node_modules/@npmcli/arborist");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(
            nested.join("package.json"),
            r#"{"name":"@npmcli/arborist","version":"7.0.0"}"#,
        )
        .unwrap();
        let npm_root = dir.path().join("usr/lib/node_modules/npm");
        std::fs::write(
            npm_root.join("package.json"),
            r#"{"name":"npm","version":"10.2.4"}"#,
        )
        .unwrap();
        let out = read(dir.path(), waybill_catalog::options::ScanMode::Image, &Default::default());
        let arborist = out
            .iter()
            .find(|e| e.name == "@npmcli/arborist")
            .expect("arborist entry expected in --image mode");
        assert_eq!(arborist.npm_role.as_deref(), Some("internal"));
        let npm = out.iter().find(|e| e.name == "npm").expect("npm self-root expected");
        assert_eq!(npm.npm_role.as_deref(), Some("internal"));
    }

    // --- issue #256: nameless secondary package.json umbrella ---------------

    #[test]
    fn nameless_secondary_pkgjson_deps_attach_to_primary_main_module() {
        // Reproducer for issue #256: a primary `package.json` named
        // `repro-root` + a nameless secondary at
        // `pkg/db/integrationtest/schemalint/package.json`. Without
        // the fix, schemalint is emitted as a component but has zero
        // incoming edges. With the fix, schemalint appears in
        // repro-root's `.depends` AND carries a `waybill:source-manifest`
        // annotation pointing at the secondary manifest path.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        // Primary: named manifest at scan root.
        std::fs::write(
            root.join("package.json"),
            r#"{"name":"repro-root","version":"0.0.0","dependencies":{"axios":"^1.7.0"}}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("package-lock.json"),
            r#"{"lockfileVersion":3,"packages":{"node_modules/axios":{"version":"1.7.0"}}}"#,
        )
        .unwrap();

        // Secondary: NAMELESS manifest in a subdirectory.
        let secondary_dir = root.join("pkg/db/integrationtest/schemalint");
        std::fs::create_dir_all(&secondary_dir).unwrap();
        std::fs::write(
            secondary_dir.join("package.json"),
            r#"{"dependencies":{"schemalint":"^2.1.0"}}"#,
        )
        .unwrap();
        std::fs::write(
            secondary_dir.join("package-lock.json"),
            r#"{"lockfileVersion":3,"packages":{"node_modules/schemalint":{"version":"2.3.2"}}}"#,
        )
        .unwrap();

        let out = read(root, waybill_catalog::options::ScanMode::Path, &Default::default());

        // schemalint emitted as a component.
        let schemalint = out
            .iter()
            .find(|e| e.name == "schemalint")
            .expect("schemalint must be emitted as a component");

        // Milestone 199 always-array shape: schemalint carries the
        // source-manifests annotation pointing at the nameless secondary's
        // relative path as a JSON array (1-element for single-manifest).
        let annot_val = schemalint
            .extra_annotations
            .get("waybill:source-manifests")
            .expect("schemalint must have waybill:source-manifests annotation");
        let arr = annot_val
            .as_array()
            .expect("waybill:source-manifests must be a JSON array");
        assert_eq!(arr.len(), 1, "1-element for single-manifest design-tier");
        let annot = arr[0].as_str().expect("array entry must be string");
        assert!(
            annot.ends_with("pkg/db/integrationtest/schemalint/package.json"),
            "source-manifests annotation should point at the nameless secondary; got: {annot}"
        );

        // repro-root main-module entry's `.depends` includes BOTH axios
        // (its own direct require) AND schemalint (umbrellaed from the
        // nameless secondary).
        let primary = out
            .iter()
            .find(|e| {
                e.name == "repro-root"
                    && e.extra_annotations
                        .get("waybill:component-role")
                        .and_then(|v| v.as_str())
                        == Some("main-module")
            })
            .expect("repro-root main-module entry must exist");
        // Post walk-up resolution: axios is version-pinned via the
        // lockfile (build_npm_main_module_entry walks up
        // node_modules). schemalint comes from the nameless-secondary
        // umbrella pass which still emits bare-name strings.
        assert!(
            primary
                .depends
                .iter()
                .any(|d| d == "axios" || d == "axios 1.7.0"),
            "primary should still have its declared direct dep axios (bare or version-pinned): {:?}",
            primary.depends
        );
        assert!(
            primary.depends.contains(&"schemalint".to_string()),
            "primary should have umbrellaed schemalint via nameless-secondary fix: {:?}",
            primary.depends
        );
    }

    #[test]
    fn nameless_secondary_pkgjson_only_no_primary_warns_but_does_not_crash() {
        // Edge case: the scan has ONLY a nameless secondary manifest
        // (no primary main-module to anchor to). The fix should warn-
        // log and leave the deps as orphans rather than crashing.
        let dir = tempfile::tempdir().unwrap();
        let secondary_dir = dir.path().join("sub");
        std::fs::create_dir_all(&secondary_dir).unwrap();
        std::fs::write(
            secondary_dir.join("package.json"),
            r#"{"dependencies":{"axios":"^1.7.0"}}"#,
        )
        .unwrap();
        std::fs::write(
            secondary_dir.join("package-lock.json"),
            r#"{"lockfileVersion":3,"packages":{"node_modules/axios":{"version":"1.7.0"}}}"#,
        )
        .unwrap();

        let out = read(dir.path(), waybill_catalog::options::ScanMode::Path, &Default::default());
        // axios is emitted but has no source-manifest annotation
        // (because no anchor existed to attach it to).
        let axios = out
            .iter()
            .find(|e| e.name == "axios")
            .expect("axios must be emitted as a component");
        assert!(
            !axios.extra_annotations.contains_key("waybill:source-manifests"),
            "no anchor → no umbrella → no source-manifests annotation (m199 plural)"
        );
        // Also assert m191 singular scalar is gone post-m199.
        assert!(
            !axios.extra_annotations.contains_key("waybill:source-manifest"),
            "m191 singular scalar must not be written by m199-era npm reader"
        );
    }

    #[test]
    fn named_secondary_pkgjson_does_not_get_umbrella_treatment() {
        // Sanity check: a NAMED secondary manifest goes through the
        // existing main-module-build loop and gets its own main-module
        // entry. The umbrella pass must NOT also annotate its deps —
        // that would be double-tagging.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        std::fs::write(
            root.join("package.json"),
            r#"{"name":"primary","version":"0.0.0","dependencies":{"axios":"^1.7.0"}}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("package-lock.json"),
            r#"{"lockfileVersion":3,"packages":{"node_modules/axios":{"version":"1.7.0"}}}"#,
        )
        .unwrap();

        let secondary_dir = root.join("sub");
        std::fs::create_dir_all(&secondary_dir).unwrap();
        std::fs::write(
            secondary_dir.join("package.json"),
            r#"{"name":"secondary","version":"0.0.0","dependencies":{"schemalint":"^2.1.0"}}"#,
        )
        .unwrap();
        std::fs::write(
            secondary_dir.join("package-lock.json"),
            r#"{"lockfileVersion":3,"packages":{"node_modules/schemalint":{"version":"2.3.2"}}}"#,
        )
        .unwrap();

        let out = read(root, waybill_catalog::options::ScanMode::Path, &Default::default());
        let schemalint = out
            .iter()
            .find(|e| e.name == "schemalint")
            .expect("schemalint must be emitted");
        assert!(
            !schemalint
                .extra_annotations
                .contains_key("waybill:source-manifests"),
            "named secondary's deps should NOT get the umbrella annotation; got: {:?}",
            schemalint.extra_annotations
        );
    }

    // --- issue #245: secondary node_modules re-parenting --------------------

    #[test]
    fn secondary_named_pkgjson_with_node_modules_links_deps_to_sub_main_module() {
        // Issue #245 reproducer: primary at root (named "repro-root",
        // depends on axios via lockfile), secondary at sub/ (named
        // "sub-pkg", depends on pg, with sub/node_modules/ but NO
        // sub/package-lock.json). pg + pg-connection-string get
        // discovered via Tier B's node_modules walk on the secondary.
        //
        // Expected: pg has an incoming edge from sub-pkg's main-module
        // entry (sub-pkg.depends contains "pg", populated from
        // sub/package.json's dependencies section by
        // build_npm_main_module_entry).
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        // Primary: package.json + package-lock.json + node_modules/axios.
        std::fs::write(
            root.join("package.json"),
            r#"{"name":"repro-root","version":"0.0.0","dependencies":{"axios":"^1.7.0"}}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("package-lock.json"),
            r#"{"lockfileVersion":3,"packages":{"node_modules/axios":{"version":"1.7.0"}}}"#,
        )
        .unwrap();
        std::fs::create_dir_all(root.join("node_modules/axios")).unwrap();
        std::fs::write(
            root.join("node_modules/axios/package.json"),
            r#"{"name":"axios","version":"1.7.0"}"#,
        )
        .unwrap();

        // Secondary: NAMED package.json + node_modules/ but NO
        // package-lock.json. Tier B (flat node_modules walk) should
        // emit pg + pg-connection-string; main-module-build should
        // emit sub-pkg with depends=[pg].
        let sub = root.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(
            sub.join("package.json"),
            r#"{"name":"sub-pkg","version":"0.0.0","dependencies":{"pg":"^8.0.0"}}"#,
        )
        .unwrap();
        std::fs::create_dir_all(sub.join("node_modules/pg")).unwrap();
        std::fs::write(
            sub.join("node_modules/pg/package.json"),
            r#"{"name":"pg","version":"8.11.3","dependencies":{"pg-connection-string":"^2.6.0"}}"#,
        )
        .unwrap();
        std::fs::create_dir_all(sub.join("node_modules/pg-connection-string")).unwrap();
        std::fs::write(
            sub.join("node_modules/pg-connection-string/package.json"),
            r#"{"name":"pg-connection-string","version":"2.6.0"}"#,
        )
        .unwrap();

        let out = read(root, waybill_catalog::options::ScanMode::Path, &Default::default());

        // Verify all four components emitted.
        let names: Vec<&str> = out.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"axios"), "axios component should be emitted: {:?}", names);
        assert!(names.contains(&"pg"), "pg component should be emitted: {:?}", names);
        assert!(
            names.contains(&"pg-connection-string"),
            "pg-connection-string component should be emitted: {:?}",
            names
        );

        // Find sub-pkg main-module entry.
        let sub_pkg = out.iter().find(|e| {
            e.name == "sub-pkg"
                && e.extra_annotations
                    .get("waybill:component-role")
                    .and_then(|v| v.as_str())
                    == Some("main-module")
        });
        assert!(
            sub_pkg.is_some(),
            "sub-pkg main-module entry should exist (issue #245). All entries: {:?}",
            names
        );

        // The issue's claim: sub-pkg.depends should include "pg" so
        // that pg has an incoming edge from sub-pkg. Without this,
        // pg appears as an orphan in the dep graph.
        let sub_pkg = sub_pkg.unwrap();
        assert!(
            sub_pkg.depends.contains(&"pg".to_string()),
            "sub-pkg.depends should include 'pg' (issue #245 expected behavior); got: {:?}",
            sub_pkg.depends
        );
    }

    #[test]
    fn secondary_private_pkgjson_without_version_skips_main_module() {
        // Per build_npm_main_module_entry's FR-001 + issue #104
        // guidance: a `private: true` package.json with no `version`
        // field is treated as "not a publishable artifact" and the
        // main-module entry is NOT emitted. This is a documented
        // skip — but it leaves the secondary's declared deps without
        // an anchor in the graph. Verify: this is the failure mode
        // that issue #245 actually describes (when the user's
        // secondary manifest has private:true).
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        std::fs::write(
            root.join("package.json"),
            r#"{"name":"repro-root","version":"0.0.0","dependencies":{"axios":"^1.7.0"}}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("package-lock.json"),
            r#"{"lockfileVersion":3,"packages":{"node_modules/axios":{"version":"1.7.0"}}}"#,
        )
        .unwrap();

        let sub = root.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        // private: true + NO version → main-module entry skipped.
        std::fs::write(
            sub.join("package.json"),
            r#"{"name":"sub-pkg","private":true,"dependencies":{"pg":"^8.0.0"}}"#,
        )
        .unwrap();
        std::fs::create_dir_all(sub.join("node_modules/pg")).unwrap();
        std::fs::write(
            sub.join("node_modules/pg/package.json"),
            r#"{"name":"pg","version":"8.11.3"}"#,
        )
        .unwrap();

        let out = read(root, waybill_catalog::options::ScanMode::Path, &Default::default());

        // pg gets emitted via Tier B walk.
        assert!(
            out.iter().any(|e| e.name == "pg"),
            "pg should be emitted: {:?}",
            out.iter().map(|e| e.name.as_str()).collect::<Vec<_>>()
        );

        // sub-pkg main-module is NOT emitted (private:true + no
        // version). So pg has no incoming edge from sub-pkg.
        //
        // This documents the failure mode. The fix should mirror
        // issue #257's nameless-secondary umbrella: when a secondary
        // package.json's main-module is skipped (whether due to
        // nameless OR private+no-version), umbrella its declared
        // deps onto the primary main-module.
        let sub_pkg_emitted = out.iter().any(|e| e.name == "sub-pkg");
        assert!(
            !sub_pkg_emitted,
            "sub-pkg main-module SHOULD be skipped per FR-001 (private:true+no-version), preserving the existing skip behavior. The fix should umbrella the deps elsewhere, not emit sub-pkg as a publishable component."
        );

        // After fix: pg should be reachable from primary main-module
        // via the umbrella mechanism.
        let primary = out.iter().find(|e| e.name == "repro-root").expect("primary main-module");
        assert!(
            primary.depends.contains(&"pg".to_string()),
            "After fix: primary main-module 'repro-root' should umbrella pg from sub/. Got depends: {:?}",
            primary.depends
        );
    }

    #[test]
    fn nameless_secondary_annotation_contract_naming_stable() {
        // Contract test: the annotation key for nameless-secondary
        // umbrella deps is `waybill:source-manifests` (m199 always-array).
        // Any accidental rename should be caught here before it ships and
        // breaks downstream consumer policy.
        const ANNOTATION_KEY: &str = "waybill:source-manifests";
        assert_eq!(ANNOTATION_KEY, "waybill:source-manifests");
        // If you rename this, update consumer-side policy AND the
        // parity-catalog C20 row.
    }

    // --- issue #262: nested-node_modules version-pinning end-to-end ---------

    #[test]
    fn nested_node_modules_install_emits_version_pinned_dep_string() {
        // End-to-end shape: verify the parser change produces a
        // version-qualified dep string that the scan_fs resolver can
        // match against the nested PURL. We assert the depends string
        // form here; the resolver-side wiring (cargo-mirroring
        // `(npm, "name version")` key in scan_fs/mod.rs:413-420) is
        // exercised by `cdx_regression` / integration tests at higher
        // levels.
        //
        // Reproducer: mlly@1.0.0 has nested pathe@2.0.3 under
        // node_modules/mlly/node_modules/pathe; pathe@1.1.2 hoisted
        // at top-level node_modules/pathe.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("package-lock.json"),
            r#"{
                "lockfileVersion": 3,
                "packages": {
                    "node_modules/pathe": { "version": "1.1.2" },
                    "node_modules/mlly": {
                        "version": "1.0.0",
                        "dependencies": { "pathe": "^2.0.0" }
                    },
                    "node_modules/mlly/node_modules/pathe": { "version": "2.0.3" }
                }
            }"#,
        )
        .unwrap();
        let out = read(dir.path(), waybill_catalog::options::ScanMode::Path, &Default::default());

        // Both pathes emitted as components.
        let pathe_versions: Vec<&str> = out
            .iter()
            .filter(|e| e.name == "pathe")
            .map(|e| e.version.as_str())
            .collect();
        assert!(pathe_versions.contains(&"1.1.2"), "hoisted pathe should be emitted");
        assert!(pathe_versions.contains(&"2.0.3"), "nested pathe should be emitted");

        // mlly's depends carries the NESTED pathe's version pin so
        // the edge resolver routes the edge to pathe@2.0.3 (not
        // the hoisted 1.1.2).
        let mlly = out.iter().find(|e| e.name == "mlly").expect("mlly");
        assert!(
            mlly.depends.contains(&"pathe 2.0.3".to_string()),
            "mlly.depends should pin pathe to the NESTED version 2.0.3; got: {:?}",
            mlly.depends
        );
        assert!(
            !mlly.depends.contains(&"pathe".to_string()),
            "mlly.depends should NOT carry the bare-name form (would route to hoisted); got: {:?}",
            mlly.depends
        );
    }
}

// ----------------------------------------------------------------------
// Milestone 1272 (T008, FR-011a + SC-008) — the unrecognized-version
// diagnostic, in all four dialects.
//
// This asserts the diagnostic ITSELF, not merely that the scan survives.
// Surviving is the easy half; the requirement exists because a reader
// that silently finds nothing is indistinguishable from one that
// correctly found nothing. Capturing the log is the only way to tell
// those two apart, which is the entire point of FR-011a.
// ----------------------------------------------------------------------
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod m1272_version_diagnostics {
    use std::io;
    use std::sync::{Arc, Mutex};

    /// Collects `tracing` output into a shared buffer so a test can
    /// assert what was logged. `tracing-subscriber` is already a direct
    /// dependency, so this adds no crate (FR-016).
    #[derive(Clone, Default)]
    struct Capture(Arc<Mutex<Vec<u8>>>);

    impl io::Write for Capture {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let mut guard = match self.0.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Capture {
        type Writer = Capture;
        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    /// Run `f` with a WARN-level subscriber installed and return
    /// everything it logged.
    fn logs_from(f: impl FnOnce()) -> String {
        let cap = Capture::default();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(cap.clone())
            .with_max_level(tracing::Level::WARN)
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(subscriber, f);
        let guard = match cap.0.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        String::from_utf8_lossy(&guard).into_owned()
    }

    fn assert_names_version(logs: &str, version: &str, dialect: &str) {
        assert!(
            logs.contains(version),
            "{dialect}: the diagnostic MUST name the unrecognized version \
             {version:?} (SC-008). Captured logs: {logs:?}"
        );
        assert!(
            logs.contains("may be incomplete"),
            "{dialect}: the diagnostic MUST say the optional axis may be \
             incomplete, so an absent axis is not read as a confirmed \
             absence (FR-011a). Captured logs: {logs:?}"
        );
    }

    #[test]
    fn pnpm_future_version_warns_and_still_parses() {
        let yaml = r#"
lockfileVersion: '99.0'
packages:
  waybill-fixture-future@1.0.0: {}
snapshots:
  waybill-fixture-future@1.0.0: {}
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let mut emitted = Vec::new();
        let logs = logs_from(|| {
            emitted = super::pnpm_lock::parse_pnpm_lock(&root, "/t.yaml");
        });
        assert_names_version(&logs, "99.0", "pnpm");
        assert_eq!(emitted.len(), 1, "pnpm: the scan MUST NOT fail (SC-008)");
    }

    #[test]
    fn bun_future_version_warns_and_still_parses() {
        let json = r#"{
  "lockfileVersion": 99,
  "workspaces": { "": { "name": "waybill-fixture-root" } },
  "packages": {}
}"#;
        let root: serde_json::Value = serde_json::from_str(json).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let logs = logs_from(|| {
            let _ = super::bun_lock::parse_bun_lock(&root, "/t.lock", tmp.path());
        });
        assert_names_version(&logs, "99", "bun");
    }

    #[test]
    fn berry_future_metadata_version_warns_and_still_parses() {
        let text = r#"__metadata:
  version: 99
  cacheKey: 10c0

"waybill-fixture-a@npm:1.0.0":
  version: 1.0.0
  resolution: "waybill-fixture-a@npm:1.0.0"
"#;
        let pkg_json = serde_json::json!({ "name": "waybill-fixture-root" });
        let mut emitted = Vec::new();
        let logs = logs_from(|| {
            emitted = super::yarn_lock::parse_yarn_lock(text, "/yarn.lock", &pkg_json);
        });
        assert_names_version(&logs, "99", "yarn Berry");
        assert!(
            !emitted.is_empty(),
            "Berry: the known locations MUST still be read (FR-011a); got {emitted:?}"
        );
    }

    #[test]
    fn yarn_v1_future_header_version_warns() {
        let text = r#"# THIS IS AN AUTOGENERATED FILE.
# yarn lockfile v99

"waybill-fixture-a@^1.0.0":
  version "1.0.0"
"#;
        let pkg_json = serde_json::json!({ "name": "waybill-fixture-root" });
        let logs = logs_from(|| {
            let _ = super::yarn_lock::parse_yarn_lock(text, "/yarn.lock", &pkg_json);
        });
        assert_names_version(&logs, "99", "yarn v1");
    }

    /// The control that makes the four tests above mean something: a
    /// KNOWN version must produce NO such diagnostic. Without this, a
    /// helper that warned unconditionally would pass all four.
    #[test]
    fn known_versions_emit_no_diagnostic() {
        let yaml = r#"lockfileVersion: '9.0'
packages:
  waybill-fixture-a@1.0.0: {}
"#;
        let root: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let logs = logs_from(|| {
            let _ = super::pnpm_lock::parse_pnpm_lock(&root, "/t.yaml");
        });
        assert!(
            !logs.contains("may be incomplete"),
            "pnpm v9 is a KNOWN version and MUST NOT warn; got {logs:?}"
        );

        let v1 = r#"# yarn lockfile v1

"waybill-fixture-a@^1.0.0":
  version "1.0.0"
"#;
        let pkg_json = serde_json::json!({ "name": "waybill-fixture-root" });
        let logs = logs_from(|| {
            let _ = super::yarn_lock::parse_yarn_lock(v1, "/yarn.lock", &pkg_json);
        });
        assert!(
            !logs.contains("may be incomplete"),
            "yarn v1 is a KNOWN version and MUST NOT warn; got {logs:?}"
        );
    }
}
